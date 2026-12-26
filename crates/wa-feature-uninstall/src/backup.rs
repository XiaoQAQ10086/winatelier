//! Backup & restore: export registry keys to `.reg` files, pack files/folders
//! into a stored (uncompressed) ZIP, write `manifest.json`, and restore from a
//! backup folder. Uses our own layout under `data\m2\backups\<id>\`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use wa_core::m2::{BackupFileEntry, BackupManifest, CleanupItem, CleanupKind};
use wa_win::fs::walk_dir;
use wa_win::proc_exec::{RunOptions, ShowMode, spawn_and_wait};
use wa_win::reg::{RegView, encode_reg_file, export_key_text, split_full_key};

use crate::data::{read_json, write_json_atomic};

// ---------------------------------------------------------------------------
// Minimal store-only ZIP (writer + sequential reader)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZipEntry {
    /// Entry name without a trailing slash (directories are flagged by `is_dir`).
    pub name: String,
    pub data: Vec<u8>,
    pub is_dir: bool,
}

fn put_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn get_u16(bytes: &[u8], at: usize) -> Result<u16, String> {
    bytes
        .get(at..at + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .ok_or_else(|| "ZIP 数据越界".to_string())
}

fn get_u32(bytes: &[u8], at: usize) -> Result<u32, String> {
    bytes
        .get(at..at + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or_else(|| "ZIP 数据越界".to_string())
}

/// Build a ZIP archive (method 0 / stored, UTF-8 file names).
pub fn build_zip(entries: &[ZipEntry]) -> Vec<u8> {
    const DOS_TIME: u16 = 0;
    const DOS_DATE: u16 = ((2026 - 1980) << 9) | (1 << 5) | 1;
    let mut out = Vec::new();
    let mut central = Vec::new();
    for e in entries {
        let name = if e.is_dir {
            format!("{}/", e.name.trim_end_matches('/'))
        } else {
            e.name.clone()
        };
        let data: &[u8] = if e.is_dir { &[] } else { &e.data };
        let crc = crc32fast::hash(data);
        let offset = out.len() as u32;
        // Local file header.
        put_u32(&mut out, 0x0403_4b50);
        put_u16(&mut out, 20);
        put_u16(&mut out, 0x0800); // UTF-8 names
        put_u16(&mut out, 0); // stored
        put_u16(&mut out, DOS_TIME);
        put_u16(&mut out, DOS_DATE);
        put_u32(&mut out, crc);
        put_u32(&mut out, data.len() as u32);
        put_u32(&mut out, data.len() as u32);
        put_u16(&mut out, name.len() as u16);
        put_u16(&mut out, 0);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
        // Central directory record.
        put_u32(&mut central, 0x0201_4b50);
        put_u16(&mut central, 20);
        put_u16(&mut central, 20);
        put_u16(&mut central, 0x0800);
        put_u16(&mut central, 0);
        put_u16(&mut central, DOS_TIME);
        put_u16(&mut central, DOS_DATE);
        put_u32(&mut central, crc);
        put_u32(&mut central, data.len() as u32);
        put_u32(&mut central, data.len() as u32);
        put_u16(&mut central, name.len() as u16);
        put_u16(&mut central, 0); // extra
        put_u16(&mut central, 0); // comment
        put_u16(&mut central, 0); // disk
        put_u16(&mut central, 0); // internal attrs
        put_u32(&mut central, 0); // external attrs
        put_u32(&mut central, offset);
        central.extend_from_slice(name.as_bytes());
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);
    // End of central directory.
    put_u32(&mut out, 0x0605_4b50);
    put_u16(&mut out, 0);
    put_u16(&mut out, 0);
    put_u16(&mut out, entries.len() as u16);
    put_u16(&mut out, entries.len() as u16);
    put_u32(&mut out, cd_size);
    put_u32(&mut out, cd_offset);
    put_u16(&mut out, 0);
    out
}

/// Parse a store-only ZIP produced by [`build_zip`] (or any store ZIP with a
/// local-header sequence). Verifies CRC32 of every entry.
pub fn parse_zip(bytes: &[u8]) -> Result<Vec<ZipEntry>, String> {
    let mut pos = 0usize;
    let mut out = Vec::new();
    while pos + 30 <= bytes.len() && get_u32(bytes, pos)? == 0x0403_4b50 {
        let _flags = get_u16(bytes, pos + 6)?;
        let method = get_u16(bytes, pos + 8)?;
        let crc = get_u32(bytes, pos + 14)?;
        let csize = get_u32(bytes, pos + 18)? as usize;
        let _usize = get_u32(bytes, pos + 22)?;
        let nlen = get_u16(bytes, pos + 26)? as usize;
        let elen = get_u16(bytes, pos + 28)? as usize;
        if method != 0 {
            return Err(format!("不支持的 ZIP 压缩方式（{method}）"));
        }
        let name_start = pos + 30;
        let name_end = name_start + nlen;
        let data_start = name_end + elen;
        let data_end = data_start + csize;
        if data_end > bytes.len() {
            return Err("ZIP 数据不完整".into());
        }
        let name = String::from_utf8_lossy(&bytes[name_start..name_end]).to_string();
        let data = bytes[data_start..data_end].to_vec();
        if crc32fast::hash(&data) != crc {
            return Err(format!("ZIP 条目校验失败：{name}"));
        }
        let is_dir = name.ends_with('/');
        out.push(ZipEntry {
            name: name.trim_end_matches('/').to_string(),
            data,
            is_dir,
        });
        pos = data_end;
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Backup creation
// ---------------------------------------------------------------------------

fn compact_stamp(unix: i64) -> String {
    let local = unix + 8 * 3600;
    let days = local.div_euclid(86400);
    let secs = local.rem_euclid(86400);
    format!(
        "{}_{:02}{:02}{:02}",
        wa_core::m2::format_date(days * 86400).replace('/', ""),
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

fn safe_component(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .take(80)
        .collect();
    if cleaned.is_empty() {
        "item".to_string()
    } else {
        cleaned
    }
}

/// Registry key path a cleanup item refers to (value items use the key part).
fn registry_source_key(item: &CleanupItem) -> Option<String> {
    match item.kind {
        CleanupKind::RegKey | CleanupKind::ContextMenu => {
            let path = item.path.split('|').next()?.trim();
            split_full_key(path).map(|_| path.to_string())
        }
        CleanupKind::RegValue | CleanupKind::Startup => {
            let (key, _) = item.path.rsplit_once('|')?;
            if key.to_ascii_uppercase().starts_with("HKEY_") {
                split_full_key(key).map(|_| key.to_string())
            } else {
                None
            }
        }
        _ => None,
    }
}

fn count_reg_values(reg_text: &str) -> u64 {
    reg_text
        .lines()
        .filter(|l| {
            let t = l.trim_start();
            !t.starts_with('[')
                && !t.starts_with("Windows Registry Editor")
                && (t.starts_with('"') || t.starts_with('@'))
        })
        .count() as u64
}

/// Create a backup package with an auto-generated id (`<timestamp>-<pid>`).
pub fn create_backup(
    backups_root: &Path,
    label: &str,
    items: &[CleanupItem],
    now: i64,
) -> Result<BackupManifest, String> {
    let id = format!("{}-{}", compact_stamp(now), std::process::id());
    create_backup_with_id(backups_root, &id, label, items, now)
}

/// Create a backup package under `backups_root/<id>/`.
pub fn create_backup_with_id(
    backups_root: &Path,
    id: &str,
    label: &str,
    items: &[CleanupItem],
    now: i64,
) -> Result<BackupManifest, String> {
    if id.is_empty() || id.contains(['/', '\\', ':']) {
        return Err("备份 ID 无效".into());
    }
    let dir = backups_root.join(id);
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建备份目录失败：{e}"))?;

    // Registry exports -----------------------------------------------------
    let mut reg_keys: Vec<String> = Vec::new();
    for item in items {
        if let Some(k) = registry_source_key(item)
            && !reg_keys.iter().any(|x| x.eq_ignore_ascii_case(&k))
        {
            reg_keys.push(k);
        }
    }
    let mut registry_files = Vec::new();
    let mut registry_entries = 0u64;
    for (n, key) in reg_keys.iter().enumerate() {
        let Some((root, sub)) = split_full_key(key) else {
            continue;
        };
        let Ok(text) = export_key_text(root, &sub, RegView::View64) else {
            continue;
        };
        registry_entries += count_reg_values(&text);
        let fname = format!("reg-{n}.reg");
        std::fs::write(dir.join(&fname), encode_reg_file(&text))
            .map_err(|e| format!("写入注册表备份失败：{e}"))?;
        registry_files.push(fname);
    }

    // Files ----------------------------------------------------------------
    let mut files: Vec<BackupFileEntry> = Vec::new();
    let mut zip_entries: Vec<ZipEntry> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut seq = 0usize;
    let mut total_bytes = 0u64;

    let add_file = |path: &Path,
                    files: &mut Vec<BackupFileEntry>,
                    zip_entries: &mut Vec<ZipEntry>,
                    seen: &mut Vec<String>,
                    seq: &mut usize,
                    total_bytes: &mut u64| {
        let key = path.to_string_lossy().to_lowercase();
        if seen.contains(&key) {
            return;
        }
        let Ok(data) = std::fs::read(path) else {
            return;
        };
        seen.push(key);
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "file".into());
        let zip_name = format!("f/{}-{}", *seq, safe_component(&name));
        *seq += 1;
        *total_bytes += data.len() as u64;
        files.push(BackupFileEntry {
            path: path.to_string_lossy().to_string(),
            is_dir: false,
            size_bytes: data.len() as u64,
            zip_name: zip_name.clone(),
        });
        zip_entries.push(ZipEntry {
            name: zip_name,
            data,
            is_dir: false,
        });
    };

    let add_dir = |path: &Path,
                   files: &mut Vec<BackupFileEntry>,
                   zip_entries: &mut Vec<ZipEntry>,
                   seen: &mut Vec<String>,
                   seq: &mut usize| {
        let key = path.to_string_lossy().to_lowercase();
        if seen.contains(&key) {
            return;
        }
        seen.push(key);
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "dir".into());
        let zip_name = format!("f/{}-{}", *seq, safe_component(&name));
        *seq += 1;
        files.push(BackupFileEntry {
            path: path.to_string_lossy().to_string(),
            is_dir: true,
            size_bytes: 0,
            zip_name: zip_name.clone(),
        });
        zip_entries.push(ZipEntry {
            name: zip_name,
            data: Vec::new(),
            is_dir: true,
        });
    };

    for item in items {
        match item.kind {
            CleanupKind::File | CleanupKind::Shortcut => {
                let p = PathBuf::from(&item.path);
                if p.is_file() {
                    add_file(
                        &p,
                        &mut files,
                        &mut zip_entries,
                        &mut seen,
                        &mut seq,
                        &mut total_bytes,
                    );
                }
            }
            CleanupKind::Folder => {
                let root = PathBuf::from(&item.path);
                if !root.is_dir() {
                    continue;
                }
                add_dir(&root, &mut files, &mut zip_entries, &mut seen, &mut seq);
                let walk = walk_dir(&root, &Default::default(), &|| false);
                // Directories first so restore recreates the tree, then files.
                for e in walk.entries.iter().filter(|e| e.is_dir) {
                    add_dir(&e.path, &mut files, &mut zip_entries, &mut seen, &mut seq);
                }
                for e in walk.entries.iter().filter(|e| !e.is_dir) {
                    add_file(
                        &e.path,
                        &mut files,
                        &mut zip_entries,
                        &mut seen,
                        &mut seq,
                        &mut total_bytes,
                    );
                }
            }
            _ => {}
        }
    }

    let zip_bytes = build_zip(&zip_entries);
    std::fs::write(dir.join("files.zip"), zip_bytes)
        .map_err(|e| format!("写入文件备份失败：{e}"))?;

    let manifest = BackupManifest {
        schema: 1,
        id: id.to_string(),
        created_at: now,
        label: label.to_string(),
        registry_files,
        files,
        registry_entries,
        total_bytes,
    };
    write_json_atomic(&dir.join("manifest.json"), &manifest)?;
    Ok(manifest)
}

// ---------------------------------------------------------------------------
// Restore / list / prune
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RestoreSummary {
    pub registry_files: usize,
    pub files: usize,
    pub dirs: usize,
}

/// Restore a backup folder: import each `.reg` and extract files to their
/// original paths. Fails with a clear message when the package is damaged.
pub fn restore_backup(backup_dir: &Path) -> Result<RestoreSummary, String> {
    let manifest: BackupManifest = read_json(&backup_dir.join("manifest.json"))
        .ok_or_else(|| "备份清单缺失或已损坏".to_string())?;
    let mut summary = RestoreSummary::default();

    for fname in &manifest.registry_files {
        let path = backup_dir.join(fname);
        if !path.is_file() {
            return Err(format!("缺少注册表备份文件：{fname}"));
        }
        let opts = RunOptions {
            show: ShowMode::Hidden,
            timeout: Some(Duration::from_secs(60)),
            kill_on_timeout: true,
            ..Default::default()
        };
        let res = spawn_and_wait(
            "reg.exe",
            &["import".to_string(), path.to_string_lossy().to_string()],
            &opts,
        )
        .map_err(|e| format!("无法运行 reg.exe：{e}"))?;
        if res.exit_code != Some(0) {
            return Err(format!(
                "导入注册表备份失败：{fname}（退出码 {:?}）",
                res.exit_code
            ));
        }
        summary.registry_files += 1;
    }

    if !manifest.files.is_empty() {
        let zip_path = backup_dir.join("files.zip");
        let bytes = std::fs::read(&zip_path).map_err(|e| format!("读取文件备份失败：{e}"))?;
        let entries = parse_zip(&bytes)?;
        let map: HashMap<&str, &ZipEntry> = entries.iter().map(|e| (e.name.as_str(), e)).collect();
        for f in &manifest.files {
            if f.is_dir {
                std::fs::create_dir_all(&f.path)
                    .map_err(|e| format!("重建目录失败：{}：{e}", f.path))?;
                summary.dirs += 1;
            } else {
                let entry = map
                    .get(f.zip_name.as_str())
                    .ok_or_else(|| format!("备份包缺少条目：{}", f.zip_name))?;
                let path = Path::new(&f.path);
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
                }
                std::fs::write(path, &entry.data)
                    .map_err(|e| format!("还原文件失败：{}：{e}", f.path))?;
                summary.files += 1;
            }
        }
    }
    Ok(summary)
}

/// Read all backup manifests under `backups_root`, newest first.
pub fn list_backups(backups_root: &Path) -> Vec<BackupManifest> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(backups_root) else {
        return out;
    };
    for entry in rd.flatten() {
        if !entry.path().is_dir() {
            continue;
        }
        if let Some(m) = read_json::<BackupManifest>(&entry.path().join("manifest.json")) {
            out.push(m);
        }
    }
    out.sort_by(|a, b| {
        b.created_at
            .cmp(&a.created_at)
            .then_with(|| b.id.cmp(&a.id))
    });
    out
}

/// Delete backups older than `max_age_secs`; returns the removed ids.
pub fn prune_backups(backups_root: &Path, max_age_secs: i64, now: i64) -> Vec<String> {
    let mut removed = Vec::new();
    for m in list_backups(backups_root) {
        if now.saturating_sub(m.created_at) > max_age_secs {
            let dir = backups_root.join(&m.id);
            if dir.is_dir() && std::fs::remove_dir_all(&dir).is_ok() {
                removed.push(m.id);
            }
        }
    }
    removed
}

/// Delete one backup folder and return whether it existed.
pub fn delete_backup(backup_dir: &Path) -> Result<(), String> {
    if !backup_dir.is_dir() {
        return Ok(());
    }
    std::fs::remove_dir_all(backup_dir).map_err(|e| format!("删除备份失败：{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wa_win::reg::{RegKey, RegRoot, delete_key_tree, key_exists, read_string};

    #[test]
    fn zip_roundtrip_and_corruption_detection() {
        let entries = vec![
            ZipEntry {
                name: "f/0-a.txt".into(),
                data: b"hello".to_vec(),
                is_dir: false,
            },
            ZipEntry {
                name: "f/1-empty".into(),
                data: Vec::new(),
                is_dir: true,
            },
            ZipEntry {
                name: "f/2-bin.dat".into(),
                data: (0u8..=255).collect(),
                is_dir: false,
            },
        ];
        let bytes = build_zip(&entries);
        let back = parse_zip(&bytes).unwrap();
        assert_eq!(back, entries);
        // Trailing central directory is ignored.
        assert_eq!(bytes[0..4], [0x50, 0x4b, 0x03, 0x04]);

        // Flip one data byte → CRC mismatch is reported.
        let mut bad = bytes.clone();
        let pos = bad.windows(5).position(|w| w == b"hello").unwrap();
        bad[pos] = b'X';
        let err = parse_zip(&bad).unwrap_err();
        assert!(err.contains("校验失败"), "{err}");
        // Truncated archive.
        assert!(parse_zip(&bytes[..40]).is_err());
        assert!(parse_zip(&[]).unwrap().is_empty());
    }

    #[test]
    fn backup_then_restore_roundtrip() {
        let pid = std::process::id();
        let base = std::env::temp_dir().join(format!(
            "wa-backup-{pid}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&base);
        let data_dir = base.join("origin");
        std::fs::create_dir_all(data_dir.join("sub")).unwrap();
        std::fs::create_dir_all(data_dir.join("empty")).unwrap();
        let f1 = data_dir.join("a.txt");
        let f2 = data_dir.join("sub").join("b.bin");
        std::fs::write(&f1, "你好 backup").unwrap();
        std::fs::write(&f2, [1u8, 2, 3, 4]).unwrap();

        let reg_rel = format!("Software\\WinAtelierTest\\bkp-{pid}");
        let _ = delete_key_tree(RegRoot::CurrentUser, &reg_rel, RegView::View64);
        let k = RegKey::create(RegRoot::CurrentUser, &reg_rel, RegView::View64).unwrap();
        k.set_string("Name", "Demo").unwrap();
        k.set_u32("Num", 7).unwrap();
        drop(k);
        let reg_full = format!("HKEY_CURRENT_USER\\{reg_rel}");
        let reg_child = format!("{reg_rel}\\Sub");
        let k = RegKey::create(RegRoot::CurrentUser, &reg_child, RegView::View64).unwrap();
        k.set_string("ChildVal", "v").unwrap();
        drop(k);

        let items = vec![
            CleanupItem::new(1, CleanupKind::File, f1.to_string_lossy().to_string()),
            CleanupItem::new(
                2,
                CleanupKind::Folder,
                data_dir.join("sub").to_string_lossy().to_string(),
            ),
            CleanupItem::new(
                3,
                CleanupKind::Folder,
                data_dir.join("empty").to_string_lossy().to_string(),
            ),
            CleanupItem::new(4, CleanupKind::RegKey, reg_full.clone()),
        ];
        let backups_root = base.join("backups");
        let now = 1_800_000_000;
        let manifest = create_backup(&backups_root, "Demo Tool", &items, now).unwrap();
        let dir = backups_root.join(&manifest.id);
        assert_eq!(manifest.schema, 1);
        assert_eq!(manifest.label, "Demo Tool");
        assert_eq!(manifest.created_at, now);
        assert_eq!(manifest.registry_files.len(), 1);
        assert_eq!(manifest.registry_entries, 3, "Name, Num and Sub\\ChildVal");
        assert!(dir.join("manifest.json").is_file());
        assert!(dir.join("files.zip").is_file());
        assert!(dir.join("reg-0.reg").is_file());
        let file_entries: Vec<_> = manifest.files.iter().filter(|f| !f.is_dir).collect();
        assert_eq!(file_entries.len(), 2);
        assert_eq!(
            file_entries.iter().map(|f| f.size_bytes).sum::<u64>(),
            "你好 backup".len() as u64 + 4
        );
        assert!(manifest.files.iter().any(|f| f.is_dir));
        assert_eq!(manifest.total_bytes, "你好 backup".len() as u64 + 4);

        // Wipe originals, then restore.
        std::fs::remove_dir_all(&data_dir).unwrap();
        delete_key_tree(RegRoot::CurrentUser, &reg_rel, RegView::View64).unwrap();
        assert!(!key_exists(RegRoot::CurrentUser, &reg_rel, RegView::View64));

        let summary = restore_backup(&dir).unwrap();
        assert_eq!(summary.registry_files, 1);
        assert_eq!(summary.files, 2);
        assert_eq!(summary.dirs, 2, "sub + empty roots");
        assert_eq!(std::fs::read_to_string(&f1).unwrap(), "你好 backup");
        assert_eq!(std::fs::read(&f2).unwrap(), vec![1u8, 2, 3, 4]);
        assert!(data_dir.join("empty").is_dir());
        assert_eq!(
            read_string(RegRoot::CurrentUser, &reg_rel, "Name", RegView::View64).as_deref(),
            Some("Demo")
        );
        assert_eq!(
            wa_win::reg::read_u32(RegRoot::CurrentUser, &reg_rel, "Num", RegView::View64),
            Some(7)
        );
        assert_eq!(
            read_string(
                RegRoot::CurrentUser,
                &reg_child,
                "ChildVal",
                RegView::View64
            )
            .as_deref(),
            Some("v")
        );

        // Listing + pruning.
        let list = list_backups(&backups_root);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, manifest.id);
        assert!(prune_backups(&backups_root, 7 * 86_400, now + 86_400).is_empty());
        let removed = prune_backups(&backups_root, 7 * 86_400, now + 8 * 86_400);
        assert_eq!(removed, vec![manifest.id.clone()]);
        assert!(!dir.exists());
        assert!(list_backups(&backups_root).is_empty());

        // Damaged packages fail cleanly.
        let bad = base.join("bad");
        std::fs::create_dir_all(&bad).unwrap();
        assert!(restore_backup(&bad).is_err());
        std::fs::write(bad.join("manifest.json"), b"{broken").unwrap();
        assert!(restore_backup(&bad).is_err());
        let manifest2 = BackupManifest {
            schema: 1,
            id: "x".into(),
            created_at: now,
            label: "X".into(),
            registry_files: vec!["reg-0.reg".into()],
            files: vec![],
            registry_entries: 0,
            total_bytes: 0,
        };
        write_json_atomic(&bad.join("manifest.json"), &manifest2).unwrap();
        assert!(
            restore_backup(&bad)
                .unwrap_err()
                .contains("缺少注册表备份文件")
        );

        let _ = delete_key_tree(RegRoot::CurrentUser, &reg_rel, RegView::View64);
        let _ = std::fs::remove_dir_all(&base);
    }
}

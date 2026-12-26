//! M2-20 & M2-21 Utility Tools:
//! - Duplicate file finder (size bucketing + CNG SHA-256 verification)
//! - Disk usage & largest-files analyzer (top subdirectories + top files)
//! - File inspector (MD5 / SHA-1 / SHA-256 / SHA-512 / CRC-32 + WinVerifyTrust signature)
//! - Safe file shredder (multi-pass overwrite + flush + random rename + delete,
//!   guarded by `clean::protect_reason` so critical system paths are never touched)

use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use wa_win::crypto::{HashAlg, SignatureInfo, hex_file, verify_signature};
use wa_win::fs::{WalkOptions, walk_dir};

use crate::clean::protect_reason;

/// One group of byte-identical files sharing the same size and SHA-256 digest.
#[derive(Clone, Debug)]
pub struct DuplicateGroup {
    pub sha256: String,
    pub size_bytes: u64,
    pub paths: Vec<PathBuf>,
}

impl DuplicateGroup {
    pub fn wasted_bytes(&self) -> u64 {
        self.size_bytes
            .saturating_mul(self.paths.len().saturating_sub(1) as u64)
    }
}

/// Find byte-identical duplicate files under `root` (`size >= min_bytes`).
pub fn find_duplicates(
    root: &Path,
    min_bytes: u64,
    cancel: &dyn Fn() -> bool,
) -> Vec<DuplicateGroup> {
    if !root.is_dir() {
        return Vec::new();
    }
    let opts = WalkOptions {
        max_entries: Some(20_000),
        ..Default::default()
    };
    let walk = walk_dir(root, &opts, cancel);
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for ent in walk.entries {
        if cancel() {
            return Vec::new();
        }
        if !ent.is_dir && ent.size >= min_bytes {
            by_size.entry(ent.size).or_default().push(ent.path);
        }
    }

    let mut groups = Vec::new();
    for (size, paths) in by_size {
        if paths.len() < 2 {
            continue;
        }
        let mut by_hash: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for p in paths {
            if cancel() {
                return groups;
            }
            if let Ok(digest) = hex_file(HashAlg::Sha256, &p) {
                by_hash.entry(digest).or_default().push(p);
            }
        }
        for (sha256, dup_paths) in by_hash {
            if dup_paths.len() >= 2 {
                groups.push(DuplicateGroup {
                    sha256,
                    size_bytes: size,
                    paths: dup_paths,
                });
            }
        }
    }
    groups.sort_by_key(|a| std::cmp::Reverse(a.wasted_bytes()));
    groups
}

/// Disk-usage breakdown for a root directory.
#[derive(Clone, Debug, Default)]
pub struct DiskUsageReport {
    pub total_bytes: u64,
    pub file_count: u64,
    pub dir_count: u64,
    /// `(path, bytes)` sorted descending.
    pub top_files: Vec<(PathBuf, u64)>,
    /// Immediate child folders `(folder_name, bytes)` sorted descending.
    pub top_folders: Vec<(String, u64)>,
}

/// Analyze disk usage under `root`, returning top `limit` files & child folders.
pub fn analyze_disk_usage(root: &Path, limit: usize, cancel: &dyn Fn() -> bool) -> DiskUsageReport {
    if !root.is_dir() {
        return DiskUsageReport::default();
    }
    let opts = WalkOptions {
        max_entries: Some(50_000),
        ..Default::default()
    };
    let walk = walk_dir(root, &opts, cancel);
    let mut files: Vec<(PathBuf, u64)> = Vec::new();
    let mut folder_totals: HashMap<String, u64> = HashMap::new();

    for ent in walk.entries {
        if ent.is_dir {
            continue;
        }
        if let Ok(rel) = ent.path.strip_prefix(root)
            && let Some(first) = rel.components().next()
        {
            let name = first.as_os_str().to_string_lossy().to_string();
            *folder_totals.entry(name).or_insert(0) += ent.size;
        }
        files.push((ent.path, ent.size));
    }

    files.sort_by_key(|a| std::cmp::Reverse(a.1));
    files.truncate(limit);

    let mut top_folders: Vec<(String, u64)> = folder_totals.into_iter().collect();
    top_folders.sort_by_key(|a| std::cmp::Reverse(a.1));
    top_folders.truncate(limit);

    DiskUsageReport {
        total_bytes: walk.total_size,
        file_count: walk.file_count,
        dir_count: walk.dir_count,
        top_files: files,
        top_folders,
    }
}

/// Hash + Authenticode signature inspection result for one file.
#[derive(Clone, Debug)]
pub struct FileInspectResult {
    pub path: PathBuf,
    pub size_bytes: u64,
    pub md5: String,
    pub sha1: String,
    pub sha256: String,
    pub sha512: String,
    pub crc32_hex: String,
    pub signature: SignatureInfo,
}

/// Compute MD5/SHA-1/SHA-256/SHA-512/CRC-32 in a single streaming pass and
/// verify Authenticode / Windows Security Catalog digital signature.
pub fn inspect_file(path: &Path) -> Result<FileInspectResult, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("无法读取文件信息：{e}"))?;
    if !meta.is_file() {
        return Err("目标不是普通文件".into());
    }
    let digests =
        wa_win::crypto::hash_all_file(path).map_err(|e| format!("文件哈希计算失败：{e}"))?;
    let signature = verify_signature(path);
    Ok(FileInspectResult {
        path: path.to_path_buf(),
        size_bytes: meta.len(),
        md5: digests.md5,
        sha1: digests.sha1,
        sha256: digests.sha256,
        sha512: digests.sha512,
        crc32_hex: format!("{:08x}", digests.crc32),
        signature,
    })
}

/// Securely shred a single file by overwriting its bytes for `passes` rounds
/// (clamped to `1..=7`), syncing to disk, renaming to a neutral placeholder,
/// and removing it. Refuses symlinks and protected Windows system paths.
pub fn shred_file(path: &Path, passes: u8) -> Result<(), String> {
    let sym = std::fs::symlink_metadata(path).map_err(|e| format!("无法访问文件：{e}"))?;
    if sym.file_type().is_symlink() {
        return Err("安全拦截：禁止粉碎符号链接/重解析点".into());
    }
    if !sym.is_file() {
        return Err("仅支持粉碎普通文件".into());
    }
    let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let canon_str = canonical.to_string_lossy();
    let check_str = canon_str.strip_prefix(r"\\?\").unwrap_or(&canon_str);
    if let Some(reason) = protect_reason(check_str) {
        return Err(format!("受保护路径禁止粉碎：{reason}"));
    }
    let meta = sym;
    // Clear read-only attribute if set (Windows-only crate).
    let mut perms = meta.permissions();
    if perms.readonly() {
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        let _ = std::fs::set_permissions(path, perms);
    }

    let len = meta.len();
    let rounds = passes.clamp(1, 7);
    {
        let mut f = OpenOptions::new()
            .write(true)
            .open(path)
            .map_err(|e| format!("无法打开文件进行覆盖写入：{e}"))?;
        let mut buf = vec![0u8; 64 * 1024];
        let mut seed = 0x9E37_79B9_7F4A_7C15u64 ^ len;
        for round in 0..rounds {
            f.seek(SeekFrom::Start(0))
                .map_err(|e| format!("定位文件头失败：{e}"))?;
            match round % 3 {
                0 => buf.fill(0x00),
                1 => buf.fill(0xFF),
                _ => {
                    for b in &mut buf {
                        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                        *b = (seed >> 33) as u8;
                    }
                }
            }
            let mut rem = len;
            while rem > 0 {
                let chunk = (rem as usize).min(buf.len());
                f.write_all(&buf[..chunk])
                    .map_err(|e| format!("覆盖写入失败：{e}"))?;
                rem -= chunk as u64;
            }
            let _ = f.sync_all();
        }
    }

    // Rename before unlink to obscure original filename in MFT.
    let final_path = if let Some(parent) = path.parent() {
        let renamed = parent.join(format!("_wa_shred_{}.tmp", std::process::id()));
        if std::fs::rename(path, &renamed).is_ok() {
            renamed
        } else {
            path.to_path_buf()
        }
    } else {
        path.to_path_buf()
    };
    std::fs::remove_file(&final_path).map_err(|e| format!("删除文件失败：{e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_disk_inspect_and_shred_work_end_to_end() {
        let root = std::env::temp_dir().join(format!("wa-tools-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let sub = root.join("sub");
        std::fs::create_dir_all(&sub).unwrap();

        let f1 = root.join("a.bin");
        let f2 = sub.join("a_copy.bin");
        let f3 = sub.join("unique.bin");
        std::fs::write(&f1, b"duplicate payload 1234567890").unwrap();
        std::fs::write(&f2, b"duplicate payload 1234567890").unwrap();
        std::fs::write(&f3, b"different content").unwrap();

        let dups = find_duplicates(&root, 1, &|| false);
        assert_eq!(dups.len(), 1);
        assert_eq!(dups[0].paths.len(), 2);
        assert_eq!(dups[0].wasted_bytes(), 28);

        let disk = analyze_disk_usage(&root, 10, &|| false);
        assert_eq!(disk.file_count, 3);
        assert_eq!(disk.total_bytes, 28 + 28 + 17);

        let info = inspect_file(&f1).unwrap();
        assert_eq!(info.sha256, dups[0].sha256);
        assert_eq!(info.md5.len(), 32);
        assert_eq!(info.crc32_hex.len(), 8);

        // Protected system path is blocked
        assert!(shred_file(Path::new(r"C:\Windows\System32\kernel32.dll"), 1).is_err());

        // Temp file shreds cleanly
        shred_file(&f3, 3).unwrap();
        assert!(!f3.exists());

        let _ = std::fs::remove_dir_all(&root);
    }
}

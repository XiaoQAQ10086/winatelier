//! M3: small, explicitly reversible Windows tuning catalogue.
//!
//! Every change follows the same transaction boundary:
//! 1. read and journal the exact original registry value/type (or absence);
//! 2. export each touched key that already exists as a UTF-16 `.reg` snapshot;
//! 3. persist `tweak-rollback.json` **before** changing anything;
//! 4. write, read back, and automatically restore the snapshots on failure;
//! 5. append an audit line. [`TweakService::rollback_last`] restores exact
//!    original values rather than deleting values or hard-coding defaults.
//!
//! No `unsafe` and no direct Win32 here: all OS access goes through `wa-win`.

pub mod backup;
pub mod catalog;
pub mod ext_rules;
pub mod hardware;
pub mod sys_actions;
pub mod webview2_lite;

use std::fmt::Write as _;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
pub use wa_compat::{CompatOutcome, OsRequirement};
use wa_win::reg::{RegData, RegKey, RegRoot, RegView};

pub use catalog::{
    Category, RegOp, RestartNeed, RiskLevel, TweakChoice, TweakId, TweakMeta, TweakReading,
};

const VIEW: RegView = RegView::View64;
const JOURNAL_FILE: &str = "tweak-rollback.json";
const BACKUPS_DIR: &str = "tweak-backups";

/// Cached Windows build number (e.g. `19045` = Win10 22H2, `22631` = Win11 23H2,
/// `26100` = Win11 24H2, `26300` = Win11 26H2). Returns `0` if unreadable.
pub fn current_os_build() -> u32 {
    static BUILD: OnceLock<u32> = OnceLock::new();
    *BUILD.get_or_init(|| {
        wa_win::reg::read_string(
            RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "CurrentBuildNumber",
            VIEW,
        )
        .and_then(|s| s.trim().parse::<u32>().ok())
        .unwrap_or(0)
    })
}

/// Concise human-readable summary of the host OS build (e.g. `Windows 11 26H2 · Build 26300`).
pub fn current_os_summary() -> String {
    static SUMMARY: OnceLock<String> = OnceLock::new();
    SUMMARY
        .get_or_init(|| {
            let build = current_os_build();
            let family = wa_compat::os_family_label(build);
            let disp = wa_win::reg::read_string(
                RegRoot::LocalMachine,
                r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
                "DisplayVersion",
                VIEW,
            )
            .unwrap_or_default();
            if build == 0 {
                "Windows".to_string()
            } else if disp.trim().is_empty() {
                format!("{family} · Build {build}")
            } else {
                format!("{family} {} · Build {build}", disp.trim())
            }
        })
        .clone()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SavedRegData {
    String(String),
    ExpandString(String),
    MultiString(Vec<String>),
    Dword(u32),
    Qword(u64),
    Binary(Vec<u8>),
    Other(u32, Vec<u8>),
}

impl From<&RegData> for SavedRegData {
    fn from(value: &RegData) -> Self {
        match value {
            RegData::String(s) => Self::String(s.clone()),
            RegData::ExpandString(s) => Self::ExpandString(s.clone()),
            RegData::MultiString(v) => Self::MultiString(v.clone()),
            RegData::Dword(v) => Self::Dword(*v),
            RegData::Qword(v) => Self::Qword(*v),
            RegData::Binary(v) => Self::Binary(v.clone()),
            RegData::Other(ty, v) => Self::Other(*ty, v.clone()),
        }
    }
}

impl SavedRegData {
    fn to_reg_data(&self) -> RegData {
        match self {
            Self::String(s) => RegData::String(s.clone()),
            Self::ExpandString(s) => RegData::ExpandString(s.clone()),
            Self::MultiString(v) => RegData::MultiString(v.clone()),
            Self::Dword(v) => RegData::Dword(*v),
            Self::Qword(v) => RegData::Qword(*v),
            Self::Binary(v) => RegData::Binary(v.clone()),
            Self::Other(ty, v) => RegData::Other(*ty, v.clone()),
        }
    }

    pub fn kind_label(&self) -> &'static str {
        match self {
            Self::String(_) => "REG_SZ",
            Self::ExpandString(_) => "REG_EXPAND_SZ",
            Self::MultiString(_) => "REG_MULTI_SZ",
            Self::Dword(_) => "REG_DWORD",
            Self::Qword(_) => "REG_QWORD",
            Self::Binary(_) => "REG_BINARY",
            Self::Other(_, _) => "REG_OTHER",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegSnapshot {
    /// Full hive name, e.g. `HKEY_CURRENT_USER`.
    pub root: String,
    pub subkey: String,
    pub name: String,
    /// False means the value did not exist (even if its parent key did).
    pub existed: bool,
    #[serde(default)]
    pub original: Option<SavedRegData>,
}

impl RegSnapshot {
    pub fn full_path(&self) -> String {
        format!(r"{}\{}\{}", self.root, self.subkey, self.name)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RollbackRecord {
    pub seq: u64,
    pub tweak_id: TweakId,
    pub title: String,
    #[serde(default)]
    pub requested_choice: TweakChoice,
    #[serde(default)]
    pub previous_choice: Option<TweakChoice>,
    pub timestamp: String,
    pub snapshots: Vec<RegSnapshot>,
    /// Existing keys exported before the write, relative to the data folder.
    pub reg_files: Vec<String>,
    #[serde(default)]
    pub restored: bool,
    #[serde(default)]
    pub restored_at: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct RollbackJournal {
    version: u32,
    records: Vec<RollbackRecord>,
}

impl Default for RollbackJournal {
    fn default() -> Self {
        Self {
            version: 1,
            records: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct TweakStatus {
    pub meta: TweakMeta,
    /// Live choice/third-state. `None` when the read failed or the tweak does not
    /// apply to the host OS build (`!compat.supported`).
    pub reading: Option<TweakReading>,
    pub error: Option<String>,
    pub compat: CompatOutcome,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TweakOutcome {
    pub seq: u64,
    pub changed: usize,
    pub backup_dir: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RollbackOutcome {
    pub seq: u64,
    pub restored_values: usize,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct TweakService {
    data_dir: PathBuf,
}

fn io_err(context: &str, err: impl std::fmt::Display) -> String {
    format!("{context}：{err}")
}

impl TweakService {
    pub fn new(data_dir: impl AsRef<Path>) -> Self {
        Self {
            data_dir: data_dir.as_ref().to_path_buf(),
        }
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn journal_path(&self) -> PathBuf {
        self.data_dir.join(JOURNAL_FILE)
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.data_dir.join(BACKUPS_DIR)
    }

    pub fn audit_path(&self) -> PathBuf {
        self.data_dir.join("logs").join("tweak-audit.log")
    }

    fn read_journal(&self) -> Result<RollbackJournal, String> {
        let path = self.journal_path();
        let bytes = match std::fs::read(&path) {
            Ok(v) => v,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(RollbackJournal::default());
            }
            Err(e) => return Err(io_err("读取回滚日志失败", e)),
        };
        let journal: RollbackJournal = serde_json::from_slice(&bytes)
            .map_err(|e| format!("回滚日志 {} 损坏，已拒绝继续修改：{e}", path.display()))?;
        if journal.version != 1 {
            return Err(format!("不支持的回滚日志版本 {}", journal.version));
        }
        Ok(journal)
    }

    fn save_journal(&self, journal: &RollbackJournal) -> Result<(), String> {
        std::fs::create_dir_all(&self.data_dir).map_err(|e| io_err("创建数据目录失败", e))?;
        let path = self.journal_path();
        let json = serde_json::to_string_pretty(journal)
            .map_err(|e| format!("序列化回滚日志失败：{e}"))?;
        let tmp = self.data_dir.join("tweak-rollback.json.tmp");
        std::fs::write(&tmp, json.as_bytes()).map_err(|e| io_err("写回滚日志临时文件失败", e))?;
        if std::fs::rename(&tmp, &path).is_err() {
            // Windows rename does not replace an existing destination.
            std::fs::write(&path, json.as_bytes()).map_err(|e| io_err("写回滚日志失败", e))?;
            let _ = std::fs::remove_file(&tmp);
        }
        Ok(())
    }

    fn audit(&self, text: &str) {
        let path = self.audit_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(
                file,
                "{} | 系统调优 | {}",
                wa_win::local_time_string(),
                text
            );
        }
    }

    /// Read live state for every catalog entry. Strictly read-only.
    pub fn list_status(&self) -> Vec<TweakStatus> {
        let build = current_os_build();
        TweakId::ALL
            .iter()
            .map(|&id| {
                let meta = id.meta();
                let compat = wa_compat::check_requirement(id.os_requirement(), build);
                if !compat.supported {
                    return TweakStatus {
                        meta,
                        reading: None,
                        error: None,
                        compat,
                    };
                }
                match id.read_state() {
                    Ok(reading) => TweakStatus {
                        meta,
                        reading: Some(reading),
                        error: None,
                        compat,
                    },
                    Err(error) => TweakStatus {
                        meta,
                        reading: None,
                        error: Some(error),
                        compat,
                    },
                }
            })
            .collect()
    }

    pub fn pending_count(&self) -> Result<usize, String> {
        Ok(self
            .read_journal()?
            .records
            .iter()
            .filter(|r| !r.restored)
            .count())
    }

    /// Snapshot and apply one catalogue entry.
    pub fn apply(&self, id: TweakId, choice: TweakChoice) -> Result<TweakOutcome, String> {
        let compat = wa_compat::check_requirement(id.os_requirement(), current_os_build());
        if !compat.supported {
            return Err(format!(
                "当前系统不适用「{}」：{}",
                id.meta().title_zh,
                compat.reason_zh.as_deref().unwrap_or("版本不兼容")
            ));
        }
        let meta = id.meta();
        let ops = id.actions(choice)?;
        self.apply_plan(id, meta.title_zh, choice, &ops)
    }

    fn apply_plan(
        &self,
        id: TweakId,
        title: &str,
        choice: TweakChoice,
        ops: &[RegOp],
    ) -> Result<TweakOutcome, String> {
        if ops.is_empty() {
            return Err("该功能没有可执行的注册表操作".to_string());
        }
        validate_plan(ops)?;
        let mut journal = self.read_journal()?;
        let previous_choice = id.read_state().ok().and_then(|r| r.choice);
        let seq = journal.records.iter().map(|r| r.seq).max().unwrap_or(0) + 1;
        let backup_rel = format!("{BACKUPS_DIR}/record-{seq:06}");
        let backup_dir = self
            .data_dir
            .join(BACKUPS_DIR)
            .join(format!("record-{seq:06}"));
        std::fs::create_dir_all(&backup_dir).map_err(|e| io_err("创建备份目录失败", e))?;

        // Capture exact original values/types first.
        let mut snapshots = Vec::with_capacity(ops.len());
        for op in ops {
            snapshots.push(capture_snapshot(op.root, op.subkey, op.name)?);
        }

        // Export existing parent keys to UTF-16 .reg files before any write.
        let mut reg_files = Vec::new();
        let mut exported: Vec<(RegRoot, &'static str)> = Vec::new();
        for op in ops {
            if exported
                .iter()
                .any(|(r, k)| *r == op.root && *k == op.subkey)
            {
                continue;
            }
            exported.push((op.root, op.subkey));
            if !wa_win::reg::key_exists(op.root, op.subkey, VIEW) {
                continue;
            }
            let leaf = op.subkey.rsplit('\\').next().unwrap_or("key");
            let safe: String = leaf
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                        c
                    } else {
                        '_'
                    }
                })
                .take(40)
                .collect();
            let filename = format!("{:02}-{}.reg", reg_files.len() + 1, safe);
            let path = backup_dir.join(&filename);
            wa_win::reg::export_key_file(op.root, op.subkey, VIEW, &path)
                .map_err(|e| format!("导出原始注册表失败（错误 {}），未修改任何值", e.0))?;
            reg_files.push(format!("{backup_rel}/{filename}"));
        }

        let record = RollbackRecord {
            seq,
            tweak_id: id,
            title: title.to_string(),
            requested_choice: choice,
            previous_choice,
            timestamp: wa_win::local_time_string(),
            snapshots: snapshots.clone(),
            reg_files,
            restored: false,
            restored_at: None,
        };
        // The journal is durable before the first registry write.
        journal.records.push(record.clone());
        self.save_journal(&journal)?;

        let mut failed: Option<String> = None;
        for op in ops {
            if let Err(e) = apply_op(op) {
                failed = Some(format!(r"{}\{}: {e}", op.root.name(), op.subkey));
                break;
            }
            if let Err(e) = verify_op(op) {
                failed = Some(e);
                break;
            }
        }

        if let Some(reason) = failed {
            let restore = self.restore_snapshots(&record.snapshots);
            if let Some(last) = journal.records.last_mut() {
                last.restored = restore.is_ok();
                last.restored_at = Some(wa_win::local_time_string());
            }
            let _ = self.save_journal(&journal);
            let tail = if restore.is_ok() {
                "已自动按原值回滚"
            } else {
                "自动回滚未完全成功，请使用回滚日志/快照手工恢复"
            };
            self.audit(&format!("失败 #{seq} 「{title}」{reason}；{tail}"));
            return Err(format!("设置失败：{reason}；{tail}"));
        }

        // Post-apply shell notifications & CLSID cleanup matching upstream Win11EasyConfig / Dism++.
        match id {
            TweakId::ClassicContextMenu if choice == TweakChoice::First => {
                for clsid in [
                    r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}",
                    r"Software\Classes\CLSID\{51668040-5e31-4023-bbe3-149163bd80f1}",
                ] {
                    let _ = wa_win::reg::delete_key_tree(RegRoot::CurrentUser, clsid, VIEW);
                }
            }
            TweakId::EnableFastStartup if choice == TweakChoice::First => {
                use std::os::windows::process::CommandExt;
                let sys_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
                if !std::path::Path::new(&format!(r"{sys_drive}\hiberfil.sys")).exists() {
                    let _ = std::process::Command::new("powercfg.exe")
                        .args(["/h", "on"])
                        .creation_flags(0x0800_0000)
                        .status();
                }
            }
            TweakId::RemoveShortcutArrow
            | TweakId::RemoveShieldOverlay
            | TweakId::RemoveShortcutSuffix => {
                wa_win::shell::refresh_icon_cache();
            }
            TweakId::ShowFileExtensions
            | TweakId::ShowHiddenFiles
            | TweakId::AlwaysShowIcons
            | TweakId::ShowFullPathTitle
            | TweakId::CenterTaskbarIcons
            | TweakId::ShowTaskViewButton
            | TweakId::ShowChatButton
            | TweakId::SecondsInTrayClock => {
                wa_win::shell::notify_tray_settings();
            }
            _ => {}
        }

        let meta = id.meta();
        let option = meta.option_zh[choice.index()];

        // Reconcile against any earlier pending record for this same tweak:
        // - If user manually reverted back to the original pre-WinAtelier state,
        //   remove all pending records for `id` so Backup & Restore stays clean.
        // - If user changed a multi-choice tweak to another non-original value,
        //   collapse into the earliest pending record preserving original snapshots.
        if let Some(orig_pos) = journal
            .records
            .iter()
            .position(|r| r.tweak_id == id && !r.restored && r.seq != seq)
        {
            let orig = journal.records[orig_pos].clone();
            let snapshots_back_to_orig = !orig.snapshots.is_empty()
                && orig.snapshots.iter().all(|s| {
                    RegRoot::parse(&s.root)
                        .and_then(|root| capture_snapshot(root, &s.subkey, &s.name).ok())
                        .is_some_and(|cur| cur == *s)
                });
            let reverted = orig.previous_choice == Some(choice) || snapshots_back_to_orig;

            if reverted {
                let removed_seqs: Vec<u64> = journal
                    .records
                    .iter()
                    .filter(|r| r.tweak_id == id && !r.restored)
                    .map(|r| r.seq)
                    .collect();
                journal
                    .records
                    .retain(|r| !(r.tweak_id == id && !r.restored));
                self.save_journal(&journal)?;
                for rseq in removed_seqs {
                    let dir = self
                        .data_dir
                        .join(BACKUPS_DIR)
                        .join(format!("record-{rseq:06}"));
                    let _ = std::fs::remove_dir_all(dir);
                }
                let msg = format!(
                    "「{}」已恢复为修改前状态「{}」，已自动移除对应备份记录",
                    title, option
                );
                self.audit(&msg);
                return Ok(TweakOutcome {
                    seq: orig.seq,
                    changed: ops.len(),
                    backup_dir: String::new(),
                    message: msg,
                });
            }

            // Still modified -> preserve earliest baseline snapshots & remove redundant records.
            let keep_seq = orig.seq;
            let dropped_seqs: Vec<u64> = journal
                .records
                .iter()
                .filter(|r| r.tweak_id == id && !r.restored && r.seq != keep_seq)
                .map(|r| r.seq)
                .collect();
            journal.records[orig_pos].requested_choice = choice;
            journal.records[orig_pos].timestamp = wa_win::local_time_string();
            journal
                .records
                .retain(|r| !(r.tweak_id == id && !r.restored && r.seq != keep_seq));
            self.save_journal(&journal)?;
            for dseq in dropped_seqs {
                let dir = self
                    .data_dir
                    .join(BACKUPS_DIR)
                    .join(format!("record-{dseq:06}"));
                let _ = std::fs::remove_dir_all(dir);
            }
            let msg = format!(
                "「{}」已更新为「{}」：写入并回读校验 {} 个值（沿用原始备份 #{keep_seq}）",
                title,
                option,
                ops.len()
            );
            self.audit(&msg);
            return Ok(TweakOutcome {
                seq: keep_seq,
                changed: ops.len(),
                backup_dir: format!("{BACKUPS_DIR}/record-{keep_seq:06}"),
                message: msg,
            });
        }

        let msg = format!(
            "「{}」已设为「{}」：写入并回读校验 {} 个值，原值已保存为记录 #{seq}",
            title,
            option,
            ops.len()
        );
        self.audit(&format!(
            "应用 #{seq} 「{title}」 choice={choice:?} option={option}，{} 个值，备份目录 {backup_rel}；{msg}",
            ops.len()
        ));
        Ok(TweakOutcome {
            seq,
            changed: ops.len(),
            backup_dir: backup_rel,
            message: msg,
        })
    }

    /// List all rollback journal records (both pending and previously restored).
    pub fn list_records(&self) -> Vec<RollbackRecord> {
        self.read_journal().map(|j| j.records).unwrap_or_default()
    }

    /// Restore a specific historical record by its sequence number `seq`.
    pub fn rollback_by_seq(&self, seq: u64) -> Result<RollbackOutcome, String> {
        let mut journal = self.read_journal()?;
        let Some(index) = journal.records.iter().position(|r| r.seq == seq) else {
            return Err(format!("未找到调优备份记录 #{seq}"));
        };
        if journal.records[index].restored {
            return Err(format!("记录 #{seq} 已经还原过"));
        }
        let record = journal.records[index].clone();
        let count = record.snapshots.len();
        self.restore_snapshots(&record.snapshots).map_err(|e| {
            self.audit(&format!("还原失败 #{} 「{}」{e}", record.seq, record.title));
            format!("还原记录 #{} 失败：{e}", record.seq)
        })?;
        journal.records[index].restored = true;
        journal.records[index].restored_at = Some(wa_win::local_time_string());
        self.save_journal(&journal)?;
        wa_win::shell::notify_tray_settings();
        wa_win::shell::refresh_icon_cache();
        let msg = format!(
            "已按原值还原记录 #{}「{}」的 {count} 个注册表值",
            record.seq, record.title
        );
        self.audit(&msg);
        Ok(RollbackOutcome {
            seq: record.seq,
            restored_values: count,
            message: msg,
        })
    }

    /// Timestamp of the most recent un-restored rollback record (for chronological undo).
    pub fn latest_pending_timestamp(&self) -> Option<String> {
        self.read_journal()
            .ok()?
            .records
            .into_iter()
            .rev()
            .find(|r| !r.restored)
            .map(|r| r.timestamp)
    }

    /// Restore the most recent record that has not been marked restored.
    pub fn rollback_last(&self) -> Result<RollbackOutcome, String> {
        let mut journal = self.read_journal()?;
        let Some(index) = journal.records.iter().rposition(|r| !r.restored) else {
            return Err("没有可还原的调优记录".to_string());
        };
        let record = journal.records[index].clone();
        let count = record.snapshots.len();
        self.restore_snapshots(&record.snapshots).map_err(|e| {
            self.audit(&format!("还原失败 #{} 「{}」{e}", record.seq, record.title));
            format!("还原记录 #{} 失败：{e}", record.seq)
        })?;
        journal.records[index].restored = true;
        journal.records[index].restored_at = Some(wa_win::local_time_string());
        self.save_journal(&journal)?;
        wa_win::shell::notify_tray_settings();
        wa_win::shell::refresh_icon_cache();
        let msg = format!(
            "已按原值还原记录 #{}「{}」的 {count} 个注册表值",
            record.seq, record.title
        );
        self.audit(&msg);
        Ok(RollbackOutcome {
            seq: record.seq,
            restored_values: count,
            message: msg,
        })
    }

    fn restore_snapshots(&self, snapshots: &[RegSnapshot]) -> Result<(), String> {
        let mut errors = Vec::new();
        for snap in snapshots.iter().rev() {
            let result = (|| -> Result<(), String> {
                let root = RegRoot::parse(&snap.root)
                    .ok_or_else(|| format!("未知注册表根 {}", snap.root))?;
                if snap.existed {
                    let data = snap
                        .original
                        .as_ref()
                        .ok_or_else(|| "快照缺少原始数据".to_string())?;
                    let reg = data.to_reg_data();
                    let key = RegKey::create(root, &snap.subkey, VIEW)
                        .map_err(|e| format!("打开/创建键失败（错误 {}）", e.0))?;
                    key.set_value(&snap.name, &reg)
                        .map_err(|e| format!("写回原值失败（错误 {}）", e.0))?;
                    let actual = wa_win::reg::read_value(root, &snap.subkey, &snap.name, VIEW);
                    if actual != Some(reg) {
                        return Err("写回后回读与原值不一致".to_string());
                    }
                } else {
                    wa_win::reg::delete_value(root, &snap.subkey, &snap.name, VIEW)
                        .map_err(|e| format!("删除新增值失败（错误 {}）", e.0))?;
                    if wa_win::reg::read_value(root, &snap.subkey, &snap.name, VIEW).is_some() {
                        return Err("删除新增值后回读仍存在".to_string());
                    }
                    // For HKCU CLSID overrides (such as Win11 Classic Context Menu),
                    // Windows checks key existence rather than just the default value,
                    // so prune the empty created InprocServer32 & parent CLSID keys.
                    let lower_sub = snap.subkey.to_lowercase();
                    if root == RegRoot::CurrentUser
                        && lower_sub.starts_with(r"software\classes\clsid\{")
                    {
                        prune_empty_clsid_chain(root, &snap.subkey, VIEW);
                    }
                }
                Ok(())
            })();
            if let Err(e) = result {
                errors.push(format!("{}：{e}", snap.full_path()));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("；"))
        }
    }
}

/// Remove an empty `Software\Classes\CLSID\{guid}\InprocServer32` key and its
/// empty `{guid}` parent key after deleting a newly-added value on rollback.
fn prune_empty_clsid_chain(root: RegRoot, subkey: &str, view: RegView) {
    let mut cur = subkey.trim_matches('\\').to_string();
    for _ in 0..3 {
        if cur.eq_ignore_ascii_case(r"software\classes\clsid")
            || !cur.to_lowercase().starts_with(r"software\classes\clsid\{")
        {
            break;
        }
        let is_empty = RegKey::open_read(root, &cur, view).ok().is_some_and(|k| {
            k.enum_subkeys().map(|s| s.is_empty()).unwrap_or(false)
                && k.enum_values().map(|v| v.is_empty()).unwrap_or(false)
        });
        if !is_empty {
            break;
        }
        let _ = wa_win::reg::delete_key_tree(root, &cur, view);
        match cur.rsplit_once('\\') {
            Some((parent, _)) => cur = parent.to_string(),
            None => break,
        }
    }
}

fn validate_plan(ops: &[RegOp]) -> Result<(), String> {
    for (i, op) in ops.iter().enumerate() {
        if op.subkey.trim_matches('\\').is_empty() && op.root == RegRoot::LocalMachine {
            return Err("拒绝写入注册表根键".to_string());
        }
        for other in &ops[..i] {
            if other.root == op.root
                && other.subkey.eq_ignore_ascii_case(op.subkey)
                && other.name.eq_ignore_ascii_case(op.name)
            {
                return Err(format!("内部错误：同一值出现重复操作 {}", op.name));
            }
        }
    }
    Ok(())
}

fn capture_snapshot(root: RegRoot, subkey: &str, name: &str) -> Result<RegSnapshot, String> {
    let key = match RegKey::open_read(root, subkey, VIEW) {
        Ok(k) => Some(k),
        Err(e) if e.0 == 2 => None,
        Err(e) => {
            return Err(format!(
                "读取原值时无法打开 {}\\{}（错误 {}），未修改任何设置",
                root.name(),
                subkey,
                e.0
            ));
        }
    };
    let value = match key {
        Some(key) => key
            .get_value(name)
            .map_err(|e| format!("读取原值 {name} 失败（错误 {}），未修改任何设置", e.0))?,
        None => None,
    };
    Ok(RegSnapshot {
        root: root.name().to_string(),
        subkey: subkey.to_string(),
        name: name.to_string(),
        existed: value.is_some(),
        original: value.as_ref().map(SavedRegData::from),
    })
}

fn apply_op(op: &RegOp) -> Result<(), String> {
    match &op.desired {
        Some(data) => {
            let key = RegKey::create(op.root, op.subkey, VIEW)
                .map_err(|e| format!("创建/打开注册表键失败（错误 {}）", e.0))?;
            key.set_value(op.name, data)
                .map_err(|e| format!("写入值失败（错误 {}）", e.0))
        }
        None => wa_win::reg::delete_value(op.root, op.subkey, op.name, VIEW)
            .map_err(|e| format!("删除值失败（错误 {}）", e.0)),
    }
}

fn verify_op(op: &RegOp) -> Result<(), String> {
    let actual = wa_win::reg::read_value(op.root, op.subkey, op.name, VIEW);
    if actual == op.desired {
        Ok(())
    } else {
        Err(format!(
            "回读校验失败：{}\\{}\\{}",
            op.root.name(),
            op.subkey,
            if op.name.is_empty() {
                "(默认值)"
            } else {
                op.name
            }
        ))
    }
}

/// Render a compact audit summary (also useful to UI/tests without Win32).
pub fn describe_snapshot(snapshot: &RegSnapshot) -> String {
    let mut out = String::new();
    let _ = write!(
        out,
        "{} => ",
        if snapshot.name.is_empty() {
            "(默认值)"
        } else {
            &snapshot.name
        }
    );
    match (&snapshot.original, snapshot.existed) {
        (Some(SavedRegData::Dword(v)), _) => {
            let _ = write!(out, "REG_DWORD 0x{v:08X} ({v})");
        }
        (Some(data), _) => {
            out.push_str(data.kind_label());
        }
        _ => out.push_str("不存在"),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture {
        data: PathBuf,
        key: String,
    }

    impl Fixture {
        fn new(tag: &str) -> Self {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let data = std::env::temp_dir().join(format!(
                "wa-tweak-test-{tag}-{}-{stamp}",
                std::process::id()
            ));
            let key = format!(
                r"Software\WinAtelierTest\Tweak-{tag}-{}-{stamp}",
                std::process::id()
            );
            let _ = wa_win::reg::delete_key_tree(RegRoot::CurrentUser, &key, VIEW);
            Self { data, key }
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = wa_win::reg::delete_key_tree(RegRoot::CurrentUser, &self.key, VIEW);
            let _ = std::fs::remove_dir_all(&self.data);
        }
    }

    #[test]
    fn catalogue_is_unique_and_every_entry_has_a_reversible_plan() {
        let set: std::collections::HashSet<_> = TweakId::ALL.iter().copied().collect();
        assert_eq!(set.len(), TweakId::ALL.len());
        assert_eq!(TweakId::ALL.len(), 44);
        for id in TweakId::ALL {
            let m = id.meta();
            assert_eq!(m.id, id);
            assert!(!m.title_zh.is_empty() && !m.title_en.is_empty());
            assert!(!m.description_zh.is_empty() && !m.description_en.is_empty());
            if id == TweakId::BlockFeatureUpdates {
                // Depends on the host's DisplayVersion; only validate it when readable.
                if wa_win::reg::read_string(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
                    "DisplayVersion",
                    VIEW,
                )
                .is_some()
                {
                    assert!(!id.actions(TweakChoice::First).unwrap().is_empty());
                }
            } else {
                assert!(
                    !id.actions(TweakChoice::First).unwrap().is_empty(),
                    "{id:?}"
                );
            }
            assert!(
                !id.actions(TweakChoice::Second).unwrap().is_empty(),
                "{id:?}"
            );
        }
    }

    #[test]
    fn every_entry_has_two_distinct_explicit_options_and_descriptions() {
        for id in TweakId::ALL {
            let m = id.meta();
            assert!(!m.title_zh.is_empty() && !m.title_en.is_empty());
            assert!(!m.option_zh[0].is_empty() && !m.option_zh[1].is_empty());
            assert!(!m.option_en[0].is_empty() && !m.option_en[1].is_empty());
            assert_ne!(m.option_zh[0], m.option_zh[1], "{id:?}");
            assert_ne!(m.option_en[0], m.option_en[1], "{id:?}");
            assert!(
                m.description_zh.contains(m.option_zh[0])
                    && m.description_zh.contains(m.option_zh[1]),
                "{:?} description must explain both option labels: {}",
                id,
                m.description_zh
            );
            assert!(
                m.description_en.contains(m.option_en[0])
                    && m.description_en.contains(m.option_en[1]),
                "{:?} English description must explain both option labels: {}",
                id,
                m.description_en
            );
        }
    }

    #[test]
    fn snapshot_exact_types_and_rollback_roundtrip_in_fixture_hive() {
        let f = Fixture::new("roundtrip");
        let key = RegKey::create(RegRoot::CurrentUser, &f.key, VIEW).unwrap();
        key.set_u32("keep", 7).unwrap();
        key.set_string("remove_me", "原始字符串").unwrap();
        let sub = f.key.clone();
        let ops = vec![
            RegOp {
                root: RegRoot::CurrentUser,
                subkey: Box::leak(sub.clone().into_boxed_str()),
                name: "keep",
                desired: Some(RegData::Dword(0)),
            },
            RegOp {
                root: RegRoot::CurrentUser,
                subkey: Box::leak(sub.clone().into_boxed_str()),
                name: "new_value",
                desired: Some(RegData::Dword(1)),
            },
            RegOp {
                root: RegRoot::CurrentUser,
                subkey: Box::leak(sub.into_boxed_str()),
                name: "remove_me",
                desired: None,
            },
        ];
        let svc = TweakService::new(&f.data);
        let out = svc
            .apply_plan(TweakId::Widgets, "fixture", TweakChoice::First, &ops)
            .expect("apply");
        assert_eq!(out.changed, 3);
        assert_eq!(
            wa_win::reg::read_u32(RegRoot::CurrentUser, &f.key, "keep", VIEW),
            Some(0)
        );
        assert_eq!(
            wa_win::reg::read_u32(RegRoot::CurrentUser, &f.key, "new_value", VIEW),
            Some(1)
        );
        assert!(wa_win::reg::read_value(RegRoot::CurrentUser, &f.key, "remove_me", VIEW).is_none());
        assert!(svc.journal_path().is_file());
        assert_eq!(svc.pending_count().unwrap(), 1);
        let reg = svc
            .backups_dir()
            .join("record-000001")
            .join("01-fixture.placeholder");
        let dir = reg.parent().unwrap();
        let file = std::fs::read_dir(dir)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let raw = std::fs::read(&file).unwrap();
        assert_eq!(&raw[..2], &[0xFF, 0xFE], ".reg export must be UTF-16LE BOM");
        let units: Vec<u16> = raw[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| u16::from_le_bytes(*b))
            .collect();
        let exported = String::from_utf16_lossy(&units);
        assert!(exported.contains(r#""keep"=dword:00000007"#), "{exported}");
        assert!(
            exported.contains(r#""remove_me"="原始字符串""#),
            "{exported}"
        );

        let undone = svc.rollback_last().expect("rollback");
        assert_eq!(undone.restored_values, 3);
        assert_eq!(
            wa_win::reg::read_u32(RegRoot::CurrentUser, &f.key, "keep", VIEW),
            Some(7)
        );
        assert!(wa_win::reg::read_u32(RegRoot::CurrentUser, &f.key, "new_value", VIEW).is_none());
        assert_eq!(
            wa_win::reg::read_string(RegRoot::CurrentUser, &f.key, "remove_me", VIEW),
            Some("原始字符串".to_string())
        );
        assert_eq!(svc.pending_count().unwrap(), 0);
        assert!(svc.rollback_last().is_err());
        let audit = std::fs::read_to_string(svc.audit_path()).unwrap();
        assert!(audit.contains("应用 #1"));
        assert!(audit.contains("已按原值还原"));
        let journal = std::fs::read_to_string(svc.journal_path()).unwrap();
        assert!(journal.contains("\"restored\": true"));
    }

    #[test]
    fn missing_value_snapshot_rolls_back_to_missing() {
        let f = Fixture::new("missing");
        let ops = vec![RegOp {
            root: RegRoot::CurrentUser,
            subkey: Box::leak(f.key.clone().into_boxed_str()),
            name: "created",
            desired: Some(RegData::String("x".into())),
        }];
        let svc = TweakService::new(&f.data);
        svc.apply_plan(
            TweakId::CeipOff,
            "fixture-missing",
            TweakChoice::First,
            &ops,
        )
        .unwrap();
        assert_eq!(
            wa_win::reg::read_string(RegRoot::CurrentUser, &f.key, "created", VIEW),
            Some("x".into())
        );
        svc.rollback_last().unwrap();
        assert!(wa_win::reg::read_value(RegRoot::CurrentUser, &f.key, "created", VIEW).is_none());
    }

    #[test]
    fn manual_revert_to_original_value_removes_core_backup_record() {
        let f = Fixture::new("manual-revert");
        let key = RegKey::create(RegRoot::CurrentUser, &f.key, VIEW).unwrap();
        key.set_u32("flag", 1).unwrap();
        let sub: &'static str = Box::leak(f.key.clone().into_boxed_str());
        let svc = TweakService::new(&f.data);

        let change_ops = vec![RegOp {
            root: RegRoot::CurrentUser,
            subkey: sub,
            name: "flag",
            desired: Some(RegData::Dword(0)),
        }];
        svc.apply_plan(
            TweakId::Widgets,
            "fixture",
            TweakChoice::Second,
            &change_ops,
        )
        .unwrap();
        assert_eq!(svc.pending_count().unwrap(), 1);

        // User manually changes it right back to original DWORD(1) -> backup record auto-removed.
        let revert_ops = vec![RegOp {
            root: RegRoot::CurrentUser,
            subkey: sub,
            name: "flag",
            desired: Some(RegData::Dword(1)),
        }];
        svc.apply_plan(TweakId::Widgets, "fixture", TweakChoice::First, &revert_ops)
            .unwrap();
        assert_eq!(svc.pending_count().unwrap(), 0);
        assert!(svc.list_records().is_empty());
    }

    #[test]
    fn corrupt_journal_blocks_changes_and_duplicate_plan_is_rejected() {
        let f = Fixture::new("corrupt");
        std::fs::create_dir_all(&f.data).unwrap();
        let svc = TweakService::new(&f.data);
        std::fs::write(svc.journal_path(), b"{broken").unwrap();
        let ops = vec![RegOp {
            root: RegRoot::CurrentUser,
            subkey: Box::leak(f.key.clone().into_boxed_str()),
            name: "x",
            desired: Some(RegData::Dword(1)),
        }];
        assert!(
            svc.apply_plan(TweakId::CeipOff, "corrupt", TweakChoice::First, &ops)
                .is_err()
        );
        assert!(wa_win::reg::read_value(RegRoot::CurrentUser, &f.key, "x", VIEW).is_none());
        let dup = vec![ops[0].clone(), ops[0].clone()];
        assert!(validate_plan(&dup).is_err());
    }

    #[test]
    fn status_read_is_non_mutating() {
        let dir = std::env::temp_dir().join(format!("wa-tweak-readonly-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let svc = TweakService::new(&dir);
        let list = svc.list_status();
        assert_eq!(list.len(), 44);
        assert!(
            !dir.exists(),
            "read-only status must not create a data directory"
        );
        assert_eq!(svc.pending_count().unwrap(), 0);
    }

    #[test]
    fn live_host_readback_and_os_compat_gating_sanity() {
        let build = current_os_build();
        assert!(build >= 10240, "expected valid Windows build, got {build}");
        let dir = std::env::temp_dir().join(format!("wa-tweak-live-ro-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let svc = TweakService::new(&dir);
        let core = svc.list_status();
        let errors: Vec<_> = core
            .iter()
            .filter_map(|st| st.error.as_ref().map(|e| format!("{:?}: {e}", st.meta.id)))
            .collect();
        assert!(
            errors.is_empty(),
            "unexpected host readback errors: {errors:?}"
        );
        // On Win11 (build >= 22000), Win10-only extended rules must be gated off.
        let ext = ext_rules::read_extended_statuses();
        if build >= wa_compat::WIN11_MIN_BUILD {
            let small_tb = ext
                .iter()
                .find(|s| s.rule.id == "dism_008_small_taskbar_icons")
                .expect("small taskbar rule");
            assert!(
                !small_tb.compat.supported && small_tb.active_option.is_none(),
                "Win10-only rule must be marked unsupported on Win11 (build {build})"
            );
            let center_tb = core
                .iter()
                .find(|s| s.meta.id == TweakId::CenterTaskbarIcons)
                .expect("center taskbar tweak");
            assert!(center_tb.compat.supported);
        }
        // On Win11 23H2+, removed Chat button (TaskbarMn) must be gated off.
        if build >= wa_compat::WIN11_23H2_BUILD {
            let chat = core
                .iter()
                .find(|s| s.meta.id == TweakId::ShowChatButton)
                .expect("chat button tweak");
            assert!(!chat.compat.supported && chat.reading.is_none());
        }
    }
}

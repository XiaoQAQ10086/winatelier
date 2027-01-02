//! Unified chronological Backup & Restore timeline for System Tuning changes
//! (Core Registry Tweaks + Extended Tweaks + System Service/Kernel Switches).
//!
//! Power Plans and Process Manager actions are intentionally excluded per user
//! specification. Every entry preserves its exact timestamp, applied choice,
//! pre-change original values, and supports selective 1-click restoration of
//! any individual historical operation.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::ext_rules::ExtTweakService;
use crate::sys_actions::{SysSwitchId, apply_sys_switch};
use crate::{TweakService, describe_snapshot};

const SYSSWITCH_JOURNAL_FILE: &str = "tweak-sysswitch-rollback.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackupTarget {
    CoreTweak { seq: u64 },
    ExtTweak { index: usize },
    SysSwitch { seq: u64 },
}

#[derive(Clone, Debug)]
pub struct TweakBackupEntry {
    pub target: BackupTarget,
    pub timestamp: String,
    pub category: &'static str,
    pub title: String,
    pub applied_label: String,
    pub details: Vec<String>,
    pub backup_dir: Option<String>,
    pub restored: bool,
    pub restored_at: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct SysSwitchRecord {
    seq: u64,
    timestamp: String,
    switch_id: SysSwitchId,
    title: String,
    applied_first: bool,
    applied_label: String,
    previous_first: bool,
    previous_label: String,
    #[serde(default)]
    restored: bool,
    #[serde(default)]
    restored_at: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct SysSwitchJournal {
    records: Vec<SysSwitchRecord>,
}

fn sw_journal_path(data_dir: &Path) -> PathBuf {
    data_dir.join(SYSSWITCH_JOURNAL_FILE)
}

fn read_sw_journal(data_dir: &Path) -> SysSwitchJournal {
    let p = sw_journal_path(data_dir);
    fs::read(&p)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_sw_journal(data_dir: &Path, j: &SysSwitchJournal) -> Result<(), String> {
    fs::create_dir_all(data_dir).map_err(|e| format!("创建数据目录失败：{e}"))?;
    let p = sw_journal_path(data_dir);
    let tmp = p.with_extension("json.tmp");
    let raw = serde_json::to_string_pretty(j).map_err(|e| e.to_string())?;
    fs::write(&tmp, &raw).map_err(|e| e.to_string())?;
    if fs::rename(&tmp, &p).is_err() {
        fs::write(&p, &raw).map_err(|e| e.to_string())?;
        let _ = fs::remove_file(&tmp);
    }
    Ok(())
}

/// Record a completed System Switch change into the chronological backup journal.
/// If the user manually reverts a previously modified switch back to its original
/// pre-WinAtelier state, the pending backup record is automatically removed so no
/// stale "restorable" entry remains.
pub fn record_sys_switch_change(
    data_dir: &Path,
    id: SysSwitchId,
    applied_first: bool,
    previous_first: bool,
) -> Result<(), String> {
    let meta = id.meta();
    let applied_label = if applied_first {
        meta.first_zh
    } else {
        meta.second_zh
    }
    .to_string();
    let previous_label = if previous_first {
        meta.first_zh
    } else {
        meta.second_zh
    }
    .to_string();

    let mut journal = read_sw_journal(data_dir);
    if let Some(first_pos) = journal
        .records
        .iter()
        .position(|r| r.switch_id == id && !r.restored)
    {
        let orig_first = journal.records[first_pos].previous_first;
        if applied_first == orig_first {
            // Reverted back to original state -> remove all pending records for this switch.
            journal
                .records
                .retain(|r| !(r.switch_id == id && !r.restored));
            return save_sw_journal(data_dir, &journal);
        }
        // Still modified: collapse into the earliest pending record preserving original baseline.
        let now = wa_win::local_time_string();
        let keep_seq = journal.records[first_pos].seq;
        journal.records[first_pos].applied_first = applied_first;
        journal.records[first_pos].applied_label = applied_label;
        journal.records[first_pos].timestamp = now;
        journal
            .records
            .retain(|r| !(r.switch_id == id && !r.restored && r.seq != keep_seq));
        return save_sw_journal(data_dir, &journal);
    }

    let seq = journal.records.iter().map(|r| r.seq).max().unwrap_or(0) + 1;
    journal.records.push(SysSwitchRecord {
        seq,
        timestamp: wa_win::local_time_string(),
        switch_id: id,
        title: meta.title_zh.to_string(),
        applied_first,
        applied_label,
        previous_first,
        previous_label,
        restored: false,
        restored_at: None,
    });
    save_sw_journal(data_dir, &journal)
}

/// Restore a specific System Switch backup entry by `seq`.
pub fn rollback_sys_switch_by_seq(data_dir: &Path, seq: u64) -> Result<String, String> {
    let mut journal = read_sw_journal(data_dir);
    let Some(idx) = journal.records.iter().position(|r| r.seq == seq) else {
        return Err(format!("未找到系统开关备份记录 #{seq}"));
    };
    if journal.records[idx].restored {
        return Err(format!("记录 #{seq} 已经还原过"));
    }
    let rec = journal.records[idx].clone();
    apply_sys_switch(rec.switch_id, rec.previous_first)?;
    journal.records[idx].restored = true;
    journal.records[idx].restored_at = Some(wa_win::local_time_string());
    save_sw_journal(data_dir, &journal)?;
    Ok(format!(
        "已将「{}」还原为修改前的「{}」",
        rec.title, rec.previous_label
    ))
}

/// List ALL System Tuning backup records (Core + Extended + System Switches),
/// strictly sorted chronologically newest-first.
pub fn list_all_tweak_backups(data_dir: &Path) -> Vec<TweakBackupEntry> {
    let mut all = Vec::new();

    // 1. Core tweaks
    let core_svc = TweakService::new(data_dir);
    for rec in core_svc.list_records() {
        let meta = rec.tweak_id.meta();
        let applied_label = meta.option_zh[rec.requested_choice.index()].to_string();
        let details: Vec<String> = rec
            .snapshots
            .iter()
            .map(|s| format!("{}（原值：{}）", s.full_path(), describe_snapshot(s)))
            .collect();
        all.push(TweakBackupEntry {
            target: BackupTarget::CoreTweak { seq: rec.seq },
            timestamp: rec.timestamp,
            category: "系统调优",
            title: rec.title,
            applied_label,
            details,
            backup_dir: Some(format!("tweak-backups\\record-{:06}", rec.seq)),
            restored: rec.restored,
            restored_at: rec.restored_at,
        });
    }

    // 2. Extended registry tweaks
    let ext_svc = ExtTweakService::new(data_dir);
    for rec in ext_svc.list_records() {
        all.push(TweakBackupEntry {
            target: BackupTarget::ExtTweak { index: rec.index },
            timestamp: rec.timestamp,
            category: "高级调优",
            title: rec.title_zh,
            applied_label: rec.option_label,
            details: rec.step_details,
            backup_dir: if rec.backup_dir.is_empty() {
                None
            } else {
                Some(rec.backup_dir.replace('/', "\\"))
            },
            restored: rec.restored,
            restored_at: rec.restored_at,
        });
    }

    // 3. System switches
    let sw_journal = read_sw_journal(data_dir);
    for rec in sw_journal.records {
        all.push(TweakBackupEntry {
            target: BackupTarget::SysSwitch { seq: rec.seq },
            timestamp: rec.timestamp,
            category: "系统开关",
            title: rec.title,
            applied_label: rec.applied_label,
            details: vec![format!("修改前状态：{}", rec.previous_label)],
            backup_dir: None,
            restored: rec.restored,
            restored_at: rec.restored_at,
        });
    }

    // Sort strictly newest-first by timestamp string (YYYY-MM-DD HH:MM:SS).
    all.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
    all
}

/// Precisely restore one user-selected historical System Tuning operation.
pub fn restore_tweak_backup(data_dir: &Path, target: BackupTarget) -> Result<String, String> {
    match target {
        BackupTarget::CoreTweak { seq } => TweakService::new(data_dir)
            .rollback_by_seq(seq)
            .map(|o| o.message),
        BackupTarget::ExtTweak { index } => ExtTweakService::new(data_dir).rollback_by_index(index),
        BackupTarget::SysSwitch { seq } => rollback_sys_switch_by_seq(data_dir, seq),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_revert_removes_pending_sys_switch_backup() {
        let dir = std::env::temp_dir().join(format!(
            "wa-backup-revert-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        record_sys_switch_change(&dir, SysSwitchId::Hibernate, false, true).unwrap();
        assert_eq!(read_sw_journal(&dir).records.len(), 1);
        // User manually switches Hibernate back ON -> pending record must be removed.
        record_sys_switch_change(&dir, SysSwitchId::Hibernate, true, false).unwrap();
        assert!(read_sw_journal(&dir).records.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sys_switch_journal_records_and_lists_chronologically() {
        let dir = std::env::temp_dir().join(format!(
            "wa-backup-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let j = SysSwitchJournal {
            records: vec![
                SysSwitchRecord {
                    seq: 1,
                    timestamp: "2026-12-26 10:00:00".into(),
                    switch_id: SysSwitchId::MemoryCompression,
                    title: "内存压缩".into(),
                    applied_first: false,
                    applied_label: "关闭".into(),
                    previous_first: true,
                    previous_label: "开启".into(),
                    restored: false,
                    restored_at: None,
                },
                SysSwitchRecord {
                    seq: 2,
                    timestamp: "2026-12-26 12:30:00".into(),
                    switch_id: SysSwitchId::Hibernate,
                    title: "系统休眠".into(),
                    applied_first: false,
                    applied_label: "关闭".into(),
                    previous_first: true,
                    previous_label: "开启".into(),
                    restored: false,
                    restored_at: None,
                },
            ],
        };
        save_sw_journal(&dir, &j).unwrap();
        let items = list_all_tweak_backups(&dir);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].timestamp, "2026-12-26 12:30:00");
        assert_eq!(items[1].timestamp, "2026-12-26 10:00:00");
        let _ = fs::remove_dir_all(&dir);
    }
}

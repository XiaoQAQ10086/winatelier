//! Transactional power-settings service.
//!
//! Every write is wrapped in a small transaction:
//! 1. read the previous value (saved to `data\powersettings-rollback.json`
//!    before anything is written; best-effort UTF-16 `.reg` snapshots go to
//!    `data\powersettings-backup\<stamp>\`),
//! 2. write through `powrprof` (only when the process is elevated),
//! 3. read back and verify, rolling the whole batch back on any failure.
//!
//! Pure helpers ([`validate_import`], [`effective_index_map`], …) are unit
//! tested; anything touching the live system stays in `wa_win::power` or in
//! the thin functions below.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use wa_win::power::{self, PowerError, PowerGuid};

use crate::format::{self, SchemeDefaultRow};
use crate::model::{
    self, ChangeKey, Channel, LockConfig, PendingChange, PendingMap, PowerUiState, SchemeInfo,
    Setting, SettingKind, Snapshot, Subgroup, Subgroup as Group,
};
use crate::script;
use crate::xml::{self, ImportEntry, ParsedImport, XmlGroup, XmlSetting};

const STATE_FILE: &str = "powersettings.json";
const JOURNAL_FILE: &str = "powersettings-rollback.json";
const BACKUP_DIR: &str = "powersettings-backup";
const LOCK_LOG: &str = "logs/power-lock.log";

fn perr(e: PowerError) -> String {
    e.to_string()
}

/// Require an elevated process for writes (same requirement as the original
/// tool, which fails with a raw Win32 exception when run as a standard user).
pub fn require_elevation() -> Result<(), String> {
    if wa_win::proc_exec::current_process_elevated() {
        Ok(())
    } else {
        Err("此操作需要管理员权限：请以管理员身份运行 WinAtelier 后重试".to_string())
    }
}

/// One reversible step stored in the rollback journal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum JournalEntry {
    Index {
        scheme: String,
        subgroup: String,
        setting: String,
        channel: Channel,
        old: Option<u32>,
        new: u32,
    },
    Hidden {
        subgroup: String,
        setting: String,
        old_attrs: u32,
        new_attrs: u32,
        old_sub_attrs: Option<u32>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journal {
    pub timestamp: String,
    pub entries: Vec<JournalEntry>,
}

/// Result of applying pending edits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApplyReport {
    pub applied: usize,
    pub reg_backups: usize,
    pub message: String,
}

/// Result of importing an XML file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportReport {
    pub applied: usize,
    pub warnings: Vec<String>,
    pub message: String,
}

/// Result of validating import entries before any write.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportValidation {
    pub changes: Vec<PendingChange>,
    pub errors: Vec<String>,
}

fn read_json<T: serde::de::DeserializeOwned + Default>(path: &Path) -> T {
    let Ok(bytes) = fs::read(path) else {
        return T::default();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json.as_bytes()).map_err(|e| e.to_string())?;
    match fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(_) => {
            fs::write(path, json.as_bytes()).map_err(|e| e.to_string())?;
            let _ = fs::remove_file(&tmp);
            Ok(())
        }
    }
}

fn compact_stamp() -> String {
    wa_win::local_time_string()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

/// Read the effective index of a cell: pending override first, then the OS.
pub fn read_index(
    scheme: &PowerGuid,
    subgroup: &PowerGuid,
    setting: &PowerGuid,
    channel: Channel,
) -> Result<u32, PowerError> {
    match channel {
        Channel::Ac => power::read_ac_index(scheme, subgroup, setting),
        Channel::Dc => power::read_dc_index(scheme, subgroup, setting),
    }
}

fn write_index(change: &PendingChange) -> Result<(), PowerError> {
    match change.channel {
        Channel::Ac => power::write_ac_index(
            &change.scheme,
            &change.subgroup,
            &change.setting,
            change.value,
        ),
        Channel::Dc => power::write_dc_index(
            &change.scheme,
            &change.subgroup,
            &change.setting,
            change.value,
        ),
    }
}

/// Effective index for export / script: pending edit if present.
pub fn effective_index(
    pending: &PendingMap,
    scheme: PowerGuid,
    subgroup: PowerGuid,
    setting: PowerGuid,
    channel: Channel,
) -> Option<u32> {
    let key = ChangeKey::new(scheme, subgroup, setting, channel);
    if let Some(value) = pending.get(&key) {
        return Some(*value);
    }
    read_index(&scheme, &subgroup, &setting, channel).ok()
}

/// Validate parsed XML entries against a live snapshot.
///
/// Strict mode: scheme / setting must exist and the value must be a legal
/// range value or a known possible-value index. Loose mode accepts every
/// parsed entry, matching the original importer. Duplicate keys keep the last
/// value.
pub fn validate_import(
    snapshot: &Snapshot,
    entries: &[ImportEntry],
    strict: bool,
) -> ImportValidation {
    let mut out = ImportValidation::default();
    let mut map: BTreeMap<ChangeKey, PendingChange> = BTreeMap::new();
    for (i, entry) in entries.iter().enumerate() {
        let row = i + 1;
        if strict {
            let scheme_ok = snapshot.schemes.iter().any(|s| s.guid == entry.scheme)
                || snapshot.overlays.iter().any(|s| s.guid == entry.scheme);
            if !scheme_ok {
                out.errors.push(format!(
                    "第 {row} 条：方案 {} 不存在于当前系统",
                    entry.scheme
                ));
                continue;
            }
            let setting = snapshot
                .subgroups
                .iter()
                .flat_map(|g| g.settings.iter())
                .find(|s| s.subgroup == entry.subgroup && s.guid == entry.setting);
            let Some(setting) = setting else {
                out.errors.push(format!(
                    "第 {row} 条：设置 {}\\{} 不存在",
                    entry.subgroup, entry.setting
                ));
                continue;
            };
            if let Err(reason) = model::validate_range(setting, entry.value) {
                out.errors.push(format!(
                    "第 {row} 条：{} 的数值 {} 无效（{reason}）",
                    setting.name, entry.value
                ));
                continue;
            }
        }
        let change = PendingChange {
            scheme: entry.scheme,
            subgroup: entry.subgroup,
            setting: entry.setting,
            channel: entry.channel,
            value: entry.value,
        };
        let key = ChangeKey::new(
            change.scheme,
            change.subgroup,
            change.setting,
            change.channel,
        );
        map.insert(key, change);
    }
    out.changes = map.into_values().collect();
    out
}

/// Build the XML export groups (schemes then overlays for every setting).
pub fn build_export_groups(snapshot: &Snapshot, pending: &PendingMap) -> (Vec<XmlGroup>, usize) {
    let all: Vec<&SchemeInfo> = snapshot
        .schemes
        .iter()
        .chain(snapshot.overlays.iter())
        .collect();
    let mut groups = Vec::new();
    let mut count = 0usize;
    for group in &snapshot.subgroups {
        let mut settings = Vec::new();
        for setting in &group.settings {
            let mut ac = Vec::new();
            let mut dc = Vec::new();
            for scheme in &all {
                if let Some(v) = effective_index(
                    pending,
                    scheme.guid,
                    setting.subgroup,
                    setting.guid,
                    Channel::Ac,
                ) {
                    ac.push((scheme.guid, v));
                    count += 1;
                }
                if let Some(v) = effective_index(
                    pending,
                    scheme.guid,
                    setting.subgroup,
                    setting.guid,
                    Channel::Dc,
                ) {
                    dc.push((scheme.guid, v));
                    count += 1;
                }
            }
            settings.push(XmlSetting {
                guid: setting.guid,
                name: setting.name.clone(),
                ac,
                dc,
            });
        }
        groups.push(XmlGroup {
            subgroup: group.guid,
            settings,
        });
    }
    (groups, count)
}

/// Re-apply the active scheme and overlay (the original does this after every
/// write so changed values take effect immediately). Returns warnings.
fn reapply_active() -> Vec<String> {
    let mut warnings = Vec::new();
    if let Ok(active) = power::get_active_scheme()
        && let Err(e) = power::set_active_scheme(&active)
    {
        warnings.push(format!("重新应用当前方案失败：{e}"));
    }
    if power::has_overlay_support()
        && let Ok(overlay) = power::get_actual_overlay_scheme()
        && let Err(e) = power::set_active_overlay_scheme(&overlay)
    {
        warnings.push(format!("重新应用当前覆盖层失败：{e}"));
    }
    warnings
}

pub struct PowerService {
    data_dir: PathBuf,
}

impl PowerService {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
        }
    }

    fn state_path(&self) -> PathBuf {
        self.data_dir.join(STATE_FILE)
    }

    fn journal_path(&self) -> PathBuf {
        self.data_dir.join(JOURNAL_FILE)
    }

    pub fn load_state(&self) -> PowerUiState {
        read_json(&self.state_path())
    }

    pub fn save_state(&self, state: &PowerUiState) -> Result<(), String> {
        write_json(&self.state_path(), state)
    }

    /// Toggle the desktop DC-channel override.
    pub fn set_dc_override(&self, enabled: bool) -> Result<(), String> {
        let mut state = self.load_state();
        state.dc_override = enabled;
        self.save_state(&state)
    }

    pub fn rollback_available(&self) -> bool {
        self.journal_path().exists()
    }

    // --- read-only enumeration ---------------------------------------------

    /// Enumerate schemes / overlays / the active scheme's settings.
    pub fn snapshot(&self) -> Snapshot {
        let mut errors = Vec::new();
        let active = match power::get_active_scheme() {
            Ok(g) => g,
            Err(e) => {
                errors.push(format!("读取当前电源计划失败：{e}"));
                PowerGuid::nil()
            }
        };
        let schemes = read_scheme_list(false);
        let overlay_supported = power::has_overlay_support();
        let overlays = if overlay_supported {
            read_scheme_list(true)
        } else {
            Vec::new()
        };
        let state = self.load_state();
        let hardware_mobile = power::is_mobile_hardware();
        // Always show DC (battery) column by default per user preference.
        let is_mobile = true;

        let mut subgroups: Vec<Subgroup> = Vec::new();
        if !active.is_zero() {
            let no_sub = power::no_subgroup_guid();
            for sg in power::enumerate_subgroups(&active) {
                let sg_name = if sg == no_sub {
                    "none".to_string()
                } else {
                    power::read_friendly_name(Some(&active), Some(&sg), None)
                        .ok()
                        .map(|s| clean_power_text(&s))
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| sg.to_string())
                };
                let mut settings = Vec::new();
                for st in power::enumerate_settings(&active, &sg) {
                    settings.push(init_setting(&active, sg, &sg_name, st));
                }
                subgroups.push(Group {
                    guid: sg,
                    name: sg_name,
                    settings,
                });
            }
        }

        Snapshot {
            active_scheme: active,
            schemes,
            overlays,
            overlay_supported,
            is_mobile,
            hardware_mobile,
            subgroups,
            locked: state.locked,
            rollback_available: self.rollback_available(),
            errors,
        }
    }

    /// The full `lblDescriptions` text for one setting (reads default indices).
    pub fn detail_text(&self, snapshot: &Snapshot, setting: &Setting) -> String {
        let mut defaults = Vec::new();
        for scheme in &snapshot.schemes {
            let Ok(ac) =
                power::read_ac_default_index(&scheme.guid, &setting.subgroup, &setting.guid)
            else {
                continue;
            };
            let Ok(dc) =
                power::read_dc_default_index(&scheme.guid, &setting.subgroup, &setting.guid)
            else {
                continue;
            };
            defaults.push(SchemeDefaultRow {
                name: scheme.name.clone(),
                ac: setting.display_index(ac),
                dc: snapshot.is_mobile.then(|| setting.display_index(dc)),
            });
        }
        format::build_detail_text(
            setting,
            &snapshot.schemes,
            &defaults,
            snapshot.is_mobile,
            !snapshot.overlays.is_empty(),
        )
    }

    // --- transactions --------------------------------------------------------

    fn write_journal(&self, journal: &Journal) -> Result<(), String> {
        write_json(&self.journal_path(), journal)
    }

    /// Exported `.reg` evidence for the setting keys touched by `changes`
    /// (best effort; the JSON journal is authoritative for rollback).
    fn backup_reg_keys(&self, stamp: &str, changes: &[PendingChange]) -> usize {
        let dir = self.data_dir.join(BACKUP_DIR).join(stamp);
        let mut count = 0usize;
        let mut seen: Vec<(PowerGuid, PowerGuid, PowerGuid)> = Vec::new();
        for ch in changes {
            let key = (ch.scheme, ch.subgroup, ch.setting);
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            let subkey = format!(
                "SYSTEM\\CurrentControlSet\\Control\\Power\\User\\PowerSchemes\\{}\\{}\\{}",
                ch.scheme, ch.subgroup, ch.setting
            );
            if !wa_win::reg::key_exists(
                wa_win::reg::RegRoot::LocalMachine,
                &subkey,
                wa_win::reg::RegView::View64,
            ) {
                continue;
            }
            if let Ok(text) = wa_win::reg::export_key_text(
                wa_win::reg::RegRoot::LocalMachine,
                &subkey,
                wa_win::reg::RegView::View64,
            ) {
                let _ = fs::create_dir_all(&dir);
                let file = dir.join(format!("{}-{}-{}.reg", ch.subgroup, ch.setting, ch.scheme));
                if fs::write(&file, text.as_bytes()).is_ok() {
                    count += 1;
                }
            }
        }
        count
    }

    /// Apply pending AC/DC index changes as one verified transaction.
    pub fn apply(&self, changes: &[PendingChange]) -> Result<ApplyReport, String> {
        self.apply_batch(changes, &[])
    }

    /// Apply index edits and hidden-attribute toggles as ONE transaction
    /// (single rollback journal, verified read-back, automatic rollback).
    pub fn apply_batch(
        &self,
        changes: &[PendingChange],
        hidden: &[(PowerGuid, PowerGuid, bool)],
    ) -> Result<ApplyReport, String> {
        if changes.is_empty() && hidden.is_empty() {
            return Err("没有待应用的更改".to_string());
        }
        require_elevation()?;

        let hidden_entries = build_hidden_entries(hidden);
        let hidden_count = hidden_entries.len();
        let mut entries = hidden_entries;
        for ch in changes {
            let old = read_index(&ch.scheme, &ch.subgroup, &ch.setting, ch.channel).ok();
            entries.push(JournalEntry::Index {
                scheme: ch.scheme.to_string(),
                subgroup: ch.subgroup.to_string(),
                setting: ch.setting.to_string(),
                channel: ch.channel,
                old,
                new: ch.value,
            });
        }
        if entries.is_empty() {
            return Ok(ApplyReport {
                applied: 0,
                reg_backups: 0,
                message: "隐藏状态没有变化".to_string(),
            });
        }

        let stamp = compact_stamp();
        let journal = Journal {
            timestamp: wa_win::local_time_string(),
            entries,
        };
        // Journal first: a crash mid-write still leaves a rollback record.
        self.write_journal(&journal)?;
        let reg_backups = self.backup_reg_keys(&stamp, changes);

        if let Err(err) = self.execute_entries(&journal.entries) {
            let rb = self.rollback_entries(&journal.entries);
            return Err(match rb {
                Ok(n) => {
                    let _ = fs::remove_file(self.journal_path());
                    format!("{err}；已自动回滚 {n} 项，未留下半写入状态")
                }
                Err(e2) => {
                    format!("{err}；自动回滚失败：{e2}（回滚记录保留在 data\\{JOURNAL_FILE}）")
                }
            });
        }

        let notes = reapply_active();
        let total = journal.entries.len();
        let mut message = format!(
            "已应用 {total} 项更改并回读校验（{} 项索引，{hidden_count} 项隐藏属性）；回滚记录已保存{}",
            changes.len(),
            if reg_backups > 0 {
                format!("（另导出 {reg_backups} 个 .reg 备份）")
            } else {
                String::new()
            }
        );
        if !notes.is_empty() {
            message.push('；');
            message.push_str(&notes.join("；"));
        }
        Ok(ApplyReport {
            applied: total,
            reg_backups,
            message,
        })
    }

    /// Execute journal entries in order; stops at the first failure.
    fn execute_entries(&self, entries: &[JournalEntry]) -> Result<(), String> {
        for entry in entries {
            match entry {
                JournalEntry::Hidden {
                    subgroup,
                    setting,
                    new_attrs,
                    old_sub_attrs,
                    ..
                } => {
                    let (Some(sg), Some(st)) =
                        (PowerGuid::parse(subgroup), PowerGuid::parse(setting))
                    else {
                        return Err("GUID 无效".to_string());
                    };
                    power::write_attributes(&sg, Some(&st), *new_attrs)
                        .map_err(|e| format!("写入隐藏属性失败：{e}"))?;
                    if let Some(sattr) = old_sub_attrs {
                        // Un-hiding: mirror the original subgroup cleanup.
                        if *sattr == 1 {
                            let subkey = format!(
                                r"SYSTEM\CurrentControlSet\Control\Power\PowerSettings\{sg}"
                            );
                            let deleted = wa_win::reg::key_exists(
                                wa_win::reg::RegRoot::LocalMachine,
                                &subkey,
                                wa_win::reg::RegView::View64,
                            )
                            .then(|| {
                                wa_win::reg::delete_value(
                                    wa_win::reg::RegRoot::LocalMachine,
                                    &subkey,
                                    "Attributes",
                                    wa_win::reg::RegView::View64,
                                )
                            })
                            .transpose()
                            .is_ok();
                            if !deleted {
                                let _ = power::write_attributes(&sg, None, 0);
                            }
                        } else if *sattr & 1 != 0 {
                            let _ = power::write_attributes(&sg, None, *sattr & !1);
                        }
                    }
                }
                JournalEntry::Index {
                    scheme,
                    subgroup,
                    setting,
                    channel,
                    new,
                    ..
                } => {
                    let (Some(s), Some(g), Some(t)) = (
                        PowerGuid::parse(scheme),
                        PowerGuid::parse(subgroup),
                        PowerGuid::parse(setting),
                    ) else {
                        return Err("GUID 无效".to_string());
                    };
                    let change = PendingChange {
                        scheme: s,
                        subgroup: g,
                        setting: t,
                        channel: *channel,
                        value: *new,
                    };
                    write_index(&change)
                        .map_err(|e| format!("写入 {} 失败：{e}", channel.label()))?;
                    let back =
                        read_index(&s, &g, &t, *channel).map_err(|e| format!("回读失败：{e}"))?;
                    if back != *new {
                        return Err(format!("回读校验失败：期望 {new}，实际 {back}"));
                    }
                }
            }
        }
        Ok(())
    }

    /// Write back every journal entry in reverse order.
    fn rollback_entries(&self, entries: &[JournalEntry]) -> Result<usize, String> {
        let mut restored = 0usize;
        for entry in entries.iter().rev() {
            match entry {
                JournalEntry::Index {
                    scheme,
                    subgroup,
                    setting,
                    channel,
                    old,
                    ..
                } => {
                    let Some(old) = old else {
                        continue;
                    };
                    let (Some(s), Some(g), Some(t)) = (
                        PowerGuid::parse(scheme),
                        PowerGuid::parse(subgroup),
                        PowerGuid::parse(setting),
                    ) else {
                        return Err("回滚记录中的 GUID 无效".to_string());
                    };
                    write_index(&PendingChange {
                        scheme: s,
                        subgroup: g,
                        setting: t,
                        channel: *channel,
                        value: *old,
                    })
                    .map_err(|e| format!("回滚 {channel} 失败：{e}"))?;
                    let back = read_index(&s, &g, &t, *channel).map_err(perr)?;
                    if back != *old {
                        return Err(format!("回滚回读校验失败：期望 {old}，实际 {back}"));
                    }
                    restored += 1;
                }
                JournalEntry::Hidden {
                    subgroup,
                    setting,
                    old_attrs,
                    old_sub_attrs,
                    ..
                } => {
                    let (Some(g), Some(t)) =
                        (PowerGuid::parse(subgroup), PowerGuid::parse(setting))
                    else {
                        return Err("回滚记录中的 GUID 无效".to_string());
                    };
                    power::write_attributes(&g, Some(&t), *old_attrs).map_err(perr)?;
                    if let Some(sa) = old_sub_attrs
                        && g != power::no_subgroup_guid()
                    {
                        power::write_attributes(&g, None, *sa).map_err(perr)?;
                    }
                    restored += 1;
                }
            }
        }
        Ok(restored)
    }

    /// Roll back the most recent transaction (index or hidden transaction).
    pub fn rollback_last(&self) -> Result<String, String> {
        require_elevation()?;
        let path = self.journal_path();
        let text = fs::read_to_string(&path).map_err(|_| "没有可用的回滚记录".to_string())?;
        let journal: Journal =
            serde_json::from_str(&text).map_err(|e| format!("回滚记录解析失败：{e}"))?;
        let restored = self.rollback_entries(&journal.entries)?;
        let _ = fs::remove_file(&path);
        let _ = reapply_active();
        Ok(format!("已还原最近一次事务（{restored} 项）"))
    }

    /// Toggle the hidden attribute of settings (and clean the subgroup
    /// attribute / registry value when un-hiding, like the original).
    pub fn apply_hidden(
        &self,
        targets: &[(PowerGuid, PowerGuid, bool)],
    ) -> Result<ApplyReport, String> {
        self.apply_batch(&[], targets)
    }

    /// Un-hide every currently hidden setting of the snapshot.
    pub fn apply_unhide_all(&self, snapshot: &Snapshot) -> Result<ApplyReport, String> {
        let mut targets = Vec::new();
        for group in &snapshot.subgroups {
            for setting in &group.settings {
                if setting.hidden {
                    targets.push((setting.subgroup, setting.guid, false));
                }
            }
        }
        if targets.is_empty() {
            return Ok(ApplyReport {
                applied: 0,
                reg_backups: 0,
                message: "当前没有隐藏的电源设置".to_string(),
            });
        }
        self.apply_hidden(&targets)
    }

    // --- custom power plans --------------------------------------------------

    /// Duplicate `template` (or the active scheme when `None`) into a new
    /// custom plan, name it, and optionally activate it.
    pub fn create_custom_scheme(
        &self,
        name: &str,
        description: &str,
        template: Option<PowerGuid>,
        activate: bool,
    ) -> Result<PowerGuid, String> {
        let name = name.trim();
        let description = description.trim();
        if name.is_empty() {
            return Err("电源计划名称不能为空".to_string());
        }
        if name.chars().count() > 64 {
            return Err("电源计划名称不能超过 64 个字符".to_string());
        }
        require_elevation()?;
        let guid = power::duplicate_scheme(template.as_ref())
            .map_err(|e| format!("创建自定义电源计划失败：{e}"))?;
        if let Err(e) = power::write_friendly_name(Some(&guid), None, None, name) {
            let _ = power::delete_scheme(&guid);
            return Err(format!("写入电源计划名称失败：{e}"));
        }
        if !description.is_empty()
            && let Err(e) = power::write_description(Some(&guid), None, None, description)
        {
            let _ = power::delete_scheme(&guid);
            return Err(format!("写入电源计划说明失败：{e}"));
        }
        if activate {
            power::set_active_scheme(&guid).map_err(|e| format!("切换到新电源计划失败：{e}"))?;
            // User explicitly switched plans: clear any conflicting lock so the
            // watchdog does not silently revert the new plan 1.5s later.
            let mut st = self.load_state();
            if st
                .locked
                .as_ref()
                .is_some_and(|lk| !lk.guid.eq_ignore_ascii_case(&guid.to_string()))
            {
                st.locked = None;
                let _ = self.save_state(&st);
            }
        }
        Ok(guid)
    }

    /// Delete a non-built-in, non-active power plan.
    pub fn delete_custom_scheme(
        &self,
        snapshot: &Snapshot,
        guid: &PowerGuid,
    ) -> Result<(), String> {
        require_elevation()?;
        if snapshot.is_builtin_scheme(guid) {
            return Err("Windows 内置电源计划（平衡/节能/高性能）不能删除".to_string());
        }
        if *guid == snapshot.active_scheme {
            return Err("不能删除当前正在使用的电源计划，请先切换到其它计划".to_string());
        }
        if !snapshot.schemes.iter().any(|s| s.guid == *guid) {
            return Err("未找到该电源计划".to_string());
        }
        power::delete_scheme(guid).map_err(|e| format!("删除电源计划失败：{e}"))?;
        let mut st = self.load_state();
        if st
            .locked
            .as_ref()
            .is_some_and(|lk| lk.guid.eq_ignore_ascii_case(&guid.to_string()))
        {
            st.locked = None;
            let _ = self.save_state(&st);
        }
        Ok(())
    }

    /// Rename a scheme (kept for completeness; custom plans can be renamed).
    pub fn rename_scheme(&self, guid: &PowerGuid, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("电源计划名称不能为空".to_string());
        }
        if name.chars().count() > 64 {
            return Err("电源计划名称不能超过 64 个字符".to_string());
        }
        require_elevation()?;
        power::write_friendly_name(Some(guid), None, None, name)
            .map_err(|e| format!("重命名失败：{e}"))
    }

    pub fn set_active_scheme(&self, guid: &PowerGuid) -> Result<(), String> {
        power::set_active_scheme(guid).map_err(|e| format!("切换电源计划失败：{e}"))?;
        // User explicitly switched plans: clear any conflicting lock so the
        // watchdog does not revert this intentional switch.
        let mut st = self.load_state();
        if st
            .locked
            .as_ref()
            .is_some_and(|lk| !lk.guid.eq_ignore_ascii_case(&guid.to_string()))
        {
            st.locked = None;
            let _ = self.save_state(&st);
        }
        Ok(())
    }

    // --- plan lock -----------------------------------------------------------

    /// Lock `guid`: persist the lock and switch to it immediately.
    pub fn lock_scheme(&self, guid: &PowerGuid, name: &str) -> Result<(), String> {
        power::set_active_scheme(guid).map_err(|e| format!("切换电源计划失败：{e}"))?;
        let mut state = self.load_state();
        state.locked = Some(LockConfig {
            guid: guid.to_string(),
            name: name.to_string(),
        });
        self.save_state(&state)
    }

    pub fn unlock_scheme(&self) -> Result<(), String> {
        let mut state = self.load_state();
        state.locked = None;
        self.save_state(&state)
    }

    /// One watchdog pass: restore the locked scheme when it changed.
    /// Returns a log line when a restoration happened.
    pub fn enforce_lock_once(&self) -> Option<String> {
        let state = self.load_state();
        let lock = state.locked?;
        let locked = PowerGuid::parse(&lock.guid)?;
        let active = power::get_active_scheme().ok()?;
        if active == locked {
            return None;
        }
        match power::set_active_scheme(&locked) {
            Ok(()) => Some(format!(
                "检测到电源计划被切换为 {active}，已恢复锁定的「{}」({locked})",
                if lock.name.is_empty() {
                    lock.guid.clone()
                } else {
                    lock.name.clone()
                }
            )),
            Err(e) => Some(format!("恢复锁定电源计划失败：{e}")),
        }
    }

    // --- XML / script --------------------------------------------------------

    /// Export the currently active power plan as a named, cross-PC portable
    /// WinAtelier JSON configuration file (excluding read-only / invalid sentinel
    /// values so re-importing on the same or another PC never emits false skips).
    pub fn export_portable_config(
        &self,
        snapshot: &Snapshot,
        pending: &PendingMap,
        hidden_pending: &std::collections::HashMap<(String, String), bool>,
        profile_name: &str,
        path: &Path,
    ) -> Result<usize, String> {
        let active_scheme = snapshot
            .schemes
            .iter()
            .find(|s| s.guid == snapshot.active_scheme)
            .or_else(|| snapshot.schemes.first())
            .ok_or_else(|| "当前没有可导出的电源计划".to_string())?;

        let clean_profile_name = clean_power_text(profile_name);
        let final_profile_name = if clean_profile_name.is_empty() {
            active_scheme.name.clone()
        } else {
            clean_profile_name
        };

        let mut entries = Vec::new();
        let mut total_values = 0usize;

        for sg in &snapshot.subgroups {
            for st in &sg.settings {
                if matches!(st.kind, crate::model::SettingKind::Unsupported) {
                    continue;
                }
                let ac =
                    effective_index(pending, active_scheme.guid, sg.guid, st.guid, Channel::Ac)
                        .filter(|&v| format::pending_value_valid(st, v));
                let dc =
                    effective_index(pending, active_scheme.guid, sg.guid, st.guid, Channel::Dc)
                        .filter(|&v| format::pending_value_valid(st, v));
                if ac.is_some() || dc.is_some() {
                    if ac.is_some() {
                        total_values += 1;
                    }
                    if dc.is_some() {
                        total_values += 1;
                    }
                    entries.push(PortableSettingEntry {
                        subgroup: sg.guid.to_string(),
                        setting: st.guid.to_string(),
                        setting_name: st.name.clone(),
                        ac,
                        dc,
                    });
                }
            }
        }

        let schemes_out = vec![PortableScheme {
            guid: active_scheme.guid.to_string(),
            name: active_scheme.name.clone(),
            description: active_scheme.description.clone(),
            is_active: true,
            settings: entries,
        }];

        let mut hidden_out = Vec::new();
        for sg in &snapshot.subgroups {
            for st in &sg.settings {
                let hk = (sg.guid.to_string(), st.guid.to_string());
                let is_hidden = hidden_pending.get(&hk).copied().unwrap_or(st.hidden);
                hidden_out.push(PortableHiddenEntry {
                    subgroup: sg.guid.to_string(),
                    setting: st.guid.to_string(),
                    hidden: is_hidden,
                });
            }
        }

        let cfg = PortablePowerConfig {
            format: "winatelier-power-config".to_string(),
            version: 2,
            profile_name: final_profile_name,
            source_scheme_name: active_scheme.name.clone(),
            source_scheme_guid: active_scheme.guid.to_string(),
            exported_at: wa_win::local_time_string(),
            schemes: schemes_out,
            hidden_attributes: hidden_out,
        };
        let json =
            serde_json::to_string_pretty(&cfg).map_err(|e| format!("序列化电源配置失败：{e}"))?;
        fs::write(path, json.as_bytes()).map_err(|e| format!("写入导出文件失败：{e}"))?;
        Ok(total_values)
    }

    /// Inspect a portable JSON or XML power configuration file without making
    /// any changes to Windows so the UI can display its profile name and ask
    /// for confirmation before creating and applying the new plan.
    pub fn preview_portable_config(
        &self,
        snapshot: &Snapshot,
        text: &str,
        fallback_name: &str,
    ) -> Result<PortableConfigPreview, String> {
        let trimmed = text.trim_start_matches('\u{FEFF}').trim();
        if trimmed.starts_with('<') {
            let parsed = xml::parse_xml(trimmed)?;
            if parsed.entries.is_empty() {
                return Err("XML 配置文件中没有有效的电源参数条目".to_string());
            }
            let name = clean_power_text(fallback_name);
            let profile_name = if name.is_empty() {
                "导入的 XML 电源配置".to_string()
            } else {
                name
            };
            return Ok(PortableConfigPreview {
                profile_name: profile_name.clone(),
                source_scheme_name: "XML 配置".to_string(),
                exported_at: String::new(),
                setting_count: parsed.entries.len(),
                target_plan_name: profile_name,
                is_xml: true,
            });
        }

        let cfg: PortablePowerConfig = serde_json::from_str(trimmed)
            .map_err(|e| format!("无法解析电源配置文件（需为 WinAtelier JSON 或 XML）：{e}"))?;
        let primary = cfg
            .schemes
            .iter()
            .find(|s| s.is_active)
            .or_else(|| cfg.schemes.first())
            .ok_or_else(|| "配置文件中没有包含任何电源计划".to_string())?;

        let raw_profile = if !cfg.profile_name.trim().is_empty() {
            cfg.profile_name.as_str()
        } else if !primary.name.trim().is_empty() {
            primary.name.as_str()
        } else {
            fallback_name
        };
        let profile_name = clean_power_text(raw_profile);
        let profile_name = if profile_name.is_empty() {
            "导入的电源计划".to_string()
        } else {
            profile_name
        };
        let source_scheme_name = if !cfg.source_scheme_name.trim().is_empty() {
            clean_power_text(&cfg.source_scheme_name)
        } else {
            clean_power_text(&primary.name)
        };
        let setting_count = primary
            .settings
            .iter()
            .map(|e| usize::from(e.ac.is_some()) + usize::from(e.dc.is_some()))
            .sum();
        let target_plan_name = unique_scheme_name(&snapshot.schemes, &profile_name);

        Ok(PortableConfigPreview {
            profile_name,
            source_scheme_name,
            exported_at: cfg.exported_at,
            setting_count,
            target_plan_name,
            is_xml: false,
        })
    }

    /// Import a shared power configuration file (WinAtelier JSON or XML).
    /// For WinAtelier JSON profiles, ALWAYS creates a brand-new independent
    /// custom power plan (cloning from the matching base scheme or Balanced)
    /// so system default plans (`平衡`/`高性能`/`节能`) and existing user
    /// plans are NEVER overwritten.
    pub fn import_portable_config(
        &self,
        snapshot: &Snapshot,
        text: &str,
    ) -> Result<ImportReport, String> {
        let trimmed = text.trim_start_matches('\u{FEFF}').trim();
        if trimmed.starts_with('<') {
            return self.import_xml(snapshot, trimmed, false);
        }
        let cfg: PortablePowerConfig = serde_json::from_str(trimmed)
            .map_err(|e| format!("无法解析电源配置文件（需为 WinAtelier JSON 或 XML）：{e}"))?;
        let primary = cfg
            .schemes
            .iter()
            .find(|s| s.is_active)
            .or_else(|| cfg.schemes.first())
            .ok_or_else(|| "配置文件中没有包含任何电源计划".to_string())?;

        let desired_name = if !cfg.profile_name.trim().is_empty() {
            clean_power_text(&cfg.profile_name)
        } else {
            clean_power_text(&primary.name)
        };
        let desired_name = if desired_name.is_empty() {
            "导入的电源计划".to_string()
        } else {
            desired_name
        };
        let target_name = unique_scheme_name(&snapshot.schemes, &desired_name);

        // Pick base template on this machine (prefer matching source GUID if present,
        // else Balanced, else active scheme) and clone a brand-new independent plan.
        let src_guid_str = if !cfg.source_scheme_guid.trim().is_empty() {
            cfg.source_scheme_guid.as_str()
        } else {
            primary.guid.as_str()
        };
        let base_guid = PowerGuid::parse(src_guid_str)
            .filter(|g| snapshot.schemes.iter().any(|s| s.guid == *g))
            .or_else(|| {
                let bal = power::balanced_guid();
                snapshot
                    .schemes
                    .iter()
                    .any(|s| s.guid == bal)
                    .then_some(bal)
            })
            .unwrap_or(snapshot.active_scheme);

        let desc = if !primary.description.trim().is_empty() {
            clean_power_text(&primary.description)
        } else {
            format!("由 WinAtelier 导入的电源配置（{target_name}）")
        };
        let dst_scheme = self.create_custom_scheme(&target_name, &desc, Some(base_guid), false)?;

        // Build validated PendingChange list against this PC's actual settings.
        let mut changes = Vec::new();
        let mut skipped = 0usize;
        for item in &primary.settings {
            let (Some(sg_g), Some(st_g)) = (
                PowerGuid::parse(&item.subgroup),
                PowerGuid::parse(&item.setting),
            ) else {
                skipped += 1;
                continue;
            };
            let Some(setting) = snapshot
                .subgroups
                .iter()
                .find(|g| g.guid == sg_g)
                .and_then(|g| g.settings.iter().find(|s| s.guid == st_g))
            else {
                skipped += 1;
                continue;
            };
            if matches!(setting.kind, crate::model::SettingKind::Unsupported) {
                continue;
            }
            for (ch, maybe_val) in [(Channel::Ac, item.ac), (Channel::Dc, item.dc)] {
                let Some(val) = maybe_val else {
                    continue;
                };
                let cur = read_index(&dst_scheme, &sg_g, &st_g, ch).ok();
                if cur == Some(val) {
                    continue;
                }
                if !format::pending_value_valid(setting, val) {
                    skipped += 1;
                    continue;
                }
                changes.push(PendingChange {
                    scheme: dst_scheme,
                    subgroup: sg_g,
                    setting: st_g,
                    channel: ch,
                    value: val,
                });
            }
        }

        // Collect hidden attribute diffs.
        let mut hidden_changes = Vec::new();
        for h in &cfg.hidden_attributes {
            if let (Some(sg_g), Some(st_g)) =
                (PowerGuid::parse(&h.subgroup), PowerGuid::parse(&h.setting))
                && let Some(st) = snapshot
                    .subgroups
                    .iter()
                    .find(|g| g.guid == sg_g)
                    .and_then(|g| g.settings.iter().find(|s| s.guid == st_g))
                && st.hidden != h.hidden
            {
                hidden_changes.push((sg_g, st_g, h.hidden));
            }
        }

        let applied = if !changes.is_empty() || !hidden_changes.is_empty() {
            self.apply_batch(&changes, &hidden_changes)?.applied
        } else {
            0
        };

        let active_note = if self.set_active_scheme(&dst_scheme).is_ok() {
            "并已设为当前计划"
        } else {
            ""
        };
        let skip_note = if skipped > 0 {
            format!("（跳过 {skipped} 项本机不支持的硬件参数）")
        } else {
            String::new()
        };

        Ok(ImportReport {
            applied,
            warnings: Vec::new(),
            message: format!(
                "已新建电源计划「{target_name}」{active_note}（写入 {applied} 项参数，未覆盖原有计划）{skip_note}"
            ),
        })
    }

    /// Write an XML export of every setting (effective values incl. pending).
    pub fn export_xml(
        &self,
        snapshot: &Snapshot,
        pending: &PendingMap,
        path: &Path,
    ) -> Result<usize, String> {
        let (groups, count) = build_export_groups(snapshot, pending);
        let text = xml::build_xml(&groups);
        fs::write(path, text.as_bytes()).map_err(|e| format!("写入导出文件失败：{e}"))?;
        Ok(count)
    }

    /// Import an XML file as one transaction.
    pub fn import_xml(
        &self,
        snapshot: &Snapshot,
        text: &str,
        strict: bool,
    ) -> Result<ImportReport, String> {
        let ParsedImport { entries, warnings } = xml::parse_xml(text)?;
        let validation = validate_import(snapshot, &entries, strict);
        if !validation.errors.is_empty() {
            let shown = validation
                .errors
                .iter()
                .take(4)
                .cloned()
                .collect::<Vec<_>>()
                .join("；");
            return Err(format!(
                "导入校验失败（共 {} 项）：{shown}",
                validation.errors.len()
            ));
        }
        if validation.changes.is_empty() {
            return Err("文件中没有可导入的修改".to_string());
        }
        let report = self.apply(&validation.changes)?;
        let mut warnings = warnings;
        warnings.extend(validation.errors);
        Ok(ImportReport {
            applied: report.applied,
            warnings,
            message: format!(
                "已导入并应用 {} 条修改（严格校验{}）",
                report.applied,
                if strict { "开启" } else { "关闭" }
            ),
        })
    }

    /// Write a `powercfg` script for the pending edits.
    pub fn save_script(
        &self,
        snapshot: &Snapshot,
        pending: &PendingMap,
        path: &Path,
    ) -> Result<usize, String> {
        let (text, commands) = script::build_script(snapshot, pending);
        if commands == 0 {
            return Err("没有待导出脚本的更改".to_string());
        }
        fs::write(path, text.as_bytes()).map_err(|e| format!("写入脚本失败：{e}"))?;
        Ok(commands)
    }

    // --- heterogeneous threshold possible values -----------------------------

    /// Add or update a custom possible value (4 threshold bytes) for one of the
    /// four heterogeneous-CPU threshold settings.
    pub fn add_possible_value(
        &self,
        setting: &Setting,
        index: u32,
        bytes: [u8; 4],
    ) -> Result<(), String> {
        if !setting.can_add_possible_values() {
            return Err("只有 4 个异核阈值设置可以编辑可能值".to_string());
        }
        require_elevation()?;
        let existing = setting.find_possible(index);
        let reg_type = existing
            .map(|v| v.reg_type)
            .or_else(|| setting.possible_values().first().map(|v| v.reg_type))
            .unwrap_or(4);
        if let Some(pv) = existing
            && pv.raw.len() != bytes.len()
        {
            return Err(format!(
                "该索引的原始数据为 {} 字节，无法写入 {} 字节",
                pv.raw.len(),
                bytes.len()
            ));
        }
        if existing.is_none() {
            power::create_possible_setting(&setting.subgroup, &setting.guid, index)
                .map_err(|e| format!("创建可能值失败：{e}"))?;
            let hex: String = bytes.iter().map(|b| format!("{b:02X}")).collect();
            let name = format!("({index}) {hex}");
            let _ =
                power::write_possible_friendly_name(&setting.subgroup, &setting.guid, index, &name);
        }
        power::write_possible_value(&setting.subgroup, &setting.guid, index, reg_type, &bytes)
            .map_err(|e| format!("写入可能值失败：{e}"))
    }
}

fn build_hidden_entries(targets: &[(PowerGuid, PowerGuid, bool)]) -> Vec<JournalEntry> {
    let no_sub = power::no_subgroup_guid();
    let mut entries = Vec::new();
    for (subgroup, setting, new_hidden) in targets {
        let old_attrs = power::read_attributes(subgroup, Some(setting));
        let was_hidden = old_attrs & 1 != 0;
        if was_hidden == *new_hidden {
            continue;
        }
        let new_attrs = if *new_hidden {
            old_attrs | 1
        } else {
            (old_attrs & !1) | 2
        };
        let old_sub_attrs = if !*new_hidden && *subgroup != no_sub {
            Some(power::read_attributes(subgroup, None))
        } else {
            None
        };
        entries.push(JournalEntry::Hidden {
            subgroup: subgroup.to_string(),
            setting: setting.to_string(),
            old_attrs,
            new_attrs,
            old_sub_attrs,
        });
    }
    entries
}

fn clean_power_text(raw: &str) -> String {
    raw.trim().trim_end_matches('。').trim_end().to_string()
}

fn unique_scheme_name(existing: &[SchemeInfo], base: &str) -> String {
    let base = clean_power_text(base);
    let base = if base.is_empty() {
        "导入的电源计划".to_string()
    } else {
        base
    };
    let exists = |cand: &str| existing.iter().any(|s| s.name.eq_ignore_ascii_case(cand));
    if !exists(&base) {
        return base;
    }
    let first_imp = format!("{base} (导入)");
    if !exists(&first_imp) {
        return first_imp;
    }
    for n in 2..=999u32 {
        let cand = format!("{base} (导入 {n})");
        if !exists(&cand) {
            return cand;
        }
    }
    format!("{base} (新)")
}

fn read_scheme_list(overlay: bool) -> Vec<SchemeInfo> {
    let guids = if overlay {
        power::enumerate_overlays()
    } else {
        power::enumerate_schemes()
    };
    let mut list: Vec<SchemeInfo> = guids
        .into_iter()
        .map(|guid| SchemeInfo {
            guid,
            name: power::read_friendly_name(Some(&guid), None, None)
                .ok()
                .map(|s| clean_power_text(&s))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| guid.to_string()),
            description: power::read_description(Some(&guid), None, None)
                .map(|s| clean_power_text(&s))
                .unwrap_or_default(),
        })
        .collect();
    if !overlay {
        // Match the reference PowerSettingsExplorer/PowerCfg visible order:
        // Balanced, High performance, Power saver, then custom schemes in the
        // API's stable enumeration order. `sort_by_key` is stable, so custom
        // plans retain that order while built-ins never swap positions when
        // Windows returns them in another order.
        list.sort_by_key(|scheme| scheme_order_rank(&scheme.guid));
    }
    list
}

fn scheme_order_rank(guid: &PowerGuid) -> u8 {
    if *guid == power::balanced_guid() {
        0
    } else if *guid == power::high_performance_guid() {
        1
    } else if *guid == power::power_saver_guid() {
        2
    } else {
        3
    }
}

fn find_first_possible_index(active: &PowerGuid, subgroup: &PowerGuid, setting: &PowerGuid) -> u32 {
    if power::read_possible_value(subgroup, setting, 0).is_ok() {
        return 0;
    }
    if let Ok(ac) = power::read_ac_index(active, subgroup, setting) {
        let mut k = ac;
        while k > 0 && power::read_possible_value(subgroup, setting, k - 1).is_ok() {
            k -= 1;
        }
        if power::read_possible_value(subgroup, setting, k).is_ok() {
            return k;
        }
    }
    0
}

fn init_setting(
    active: &PowerGuid,
    subgroup: PowerGuid,
    subgroup_name: &str,
    guid: PowerGuid,
) -> Setting {
    let hidden = power::read_attributes(&subgroup, Some(&guid)) & 1 != 0;
    let name = power::read_friendly_name(Some(active), Some(&subgroup), Some(&guid))
        .ok()
        .map(|s| clean_power_text(&s))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| guid.to_string());
    let description = power::read_description(Some(active), Some(&subgroup), Some(&guid))
        .ok()
        .map(|s| clean_power_text(&s))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "-".to_string());
    let hetero = format::can_add_possible_values(&guid);

    let (kind, initialized) =
        if let Ok((min, max, increment)) = power::read_value_range(&subgroup, &guid) {
            let units = power::read_value_units(&subgroup, &guid)
                .ok()
                .map(|s| clean_power_text(&s))
                .filter(|s| !s.is_empty());
            (
                SettingKind::Ranged {
                    min,
                    max,
                    increment,
                    units,
                },
                true,
            )
        } else {
            let mut values = Vec::new();
            let mut idx = find_first_possible_index(active, &subgroup, &guid);
            while let Ok((reg_type, raw)) = power::read_possible_value(&subgroup, &guid, idx) {
                let mut pv_name = power::read_possible_friendly_name(&subgroup, &guid, idx)
                    .ok()
                    .map(|s| clean_power_text(&s))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("Value #{idx}"));
                if hetero {
                    pv_name = format::hetero_display_name(&raw);
                }
                let pv_desc = power::read_possible_description(&subgroup, &guid, idx)
                    .map(|s| clean_power_text(&s))
                    .unwrap_or_default();
                values.push(crate::model::PossibleValue {
                    index: idx,
                    name: pv_name,
                    description: pv_desc,
                    reg_type,
                    raw,
                });
                idx = idx.saturating_add(1);
                if values.len() > 512 {
                    break;
                }
            }
            if values.is_empty() {
                (SettingKind::Unsupported, false)
            } else {
                (SettingKind::Enum { values }, true)
            }
        };

    Setting {
        subgroup,
        subgroup_name: subgroup_name.to_string(),
        guid,
        name,
        description,
        hidden,
        kind,
        initialized,
    }
}

/// Append one line to `data\logs\power-lock.log` (used by the watchdog).
pub fn append_lock_log(data_dir: &Path, line: &str) {
    let path = data_dir.join(LOCK_LOG);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        use std::io::Write as _;
        let _ = writeln!(file, "{} {line}", wa_win::local_time_string());
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PortableSettingEntry {
    subgroup: String,
    setting: String,
    #[serde(default)]
    setting_name: String,
    #[serde(default)]
    ac: Option<u32>,
    #[serde(default)]
    dc: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PortableScheme {
    guid: String,
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    is_active: bool,
    #[serde(default)]
    settings: Vec<PortableSettingEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PortableHiddenEntry {
    subgroup: String,
    setting: String,
    hidden: bool,
}

/// Parsed metadata returned by [`PowerService::preview_portable_config`] before
/// the user confirms creating and activating the imported power plan.
#[derive(Clone, Debug)]
pub struct PortableConfigPreview {
    pub profile_name: String,
    pub source_scheme_name: String,
    pub exported_at: String,
    pub setting_count: usize,
    pub target_plan_name: String,
    pub is_xml: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PortablePowerConfig {
    format: String,
    version: u32,
    #[serde(default)]
    profile_name: String,
    #[serde(default)]
    source_scheme_name: String,
    #[serde(default)]
    source_scheme_guid: String,
    #[serde(default)]
    exported_at: String,
    schemes: Vec<PortableScheme>,
    #[serde(default)]
    hidden_attributes: Vec<PortableHiddenEntry>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{PossibleValue, SchemeInfo};

    fn g(s: &str) -> PowerGuid {
        PowerGuid::parse(s).unwrap()
    }

    #[test]
    fn clean_power_text_and_unique_scheme_name_work() {
        assert_eq!(clean_power_text("已启用。"), "已启用");
        assert_eq!(clean_power_text("  关闭。。  "), "关闭");
        let existing = vec![
            SchemeInfo {
                guid: g("381b4222-f694-41f0-9685-ff5bb260df2e"),
                name: "平衡".into(),
                description: String::new(),
            },
            SchemeInfo {
                guid: g("11111111-2222-3333-4444-555555555555"),
                name: "平衡 (导入)".into(),
                description: String::new(),
            },
        ];
        assert_eq!(
            unique_scheme_name(&existing, "我的游戏计划"),
            "我的游戏计划"
        );
        assert_eq!(unique_scheme_name(&existing, "平衡"), "平衡 (导入 2)");
    }

    #[test]
    fn builtin_scheme_rank_matches_power_settings_explorer_order() {
        let balanced = g("381b4222-f694-41f0-9685-ff5bb260df2e");
        let high = g("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c");
        let saver = g("a1841308-3541-4fab-bc81-f71556f20b4a");
        assert_eq!(scheme_order_rank(&balanced), 0);
        assert_eq!(scheme_order_rank(&high), 1);
        assert_eq!(scheme_order_rank(&saver), 2);
        let mut order = vec![
            saver,
            high,
            balanced,
            g("11111111-2222-3333-4444-555555555555"),
        ];
        order.sort_by_key(scheme_order_rank);
        assert_eq!(
            order,
            vec![
                balanced,
                high,
                saver,
                g("11111111-2222-3333-4444-555555555555")
            ]
        );
    }

    fn sample_snapshot() -> Snapshot {
        let s1 = g("381b4222-f694-41f0-9685-ff5bb260df2e");
        let sg = g("7516b95f-f776-4464-8c53-06167f40cc99");
        let ranged = g("29f6c1db-86da-48c5-9fdb-f2b67b1f44da");
        let enum_st = g("b000397d-9b0b-483d-98c9-692a6060cfbf");
        let sg2 = g("fea3413e-7e05-4911-9a71-700331f1c294");
        Snapshot {
            active_scheme: s1,
            schemes: vec![SchemeInfo {
                guid: s1,
                name: "平衡".into(),
                description: String::new(),
            }],
            overlays: vec![],
            overlay_supported: false,
            is_mobile: false,
            hardware_mobile: false,
            subgroups: vec![
                Subgroup {
                    guid: sg,
                    name: "显示器".into(),
                    settings: vec![Setting {
                        subgroup: sg,
                        subgroup_name: "显示器".into(),
                        guid: ranged,
                        name: "关闭显示器后".into(),
                        description: String::new(),
                        hidden: false,
                        kind: SettingKind::Ranged {
                            min: 0,
                            max: 3600,
                            increment: 60,
                            units: None,
                        },
                        initialized: true,
                    }],
                },
                Subgroup {
                    guid: sg2,
                    name: "none".into(),
                    settings: vec![Setting {
                        subgroup: sg2,
                        subgroup_name: "none".into(),
                        guid: enum_st,
                        name: "异核阈值".into(),
                        description: String::new(),
                        hidden: false,
                        kind: SettingKind::Enum {
                            values: vec![PossibleValue {
                                index: 0,
                                name: "50,60,70,80".into(),
                                description: String::new(),
                                reg_type: 4,
                                raw: vec![50, 60, 70, 80],
                            }],
                        },
                        initialized: true,
                    }],
                },
            ],
            locked: None,
            rollback_available: false,
            errors: Vec::new(),
        }
    }

    #[test]
    fn strict_import_accepts_valid_entries_and_dedupes() {
        let snap = sample_snapshot();
        let scheme = snap.schemes[0].guid;
        let sg = g("7516b95f-f776-4464-8c53-06167f40cc99");
        let st = g("29f6c1db-86da-48c5-9fdb-f2b67b1f44da");
        let entries = vec![
            ImportEntry {
                subgroup: sg,
                setting: st,
                scheme,
                channel: Channel::Ac,
                value: 120,
            },
            ImportEntry {
                subgroup: sg,
                setting: st,
                scheme,
                channel: Channel::Ac,
                value: 300,
            },
        ];
        let v = validate_import(&snap, &entries, true);
        assert!(v.errors.is_empty());
        assert_eq!(v.changes.len(), 1);
        assert_eq!(v.changes[0].value, 300);
    }

    #[test]
    fn strict_import_rejects_unknown_guids_and_out_of_range_values() {
        let snap = sample_snapshot();
        let scheme = snap.schemes[0].guid;
        let sg = g("7516b95f-f776-4464-8c53-06167f40cc99");
        let st = g("29f6c1db-86da-48c5-9fdb-f2b67b1f44da");
        let stranger = g("11111111-2222-3333-4444-555555555555");
        let entries = vec![
            // unknown scheme
            ImportEntry {
                subgroup: sg,
                setting: st,
                scheme: stranger,
                channel: Channel::Ac,
                value: 10,
            },
            // value out of range (valid step but > max)
            ImportEntry {
                subgroup: sg,
                setting: st,
                scheme,
                channel: Channel::Ac,
                value: 4000,
            },
            // unknown setting
            ImportEntry {
                subgroup: sg,
                setting: stranger,
                scheme,
                channel: Channel::Dc,
                value: 1,
            },
            // enum index that does not exist
            ImportEntry {
                subgroup: g("fea3413e-7e05-4911-9a71-700331f1c294"),
                setting: g("b000397d-9b0b-483d-98c9-692a6060cfbf"),
                scheme,
                channel: Channel::Ac,
                value: 2,
            },
        ];
        let strict = validate_import(&snap, &entries, true);
        assert_eq!(strict.errors.len(), 4);
        assert!(strict.changes.is_empty());
        // Loose mode accepts everything that parsed.
        let loose = validate_import(&snap, &entries, false);
        assert!(loose.errors.is_empty());
        assert_eq!(loose.changes.len(), 4);
    }

    #[test]
    fn journal_roundtrips_through_json() {
        let journal = Journal {
            timestamp: "2026-12-21 13:00:00".into(),
            entries: vec![
                JournalEntry::Index {
                    scheme: "381b4222-f694-41f0-9685-ff5bb260df2e".into(),
                    subgroup: "7516b95f-f776-4464-8c53-06167f40cc99".into(),
                    setting: "29f6c1db-86da-48c5-9fdb-f2b67b1f44da".into(),
                    channel: Channel::Ac,
                    old: Some(600),
                    new: 300,
                },
                JournalEntry::Hidden {
                    subgroup: "7516b95f-f776-4464-8c53-06167f40cc99".into(),
                    setting: "29f6c1db-86da-48c5-9fdb-f2b67b1f44da".into(),
                    old_attrs: 1,
                    new_attrs: 3,
                    old_sub_attrs: Some(1),
                },
            ],
        };
        let json = serde_json::to_string(&journal).unwrap();
        assert!(json.contains("\"kind\":\"index\""));
        assert!(json.contains("\"kind\":\"hidden\""));
        let back: Journal = serde_json::from_str(&json).unwrap();
        assert_eq!(back, journal);
    }

    #[test]
    fn state_file_reads_aliases_and_defaults() {
        let dir = std::env::temp_dir().join(format!("wa-power-state-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let svc = PowerService::new(&dir);
        assert_eq!(svc.load_state(), PowerUiState::default());
        fs::write(
            dir.join(STATE_FILE),
            r#"{"DC": true, "locked": {"guid": "381b4222-f694-41f0-9685-ff5bb260df2e", "name": "平衡"}}"#.as_bytes(),
        )
        .unwrap();
        let state = svc.load_state();
        assert!(state.dc_override);
        assert_eq!(state.locked.unwrap().name, "平衡");
        // Saving the lock and reading it back.
        svc.save_state(&PowerUiState {
            locked: Some(LockConfig {
                guid: "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c".into(),
                name: "高性能".into(),
            }),
            dc_override: false,
        })
        .unwrap();
        let again = svc.load_state();
        assert_eq!(
            again.locked.unwrap().guid,
            "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_groups_cover_schemes_and_overlays_using_pending_values() {
        let mut snap = sample_snapshot();
        let ov = g("00000000-0000-0000-0000-00000000000a");
        snap.overlays.push(SchemeInfo {
            guid: ov,
            name: "Better Performance".into(),
            description: String::new(),
        });
        let sg = g("fea3413e-7e05-4911-9a71-700331f1c294");
        let st = g("b000397d-9b0b-483d-98c9-692a6060cfbf");
        let mut pending = PendingMap::new();
        pending.insert(ChangeKey::new(ov, sg, st, Channel::Ac), 0);
        let (groups, _count) = build_export_groups(&snap, &pending);
        let hetero = groups
            .iter()
            .flat_map(|gr| gr.settings.iter())
            .find(|s| s.guid == st)
            .unwrap();
        // The synthetic base scheme cannot be read from the live OS, so only
        // the pending overlay entry resolves; either way it must carry value 0.
        assert!(!hetero.ac.is_empty());
        assert!(hetero.ac.iter().any(|(g, v)| *g == ov && *v == 0));
    }

    #[test]
    fn builtin_scheme_detection() {
        let snap = sample_snapshot();
        assert!(snap.is_builtin_scheme(&g("381b4222-f694-41f0-9685-ff5bb260df2e")));
        assert!(snap.is_builtin_scheme(&g("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c")));
        assert!(snap.is_builtin_scheme(&g("a1841308-3541-4fab-bc81-f71556f20b4a")));
        assert!(!snap.is_builtin_scheme(&g("11111111-2222-3333-4444-555555555555")));
    }

    #[test]
    fn live_snapshot_is_read_only_and_initialises_settings() {
        // Read-only integration check against the running system.
        let dir = std::env::temp_dir().join(format!("wa-power-live-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let svc = PowerService::new(&dir);
        let started = std::time::Instant::now();
        let snap = svc.snapshot();
        let elapsed = started.elapsed();
        assert!(!snap.active_scheme.is_zero(), "errors: {:?}", snap.errors);
        assert!(!snap.schemes.is_empty());
        assert!(snap.total_settings() > 0, "no settings enumerated");
        let flat = snap.flat_settings();
        let initialized = flat.iter().filter(|s| s.initialized).count();
        assert!(
            initialized * 2 >= flat.len(),
            "expected most settings to initialise, got {initialized}/{}",
            flat.len()
        );
        let ranged = flat.iter().filter(|s| s.is_ranged()).count();
        let enumerated = flat.iter().filter(|s| s.is_enum()).count();
        assert!(ranged + enumerated > 0);
        // Detail text for the first initialised setting must never panic.
        if let Some(first) = flat.iter().find(|s| s.initialized) {
            let detail = svc.detail_text(&snap, first);
            assert!(detail.contains("Subgroup / Setting GUIDs:"));
            assert!(detail.contains(&first.guid.to_string()));
        }
        eprintln!(
            "live snapshot: {} schemes, {} subgroups, {} settings ({} ranged, {} enum) in {:?}",
            snap.schemes.len(),
            snap.subgroups.len(),
            flat.len(),
            ranged,
            enumerated,
            elapsed
        );
        // Nothing was written by the read-only pass.
        assert!(!svc.rollback_available());
        let _ = fs::remove_dir_all(&dir);
    }
}

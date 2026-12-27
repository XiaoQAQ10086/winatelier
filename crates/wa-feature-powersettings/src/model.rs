//! Data model shared by the service, the pure formatters and the UI.
//!
//! The model is deliberately Win32-free: GUIDs come from `wa_win::power`
//! (`Display` / `FromStr`), everything else is plain Rust data that can be
//! serialised or unit-tested without touching the system.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use wa_win::power::PowerGuid;

/// Which channel of a power setting is addressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Ac,
    Dc,
}

impl Channel {
    pub fn as_str(self) -> &'static str {
        match self {
            Channel::Ac => "ac",
            Channel::Dc => "dc",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Channel::Ac => "AC",
            Channel::Dc => "DC",
        }
    }
}

impl fmt::Display for Channel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One possible value of an enumerable setting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PossibleValue {
    pub index: u32,
    /// Friendly name; for the four heterogeneous-CPU threshold settings this
    /// is the raw bytes joined with commas (same rule as the original tool).
    pub name: String,
    pub description: String,
    /// Win32 registry value type (`REG_SZ` = 1 … `REG_QWORD` = 11).
    pub reg_type: u32,
    pub raw: Vec<u8>,
}

impl PossibleValue {
    pub fn value_text(&self) -> String {
        crate::format::format_value(self.reg_type, &self.raw)
    }

    /// `"{Index} - '{Value}' - {Name} - {Descr}"` (quoted for string types).
    pub fn display_line(&self) -> String {
        let value = self.value_text();
        if matches!(self.reg_type, 1 | 2 | 6 | 7) {
            format!(
                "{} - '{}' - {} - {}",
                self.index, value, self.name, self.description
            )
        } else {
            format!(
                "{} - {} - {} - {}",
                self.index, value, self.name, self.description
            )
        }
    }

    /// Label used by dropdowns: unique and readable (`1 · 最高性能`).
    pub fn option_label(&self) -> String {
        format!("{} · {}", self.value_text(), self.name)
    }

    /// Clean human-readable label for AC/DC cells without raw hex prefixes or trailing periods.
    pub fn display_label(&self) -> String {
        let trimmed = self.name.trim().trim_end_matches('。').trim_end();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
        if self.reg_type == 4 && !self.raw.is_empty() {
            let mut b = [0u8; 4];
            let n = self.raw.len().min(4);
            b[..n].copy_from_slice(&self.raw[..n]);
            return u32::from_le_bytes(b).to_string();
        }
        let vt = self.value_text();
        let vt_clean = vt.trim().trim_end_matches('。').trim_end();
        if !vt_clean.is_empty() {
            vt_clean.to_string()
        } else {
            format!("#{}", self.index)
        }
    }
}

/// How a setting's value is defined.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingKind {
    /// `PowerReadValueMin/Max/Increment` all succeeded.
    Ranged {
        min: u32,
        max: u32,
        increment: u32,
        units: Option<String>,
    },
    /// `PowerReadPossibleValue` enumerated at least one entry.
    Enum { values: Vec<PossibleValue> },
    /// Neither range nor possible values could be read; shown read-only.
    Unsupported,
}

/// One power setting (subgroup + setting GUID) of the active scheme.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setting {
    pub subgroup: PowerGuid,
    pub subgroup_name: String,
    pub guid: PowerGuid,
    pub name: String,
    pub description: String,
    /// Bit 0 of `PowerReadSettingAttributes` at enumeration time.
    pub hidden: bool,
    pub kind: SettingKind,
    pub initialized: bool,
}

impl Setting {
    pub fn is_ranged(&self) -> bool {
        matches!(self.kind, SettingKind::Ranged { .. })
    }

    pub fn is_enum(&self) -> bool {
        matches!(self.kind, SettingKind::Enum { .. })
    }

    pub fn can_add_possible_values(&self) -> bool {
        crate::format::can_add_possible_values(&self.guid)
    }

    /// `HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Power\PowerSettings\...`
    pub fn registry_path(&self) -> String {
        registry_path(self.subgroup, Some(self.guid))
    }

    /// Subgroup key inside `HKLM`, passed to `wa_win::reg` helpers.
    pub fn subgroup_registry_subkey(&self) -> Option<String> {
        subgroup_registry_subkey(self.subgroup)
    }

    pub fn possible_values(&self) -> &[PossibleValue] {
        match &self.kind {
            SettingKind::Enum { values } => values,
            _ => &[],
        }
    }

    pub fn find_possible(&self, index: u32) -> Option<&PossibleValue> {
        self.possible_values().iter().find(|v| v.index == index)
    }

    /// Display text for an index: the possible value's name for enum settings
    /// (never panics on unknown indices — shows `#index (未知)` instead).
    pub fn display_index(&self, index: u32) -> String {
        match &self.kind {
            SettingKind::Ranged { .. } | SettingKind::Unsupported => index.to_string(),
            SettingKind::Enum { values } => values
                .iter()
                .find(|v| v.index == index)
                .map(|v| v.name.clone())
                .unwrap_or_else(|| format!("#{index}（未知）")),
        }
    }

    pub fn range(&self) -> Option<(u32, u32, u32)> {
        match self.kind {
            SettingKind::Ranged {
                min,
                max,
                increment,
                ..
            } => Some((min, max, increment)),
            _ => None,
        }
    }
}

/// `HKLM\SYSTEM\CurrentControlSet\Control\Power\PowerSettings\...` path for a
/// setting (or a subgroup when `setting` is `None`).
pub fn registry_path(subgroup: PowerGuid, setting: Option<PowerGuid>) -> String {
    let base = r"HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Power\PowerSettings";
    let no_sub = wa_win::power::no_subgroup_guid();
    match setting {
        Some(s) if subgroup == no_sub => format!(r"{base}\{s}"),
        Some(s) => format!(r"{base}\{subgroup}\{s}"),
        None if subgroup == no_sub => base.to_string(),
        None => format!(r"{base}\{subgroup}"),
    }
}

/// Subgroup subkey (relative to `HKLM`) for registry helpers.
pub fn subgroup_registry_subkey(subgroup: PowerGuid) -> Option<String> {
    if subgroup == wa_win::power::no_subgroup_guid() {
        None
    } else {
        Some(format!(
            r"SYSTEM\CurrentControlSet\Control\Power\PowerSettings\{subgroup}"
        ))
    }
}

/// A power scheme or overlay as shown in the right-hand table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchemeInfo {
    pub guid: PowerGuid,
    pub name: String,
    pub description: String,
}

/// Settings under one subgroup, in enumeration order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subgroup {
    pub guid: PowerGuid,
    pub name: String,
    pub settings: Vec<Setting>,
}

/// User configuration persisted in `data\powersettings.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockConfig {
    pub guid: String,
    #[serde(default)]
    pub name: String,
}

/// Persisted page state: the locked scheme and the DC-channel override.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerUiState {
    #[serde(default)]
    pub locked: Option<LockConfig>,
    /// Force the DC column on desktop machines (same meaning as `dc=true`
    /// in the original `.exe.config`).
    #[serde(default, alias = "DC", alias = "dc")]
    pub dc_override: bool,
}

/// Everything the page needs after one enumeration pass.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub active_scheme: PowerGuid,
    pub schemes: Vec<SchemeInfo>,
    pub overlays: Vec<SchemeInfo>,
    pub overlay_supported: bool,
    pub is_mobile: bool,
    pub hardware_mobile: bool,
    pub subgroups: Vec<Subgroup>,
    pub locked: Option<LockConfig>,
    pub rollback_available: bool,
    /// Non-fatal problems encountered while reading the system (shown in UI).
    pub errors: Vec<String>,
}

impl Snapshot {
    /// Flat view of all settings, used by the canvas table.
    pub fn flat_settings(&self) -> Vec<&Setting> {
        self.subgroups
            .iter()
            .flat_map(|g| g.settings.iter())
            .collect()
    }

    pub fn total_settings(&self) -> usize {
        self.subgroups.iter().map(|g| g.settings.len()).sum()
    }

    pub fn find_scheme(&self, guid: &str) -> Option<&SchemeInfo> {
        self.schemes
            .iter()
            .chain(self.overlays.iter())
            .find(|s| s.guid.to_string().eq_ignore_ascii_case(guid))
    }

    pub fn schemes_for_tab(&self, tab: SchemeTab) -> &[SchemeInfo] {
        match tab {
            SchemeTab::Schemes => &self.schemes,
            SchemeTab::Overlays => &self.overlays,
        }
    }

    /// Is `guid` one of the built-in schemes Windows always keeps?
    pub fn is_builtin_scheme(&self, guid: &PowerGuid) -> bool {
        *guid == wa_win::power::balanced_guid()
            || *guid == wa_win::power::high_performance_guid()
            || *guid == wa_win::power::power_saver_guid()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SchemeTab {
    Schemes,
    Overlays,
}

/// Stable key of one editable cell (scheme × setting × channel).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChangeKey {
    pub scheme: String,
    pub subgroup: String,
    pub setting: String,
    pub channel: Channel,
}

impl ChangeKey {
    pub fn new(
        scheme: PowerGuid,
        subgroup: PowerGuid,
        setting: PowerGuid,
        channel: Channel,
    ) -> Self {
        Self {
            scheme: scheme.to_string(),
            subgroup: subgroup.to_string(),
            setting: setting.to_string(),
            channel,
        }
    }
}

/// Pending, not yet written cell edits.
pub type PendingMap = BTreeMap<ChangeKey, u32>;

/// A concrete write request handed to the transaction runner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingChange {
    pub scheme: PowerGuid,
    pub subgroup: PowerGuid,
    pub setting: PowerGuid,
    pub channel: Channel,
    pub value: u32,
}

impl PendingChange {
    pub fn from_key(key: &ChangeKey, value: u32) -> Option<Self> {
        Some(Self {
            scheme: PowerGuid::parse(&key.scheme)?,
            subgroup: PowerGuid::parse(&key.subgroup)?,
            setting: PowerGuid::parse(&key.setting)?,
            channel: key.channel,
            value,
        })
    }
}

/// Validate a requested ranged value against the setting definition.
pub fn validate_range(settings: &Setting, value: u32) -> Result<(), String> {
    match &settings.kind {
        SettingKind::Ranged {
            min,
            max,
            increment,
            ..
        } => {
            if value < *min || value > *max {
                return Err(format!("数值需在 {min} 到 {max} 之间"));
            }
            if *increment > 0 && !(value - min).is_multiple_of(*increment) {
                return Err(format!("数值需为 {min} + N×{increment}"));
            }
            Ok(())
        }
        SettingKind::Enum { .. } => Err("此设置只能选择列出的可能值".into()),
        SettingKind::Unsupported => Err("此设置无法读取范围/可能值，不能编辑".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guid(s: &str) -> PowerGuid {
        PowerGuid::parse(s).unwrap()
    }

    #[test]
    fn registry_paths_match_original_format() {
        let no_sg = wa_win::power::no_subgroup_guid();
        let sg = guid("7516b95f-f776-4464-8c53-06167f40cc99");
        let st = guid("245d8541-3943-4422-b025-13a784f679b7");
        assert_eq!(
            registry_path(no_sg, Some(st)),
            r"HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Power\PowerSettings\245d8541-3943-4422-b025-13a784f679b7"
        );
        assert_eq!(
            registry_path(sg, Some(st)),
            r"HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Power\PowerSettings\7516b95f-f776-4464-8c53-06167f40cc99\245d8541-3943-4422-b025-13a784f679b7"
        );
        assert_eq!(
            registry_path(sg, None),
            r"HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Power\PowerSettings\7516b95f-f776-4464-8c53-06167f40cc99"
        );
        // The pseudo subgroup has no registry key of its own.
        assert!(subgroup_registry_subkey(no_sg).is_none());
        assert!(subgroup_registry_subkey(sg).is_some());
    }

    #[test]
    fn display_index_never_panics_and_falls_back() {
        let sg = guid("7516b95f-f776-4464-8c53-06167f40cc99");
        let st = guid("b000397d-9b0b-483d-98c9-692a6060cfbf");
        let mut setting = Setting {
            subgroup: sg,
            subgroup_name: "显示".into(),
            guid: st,
            name: "异核阈值".into(),
            description: "d".into(),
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
        };
        assert_eq!(setting.display_index(0), "50,60,70,80");
        assert_eq!(setting.display_index(9), "#9（未知）");
        assert_eq!(setting.possible_values()[0].display_label(), "50,60,70,80");
        let fallback_pv = PossibleValue {
            index: 1,
            name: String::new(),
            description: String::new(),
            reg_type: 4,
            raw: 1u32.to_le_bytes().to_vec(),
        };
        assert_eq!(fallback_pv.display_label(), "1");
        assert!(setting.can_add_possible_values());
        setting.guid = guid("7516b95f-f776-4464-8c53-06167f40cc99");
        assert!(!setting.can_add_possible_values());
    }

    #[test]
    fn range_validation_checks_bounds_and_step() {
        let setting = Setting {
            subgroup: PowerGuid::nil(),
            subgroup_name: String::new(),
            guid: PowerGuid::nil(),
            name: "x".into(),
            description: String::new(),
            hidden: false,
            kind: SettingKind::Ranged {
                min: 5,
                max: 100,
                increment: 5,
                units: Some("%".into()),
            },
            initialized: true,
        };
        assert!(validate_range(&setting, 5).is_ok());
        assert!(validate_range(&setting, 100).is_ok());
        assert!(validate_range(&setting, 4).is_err());
        assert!(validate_range(&setting, 101).is_err());
        assert!(validate_range(&setting, 7).is_err());
        let enum_setting = Setting {
            kind: SettingKind::Enum { values: vec![] },
            ..setting.clone()
        };
        assert!(validate_range(&enum_setting, 0).is_err());
        let none = Setting {
            kind: SettingKind::Unsupported,
            ..setting
        };
        assert!(validate_range(&none, 0).is_err());
    }

    #[test]
    fn change_key_roundtrips_to_pending_change() {
        let s = guid("381b4222-f694-41f0-9685-ff5bb260df2e");
        let g = guid("7516b95f-f776-4464-8c53-06167f40cc99");
        let t = guid("29f6c1db-86da-48c5-9fdb-f2b67b1f44da");
        let key = ChangeKey::new(s, g, t, Channel::Ac);
        let change = PendingChange::from_key(&key, 42).unwrap();
        assert_eq!(change.scheme, s);
        assert_eq!(change.channel, Channel::Ac);
        assert_eq!(change.value, 42);
        assert!(PendingChange::from_key(&ChangeKey::new(s, g, t, Channel::Dc), 1).is_some());
        assert_eq!(Channel::Dc.label(), "DC");
        assert_eq!(Channel::Ac.to_string(), "ac");
    }
}

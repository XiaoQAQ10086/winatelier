//! Persistent user preferences, stored next to the exe in `data\settings.json`.
//!
//! Everything here is optional: a missing or broken file falls back to the
//! defaults (hide to tray on close), and unknown fields are ignored so older
//! builds (which also stored `auto_refresh` / `refresh_secs`) still load.
//! Automatic refresh of the process list is fixed at once per second and has
//! no preference any more.

use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Theme selection exposed in the settings page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 3] = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark];

    pub fn label_zh(self) -> &'static str {
        match self {
            ThemeMode::System => "跟随系统",
            ThemeMode::Light => "浅色",
            ThemeMode::Dark => "深色",
        }
    }

    pub fn label_en(self) -> &'static str {
        match self {
            ThemeMode::System => "System",
            ThemeMode::Light => "Light",
            ThemeMode::Dark => "Dark",
        }
    }
}

/// UI language preference exposed in the settings page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LanguageMode {
    #[default]
    System,
    Zh,
    En,
}

impl LanguageMode {
    pub const ALL: [LanguageMode; 3] = [LanguageMode::System, LanguageMode::Zh, LanguageMode::En];

    pub fn label_zh(self) -> &'static str {
        match self {
            LanguageMode::System => "跟随系统",
            LanguageMode::Zh => "简体中文",
            LanguageMode::En => "English",
        }
    }

    pub fn label_en(self) -> &'static str {
        match self {
            LanguageMode::System => "System",
            LanguageMode::Zh => "简体中文",
            LanguageMode::En => "English",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: ThemeMode,
    /// UI language (System follows Windows UI language).
    pub language: LanguageMode,
    /// Closing the window hides into the tray instead of exiting.
    pub close_to_tray: bool,
    /// Exiting the GUI spawns `winatelier.exe --daemon` so rules keep running
    /// headlessly until the next GUI start (or an explicit stop).
    pub background_engine: bool,
    /// Last saved logical window width (restored on next launch).
    pub window_width: Option<u32>,
    /// Last saved logical window height (restored on next launch).
    pub window_height: Option<u32>,
    /// Remember whether user wants auto-backup before M2 cleanup.
    pub m2_backup_before_clean: bool,
    /// Remember whether user wants M2 file deletions moved to Recycle Bin.
    pub m2_recycle_bin: bool,
    /// Mem Reduct kernel memory cleaning bitmask (default: Balanced `0x33`).
    pub mem_clean_mask: u32,
    /// Auto-clean memory when physical RAM usage reaches `mem_auto_threshold_pct`.
    pub mem_auto_threshold_enabled: bool,
    /// Physical RAM usage percentage trigger (`50..=98`).
    pub mem_auto_threshold_pct: u32,
    /// Auto-clean memory on a fixed minute interval.
    pub mem_auto_interval_enabled: bool,
    /// Fixed auto-clean interval in minutes (`5..=720`).
    pub mem_auto_interval_mins: u32,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            language: LanguageMode::System,
            close_to_tray: true,
            background_engine: false,
            window_width: None,
            window_height: None,
            m2_backup_before_clean: true,
            m2_recycle_bin: true,
            mem_clean_mask: wa_win::memreduct::PRESET_BALANCED,
            mem_auto_threshold_enabled: false,
            mem_auto_threshold_pct: 80,
            mem_auto_interval_enabled: false,
            mem_auto_interval_mins: 30,
        }
    }
}

impl AppSettings {
    /// Load preferences, falling back to defaults when the file is missing or
    /// unreadable. Never fails: a corrupt file should not block startup.
    pub fn load(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    /// Save atomically (temp file + rename) so a crash can't truncate the
    /// previous preferences.
    pub fn save(&self, path: &Path) -> Result<(), SettingsError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| SettingsError(e.to_string()))?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| SettingsError(e.to_string()))?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json.as_bytes()).map_err(|e| SettingsError(e.to_string()))?;
        std::fs::rename(&tmp, path).map_err(|e| SettingsError(e.to_string()))?;
        Ok(())
    }
}

#[derive(Debug)]
pub struct SettingsError(pub String);

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for SettingsError {}

pub fn settings_path(data_dir: &Path) -> PathBuf {
    data_dir.join("settings.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("wa-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn roundtrip_and_atomic_save() {
        let dir = temp_dir("roundtrip");
        let path = settings_path(&dir);
        let mut s = AppSettings::default();
        assert_eq!(s.theme, ThemeMode::System);
        assert!(s.close_to_tray);

        s.theme = ThemeMode::Dark;
        s.close_to_tray = false;
        s.save(&path).expect("save");

        let loaded = AppSettings::load(&path);
        assert_eq!(loaded, s);
        assert!(!path.with_extension("json.tmp").exists());
        // The removed refresh fields must not come back.
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("auto_refresh"), "{raw}");
        assert!(!raw.contains("refresh_secs"), "{raw}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn broken_file_and_legacy_fields_fall_back() {
        let dir = temp_dir("broken");
        std::fs::create_dir_all(&dir).unwrap();
        let path = settings_path(&dir);
        std::fs::write(&path, b"not json").unwrap();
        assert_eq!(AppSettings::load(&path), AppSettings::default());

        // A v6 settings file (with auto_refresh/refresh_secs) still loads.
        std::fs::write(
            &path,
            br#"{"theme": "dark", "close_to_tray": false, "auto_refresh": true, "refresh_secs": 5, "future": 1}"#,
        )
        .unwrap();
        let loaded = AppSettings::load(&path);
        assert_eq!(loaded.theme, ThemeMode::Dark);
        assert!(!loaded.close_to_tray);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

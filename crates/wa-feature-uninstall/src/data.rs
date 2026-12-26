//! Data-directory layout (`data\m2\...`, portable next to the exe) and small
//! JSON persistence helpers.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Paths under `<exe dir>\data`.
#[derive(Clone, Debug)]
pub struct DataPaths {
    root: PathBuf,
}

impl DataPaths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn m2(&self) -> PathBuf {
        self.root.join("m2")
    }

    pub fn apps_cache(&self) -> PathBuf {
        self.m2().join("apps-cache.json")
    }

    pub fn hidden(&self) -> PathBuf {
        self.m2().join("hidden.json")
    }

    pub fn overrides(&self) -> PathBuf {
        self.m2().join("overrides.json")
    }

    pub fn reports(&self) -> PathBuf {
        self.m2().join("reports")
    }

    pub fn backups(&self) -> PathBuf {
        self.m2().join("backups")
    }

    pub fn rollback(&self) -> PathBuf {
        self.m2().join("rollback")
    }

    pub fn monitor(&self) -> PathBuf {
        self.m2().join("monitor")
    }

    pub fn rules(&self) -> PathBuf {
        self.m2().join("rules")
    }

    pub fn settings(&self) -> PathBuf {
        self.m2().join("settings.json")
    }
}

/// Current unix time in seconds.
pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Write JSON to `path` atomically (temp file in the same folder + rename).
/// Creates parent directories as needed.
pub fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    write_text_atomic(path, &text)
}

/// Write UTF-8 text to `path` atomically.
pub fn write_text_atomic(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
    }
    let tmp = path.with_extension(format!(
        "{}.tmp{}",
        path.extension().and_then(|e| e.to_str()).unwrap_or(""),
        std::process::id()
    ));
    std::fs::write(&tmp, text.as_bytes()).map_err(|e| format!("写入失败：{e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("保存失败：{e}")
    })
}

/// Read JSON; returns `None` when missing or invalid (invalid files are never
/// fatal — the caller falls back to defaults).
pub fn read_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// Read a UTF-8 text file, returning `None` when missing.
pub fn read_text(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_json_roundtrip_and_corrupt_file() {
        let dir = std::env::temp_dir().join(format!("wa-uninst-data-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = DataPaths::new(&dir);
        assert!(paths.apps_cache().starts_with(dir.join("m2")));
        assert_eq!(paths.reports().file_name().unwrap(), "reports");

        let value = vec!["a".to_string(), "b".to_string()];
        write_json_atomic(&paths.hidden(), &value).unwrap();
        let back: Option<Vec<String>> = read_json(&paths.hidden());
        assert_eq!(back, Some(value));

        // Corrupt content → None, no panic.
        std::fs::write(paths.hidden(), b"{not json").unwrap();
        let back: Option<Vec<String>> = read_json(&paths.hidden());
        assert_eq!(back, None);
        // Missing file → None.
        let back: Option<Vec<String>> = read_json(&paths.overrides());
        assert_eq!(back, None);
        assert!(now_unix() > 1_600_000_000);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

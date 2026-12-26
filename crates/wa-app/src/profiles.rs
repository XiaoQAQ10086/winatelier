//! Configuration profiles: a named snapshot of `config.json` + `rules.json`
//! stored under `data\profiles\<name>.json`. Applying a profile replaces the
//! live configuration and rule book (and pushes both to the engine).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use wa_core::{EngineConfig, RuleBook};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileFile {
    pub name: String,
    pub saved_at: String,
    pub config: EngineConfig,
    pub rules: RuleBook,
}

/// Directory holding every profile (`data\profiles`).
pub fn profiles_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("profiles")
}

/// Validate a user-supplied profile name and map it to a safe file path.
pub fn profile_path(data_dir: &Path, name: &str) -> Result<PathBuf, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("档案名称不能为空。".into());
    }
    if trimmed.chars().count() > 48 {
        return Err("档案名称最多 48 个字符。".into());
    }
    if trimmed == "." || trimmed == ".." || trimmed.contains("..") {
        return Err("档案名称不能包含 ..".into());
    }
    if trimmed.chars().any(|c| {
        matches!(
            c,
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '\0'
        ) || (c as u32) < 0x20
    }) {
        return Err("档案名称不能包含 \\ / : * ? \" < > | 等字符。".into());
    }
    Ok(profiles_dir(data_dir).join(format!("{trimmed}.json")))
}

/// Sorted names of every stored profile (file stems of `data\profiles\*.json`).
pub fn list_profiles(data_dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(profiles_dir(data_dir)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| {
            e.path()
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
        })
        .collect();
    names.sort_by_key(|a| a.to_lowercase());
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_names_are_sandboxed() {
        let dir = Path::new(r"D:\data");
        assert!(profile_path(dir, "游戏模式").is_ok());
        assert!(profile_path(dir, "  ").is_err());
        assert!(profile_path(dir, "a/b").is_err());
        assert!(profile_path(dir, "..").is_err());
        assert!(profile_path(dir, "x\\y").is_err());
        let p = profile_path(dir, "Work").unwrap();
        assert_eq!(p, dir.join("profiles").join("Work.json"));
    }
}

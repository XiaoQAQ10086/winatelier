//! M2-12 Install Monitor:
//! Snapshots registry Uninstall keys before installation, watches selected
//! directories live via `wa_win::filemon::watch_directory`, and diffs after
//! installation to produce a `MonitorLog` persisted under `data\m2\logs\`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use wa_core::m2::{CleanupKind, MonitorItem, MonitorLog};
use wa_win::filemon::{DirectoryWatcher, FileAction, FileEvent, watch_directory};

use crate::apps::{default_roots, scan_roots};
use crate::data::{now_unix, write_json_atomic};

/// Live installation monitoring session.
pub struct MonitorSession {
    pub program_name: String,
    pub started_at: i64,
    before_reg_keys: HashSet<String>,
    watchers: Vec<(DirectoryWatcher, Receiver<FileEvent>)>,
}

impl MonitorSession {
    /// Start watching `watch_dirs` and record a baseline Uninstall snapshot.
    pub fn start(program_name: impl Into<String>, watch_dirs: &[PathBuf]) -> Result<Self, String> {
        let before_reg_keys: HashSet<String> = scan_roots(&default_roots())
            .into_iter()
            .map(|a| a.reg_key.to_lowercase())
            .collect();
        let mut watchers = Vec::new();
        for dir in watch_dirs {
            if dir.is_dir() {
                match watch_directory(dir, true) {
                    Ok(pair) => watchers.push(pair),
                    Err(e) => return Err(format!("无法监控目录 {}：{e}", dir.display())),
                }
            }
        }
        Ok(Self {
            program_name: program_name.into(),
            started_at: now_unix(),
            before_reg_keys,
            watchers,
        })
    }

    /// Stop all watchers, drain file events, diff Uninstall keys, and return a
    /// `MonitorLog` ready for persistence and leftover scanning.
    pub fn finish(self) -> MonitorLog {
        let mut items = Vec::new();
        let mut seen_paths = HashSet::new();

        for (watcher, rx) in self.watchers {
            watcher.stop();
            for ev in rx.try_iter() {
                if !matches!(ev.action, FileAction::Added | FileAction::RenamedNew) {
                    continue;
                }
                let p = ev.path.to_string_lossy().to_string();
                if !seen_paths.insert(p.to_lowercase()) {
                    continue;
                }
                items.push(MonitorItem {
                    kind: if ev.path.is_dir() {
                        CleanupKind::Folder
                    } else {
                        CleanupKind::File
                    },
                    path: p,
                    data: String::new(),
                });
            }
        }

        for a in scan_roots(&default_roots()) {
            if !self.before_reg_keys.contains(&a.reg_key.to_lowercase()) {
                items.push(MonitorItem {
                    kind: CleanupKind::RegKey,
                    path: a.reg_key,
                    data: a.name,
                });
            }
        }

        let finished = now_unix();
        MonitorLog {
            schema: 1,
            id: format!("mon-{finished}"),
            program_name: self.program_name,
            program_key: String::new(),
            setup_path: String::new(),
            created_at: finished,
            elapsed_secs: finished.saturating_sub(self.started_at).max(0) as u64,
            items,
        }
    }
}

/// Save a `MonitorLog` to `logs_dir/<safe_name>_<timestamp>.json`.
pub fn save_monitor_log(logs_dir: &Path, log: &MonitorLog) -> Result<PathBuf, String> {
    std::fs::create_dir_all(logs_dir).map_err(|e| format!("创建监控日志目录失败：{e}"))?;
    let safe: String = log
        .program_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(48)
        .collect();
    let name = if safe.is_empty() {
        format!("install_{}.json", log.created_at)
    } else {
        format!("{safe}_{}.json", log.created_at)
    };
    let path = logs_dir.join(name);
    write_json_atomic(&path, log)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monitor_session_captures_created_files_and_persists_log() {
        let root = std::env::temp_dir().join(format!("wa-monitor-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let session = MonitorSession::start("FixtureInstall", std::slice::from_ref(&root)).unwrap();
        let created = root.join("installed.bin");
        std::fs::write(&created, b"payload").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(120));
        let log = session.finish();
        assert!(
            log.items
                .iter()
                .any(|i| i.kind == CleanupKind::File && i.path.ends_with("installed.bin")),
            "expected installed.bin in {:?}",
            log.items
        );

        let saved = save_monitor_log(&root.join("logs"), &log).unwrap();
        assert!(saved.is_file());
        let _ = std::fs::remove_dir_all(&root);
    }
}

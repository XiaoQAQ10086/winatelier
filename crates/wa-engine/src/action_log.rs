//! Append-only action log (`data\logs\actions.log`) with size-based rotation.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub struct ActionLog {
    path: PathBuf,
    max_bytes: u64,
}

impl ActionLog {
    pub fn new(dir: &Path, max_bytes: u64) -> Self {
        Self {
            path: dir.join("actions.log"),
            max_bytes: max_bytes.max(4096),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Append one line: `ts [category] message`. Rotates to `actions.old.log`
    /// once the file exceeds `max_bytes`.
    pub fn append(&self, ts: &str, category: &str, message: &str) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if let Ok(meta) = std::fs::metadata(&self.path)
            && meta.len() >= self.max_bytes
        {
            let old = self.path.with_file_name("actions.old.log");
            let _ = std::fs::rename(&self.path, &old);
        }
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        writeln!(file, "{ts} [{category}] {message}")
    }

    /// Last `limit` complete lines (oldest first), lossy UTF-8.
    pub fn recent(&self, limit: usize) -> Vec<String> {
        let Ok(mut file) = std::fs::File::open(&self.path) else {
            return Vec::new();
        };
        let len = file.metadata().map(|m| m.len()).unwrap_or(0);
        // Read at most 256 KB from the tail: plenty for the UI log page.
        let start = len.saturating_sub(262_144);
        let mut buf = Vec::new();
        if file.seek(SeekFrom::Start(start)).is_ok() && file.read_to_end(&mut buf).is_ok() {
            let text = String::from_utf8_lossy(&buf);
            let mut lines: Vec<String> = text
                .lines()
                .filter(|l| !l.is_empty())
                .map(|l| l.to_string())
                .collect();
            if lines.len() > limit {
                lines = lines.split_off(lines.len() - limit);
            }
            lines
        } else {
            Vec::new()
        }
    }

    /// Recent lines across this session's rotated archive and active file.
    pub fn recent_session(dir: &Path, limit: usize) -> Vec<String> {
        let mut lines = Vec::new();
        for name in ["actions.old.log", "actions.log"] {
            let path = dir.join(name);
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let text = String::from_utf8_lossy(&bytes);
            lines.extend(
                text.lines()
                    .filter(|line| !line.is_empty())
                    .map(str::to_string),
            );
        }
        if lines.len() > limit {
            lines.split_off(lines.len() - limit)
        } else {
            lines
        }
    }

    /// Full text of this session in chronological order (archive then active).
    pub fn read_session(dir: &Path) -> String {
        let mut out = String::new();
        for name in ["actions.old.log", "actions.log"] {
            let Ok(bytes) = std::fs::read(dir.join(name)) else {
                continue;
            };
            let text = String::from_utf8_lossy(&bytes);
            if !out.is_empty() && !out.ends_with('\n') && !text.is_empty() {
                out.push('\n');
            }
            out.push_str(&text);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_recent_and_rotate() {
        let dir = std::env::temp_dir().join(format!("wa-actionlog-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let log = ActionLog::new(&dir, 4096);
        log.append("2026-12-18 19:00:00", "ProBalance", "降低 demo.exe")
            .unwrap();
        log.append("2026-12-18 19:00:01", "SmartTrim", "整理 3 个进程")
            .unwrap();
        let recent = log.recent(10);
        assert_eq!(recent.len(), 2);
        assert!(recent[1].contains("SmartTrim"));
        assert_eq!(log.recent(1).len(), 1);

        // Fill past max_bytes so the next append rotates the old file.
        let big = "x".repeat(4000);
        log.append("t", "Fill", &big).unwrap();
        log.append("t", "Fill2", &big).unwrap();
        assert!(dir.join("actions.old.log").exists());
        assert!(log.recent(100).iter().any(|l| l.contains("Fill2")));

        let combined = ActionLog::recent_session(&dir, 100);
        assert!(combined.iter().any(|l| l.contains("Fill2")));
        let all = ActionLog::read_session(&dir);
        assert!(all.contains("Fill") && all.contains("Fill2"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

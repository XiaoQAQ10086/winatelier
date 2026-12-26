//! wa-engine — sampler, rule runner, rollback journal.
//!
//! M1 has two jobs here: turn per-process CPU-time counters into a short-window
//! CPU% reading, and persist the "原值 → 新值" journal that makes every change
//! undoable (survives a restart, guarded by ProcessKey so PID reuse can't fool it).

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use wa_core::{ChangeField, ChangeRecord, ProcessKey};

mod action_log;
mod probalance;
pub use action_log::ActionLog;
pub use probalance::{Decision, ProBalanceEngine, SampleProc};

/// A per-process CPU sampler. Keep one instance between refreshes.
pub struct CpuSampler {
    ncpu: f32,
    prev: HashMap<ProcessKey, u64>,
    last: Option<Instant>,
}

impl CpuSampler {
    pub fn new(logical_cpus: u32) -> Self {
        Self {
            ncpu: logical_cpus.max(1) as f32,
            prev: HashMap::new(),
            last: None,
        }
    }

    /// Feed the latest `(key, cpu_time_100ns)` list; returns CPU% per key.
    ///
    /// The first call has no baseline, so every value is 0.0. Unknown/new
    /// processes also read 0.0 for their first sample.
    pub fn sample(&mut self, now: &[(ProcessKey, u64)]) -> HashMap<ProcessKey, f32> {
        let at = Instant::now();
        let elapsed = self
            .last
            .map(|last| at.duration_since(last).as_secs_f64())
            .unwrap_or(0.0);

        let mut out = HashMap::new();
        for (key, cpu) in now {
            let pct = match (self.prev.get(key), elapsed) {
                (Some(prev), secs) if secs > 0.0 => {
                    cpu_percent(cpu.saturating_sub(*prev), secs, self.ncpu)
                }
                _ => 0.0,
            };
            out.insert(*key, pct);
        }
        self.prev = now.iter().copied().collect();
        self.last = Some(at);
        out
    }
}

/// CPU% of total machine CPU for a counter delta.
pub fn cpu_percent(delta_100ns: u64, elapsed_secs: f64, ncpu: f32) -> f32 {
    if elapsed_secs <= 0.0 || ncpu <= 0.0 {
        return 0.0;
    }
    let value = (delta_100ns as f64 / 10_000_000.0) / elapsed_secs / (ncpu as f64) * 100.0;
    (value as f32).clamp(0.0, 100.0)
}

/// An error while loading/saving the rollback journal.
#[derive(Debug)]
pub struct JournalError(pub String);

impl fmt::Display for JournalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for JournalError {}

/// Persistent rollback journal. File format: JSON array of ChangeRecord.
pub struct RollbackJournal {
    path: PathBuf,
    entries: Vec<ChangeRecord>,
    next_id: u64,
}

impl RollbackJournal {
    /// Load from `path`; a missing or corrupt file starts an empty journal.
    pub fn load(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let entries: Vec<ChangeRecord> = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let next_id = entries.iter().map(|e| e.id).max().unwrap_or(0) + 1;
        Self {
            path,
            entries,
            next_id,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn entries(&self) -> &[ChangeRecord] {
        &self.entries
    }

    pub fn active_count(&self) -> usize {
        self.entries.iter().filter(|e| !e.undone).count()
    }

    /// The most recent not-yet-undone change.
    pub fn last_active(&self) -> Option<&ChangeRecord> {
        self.entries.iter().rev().find(|e| !e.undone)
    }

    /// Append a change record and persist the journal.
    pub fn record(
        &mut self,
        key: ProcessKey,
        name: impl Into<String>,
        field: ChangeField,
        old_value: u64,
        new_value: u64,
    ) -> Result<ChangeRecord, JournalError> {
        let rec = ChangeRecord {
            id: self.next_id,
            at_unix_ms: unix_ms(),
            key,
            name: name.into(),
            field,
            old_value,
            new_value,
            undone: false,
        };
        self.next_id += 1;
        self.entries.push(rec.clone());
        self.save()?;
        Ok(rec)
    }

    /// Mark an entry as undone and persist.
    pub fn mark_undone(&mut self, id: u64) -> Result<(), JournalError> {
        let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) else {
            return Err(JournalError(format!("没有编号 {id} 的回滚记录")));
        };
        entry.undone = true;
        self.save()
    }

    /// Remove already-undone entries from the journal and return how many were removed.
    pub fn clear_undone(&mut self) -> Result<usize, JournalError> {
        let before = self.entries.len();
        self.entries.retain(|e| !e.undone);
        let removed = before - self.entries.len();
        if removed > 0 {
            self.save()?;
        }
        Ok(removed)
    }

    pub fn save(&self) -> Result<(), JournalError> {
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|e| JournalError(e.to_string()))?;
        }
        let data =
            serde_json::to_vec_pretty(&self.entries).map_err(|e| JournalError(e.to_string()))?;
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, &data).map_err(|e| JournalError(e.to_string()))?;
        match std::fs::rename(&tmp, &self.path) {
            Ok(()) => Ok(()),
            Err(_) => {
                std::fs::write(&self.path, &data).map_err(|e| JournalError(e.to_string()))?;
                let _ = std::fs::remove_file(&tmp);
                Ok(())
            }
        }
    }
}

pub fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Persisted journal snapshot (for tests via serde).
#[derive(Serialize, Deserialize, Default)]
pub struct JournalFile {
    pub entries: Vec<ChangeRecord>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(pid: u32) -> ProcessKey {
        ProcessKey { pid, created: 7 }
    }

    #[test]
    fn cpu_percent_formula() {
        // 0.5 s of CPU time in a 1 s window, 16 logical CPUs = 3.125% of total.
        assert!((cpu_percent(5_000_000, 1.0, 16.0) - 3.125).abs() < 0.001);
        assert_eq!(cpu_percent(0, 1.0, 8.0), 0.0);
    }

    #[test]
    fn journal_record_and_undo() {
        let dir = std::env::temp_dir().join(format!("wa-engine-test-{}", std::process::id()));
        let path = dir.join("rollback.json");
        let _ = std::fs::remove_file(&path);
        let mut j = RollbackJournal::load(&path);
        assert_eq!(j.active_count(), 0);

        let rec = j
            .record(
                key(42),
                "demo.exe",
                ChangeField::PriorityClass,
                0x20,
                0x4000,
            )
            .unwrap();
        assert_eq!(rec.id, 1);
        assert_eq!(j.active_count(), 1);
        assert!(path.exists());

        let again = RollbackJournal::load(&path);
        assert_eq!(again.entries().len(), 1);
        assert_eq!(again.last_active().unwrap().name, "demo.exe");

        j.mark_undone(1).unwrap();
        assert_eq!(j.active_count(), 0);
        j.mark_undone(1).unwrap(); // idempotent for an already-undone entry
        let _ = std::fs::remove_dir_all(&dir);
    }
}

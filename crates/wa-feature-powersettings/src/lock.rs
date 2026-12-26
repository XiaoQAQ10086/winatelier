//! Background enforcement of the "locked power plan" feature.
//!
//! A lightweight daemon thread polls the persisted lock state every 1.5 s; if
//! Windows (or the user, or another tool) switched the active scheme away from
//! the locked one, it switches back and appends a line to
//! `data\logs\power-lock.log`.
//!
//! The thread lives in the GUI process (which also stays alive in the tray), so
//! locking keeps working while the window is hidden. If the user exits
//! WinAtelier completely, Windows keeps the current scheme and the lock resumes
//! on the next start.

use std::io::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use wa_win::power::PowerGuid;

use crate::service::{PowerService, append_lock_log};

/// Poll interval of the watchdog thread.
pub const LOCK_POLL_MS: u64 = 1500;

static WATCHDOG_STARTED: AtomicBool = AtomicBool::new(false);

/// Pure decision helper: should the watchdog restore `locked`?
pub fn needs_restore(locked: &PowerGuid, active: &PowerGuid) -> bool {
    locked != active
}

/// Start the single watchdog thread for this process (idempotent).
pub fn spawn_lock_watchdog(data_dir: PathBuf) {
    if WATCHDOG_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = thread::Builder::new()
        .name("wa-power-lock".to_string())
        .spawn(move || {
            loop {
                thread::sleep(Duration::from_millis(LOCK_POLL_MS));
                let svc = PowerService::new(&data_dir);
                if let Some(line) = svc.enforce_lock_once() {
                    append_lock_log(&data_dir, &line);
                    append_session_log(&data_dir, &line);
                }
            }
        });
}

fn append_session_log(data_dir: &std::path::Path, line: &str) {
    let enabled = std::fs::read_to_string(data_dir.join("config.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|v| v.get("log_enabled").and_then(serde_json::Value::as_bool))
        .unwrap_or(true);
    if !enabled {
        return;
    }
    let dir = data_dir.join("logs").join("current");
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("actions.log"))
    {
        let _ = writeln!(
            file,
            "{} [电源计划守护] {line}",
            wa_win::local_time_string()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_decision_is_guid_equality() {
        let a = PowerGuid::parse("381b4222-f694-41f0-9685-ff5bb260df2e").unwrap();
        let b = PowerGuid::parse("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c").unwrap();
        assert!(!needs_restore(&a, &a));
        assert!(needs_restore(&a, &b));
        assert!(needs_restore(&b, &a));
    }
}

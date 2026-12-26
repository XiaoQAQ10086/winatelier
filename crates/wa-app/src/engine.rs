//! Background engine host: owns the `EngineRunner` thread inside the GUI process.
//!
//! The thread blocks on a channel (0% CPU) while the master switch is off and
//! wakes up every `tick_ms` while it is on. Configuration/rule edits are sent
//! over the same channel so the engine always evaluates the latest state.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use wa_core::{EngineConfig, RuleBook};
use wa_feature_process::{EngineRunner, EngineStats, smart_trim_now};

pub enum EngineCmd {
    Reload {
        config: Box<EngineConfig>,
        rules: Box<RuleBook>,
    },
    TrimNow {
        min_ws_mb: u64,
    },
    /// Manual timed keep-awake (`seconds == 0` cancels it).
    KeepAwake {
        seconds: u64,
    },
    Shutdown,
}

pub struct EngineHandle {
    tx: Sender<EngineCmd>,
    stats: Arc<Mutex<EngineStats>>,
    log_max_bytes: u64,
}

impl EngineHandle {
    pub fn spawn(log_dir: PathBuf, config: EngineConfig, rules: RuleBook) -> Self {
        let (tx, rx) = channel::<EngineCmd>();
        let stats = Arc::new(Mutex::new(EngineStats::default()));
        let stats_thread = Arc::clone(&stats);
        let log_max_bytes = config.log_max_bytes;
        let _ = std::thread::Builder::new()
            .name("wa-engine".into())
            .spawn(move || engine_loop(rx, log_dir, config, rules, stats_thread, log_max_bytes));
        Self {
            tx,
            stats,
            log_max_bytes,
        }
    }

    pub fn log_max_bytes(&self) -> u64 {
        self.log_max_bytes
    }

    pub fn reload(&self, config: &EngineConfig, rules: &RuleBook) {
        let _ = self.tx.send(EngineCmd::Reload {
            config: Box::new(config.clone()),
            rules: Box::new(rules.clone()),
        });
    }

    pub fn trim_now(&self, min_ws_mb: u64) {
        let _ = self.tx.send(EngineCmd::TrimNow { min_ws_mb });
    }

    pub fn keep_awake_for(&self, seconds: u64) {
        let _ = self.tx.send(EngineCmd::KeepAwake { seconds });
    }

    pub fn stats(&self) -> EngineStats {
        self.stats.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn wrapped_stats(&self) -> Arc<Mutex<EngineStats>> {
        Arc::clone(&self.stats)
    }
}

impl Drop for EngineHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(EngineCmd::Shutdown);
    }
}

fn engine_loop(
    rx: Receiver<EngineCmd>,
    log_dir: PathBuf,
    mut config: EngineConfig,
    mut rules: RuleBook,
    stats: Arc<Mutex<EngineStats>>,
    log_max_bytes: u64,
) {
    let mut runner = EngineRunner::new(&log_dir, log_max_bytes);
    let mut next_tick = Instant::now();
    loop {
        // Automatically enforce configured process rules whenever the app is
        // alive (including in the system tray). When no autonomous rules are
        // active and no legacy global automation is enabled, block at 0% CPU.
        let active = rules.has_autonomous_rules() || config.engine_enabled;
        let cmd = if active {
            let timeout = next_tick
                .saturating_duration_since(Instant::now())
                .min(Duration::from_millis(1000));
            rx.recv_timeout(timeout)
        } else {
            rx.recv()
                .map_err(|_| std::sync::mpsc::RecvTimeoutError::Disconnected)
        };
        match cmd {
            Ok(EngineCmd::Reload {
                config: c,
                rules: r,
            }) => {
                config = *c;
                rules = *r;
                config.sanitize();
                next_tick = Instant::now();
            }
            Ok(EngineCmd::TrimNow { min_ws_mb }) => {
                let (trimmed, freed) = smart_trim_now(min_ws_mb, &rules.smarttrim_exclusions);
                let summary = format!(
                    "整理 {trimmed} 个进程，回收约 {:.1} MB",
                    freed as f64 / (1024.0 * 1024.0)
                );
                runner.log(&config, "SmartTrim", &summary);
                if let Ok(mut s) = stats.lock() {
                    s.smarttrim_runs += 1;
                    s.last_trim_summary = summary.clone();
                    s.last_action = format!("SmartTrim（手动）：{summary}");
                }
            }
            Ok(EngineCmd::KeepAwake { seconds }) => {
                runner.set_timed_keep_awake(&config, seconds);
            }
            Ok(EngineCmd::Shutdown) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
        }
        let active_now = rules.has_autonomous_rules() || config.engine_enabled;
        if active_now && Instant::now() >= next_tick {
            if let Ok(mut s) = stats.lock() {
                runner.tick(&config, &rules, &mut s);
            }
            next_tick = Instant::now() + Duration::from_millis(config.tick_ms.max(250));
        }
    }
}

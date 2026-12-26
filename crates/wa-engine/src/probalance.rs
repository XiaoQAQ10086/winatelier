//! ProBalance restraint/restore state machine (pure logic, no OS calls).
//!
//! The caller feeds one sample per tick (per-process CPU%, priority class and
//! eligibility flags). The engine only decides *who* should be restrained or
//! restored and when; `wa-feature-process` performs the actual Win32 writes
//! and remembers the original values for a faithful restore.

use std::collections::HashMap;

use wa_core::{PriorityClass, ProBalanceConfig, ProcessKey};

/// One process in a sampling tick.
#[derive(Clone, Debug)]
pub struct SampleProc {
    pub key: ProcessKey,
    pub name: String,
    pub cpu_pct: f32,
    /// Current priority class (as read from Windows).
    pub priority: PriorityClass,
    /// Human-readable reason the process is not eligible, if any.
    pub ineligible: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Lower this process (priority class / EcoQoS / I/O / affinity).
    Restrain(ProcessKey),
    /// Put the process back to its recorded original values.
    Restore(ProcessKey),
}

#[derive(Clone, Debug)]
struct Restraint {
    since_ms: u64,
    calm_since_ms: Option<u64>,
}

#[derive(Default)]
pub struct ProBalanceEngine {
    over_quota_since: HashMap<ProcessKey, u64>,
    restrained: HashMap<ProcessKey, Restraint>,
}

/// Why a process was skipped (used for the log / diagnostics).
impl ProBalanceEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn restrained_keys(&self) -> Vec<ProcessKey> {
        self.restrained.keys().copied().collect()
    }

    pub fn is_restrained(&self, key: &ProcessKey) -> bool {
        self.restrained.contains_key(key)
    }

    pub fn restraint_count(&self) -> usize {
        self.restrained.len()
    }

    /// Drop bookkeeping for processes that exited (call after `decide`).
    pub fn prune(&mut self, alive: &[ProcessKey]) {
        self.over_quota_since.retain(|k, _| alive.contains(k));
        self.restrained.retain(|k, _| alive.contains(k));
    }

    /// Restore everything (feature disabled / engine stopping).
    pub fn release_all(&mut self) -> Vec<ProcessKey> {
        self.over_quota_since.clear();
        let keys: Vec<ProcessKey> = self.restrained.keys().copied().collect();
        self.restrained.clear();
        keys
    }

    /// Evaluate one tick. `now_ms` is a monotonic millisecond clock.
    pub fn decide(
        &mut self,
        now_ms: u64,
        total_cpu_pct: f32,
        samples: &[SampleProc],
        cfg: &ProBalanceConfig,
    ) -> Vec<Decision> {
        let mut decisions = Vec::new();
        if !cfg.enabled {
            for key in self.release_all() {
                decisions.push(Decision::Restore(key));
            }
            return decisions;
        }
        let by_key: HashMap<ProcessKey, &SampleProc> = samples.iter().map(|s| (s.key, s)).collect();

        // 1) Existing restraints: restore on idle/max duration, or when gone.
        let mut to_restore: Vec<ProcessKey> = Vec::new();
        for (key, r) in &mut self.restrained {
            let Some(s) = by_key.get(key) else {
                to_restore.push(*key);
                continue;
            };
            let elapsed = now_ms.saturating_sub(r.since_ms);
            if s.cpu_pct <= cfg.restore_below_pct {
                let calm = *r.calm_since_ms.get_or_insert(now_ms);
                if elapsed >= cfg.min_restraint_ms
                    && now_ms.saturating_sub(calm) >= cfg.min_restraint_ms
                {
                    to_restore.push(*key);
                }
            } else {
                r.calm_since_ms = None;
                if elapsed >= cfg.max_restraint_ms {
                    to_restore.push(*key);
                }
            }
        }
        for key in to_restore {
            self.restrained.remove(&key);
            decisions.push(Decision::Restore(key));
        }

        // 2) New candidates only while the machine is actually busy.
        if total_cpu_pct < cfg.total_cpu_pct {
            self.over_quota_since.clear();
            return decisions;
        }

        let mut candidates: Vec<&SampleProc> = samples
            .iter()
            .filter(|s| {
                s.cpu_pct >= cfg.per_process_pct
                    && s.ineligible.is_none()
                    && !self.restrained.contains_key(&s.key)
                    && (!cfg.tame_only_normal || s.priority == PriorityClass::Normal)
            })
            .collect();
        candidates.sort_by(|a, b| {
            b.cpu_pct
                .partial_cmp(&a.cpu_pct)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        for s in candidates.iter().take(16) {
            let since = *self.over_quota_since.entry(s.key).or_insert(now_ms);
            if now_ms.saturating_sub(since) >= cfg.time_over_quota_ms {
                self.over_quota_since.remove(&s.key);
                self.restrained.insert(
                    s.key,
                    Restraint {
                        since_ms: now_ms,
                        calm_since_ms: None,
                    },
                );
                decisions.push(Decision::Restrain(s.key));
            }
        }
        // Forget quota timers for processes that dropped below quota or exited.
        let quota: Vec<ProcessKey> = sample_keys(samples);
        self.over_quota_since.retain(|k, _| {
            quota.contains(k)
                && by_key
                    .get(k)
                    .map(|s| s.cpu_pct >= cfg.per_process_pct)
                    .unwrap_or(false)
        });
        decisions
    }
}

fn sample_keys(samples: &[SampleProc]) -> Vec<ProcessKey> {
    samples.iter().map(|s| s.key).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(pid: u32) -> ProcessKey {
        ProcessKey { pid, created: 1 }
    }

    fn proc(pid: u32, cpu: f32) -> SampleProc {
        SampleProc {
            key: key(pid),
            name: format!("p{pid}.exe"),
            cpu_pct: cpu,
            priority: PriorityClass::Normal,
            ineligible: None,
        }
    }

    #[test]
    fn restrains_after_quota_and_restores_when_calm() {
        let mut engine = ProBalanceEngine::new();
        let mut cfg = ProBalanceConfig {
            enabled: true,
            time_over_quota_ms: 500,
            min_restraint_ms: 1000,
            max_restraint_ms: 8000,
            ..Default::default()
        };
        cfg.total_cpu_pct = 70.0;
        cfg.per_process_pct = 10.0;
        cfg.restore_below_pct = 5.0;

        let hot = vec![proc(10, 40.0), proc(11, 2.0)];
        // First tick starts the quota timer; no restraint yet.
        assert!(engine.decide(0, 90.0, &hot, &cfg).is_empty());
        assert!(engine.decide(400, 90.0, &hot, &cfg).is_empty());
        let d = engine.decide(600, 90.0, &hot, &cfg);
        assert_eq!(d, vec![Decision::Restrain(key(10))]);
        // Still hot: max duration forces a restore at 8600.
        assert!(engine.decide(2000, 90.0, &hot, &cfg).is_empty());
        let d = engine.decide(600 + 8000, 90.0, &hot, &cfg);
        assert_eq!(d, vec![Decision::Restore(key(10))]);

        // Still hot after the max-duration restore: it must re-qualify through
        // the quota timer again instead of being restrained on the same tick.
        assert!(engine.decide(9000, 90.0, &hot, &cfg).is_empty());
        let d = engine.decide(9600, 90.0, &hot, &cfg);
        assert_eq!(d, vec![Decision::Restrain(key(10))]);

        // Calm process restores only after both the restraint and calm windows
        // have elapsed.
        let calm = vec![proc(10, 1.0), proc(11, 2.0)];
        assert!(engine.decide(10000, 90.0, &calm, &cfg).is_empty());
        assert!(engine.decide(10600, 90.0, &calm, &cfg).is_empty());
        assert!(engine.decide(10900, 90.0, &calm, &cfg).is_empty());
        let d = engine.decide(11100, 90.0, &calm, &cfg);
        assert_eq!(d, vec![Decision::Restore(key(10))]);
        assert_eq!(engine.restraint_count(), 0);
    }

    #[test]
    fn idle_system_never_restrains_and_ineligible_skipped() {
        let mut engine = ProBalanceEngine::new();
        let cfg = ProBalanceConfig {
            enabled: true,
            ..Default::default()
        };
        let hot = vec![proc(10, 60.0)];
        for t in 0..20 {
            assert!(engine.decide(t * 500, 20.0, &hot, &cfg).is_empty());
        }
        let mut ineligible = vec![proc(12, 60.0)];
        ineligible[0].ineligible = Some("foreground");
        for t in 0..20 {
            assert!(engine.decide(t * 500, 95.0, &ineligible, &cfg).is_empty());
        }
    }

    #[test]
    fn disabled_config_restores_everything() {
        let mut engine = ProBalanceEngine::new();
        let mut cfg = ProBalanceConfig {
            enabled: true,
            time_over_quota_ms: 0,
            ..Default::default()
        };
        let hot = vec![proc(10, 50.0)];
        let d = engine.decide(0, 95.0, &hot, &cfg);
        assert_eq!(d, vec![Decision::Restrain(key(10))]);
        cfg.enabled = false;
        let d = engine.decide(100, 95.0, &hot, &cfg);
        assert_eq!(d, vec![Decision::Restore(key(10))]);
    }
}

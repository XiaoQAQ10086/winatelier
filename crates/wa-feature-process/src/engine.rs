//! Background rule/automation engine ("governor") — runs inside the GUI process.
//!
//! One `tick` = snapshot → evaluate every rule family → apply changes via the
//! safe `wa-win` wrappers → write the action log. The engine is completely
//! stateless between runs except for the caches below; disabling the master
//! switch makes it stop polling (so the idle CPU budget stays untouched).

use std::collections::{HashMap, HashSet};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::time::{Duration, Instant};

use wa_core::{
    EngineConfig, GpuPriority, IoPriority, PriorityClass, ProcessKey, RuleBook, RuleValue,
    ThrottleLevel, WatchdogAction, WatchdogMetric, wildcard_match,
};
use wa_engine::{ActionLog, CpuSampler, Decision, ProBalanceEngine, SampleProc};

const SYSTEM_NAMES: &[&str] = &[
    "system",
    "idle",
    "registry",
    "memory compression",
    "secure system",
    "system interrupts",
];

#[derive(Clone, Debug)]
pub struct EngineStats {
    pub ticks: u64,
    pub last_tick_ms: f32,
    pub probalance_events: u64,
    pub probalance_active: usize,
    pub restrained_names: Vec<String>,
    pub perf_mode_engaged: bool,
    pub perf_mode_auto: bool,
    pub power_scheme: String,
    pub keep_awake: bool,
    pub timer_resolution_100ns: u32,
    pub limits_active: usize,
    pub smarttrim_runs: u64,
    pub last_trim_summary: String,
    pub last_action: String,
    /// Scheduling responsiveness score 0..=100 (100 = idle, lower = contended).
    pub responsiveness: f32,
    /// Seconds left on a manual "keep awake for N minutes" timer (0 = none).
    pub timed_keep_awake_left_secs: u64,
    /// Active per-app power profile GUID (empty when none matched).
    pub power_profile: String,
    /// Number of processes currently restricted one-logical-CPU-per-core.
    pub smt_active: usize,
    /// Number of processes currently spread across processor groups.
    pub group_extended: usize,
}

impl Default for EngineStats {
    fn default() -> Self {
        Self {
            ticks: 0,
            last_tick_ms: 0.0,
            probalance_events: 0,
            probalance_active: 0,
            restrained_names: Vec::new(),
            perf_mode_engaged: false,
            perf_mode_auto: false,
            power_scheme: String::new(),
            keep_awake: false,
            timer_resolution_100ns: 0,
            limits_active: 0,
            smarttrim_runs: 0,
            last_trim_summary: String::new(),
            last_action: String::new(),
            responsiveness: 100.0,
            timed_keep_awake_left_secs: 0,
            power_profile: String::new(),
            smt_active: 0,
            group_extended: 0,
        }
    }
}

#[derive(Clone)]
struct CachedDetail {
    detail: wa_win::ProcessDetail,
    fetched: Instant,
}

#[derive(Clone)]
struct ProcInfo {
    key: ProcessKey,
    pid: u32,
    parent_pid: u32,
    name: String,
    path: Option<String>,
    cmdline: Option<String>,
    priority: Option<PriorityClass>,
    affinity: Option<u64>,
    threads: u32,
    ws_bytes: u64,
    cpu: f32,
    session_id: Option<u32>,
    detail: wa_win::ProcessDetail,
}

impl ProcInfo {
    fn matches(&self, matcher: &wa_core::Matcher) -> bool {
        matcher.matches(&self.name, self.path.as_deref(), self.cmdline.as_deref())
    }
    fn matches_any(patterns: &[String], name: &str, path: Option<&str>) -> bool {
        patterns.iter().any(|p| {
            wildcard_match(p, name) || path.map(|full| wildcard_match(p, full)).unwrap_or(false)
        })
    }
}

struct BoostState {
    orig_priority: Option<PriorityClass>,
    orig_eco: Option<bool>,
    until: Instant,
}

struct ProbOriginal {
    name: String,
    orig_priority: Option<PriorityClass>,
    applied_priority: Option<PriorityClass>,
    orig_eco: Option<bool>,
    eco_changed: bool,
    orig_io: Option<IoPriority>,
    io_changed: bool,
    orig_affinity: Option<u64>,
}

struct FgBoost {
    orig_class: PriorityClass,
    target: PriorityClass,
    gpu_changed: bool,
}

struct WatchdogState {
    since: Option<Instant>,
    fired: bool,
    clear_since: Option<Instant>,
    orig_priority: Option<PriorityClass>,
    orig_affinity: Option<u64>,
    applied: Option<WatchdogAction>,
}

pub struct EngineRunner {
    log: ActionLog,
    cpu_count: u32,
    sampler: CpuSampler,
    probalance: ProBalanceEngine,
    started: Instant,
    details: HashMap<ProcessKey, CachedDetail>,
    applied_once: HashSet<(ProcessKey, u64)>,
    failed_always_logged: HashSet<(ProcessKey, u64)>,
    boosts: HashMap<ProcessKey, BoostState>,
    prob_originals: HashMap<ProcessKey, ProbOriginal>,
    limit_quota_since: HashMap<(u64, ProcessKey), Instant>,
    active_limits: HashMap<(u64, ProcessKey), Instant>,
    hard_applied: HashMap<ProcessKey, ThrottleLevel>,
    fg_boosted: HashMap<ProcessKey, FgBoost>,
    wd_states: HashMap<(u64, ProcessKey), WatchdogState>,
    keep_last_launch: HashMap<u64, Instant>,
    keep_seen: HashMap<u64, Instant>,
    last_trim: Option<Instant>,
    perf_engaged: bool,
    saved_power: Option<String>,
    idle_saver_active: bool,
    idle_saved_power: Option<String>,
    timer_requested: bool,
    keep_awake_mode: u8,
    /// Keep-awake mode requested by enabled per-process rules (last tick).
    rules_keep_awake_mode: u8,
    timed_keep_awake_until: Option<Instant>,
    smt_mask: Option<u64>,
    /// Processes currently running with SMT disabled: key -> (rule, original mask).
    smt_saved: HashMap<ProcessKey, (String, u64)>,
    group_applied: HashSet<ProcessKey>,
    group_noop_logged: bool,
    power_profile_active: Option<u64>,
    power_profile_saved: Option<String>,
    self_pid: u32,
}

impl EngineRunner {
    pub fn new(log_dir: &Path, max_bytes: u64) -> Self {
        let cpu_count = wa_win::active_processor_count();
        Self {
            log: ActionLog::new(log_dir, max_bytes),
            cpu_count,
            sampler: CpuSampler::new(cpu_count),
            probalance: ProBalanceEngine::new(),
            started: Instant::now(),
            details: HashMap::new(),
            applied_once: HashSet::new(),
            failed_always_logged: HashSet::new(),
            boosts: HashMap::new(),
            prob_originals: HashMap::new(),
            limit_quota_since: HashMap::new(),
            active_limits: HashMap::new(),
            hard_applied: HashMap::new(),
            fg_boosted: HashMap::new(),
            wd_states: HashMap::new(),
            keep_last_launch: HashMap::new(),
            keep_seen: HashMap::new(),
            last_trim: None,
            perf_engaged: false,
            saved_power: None,
            idle_saver_active: false,
            idle_saved_power: None,
            timer_requested: false,
            keep_awake_mode: 0,
            rules_keep_awake_mode: 0,
            timed_keep_awake_until: None,
            smt_mask: None,
            smt_saved: HashMap::new(),
            group_applied: HashSet::new(),
            group_noop_logged: false,
            power_profile_active: None,
            power_profile_saved: None,
            self_pid: std::process::id(),
        }
    }

    /// Arm (or clear with `seconds == 0`) a temporary manual keep-awake timer.
    /// Works even while the background engine master switch is off.
    pub fn set_timed_keep_awake(&mut self, cfg: &EngineConfig, seconds: u64) {
        if seconds == 0 {
            if self.timed_keep_awake_until.take().is_some() {
                self.log(cfg, "防睡眠", "已取消定时保持唤醒");
            }
        } else {
            self.timed_keep_awake_until = Some(Instant::now() + Duration::from_secs(seconds));
            self.log(
                cfg,
                "防睡眠",
                &format!("定时保持唤醒 {} 分钟", seconds.div_ceil(60)),
            );
        }
        self.apply_keep_awake_state();
    }

    fn apply_keep_awake_state(&mut self) {
        let timed = self
            .timed_keep_awake_until
            .is_some_and(|until| until > Instant::now());
        let want = self.rules_keep_awake_mode.max(if timed { 1 } else { 0 });
        if want != self.keep_awake_mode {
            self.keep_awake_mode = want;
            wa_win::set_keep_awake(want);
        }
    }

    /// Housekeeping for the manual keep-awake timer while the engine is off.
    pub fn service_timed_keep_awake(&mut self, cfg: &EngineConfig, stats: &mut EngineStats) {
        if let Some(until) = self.timed_keep_awake_until
            && until <= Instant::now()
        {
            self.timed_keep_awake_until = None;
            self.log(cfg, "防睡眠", "定时保持唤醒已到期，自动取消");
            self.apply_keep_awake_state();
        }
        stats.keep_awake = self.keep_awake_mode > 0;
        stats.timed_keep_awake_left_secs = self
            .timed_keep_awake_until
            .map(|t| t.saturating_duration_since(Instant::now()).as_secs())
            .unwrap_or(0);
    }

    pub fn log(&self, cfg: &EngineConfig, category: &str, message: &str) {
        if cfg.log_enabled {
            let _ = self
                .log
                .append(&wa_win::local_time_string(), category, message);
        }
    }

    pub fn recent_log(&self, limit: usize) -> Vec<String> {
        self.log.recent(limit)
    }

    /// One full evaluation pass over every feature family.
    ///
    /// Runs whenever either the master engine flag is enabled OR the user has
    /// any enabled rules in `rules.json` (all 13 advanced categories + default
    /// per-process rules). Global automation passes (ProBalance / SmartTrim /
    /// PerfMode / IdleSaver / ForegroundBoost / TimerRes) remain gated on
    /// `cfg.engine_enabled`.
    pub fn tick(&mut self, cfg: &EngineConfig, rules: &RuleBook, stats: &mut EngineStats) {
        if !cfg.engine_enabled && !rules.has_autonomous_rules() {
            return;
        }
        let t0 = Instant::now();
        let now_ms = self.started.elapsed().as_millis() as u64;
        let snapshot = wa_win::snapshot_processes();
        let times: Vec<(ProcessKey, u64)> = snapshot
            .iter()
            .map(|p| (p.key(), p.cpu_time_100ns))
            .collect();
        let cpu = self.sampler.sample(&times);
        let total_cpu: f32 = (cpu.values().sum::<f32>()).min(100.0);
        let fg_pid = wa_win::foreground_pid();

        // Refresh the cached extended details (one query per new process).
        let mut live_set: HashSet<ProcessKey> = HashSet::with_capacity(snapshot.len());
        for p in &snapshot {
            let key = p.key();
            live_set.insert(key);
            let stale = self
                .details
                .get(&key)
                .map(|c| c.fetched.elapsed() > Duration::from_secs(30))
                .unwrap_or(true);
            if stale && let Some(d) = wa_win::query_detail(p.pid) {
                self.details.insert(
                    key,
                    CachedDetail {
                        detail: d,
                        fetched: Instant::now(),
                    },
                );
            }
        }
        self.details.retain(|k, _| live_set.contains(k));

        let procs: Vec<ProcInfo> = snapshot
            .iter()
            .map(|p| {
                let key = p.key();
                let d = self
                    .details
                    .get(&key)
                    .map(|c| c.detail.clone())
                    .unwrap_or_default();
                ProcInfo {
                    key,
                    pid: p.pid,
                    parent_pid: p.parent_pid,
                    name: p.name.clone(),
                    path: p.path.clone(),
                    cmdline: d.cmdline.clone(),
                    priority: p.priority_raw.and_then(PriorityClass::from_win32_value),
                    affinity: p.affinity_mask,
                    threads: p.threads,
                    ws_bytes: p.working_set_bytes,
                    cpu: cpu.get(&key).copied().unwrap_or(0.0),
                    session_id: d.session_id,
                    detail: d,
                }
            })
            .collect();

        // Autonomous rule evaluators always run when rules exist.
        self.apply_default_rules(cfg, rules, &procs);
        let terminated = self.apply_disallowed(cfg, rules, &procs);
        let procs: Vec<ProcInfo> = procs
            .into_iter()
            .filter(|p| !terminated.contains(&p.key))
            .collect();
        self.apply_instance_limits(cfg, rules, &procs);
        self.apply_keep_running(cfg, rules, &procs);
        self.apply_cpu_limits(cfg, rules, &procs);
        self.apply_hard_throttles(cfg, rules, &procs);
        self.apply_instance_balancer(cfg, rules, &procs);
        self.apply_startup_boost(cfg, rules, &procs);
        self.apply_disable_smt(cfg, rules, &procs);
        self.apply_group_extender(cfg, rules, &procs);
        self.apply_power_profiles(cfg, rules, &procs, stats);
        self.apply_prevent_sleep(cfg, rules, &procs, stats);
        self.apply_watchdog(cfg, rules, &procs);

        // Legacy global automation passes stay gated on explicit `engine_enabled`.
        if cfg.engine_enabled {
            self.apply_probalance(cfg, rules, &procs, total_cpu, fg_pid, now_ms, stats);
            self.apply_perf_mode(cfg, rules, &procs, stats);
            let profile_active = self.power_profile_active.is_some();
            self.apply_idle_saver(cfg, rules, &procs, total_cpu, profile_active, stats);
            self.apply_foreground_boost(cfg, rules, &procs, fg_pid);
            self.apply_timer_resolution(cfg, stats);
            self.apply_smarttrim(cfg, rules, stats);
        }

        // O(N) Housekeeping via live_set.
        let alive_pids: Vec<u32> = procs.iter().map(|p| p.pid).collect();
        wa_win::prune_cpu_rate_limits(&alive_pids);
        self.applied_once.retain(|(k, _)| live_set.contains(k));
        self.failed_always_logged
            .retain(|(k, _)| live_set.contains(k));
        self.boosts.retain(|k, _| live_set.contains(k));
        self.fg_boosted.retain(|k, _| live_set.contains(k));
        self.wd_states.retain(|(_, k), _| live_set.contains(k));
        self.limit_quota_since
            .retain(|(_, k), _| live_set.contains(k));
        self.active_limits.retain(|(_, k), _| live_set.contains(k));
        self.hard_applied.retain(|k, _| live_set.contains(k));

        stats.ticks += 1;
        stats.last_tick_ms = t0.elapsed().as_secs_f32() * 1000.0;
        stats.power_scheme = wa_win::active_power_scheme().unwrap_or_default();
        stats.limits_active = self.active_limits.len() + self.hard_applied.len();
        stats.probalance_active = self.prob_originals.len();
        stats.restrained_names = self
            .prob_originals
            .values()
            .map(|p| p.name.clone())
            .collect();
        stats.responsiveness = 100.0;
        stats.timed_keep_awake_left_secs = self
            .timed_keep_awake_until
            .map(|t| t.saturating_duration_since(Instant::now()).as_secs())
            .unwrap_or(0);
        stats.smt_active = self.smt_saved.len();
        stats.group_extended = self.group_applied.len();
    }

    // --- default rules -------------------------------------------------------

    fn apply_default_rules(&mut self, cfg: &EngineConfig, rules: &RuleBook, procs: &[ProcInfo]) {
        for rule in rules.default_rules.iter().filter(|r| r.enabled) {
            for info in procs {
                if info.pid <= 4 || info.pid == self.self_pid {
                    continue;
                }
                if !info.matches(&rule.matcher) {
                    continue;
                }
                let once_key = (info.key, rule.id);
                if (!rule.always && self.applied_once.contains(&once_key))
                    || self.failed_always_logged.contains(&once_key)
                {
                    continue;
                }
                if self.default_value_matches(info, &rule.value) {
                    self.applied_once.insert(once_key);
                    continue;
                }
                match self.write_value(cfg, info, &rule.value, "默认规则") {
                    Ok(changed) => {
                        if changed {
                            self.applied_once.insert(once_key);
                        }
                    }
                    Err(e) => {
                        // Log once per process/rule even for `always: true` to prevent spam.
                        self.applied_once.insert(once_key);
                        self.failed_always_logged.insert(once_key);
                        self.log(
                            cfg,
                            "默认规则",
                            &format!("对 {} (PID {}) 应用失败：{e}", info.name, info.pid),
                        );
                    }
                }
            }
        }
    }

    fn default_value_matches(&self, info: &ProcInfo, value: &RuleValue) -> bool {
        match value {
            RuleValue::Priority(c) => info.priority == Some(*c),
            RuleValue::Affinity(m) => info.affinity == Some(*m),
            RuleValue::CpuSets(m) => info.detail.cpu_sets == Some(*m),
            RuleValue::ReservedCpuSets(reserved) => {
                info.detail.cpu_sets == Some(wa_win::cpu_set_mask() & !*reserved)
            }
            RuleValue::Efficiency(b) => info.detail.efficiency_mode == Some(*b),
            RuleValue::Io(p) => info.detail.io_priority == Some(*p),
            RuleValue::Gpu(p) => info.detail.gpu_priority == Some(*p),
            RuleValue::Memory(p) => info.detail.memory_priority == Some(*p),
            RuleValue::ThreadBoost(b) => info.detail.thread_boost_disabled == Some(*b),
        }
    }

    /// Apply one rule value to a process; returns whether anything changed.
    fn write_value(
        &mut self,
        cfg: &EngineConfig,
        info: &ProcInfo,
        value: &RuleValue,
        category: &str,
    ) -> Result<bool, String> {
        let pid = info.pid;
        let (changed, what, old_text, new_text) = match value {
            RuleValue::Priority(c) => {
                let old = info.priority;
                if old == Some(*c) {
                    return Ok(false);
                }
                wa_win::set_priority_class(pid, *c).map_err(|e| e.to_string())?;
                (
                    true,
                    "优先级",
                    old.map(|o| o.label_zh().to_string()).unwrap_or_default(),
                    c.label_zh().to_string(),
                )
            }
            RuleValue::Affinity(m) => {
                let old = info.affinity;
                if old == Some(*m) {
                    return Ok(false);
                }
                wa_win::set_process_affinity(pid, *m).map_err(|e| e.to_string())?;
                (
                    true,
                    "亲和性",
                    old.map(|o| format!("{o:#x}")).unwrap_or_default(),
                    format!("{m:#x}"),
                )
            }
            RuleValue::CpuSets(m) => {
                if info.detail.cpu_sets == Some(*m) {
                    return Ok(false);
                }
                wa_win::set_cpu_sets(pid, *m).map_err(|e| e.to_string())?;
                (true, "CPU Sets", String::new(), format!("{m:#x}"))
            }
            RuleValue::ReservedCpuSets(reserved) => {
                let allowed = wa_win::cpu_set_mask() & !*reserved;
                if allowed == 0 {
                    return Err("保留的 CPU 过多：至少要留一个可用 CPU".into());
                }
                if info.detail.cpu_sets == Some(allowed) {
                    return Ok(false);
                }
                wa_win::set_cpu_sets(pid, allowed).map_err(|e| e.to_string())?;
                (
                    true,
                    "保留 CPU Sets",
                    String::new(),
                    format!("排除 {reserved:#x}"),
                )
            }
            RuleValue::Efficiency(b) => {
                if info.detail.efficiency_mode == Some(*b) {
                    return Ok(false);
                }
                wa_win::set_efficiency_mode(pid, *b).map_err(|e| e.to_string())?;
                let suffix = if wa_win::efficiency_mode_supported() {
                    ""
                } else {
                    "（软节流）"
                };
                (
                    true,
                    "能效模式",
                    String::new(),
                    format!("{}{suffix}", if *b { "开启" } else { "关闭" }),
                )
            }
            RuleValue::Io(p) => {
                if info.detail.io_priority == Some(*p) {
                    return Ok(false);
                }
                wa_win::set_io_priority(pid, *p).map_err(|e| e.to_string())?;
                (true, "I/O 优先级", String::new(), p.label_zh().to_string())
            }
            RuleValue::Gpu(p) => {
                if info.detail.gpu_priority == Some(*p) {
                    return Ok(false);
                }
                wa_win::set_gpu_priority(pid, *p).map_err(|e| e.to_string())?;
                (true, "GPU 优先级", String::new(), p.label_zh().to_string())
            }
            RuleValue::Memory(p) => {
                if info.detail.memory_priority == Some(*p) {
                    return Ok(false);
                }
                wa_win::set_memory_priority(pid, *p).map_err(|e| e.to_string())?;
                (true, "内存优先级", String::new(), p.label_zh().to_string())
            }
            RuleValue::ThreadBoost(b) => {
                if info.detail.thread_boost_disabled == Some(*b) {
                    return Ok(false);
                }
                wa_win::set_thread_boost_disabled(pid, *b).map_err(|e| e.to_string())?;
                (
                    true,
                    "线程动态提升",
                    String::new(),
                    if *b { "禁用" } else { "启用" }.into(),
                )
            }
        };
        if changed {
            self.patch_cache(info.key, value);
            self.log(
                cfg,
                category,
                &format!(
                    "{} (PID {}) 的{what}：{} → {new_text}",
                    info.name,
                    pid,
                    if old_text.is_empty() {
                        "默认"
                    } else {
                        &old_text
                    }
                ),
            );
        }
        Ok(changed)
    }

    fn patch_cache(&mut self, key: ProcessKey, value: &RuleValue) {
        let Some(cached) = self.details.get_mut(&key) else {
            return;
        };
        match value {
            RuleValue::CpuSets(m) => cached.detail.cpu_sets = Some(*m),
            RuleValue::ReservedCpuSets(r) => {
                cached.detail.cpu_sets = Some(wa_win::cpu_set_mask() & !*r)
            }
            RuleValue::Efficiency(b) => cached.detail.efficiency_mode = Some(*b),
            RuleValue::Io(p) => cached.detail.io_priority = Some(*p),
            RuleValue::Gpu(p) => cached.detail.gpu_priority = Some(*p),
            RuleValue::Memory(p) => cached.detail.memory_priority = Some(*p),
            RuleValue::ThreadBoost(b) => cached.detail.thread_boost_disabled = Some(*b),
            RuleValue::Priority(_) | RuleValue::Affinity(_) => {}
        }
    }

    // --- disallowed / instance limits / keep running ------------------------

    fn apply_disallowed(
        &mut self,
        cfg: &EngineConfig,
        rules: &RuleBook,
        procs: &[ProcInfo],
    ) -> HashSet<ProcessKey> {
        let mut terminated = HashSet::new();
        for rule in rules.disallowed.iter().filter(|r| r.enabled) {
            for info in procs {
                if info.pid <= 4 || info.pid == self.self_pid || terminated.contains(&info.key) {
                    continue;
                }
                if !info.matches(&rule.matcher) {
                    continue;
                }
                if ProcInfo::matches_any(&rules.allowed, &info.name, info.path.as_deref()) {
                    continue;
                }
                match wa_win::terminate_process(info.pid) {
                    Ok(()) => {
                        terminated.insert(info.key);
                        self.log(
                            cfg,
                            "禁止进程",
                            &format!("{} (PID {}) 命中禁止列表，已结束", info.name, info.pid),
                        );
                    }
                    Err(e) => self.log(
                        cfg,
                        "禁止进程",
                        &format!("结束 {} (PID {}) 失败：{e}", info.name, info.pid),
                    ),
                }
            }
        }
        terminated
    }

    fn apply_instance_limits(&mut self, cfg: &EngineConfig, rules: &RuleBook, procs: &[ProcInfo]) {
        for rule in rules.instance_limits.iter().filter(|r| r.enabled) {
            if rule.max_instances == 0 {
                continue;
            }
            let mut matched: Vec<&ProcInfo> = procs
                .iter()
                .filter(|p| p.pid > 4 && p.pid != self.self_pid && p.matches(&rule.matcher))
                .collect();
            if matched.len() <= rule.max_instances as usize {
                continue;
            }
            // Newest instances first.
            matched.sort_by_key(|p| std::cmp::Reverse(p.key.created));
            let excess = matched.len() - rule.max_instances as usize;
            for info in matched.into_iter().take(excess) {
                match wa_win::terminate_process(info.pid) {
                    Ok(()) => self.log(
                        cfg,
                        "实例限制",
                        &format!(
                            "{} (PID {}) 超出实例上限 {}，已结束",
                            info.name, info.pid, rule.max_instances
                        ),
                    ),
                    Err(e) => self.log(
                        cfg,
                        "实例限制",
                        &format!("结束 {} (PID {}) 失败：{e}", info.name, info.pid),
                    ),
                }
            }
        }
    }

    fn apply_keep_running(&mut self, cfg: &EngineConfig, rules: &RuleBook, procs: &[ProcInfo]) {
        for rule in rules.keep_running.iter().filter(|r| r.enabled) {
            let pattern = rule.pattern.trim();
            if pattern.is_empty() {
                continue;
            }
            let alive = procs.iter().any(|p| {
                wildcard_match(pattern, &p.name)
                    || p.path
                        .as_deref()
                        .map(|full| wildcard_match(pattern, full))
                        .unwrap_or(false)
            });
            if alive {
                self.keep_seen.entry(rule.id).or_insert_with(Instant::now);
                continue;
            }
            // A process that ran for a while and then exited is relaunched
            // right away; one that dies within 3s (crash loop) or never
            // appears (bad command line) is retried at most every 20s.
            let stable = self
                .keep_seen
                .remove(&rule.id)
                .map(|seen| seen.elapsed() >= Duration::from_secs(3))
                .unwrap_or(false);
            let recent = !stable
                && self
                    .keep_last_launch
                    .get(&rule.id)
                    .map(|t| t.elapsed() < Duration::from_secs(20))
                    .unwrap_or(false);
            if recent {
                continue;
            }
            self.keep_last_launch.insert(rule.id, Instant::now());
            match launch_keep_running(pattern, &rule.command_line) {
                Ok(()) => self.log(cfg, "保持运行", &format!("{pattern} 未运行，已自动启动")),
                Err(e) => self.log(cfg, "保持运行", &format!("自动启动 {pattern} 失败：{e}")),
            }
        }
    }

    // --- CPU limiter / hard throttle / balancer / startup boost --------------

    fn apply_cpu_limits(&mut self, cfg: &EngineConfig, rules: &RuleBook, procs: &[ProcInfo]) {
        let now = Instant::now();
        // Expire finished limits.
        let expired: Vec<(u64, ProcessKey)> = self
            .active_limits
            .iter()
            .filter(|(_, until)| **until <= now)
            .map(|(k, _)| *k)
            .collect();
        for (rule_id, key) in expired {
            self.active_limits.remove(&(rule_id, key));
            if !self.hard_applied.contains_key(&key) {
                let _ = wa_win::clear_cpu_rate_limit(key.pid);
            }
            self.log(
                cfg,
                "CPU 限制器",
                &format!("PID {} 的 CPU 限制已到期解除", key.pid),
            );
        }

        for rule in rules.cpu_limits.iter().filter(|r| r.enabled) {
            for info in procs {
                if info.pid <= 4 || info.pid == self.self_pid || !info.matches(&rule.matcher) {
                    continue;
                }
                let state_key = (rule.id, info.key);
                if self.active_limits.contains_key(&state_key) {
                    continue;
                }
                if info.cpu >= rule.threshold_pct {
                    let since = *self.limit_quota_since.entry(state_key).or_insert(now);
                    if since.elapsed().as_secs_f64() >= rule.threshold_secs as f64 {
                        self.limit_quota_since.remove(&state_key);
                        match wa_win::apply_cpu_rate_limit(info.pid, rule.limit_percent) {
                            Ok(()) => {
                                let until = now + Duration::from_secs(rule.duration_secs.max(1));
                                self.active_limits.insert(state_key, until);
                                self.log(
                                    cfg,
                                    "CPU 限制器",
                                    &format!(
                                        "{} (PID {}) 连续 {} 秒超过 {:.0}%，限制为整机 {:.2}% 并持续 {} 秒",
                                        info.name,
                                        info.pid,
                                        rule.threshold_secs,
                                        rule.threshold_pct,
                                        rule.limit_percent,
                                        rule.duration_secs
                                    ),
                                );
                            }
                            Err(e) => self.log(
                                cfg,
                                "CPU 限制器",
                                &format!("限制 {} (PID {}) 失败：{e}", info.name, info.pid),
                            ),
                        }
                    }
                } else {
                    self.limit_quota_since.remove(&state_key);
                }
            }
        }
    }

    fn apply_hard_throttles(&mut self, cfg: &EngineConfig, rules: &RuleBook, procs: &[ProcInfo]) {
        let mut desired: HashMap<ProcessKey, (u32, &str, ThrottleLevel)> = HashMap::new();
        for rule in rules.hard_throttles.iter().filter(|r| r.enabled) {
            let name = rule.name.trim();
            if name.is_empty() {
                continue;
            }
            for info in procs {
                if info.pid > 4 && info.pid != self.self_pid && info.name.eq_ignore_ascii_case(name)
                {
                    desired.insert(info.key, (info.pid, info.name.as_str(), rule.level));
                }
            }
        }
        // Remove throttles that no longer apply.
        let stale: Vec<ProcessKey> = self
            .hard_applied
            .keys()
            .filter(|k| !desired.contains_key(k))
            .copied()
            .collect();
        for key in stale {
            self.hard_applied.remove(&key);
            if !self.active_limits.keys().any(|(_, k)| *k == key) {
                let _ = wa_win::clear_cpu_rate_limit(key.pid);
            }
            self.log(cfg, "硬节流", &format!("PID {} 的硬节流已解除", key.pid));
        }
        for (key, (pid, name, level)) in desired {
            if self.hard_applied.get(&key) == Some(&level) {
                continue;
            }
            match wa_win::apply_cpu_rate_limit(pid, level.rate_percent()) {
                Ok(()) => {
                    self.hard_applied.insert(key, level);
                    self.log(
                        cfg,
                        "硬节流",
                        &format!(
                            "{name} (PID {pid}) 硬节流：{}（整机 {:.1}%）",
                            level.label_zh(),
                            level.rate_percent()
                        ),
                    );
                }
                Err(e) => self.log(
                    cfg,
                    "硬节流",
                    &format!("对 {name} (PID {pid}) 应用硬节流失败：{e}"),
                ),
            }
        }
    }

    fn apply_instance_balancer(
        &mut self,
        cfg: &EngineConfig,
        rules: &RuleBook,
        procs: &[ProcInfo],
    ) {
        for rule in rules.instance_balancer.iter().filter(|r| r.enabled) {
            let n = self.cpu_count.min(64);
            let usable = n.saturating_sub(rule.reserved_cores).max(1);
            let cores = rule.cores_per_instance.clamp(1, usable);
            let mut matched: Vec<&ProcInfo> = procs
                .iter()
                .filter(|p| p.pid > 4 && p.pid != self.self_pid && p.matches(&rule.matcher))
                .collect();
            if matched.len() <= 1 {
                continue;
            }
            matched.sort_by_key(|p| p.key.created);
            for (idx, info) in matched.iter().enumerate() {
                let start = if rule.randomize {
                    (info.pid as usize * 7) % usable as usize
                } else {
                    (idx * cores as usize) % usable as usize
                };
                let mut mask = 0u64;
                for i in 0..cores as usize {
                    mask |= 1u64 << ((start + i) % usable as usize);
                }
                if info.affinity == Some(mask) {
                    continue;
                }
                match wa_win::set_process_affinity(info.pid, mask) {
                    Ok(()) => self.log(
                        cfg,
                        "实例均衡",
                        &format!(
                            "{} (PID {}) 分配 CPU 亲和性 {mask:#x}（第 {} 个实例，每实例 {} 核）",
                            info.name,
                            info.pid,
                            idx + 1,
                            cores
                        ),
                    ),
                    Err(e) => self.log(
                        cfg,
                        "实例均衡",
                        &format!("调整 {} (PID {}) 亲和性失败：{e}", info.name, info.pid),
                    ),
                }
            }
        }
    }

    fn apply_startup_boost(&mut self, cfg: &EngineConfig, rules: &RuleBook, procs: &[ProcInfo]) {
        let now = Instant::now();
        // Expire boosts.
        let expired: Vec<ProcessKey> = self
            .boosts
            .iter()
            .filter(|(_, b)| b.until <= now)
            .map(|(k, _)| *k)
            .collect();
        for key in expired {
            if let Some(state) = self.boosts.remove(&key) {
                let mut restored = Vec::new();
                if let Some(orig) = state.orig_priority
                    && wa_win::set_priority_class(key.pid, orig).is_ok()
                {
                    restored.push(format!("优先级恢复为 {}", orig.label_zh()));
                }
                if state.orig_eco == Some(true)
                    && wa_win::set_efficiency_mode(key.pid, true).is_ok()
                {
                    restored.push("恢复能效模式".into());
                }
                self.log(
                    cfg,
                    "启动加速",
                    &format!(
                        "PID {} 的启动加速结束{}",
                        key.pid,
                        if restored.is_empty() {
                            String::new()
                        } else {
                            format!("：{}", restored.join("，"))
                        }
                    ),
                );
            }
        }
        // New boosts.
        for rule in rules.startup_boost.iter().filter(|r| r.enabled) {
            for info in procs {
                if info.pid <= 4 || info.pid == self.self_pid || !info.matches(&rule.matcher) {
                    continue;
                }
                let once_key = (info.key, rule.id);
                if self.applied_once.contains(&once_key) || self.boosts.contains_key(&info.key) {
                    continue;
                }
                self.applied_once.insert(once_key);
                let orig_priority = info.priority;
                let orig_eco = info.detail.efficiency_mode;
                let mut changed = false;
                if orig_priority != Some(rule.boost)
                    && wa_win::set_priority_class(info.pid, rule.boost).is_ok()
                {
                    changed = true;
                }
                if rule.disable_eco
                    && orig_eco == Some(true)
                    && wa_win::set_efficiency_mode(info.pid, false).is_ok()
                {
                    changed = true;
                }
                if changed {
                    self.boosts.insert(
                        info.key,
                        BoostState {
                            orig_priority,
                            orig_eco,
                            until: now + Duration::from_secs(rule.duration_secs.max(1)),
                        },
                    );
                    self.log(
                        cfg,
                        "启动加速",
                        &format!(
                            "{} (PID {}) 临时提升到 {}，持续 {} 秒",
                            info.name,
                            info.pid,
                            rule.boost.label_zh(),
                            rule.duration_secs
                        ),
                    );
                }
            }
        }
    }

    // --- ProBalance ----------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn apply_probalance(
        &mut self,
        cfg: &EngineConfig,
        rules: &RuleBook,
        procs: &[ProcInfo],
        total_cpu: f32,
        fg_pid: Option<u32>,
        now_ms: u64,
        stats: &mut EngineStats,
    ) {
        let idle_ms = wa_win::idle_time_ms();
        let mut pb_cfg = cfg.probalance.clone();
        if pb_cfg.enabled && pb_cfg.disable_when_idle && idle_ms >= 5 * 60_000 {
            pb_cfg.enabled = false;
        }
        let samples: Vec<SampleProc> = procs
            .iter()
            .map(|p| {
                let mut ineligible: Option<&'static str> = None;
                if p.pid <= 4
                    || p.pid == self.self_pid
                    || SYSTEM_NAMES.contains(&p.name.to_lowercase().as_str())
                {
                    ineligible = Some("系统进程");
                } else if ProcInfo::matches_any(
                    &rules.probalance_exclusions,
                    &p.name,
                    p.path.as_deref(),
                ) {
                    ineligible = Some("排除列表");
                } else if pb_cfg.exclude_services && p.session_id == Some(0) {
                    ineligible = Some("系统服务");
                } else if pb_cfg.exclude_foreground && fg_pid == Some(p.pid) {
                    ineligible = Some("前台进程");
                } else if pb_cfg.exclude_children_of_foreground
                    && fg_pid.is_some_and(|fg| p.parent_pid == fg)
                {
                    ineligible = Some("前台子进程");
                }
                SampleProc {
                    key: p.key,
                    name: p.name.clone(),
                    cpu_pct: p.cpu,
                    priority: p.priority.unwrap_or(PriorityClass::Normal),
                    ineligible,
                }
            })
            .collect();

        let decisions = self.probalance.decide(now_ms, total_cpu, &samples, &pb_cfg);
        for decision in decisions {
            match decision {
                Decision::Restrain(key) => {
                    let Some(info) = procs.iter().find(|p| p.key == key) else {
                        continue;
                    };
                    let target = if pb_cfg.lower_to_idle {
                        PriorityClass::Idle
                    } else {
                        PriorityClass::BelowNormal
                    };
                    let orig_priority = info.priority;
                    let mut applied_priority = None;
                    if let Some(orig) = orig_priority
                        && orig != target
                        && wa_win::set_priority_class(info.pid, target).is_ok()
                    {
                        applied_priority = Some(target);
                    }
                    let mut eco_changed = false;
                    if pb_cfg.use_efficiency_mode
                        && info.detail.efficiency_mode == Some(false)
                        && wa_win::set_efficiency_mode(info.pid, true).is_ok()
                    {
                        eco_changed = true;
                    }
                    let mut io_changed = false;
                    let orig_io = info.detail.io_priority;
                    if pb_cfg.lower_io
                        && orig_io.is_some_and(|i| i.win32_value() > IoPriority::Low.win32_value())
                        && wa_win::set_io_priority(info.pid, IoPriority::Low).is_ok()
                    {
                        io_changed = true;
                    }
                    let mut orig_affinity = None;
                    if (pb_cfg.drop_one_core || pb_cfg.change_affinity)
                        && let Some(mask) = info.affinity
                        && mask.count_ones() > 1
                    {
                        let bits: Vec<u32> = (0..64).filter(|i| mask & (1u64 << i) != 0).collect();
                        let drop_bit = bits[(info.pid as usize) % bits.len()];
                        let new_mask = mask & !(1u64 << drop_bit);
                        if wa_win::set_process_affinity(info.pid, new_mask).is_ok() {
                            orig_affinity = Some(mask);
                        }
                    }
                    self.log(
                        cfg,
                        "ProBalance",
                        &format!(
                            "临时降低 {} (PID {})：{}{}{}{}",
                            info.name,
                            info.pid,
                            if applied_priority.is_some() {
                                format!(
                                    "优先级 {} → {}",
                                    orig_priority.map(|c| c.label_zh()).unwrap_or("未知"),
                                    target.label_zh()
                                )
                            } else {
                                "维持优先级不变".into()
                            },
                            if eco_changed {
                                "，开启能效模式"
                            } else {
                                ""
                            },
                            if io_changed {
                                "，I/O 优先级降为低"
                            } else {
                                ""
                            },
                            if orig_affinity.is_some() {
                                "，临时移除一个 CPU 核"
                            } else {
                                ""
                            }
                        ),
                    );
                    self.prob_originals.insert(
                        key,
                        ProbOriginal {
                            name: info.name.clone(),
                            orig_priority,
                            applied_priority,
                            orig_eco: info.detail.efficiency_mode,
                            eco_changed,
                            orig_io,
                            io_changed,
                            orig_affinity,
                        },
                    );
                    stats.probalance_events += 1;
                    stats.last_action = format!("ProBalance 降低 {} (PID {})", info.name, info.pid);
                }
                Decision::Restore(key) => {
                    let Some(orig) = self.prob_originals.remove(&key) else {
                        continue;
                    };
                    if let (Some(target), Some(orig_class)) =
                        (orig.applied_priority, orig.orig_priority)
                        && wa_win::get_priority_class(key.pid).ok() == Some(target.win32_value())
                    {
                        let _ = wa_win::set_priority_class(key.pid, orig_class);
                    }
                    if orig.eco_changed && orig.orig_eco == Some(false) {
                        let _ = wa_win::set_efficiency_mode(key.pid, false);
                    }
                    if orig.io_changed
                        && let Some(io) = orig.orig_io
                    {
                        let _ = wa_win::set_io_priority(key.pid, io);
                    }
                    if let Some(mask) = orig.orig_affinity {
                        let _ = wa_win::set_process_affinity(key.pid, mask);
                    }
                    self.log(
                        cfg,
                        "ProBalance",
                        &format!("恢复 {} (PID {}) 的原始设置", orig.name, key.pid),
                    );
                    stats.last_action = format!("ProBalance 恢复 {} (PID {})", orig.name, key.pid);
                }
            }
        }
        // Drop bookkeeping for dead processes (they need no restore).
        let alive: Vec<ProcessKey> = procs.iter().map(|p| p.key).collect();
        self.probalance.prune(&alive);
        self.prob_originals.retain(|k, _| alive.contains(k));
    }

    // --- performance mode / idle saver --------------------------------------

    fn apply_perf_mode(
        &mut self,
        cfg: &EngineConfig,
        rules: &RuleBook,
        procs: &[ProcInfo],
        stats: &mut EngineStats,
    ) {
        let auto_engaged = cfg.perf_mode.auto_detect
            && procs.iter().any(|p| {
                p.pid > 4
                    && ProcInfo::matches_any(&rules.perf_mode_processes, &p.name, p.path.as_deref())
                    && !ProcInfo::matches_any(
                        &rules.perf_mode_exclusions,
                        &p.name,
                        p.path.as_deref(),
                    )
            });
        let engaged = cfg.perf_mode.engaged || auto_engaged;
        stats.perf_mode_auto = auto_engaged && !cfg.perf_mode.engaged;
        if engaged != self.perf_engaged {
            self.perf_engaged = engaged;
            self.log(
                cfg,
                "性能模式",
                if engaged {
                    if auto_engaged && !cfg.perf_mode.engaged {
                        "检测到指定游戏/多媒体进程，性能模式自动开启"
                    } else {
                        "性能模式已开启"
                    }
                } else {
                    "性能模式已关闭"
                },
            );
            stats.last_action = if engaged {
                "性能模式开启".into()
            } else {
                "性能模式关闭".into()
            };
        }
        if cfg.perf_mode.change_power {
            if engaged && self.saved_power.is_none() {
                self.saved_power = wa_win::active_power_scheme();
                match wa_win::set_active_power_scheme(&cfg.perf_mode.power_guid) {
                    Ok(()) => self.log(
                        cfg,
                        "性能模式",
                        &format!("已切换电源计划到 {}", cfg.perf_mode.power_guid),
                    ),
                    Err(e) => self.log(cfg, "性能模式", &format!("切换电源计划失败：{e}")),
                }
            } else if !engaged && let Some(orig) = self.saved_power.take() {
                let _ = wa_win::set_active_power_scheme(&orig);
                self.log(cfg, "性能模式", &format!("已恢复原电源计划 {orig}"));
            }
        } else if let Some(orig) = self.saved_power.take() {
            let _ = wa_win::set_active_power_scheme(&orig);
        }
        stats.perf_mode_engaged = engaged;
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_idle_saver(
        &mut self,
        cfg: &EngineConfig,
        rules: &RuleBook,
        procs: &[ProcInfo],
        total_cpu: f32,
        profile_active: bool,
        stats: &mut EngineStats,
    ) {
        let idle_cfg = &cfg.idle_saver;
        let excluded_running = procs.iter().any(|p| {
            p.pid > 4
                && ProcInfo::matches_any(&rules.idle_saver_exclusions, &p.name, p.path.as_deref())
        });
        let suppressed = !idle_cfg.enabled
            || excluded_running
            || profile_active
            || (idle_cfg.disable_during_perf_mode && stats.perf_mode_engaged);
        if suppressed {
            if self.idle_saver_active {
                if let Some(orig) = self.idle_saved_power.take() {
                    let _ = wa_win::set_active_power_scheme(&orig);
                }
                self.idle_saver_active = false;
                self.log(cfg, "IdleSaver", "IdleSaver 已停用，恢复原电源计划");
            }
            return;
        }
        let idle_ms = wa_win::idle_time_ms();
        let idle_enough = idle_ms >= idle_cfg.idle_minutes.saturating_mul(60_000);
        let cpu_low = total_cpu <= idle_cfg.cpu_threshold_pct;
        if !self.idle_saver_active && idle_enough && cpu_low {
            self.idle_saved_power = wa_win::active_power_scheme();
            match wa_win::set_active_power_scheme(&idle_cfg.target_power_guid) {
                Ok(()) => {
                    self.idle_saver_active = true;
                    self.log(
                        cfg,
                        "IdleSaver",
                        &format!(
                            "空闲 {} 分钟且 CPU {:.1}%，切换电源计划到 {}",
                            idle_cfg.idle_minutes, total_cpu, idle_cfg.target_power_guid
                        ),
                    );
                    stats.last_action = "IdleSaver 切换节能电源计划".into();
                }
                Err(e) => self.log(cfg, "IdleSaver", &format!("切换电源计划失败：{e}")),
            }
        } else if self.idle_saver_active && idle_ms < 30_000 {
            if let Some(orig) = self.idle_saved_power.take() {
                let _ = wa_win::set_active_power_scheme(&orig);
            }
            self.idle_saver_active = false;
            self.log(cfg, "IdleSaver", "检测到用户活动，恢复原电源计划");
        }
    }

    // --- foreground boost / prevent sleep / timer / smarttrim / watchdog -----

    fn apply_foreground_boost(
        &mut self,
        cfg: &EngineConfig,
        rules: &RuleBook,
        procs: &[ProcInfo],
        fg_pid: Option<u32>,
    ) {
        let fg_cfg = &cfg.foreground_boost;
        let fg_proc = fg_pid.and_then(|pid| procs.iter().find(|p| p.pid == pid));
        let mut boosted_now: Option<ProcessKey> = None;
        if fg_cfg.enabled
            && let Some(info) = fg_proc
            && info.pid > 4
            && info.pid != self.self_pid
            && !ProcInfo::matches_any(
                &rules.foreground_boost_exclusions,
                &info.name,
                info.path.as_deref(),
            )
            && let Some(cur) = info.priority
            && (!fg_cfg.only_normal || cur == PriorityClass::Normal)
            && cur != fg_cfg.target
            && !self.fg_boosted.contains_key(&info.key)
            && wa_win::set_priority_class(info.pid, fg_cfg.target).is_ok()
        {
            {
                let mut gpu_changed = false;
                if fg_cfg.gpu_boost
                    && info.detail.gpu_priority == Some(GpuPriority::Normal)
                    && wa_win::set_gpu_priority(info.pid, GpuPriority::High).is_ok()
                {
                    gpu_changed = true;
                }
                self.fg_boosted.insert(
                    info.key,
                    FgBoost {
                        orig_class: cur,
                        target: fg_cfg.target,
                        gpu_changed,
                    },
                );
                self.log(
                    cfg,
                    "前台加速",
                    &format!(
                        "前台进程 {} (PID {}) 提升到 {}{}",
                        info.name,
                        info.pid,
                        fg_cfg.target.label_zh(),
                        if gpu_changed {
                            "（并提升 GPU 优先级）"
                        } else {
                            ""
                        }
                    ),
                );
            }
        }
        if let Some(info) = fg_proc {
            boosted_now = Some(info.key);
        }
        let to_restore: Vec<ProcessKey> = self
            .fg_boosted
            .iter()
            .filter(|(k, _)| Some(**k) != boosted_now)
            .map(|(k, _)| *k)
            .collect();
        for key in to_restore {
            if let Some(state) = self.fg_boosted.remove(&key) {
                // Only undo if the process still runs with the boosted class.
                if info_priority(procs, key) == Some(state.target) {
                    let _ = wa_win::set_priority_class(key.pid, state.orig_class);
                }
                if state.gpu_changed {
                    let _ = wa_win::set_gpu_priority(key.pid, GpuPriority::Normal);
                }
            }
        }
    }

    fn apply_prevent_sleep(
        &mut self,
        cfg: &EngineConfig,
        rules: &RuleBook,
        procs: &[ProcInfo],
        stats: &mut EngineStats,
    ) {
        if let Some(until) = self.timed_keep_awake_until
            && until <= Instant::now()
        {
            self.timed_keep_awake_until = None;
            self.log(cfg, "防睡眠", "定时保持唤醒已到期，自动取消");
        }
        let mut rule_want: u8 = 0;
        for rule in rules.prevent_sleep.iter().filter(|r| r.enabled) {
            if procs.iter().any(|p| p.pid > 4 && p.matches(&rule.matcher)) {
                rule_want = rule_want.max(if rule.display { 2 } else { 1 });
            }
        }
        self.rules_keep_awake_mode = rule_want;
        let timed = self
            .timed_keep_awake_until
            .is_some_and(|until| until > Instant::now());
        let want = rule_want.max(if timed { 1 } else { 0 });
        if want != self.keep_awake_mode {
            self.keep_awake_mode = want;
            wa_win::set_keep_awake(want);
            self.log(
                cfg,
                "防睡眠",
                match want {
                    0 => "命中进程已退出，取消防睡眠",
                    1 => {
                        if rule_want > 0 {
                            "命中进程正在运行，阻止系统睡眠"
                        } else {
                            "定时保持唤醒生效，阻止系统睡眠"
                        }
                    }
                    _ => "命中进程正在运行，阻止系统睡眠与关闭显示器",
                },
            );
        }
        stats.keep_awake = want > 0;
    }

    fn apply_timer_resolution(&mut self, cfg: &EngineConfig, stats: &mut EngineStats) {
        let want = cfg.timer_resolution.enabled;
        if want != self.timer_requested {
            match wa_win::set_timer_resolution(want) {
                Ok(()) => {
                    self.timer_requested = want;
                    self.log(
                        cfg,
                        "计时器精度",
                        if want {
                            "已请求 0.5 ms 系统计时器精度"
                        } else {
                            "已释放计时器精度请求"
                        },
                    );
                }
                Err(e) => self.log(cfg, "计时器精度", &format!("设置计时器精度失败：{e}")),
            }
        }
        stats.timer_resolution_100ns = wa_win::timer_resolution_100ns().unwrap_or(0);
    }

    fn apply_smarttrim(&mut self, cfg: &EngineConfig, rules: &RuleBook, stats: &mut EngineStats) {
        let st = &cfg.smarttrim;
        if !st.enabled {
            return;
        }
        let due = self
            .last_trim
            .map(|t| t.elapsed() >= Duration::from_secs(st.interval_mins.max(1) * 60))
            .unwrap_or(true);
        if !due {
            return;
        }
        self.last_trim = Some(Instant::now());
        let mem = wa_win::memory_status();
        if mem.load_percent < st.min_ram_load_pct {
            stats.last_trim_summary = format!(
                "内存负载 {}% 低于阈值 {}%，未整理",
                mem.load_percent, st.min_ram_load_pct
            );
            return;
        }
        let (trimmed, freed) = smart_trim_now(st.min_ws_mb, &rules.smarttrim_exclusions);
        let purge_text = if st.clear_standby {
            match wa_win::purge_standby_list() {
                Ok(()) => "，已清空待机列表".to_string(),
                Err(e) => format!("，清空待机列表失败（{e}）"),
            }
        } else {
            String::new()
        };
        stats.smarttrim_runs += 1;
        stats.last_trim_summary = format!(
            "整理 {trimmed} 个进程，回收约 {:.1} MB{purge_text}",
            freed as f64 / (1024.0 * 1024.0)
        );
        let msg = stats.last_trim_summary.clone();
        self.log(cfg, "SmartTrim", &msg);
        stats.last_action = format!("SmartTrim：{msg}");
    }

    fn apply_watchdog(&mut self, cfg: &EngineConfig, rules: &RuleBook, procs: &[ProcInfo]) {
        let now = Instant::now();
        for rule in rules.watchdog.iter().filter(|r| r.enabled) {
            for info in procs {
                if info.pid <= 4 || info.pid == self.self_pid || !info.matches(&rule.matcher) {
                    continue;
                }
                let value = match rule.metric {
                    WatchdogMetric::CpuPercent => info.cpu.round() as u64,
                    WatchdogMetric::WorkingSetMb => info.ws_bytes / (1024 * 1024),
                    WatchdogMetric::Threads => u64::from(info.threads),
                };
                let over = value > rule.threshold;
                let key = (rule.id, info.key);
                let state = self.wd_states.entry(key).or_insert(WatchdogState {
                    since: None,
                    fired: false,
                    clear_since: None,
                    orig_priority: None,
                    orig_affinity: None,
                    applied: None,
                });
                let label = if rule.name.trim().is_empty() {
                    format!("看门狗 #{}", rule.id)
                } else {
                    rule.name.clone()
                };
                if over {
                    state.clear_since = None;
                    if !state.fired {
                        let since = *state.since.get_or_insert(now);
                        if since.elapsed().as_secs_f64() >= rule.duration_secs as f64 {
                            state.since = None;
                            match &rule.action {
                                WatchdogAction::Priority(c) => {
                                    state.orig_priority = info.priority;
                                    match wa_win::set_priority_class(info.pid, *c) {
                                        Ok(()) => {
                                            state.fired = true;
                                            state.applied = Some(rule.action.clone());
                                            self.log(
                                                cfg,
                                                "看门狗",
                                                &format!(
                                                    "[{label}] {} (PID {}) 的 {} = {value} 超过 {} 持续 {} 秒 → 设置优先级 {}",
                                                    info.name, info.pid, rule.metric.label_zh(), rule.threshold, rule.duration_secs, c.label_zh()
                                                ),
                                            );
                                        }
                                        Err(e) => {
                                            state.fired = true;
                                            self.log(
                                                cfg,
                                                "看门狗",
                                                &format!(
                                                    "[{label}] 设置 {} (PID {}) 优先级失败：{e}",
                                                    info.name, info.pid
                                                ),
                                            );
                                        }
                                    }
                                }
                                WatchdogAction::Affinity(m) => {
                                    state.orig_affinity = info.affinity;
                                    match wa_win::set_process_affinity(info.pid, *m) {
                                        Ok(()) => {
                                            state.fired = true;
                                            state.applied = Some(rule.action.clone());
                                            self.log(
                                                cfg,
                                                "看门狗",
                                                &format!(
                                                    "[{label}] {} (PID {}) 超过阈值 → 设置亲和性 {m:#x}",
                                                    info.name, info.pid
                                                ),
                                            );
                                        }
                                        Err(e) => {
                                            state.fired = true;
                                            self.log(
                                                cfg,
                                                "看门狗",
                                                &format!(
                                                    "[{label}] 设置 {} (PID {}) 亲和性失败：{e}",
                                                    info.name, info.pid
                                                ),
                                            );
                                        }
                                    }
                                }
                                WatchdogAction::Terminate => {
                                    state.fired = true;
                                    match wa_win::terminate_process(info.pid) {
                                        Ok(()) => self.log(
                                            cfg,
                                            "看门狗",
                                            &format!(
                                                "[{label}] {} (PID {}) 超过阈值 → 已结束进程",
                                                info.name, info.pid
                                            ),
                                        ),
                                        Err(e) => self.log(
                                            cfg,
                                            "看门狗",
                                            &format!(
                                                "[{label}] 结束 {} (PID {}) 失败：{e}",
                                                info.name, info.pid
                                            ),
                                        ),
                                    }
                                }
                                WatchdogAction::Restart => {
                                    state.fired = true;
                                    let target = info
                                        .cmdline
                                        .clone()
                                        .filter(|c| !c.trim().is_empty())
                                        .or_else(|| info.path.clone())
                                        .unwrap_or_else(|| info.name.clone());
                                    if let Err(e) = wa_win::terminate_process(info.pid) {
                                        self.log(
                                            cfg,
                                            "看门狗",
                                            &format!(
                                                "[{label}] 重启前结束原进程 {} (PID {}) 失败：{e}",
                                                info.name, info.pid
                                            ),
                                        );
                                    } else {
                                        match launch_command_line(&target) {
                                            Ok(()) => self.log(
                                                cfg,
                                                "看门狗",
                                                &format!(
                                                    "[{label}] {} (PID {}) 超过阈值 → 已结束并重新启动",
                                                    info.name, info.pid
                                                ),
                                            ),
                                            Err(e) => self.log(
                                                cfg,
                                                "看门狗",
                                                &format!("[{label}] 重启 {} 失败：{e}", info.name),
                                            ),
                                        }
                                    }
                                }
                            }
                        }
                    }
                } else {
                    state.since = None;
                    if state.fired && rule.undo_after_secs > 0 {
                        let clear = *state.clear_since.get_or_insert(now);
                        if clear.elapsed().as_secs_f64() >= rule.undo_after_secs as f64 {
                            match &state.applied {
                                Some(WatchdogAction::Priority(_)) => {
                                    if let Some(orig) = state.orig_priority {
                                        let _ = wa_win::set_priority_class(info.pid, orig);
                                    }
                                }
                                Some(WatchdogAction::Affinity(_)) => {
                                    if let Some(orig) = state.orig_affinity {
                                        let _ = wa_win::set_process_affinity(info.pid, orig);
                                    }
                                }
                                _ => {}
                            }
                            state.fired = false;
                            state.applied = None;
                            state.clear_since = None;
                            self.log(
                                cfg,
                                "看门狗",
                                &format!(
                                    "[{label}] {} (PID {}) 条件已恢复，撤销动作",
                                    info.name, info.pid
                                ),
                            );
                        }
                    }
                }
            }
        }
        // Drop states for exited processes.
        let alive: Vec<ProcessKey> = procs.iter().map(|p| p.key).collect();
        self.wd_states.retain(|(_, k), _| alive.contains(k));
    }

    // --- Pro rule families (v9): SMT, processor groups, power profiles -------

    /// "Disable SMT": restrict every matching process to one logical CPU per
    /// physical core by masking its affinity with `smt_keep_mask()`. The
    /// original affinity is restored when the rule goes away.
    fn apply_disable_smt(&mut self, cfg: &EngineConfig, rules: &RuleBook, procs: &[ProcInfo]) {
        let mask = *self.smt_mask.get_or_insert_with(wa_win::smt_keep_mask);
        let mut wanted: Vec<(ProcessKey, String)> = Vec::new();
        if mask != 0 && !rules.disable_smt.is_empty() {
            for p in procs {
                if p.pid <= 4 || p.pid == self.self_pid {
                    continue;
                }
                if let Some(pat) = rules.disable_smt.iter().find(|pat| {
                    ProcInfo::matches_any(std::slice::from_ref(*pat), &p.name, p.path.as_deref())
                }) {
                    wanted.push((p.key, pat.clone()));
                }
            }
        }
        for (key, pat) in &wanted {
            let Some(info) = procs.iter().find(|p| p.key == *key) else {
                continue;
            };
            let Some(cur) = info.affinity else { continue };
            let mut desired = cur & mask;
            if desired == 0 {
                desired = cur.isolate_lowest_one();
            }
            if desired == cur {
                self.smt_saved
                    .entry(info.key)
                    .or_insert_with(|| (pat.clone(), cur));
                continue;
            }
            let first = !self.smt_saved.contains_key(&info.key);
            let orig = self
                .smt_saved
                .get(&info.key)
                .map(|(_, m)| *m)
                .unwrap_or(cur);
            match wa_win::set_process_affinity(info.pid, desired) {
                Ok(()) => {
                    self.smt_saved.insert(info.key, (pat.clone(), orig));
                    if first {
                        self.log(
                            cfg,
                            "禁用 SMT",
                            &format!(
                                "{} (PID {}) 亲和性 {cur:#x} → {desired:#x}（每物理核仅保留一个逻辑处理器）",
                                info.name, info.pid
                            ),
                        );
                    }
                }
                Err(e) => {
                    if first {
                        self.smt_saved.insert(info.key, (pat.clone(), cur));
                        self.log(
                            cfg,
                            "禁用 SMT",
                            &format!("{} (PID {}) 禁用 SMT 失败：{e}", info.name, info.pid),
                        );
                    }
                }
            }
        }
        // Restore processes that no longer match (or exited).
        let wanted_keys: HashSet<ProcessKey> = wanted.iter().map(|(k, _)| *k).collect();
        let to_restore: Vec<ProcessKey> = self
            .smt_saved
            .keys()
            .filter(|k| !wanted_keys.contains(k))
            .copied()
            .collect();
        for key in to_restore {
            if let Some((pat, orig)) = self.smt_saved.remove(&key)
                && procs.iter().any(|p| p.key == key)
            {
                let _ = wa_win::set_process_affinity(key.pid, orig);
                self.log(
                    cfg,
                    "禁用 SMT",
                    &format!(
                        "{pat} 不再需要禁用 SMT，已恢复 PID {} 的亲和性 {orig:#x}",
                        key.pid
                    ),
                );
            }
        }
    }

    /// Processor Group Extender: when a machine has more than one processor
    /// group (> 64 logical CPUs), place the threads of every matching process
    /// round-robin across all groups. On single-group machines this is a no-op
    /// (logged once).
    fn apply_group_extender(&mut self, cfg: &EngineConfig, rules: &RuleBook, procs: &[ProcInfo]) {
        if rules.group_extender.is_empty() {
            self.group_applied.clear();
            return;
        }
        let groups = wa_win::processor_group_count();
        let mut matched: HashSet<ProcessKey> = HashSet::new();
        for p in procs {
            if p.pid <= 4 || p.pid == self.self_pid {
                continue;
            }
            if !ProcInfo::matches_any(&rules.group_extender, &p.name, p.path.as_deref()) {
                continue;
            }
            matched.insert(p.key);
            if groups <= 1 {
                if !self.group_noop_logged {
                    self.group_noop_logged = true;
                    self.log(
                        cfg,
                        "处理器组扩展",
                        "当前系统只有 1 个处理器组（≤64 逻辑核），规则已保存，待多处理器组机器生效",
                    );
                }
                continue;
            }
            if self.group_applied.contains(&p.key) {
                continue;
            }
            match wa_win::spread_threads_across_groups(p.pid) {
                Ok(n) if n > 0 => {
                    self.group_applied.insert(p.key);
                    self.log(
                        cfg,
                        "处理器组扩展",
                        &format!(
                            "{} (PID {}) 的 {n} 个线程已轮询分布到 {groups} 个处理器组",
                            p.name, p.pid
                        ),
                    );
                }
                Ok(_) => {}
                Err(e) => {
                    self.group_applied.insert(p.key);
                    self.log(
                        cfg,
                        "处理器组扩展",
                        &format!("{} (PID {}) 扩展处理器组失败：{e}", p.name, p.pid),
                    );
                }
            }
        }
        self.group_applied.retain(|k| matched.contains(k));
    }

    /// Per-application power configuration: the first enabled rule with a
    /// running matching process switches the active power plan to its GUID;
    /// when no rule matches any more, the previously active plan is restored.
    fn apply_power_profiles(
        &mut self,
        cfg: &EngineConfig,
        rules: &RuleBook,
        procs: &[ProcInfo],
        stats: &mut EngineStats,
    ) {
        let active = rules.power_profiles.iter().filter(|r| r.enabled).find(|r| {
            procs
                .iter()
                .any(|p| p.pid > 4 && p.pid != self.self_pid && p.matches(&r.matcher))
        });
        let wanted = active.map(|r| r.id);
        if wanted != self.power_profile_active {
            match active {
                Some(rule) => {
                    let guid = rule.resolved_guid();
                    if self.power_profile_saved.is_none() {
                        self.power_profile_saved = wa_win::active_power_scheme();
                    }
                    match wa_win::set_active_power_scheme(&guid) {
                        Ok(()) => {
                            self.power_profile_active = Some(rule.id);
                            self.log(
                                cfg,
                                "应用电源配置",
                                &format!(
                                    "匹配进程正在运行（{}），电源计划切换到 {guid}",
                                    rule.matcher.pattern
                                ),
                            );
                            stats.last_action = format!("应用电源配置 → {guid}");
                        }
                        Err(e) => {
                            self.power_profile_active = Some(rule.id);
                            self.log(
                                cfg,
                                "应用电源配置",
                                &format!("切换电源计划 {guid} 失败：{e}"),
                            );
                        }
                    }
                }
                None => {
                    self.power_profile_active = None;
                    if let Some(orig) = self.power_profile_saved.take() {
                        let _ = wa_win::set_active_power_scheme(&orig);
                        self.log(
                            cfg,
                            "应用电源配置",
                            &format!("匹配进程已退出，恢复原电源计划 {orig}"),
                        );
                    }
                }
            }
        }
        stats.power_profile = active.map(|r| r.resolved_guid()).unwrap_or_default();
    }
}

fn info_priority(procs: &[ProcInfo], key: ProcessKey) -> Option<PriorityClass> {
    procs.iter().find(|p| p.key == key).and_then(|p| p.priority)
}

/// Split the first token of a command line (respecting double quotes).
fn split_program(cmd: &str) -> (String, String) {
    let trimmed = cmd.trim();
    if let Some(rest) = trimmed.strip_prefix('"')
        && let Some(end) = rest.find('"')
    {
        return (rest[..end].to_string(), rest[end + 1..].trim().to_string());
    }
    match trimmed.find(char::is_whitespace) {
        Some(idx) => (
            trimmed[..idx].to_string(),
            trimmed[idx..].trim().to_string(),
        ),
        None => (trimmed.to_string(), String::new()),
    }
}

fn launch_command_line(cmd: &str) -> Result<(), String> {
    let (program, args) = split_program(cmd);
    if program.is_empty() {
        return Err("命令为空".into());
    }
    let mut command = std::process::Command::new(&program);
    if !args.is_empty() {
        // Preserve Windows quoting verbatim (including quoted paths with spaces).
        command.raw_arg(&args);
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("启动 {program} 失败：{e}"))
}

fn launch_keep_running(pattern: &str, command_line: &str) -> Result<(), String> {
    if !command_line.trim().is_empty() {
        return launch_command_line(command_line);
    }
    launch_command_line(pattern)
}

/// Trim working sets of all processes above `min_ws_mb` (SmartTrim / "Trim Now").
/// Returns `(trimmed_count, working_set_bytes_before_trim)`.
pub fn smart_trim_now(min_ws_mb: u64, exclusions: &[String]) -> (usize, u64) {
    let snapshot = wa_win::snapshot_processes();
    let self_pid = std::process::id();
    let min_bytes = min_ws_mb.saturating_mul(1024 * 1024);
    let mut trimmed = 0usize;
    let mut freed = 0u64;
    for p in snapshot {
        if p.pid <= 4 || p.pid == self_pid || p.working_set_bytes < min_bytes {
            continue;
        }
        let lower = p.name.to_lowercase();
        if SYSTEM_NAMES.contains(&lower.as_str()) {
            continue;
        }
        if exclusions.iter().any(|pat| {
            wildcard_match(pat, &p.name)
                || p.path
                    .as_deref()
                    .map(|full| wildcard_match(pat, full))
                    .unwrap_or(false)
        }) {
            continue;
        }
        if wa_win::trim_process(p.pid).is_ok() {
            trimmed += 1;
            freed = freed.saturating_add(p.working_set_bytes);
        }
    }
    (trimmed, freed)
}

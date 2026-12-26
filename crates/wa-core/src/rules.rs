//! Rule centre + engine configuration model (OS-free, 100% unit-testable).
//!
//! Covers the full Process Lasso 19.2 feature surface observed in the
//! reference binaries (default rules for priority/affinity/CPU sets/EcoQoS/
//! I/O/GPU/memory/thread boost, disallowed processes, instance limits,
//! keep-running, CPU limiter, instance balancer, startup boost, hard throttle,
//! watchdog, performance mode, IdleSaver, prevent-sleep, ProBalance, SmartTrim,
//! foreground boost, timer resolution).

use serde::{Deserialize, Serialize};

use crate::PriorityClass;

// --- small value enums -------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IoPriority {
    VeryLow,
    Low,
    Normal,
    High,
}

impl IoPriority {
    pub const ALL: [Self; 4] = [Self::VeryLow, Self::Low, Self::Normal, Self::High];

    pub const fn win32_value(self) -> u32 {
        match self {
            Self::VeryLow => 0,
            Self::Low => 1,
            Self::Normal => 2,
            Self::High => 3,
        }
    }

    pub fn from_win32_value(v: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.win32_value() == v)
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::VeryLow => "很低",
            Self::Low => "低",
            Self::Normal => "正常",
            Self::High => "高",
        }
    }

    pub const fn label_en(self) -> &'static str {
        match self {
            Self::VeryLow => "Very Low",
            Self::Low => "Low",
            Self::Normal => "Normal",
            Self::High => "High",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryPriority {
    VeryLow,
    Low,
    Medium,
    BelowNormal,
    Normal,
}

impl MemoryPriority {
    pub const ALL: [Self; 5] = [
        Self::VeryLow,
        Self::Low,
        Self::Medium,
        Self::BelowNormal,
        Self::Normal,
    ];

    pub const fn win32_value(self) -> u32 {
        match self {
            Self::VeryLow => 1,
            Self::Low => 2,
            Self::Medium => 3,
            Self::BelowNormal => 4,
            Self::Normal => 5,
        }
    }

    pub fn from_win32_value(v: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.win32_value() == v)
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::VeryLow => "最低",
            Self::Low => "低",
            Self::Medium => "中",
            Self::BelowNormal => "低于正常",
            Self::Normal => "正常",
        }
    }

    pub const fn label_en(self) -> &'static str {
        match self {
            Self::VeryLow => "Very Low",
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::BelowNormal => "Below Normal",
            Self::Normal => "Normal",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GpuPriority {
    Idle,
    BelowNormal,
    Normal,
    AboveNormal,
    High,
}

impl GpuPriority {
    pub const ALL: [Self; 5] = [
        Self::Idle,
        Self::BelowNormal,
        Self::Normal,
        Self::AboveNormal,
        Self::High,
    ];

    /// Values of `D3DKMT_SCHEDULINGPRIORITYCLASS`.
    pub const fn win32_value(self) -> i32 {
        match self {
            Self::Idle => 0,
            Self::BelowNormal => 1,
            Self::Normal => 2,
            Self::AboveNormal => 3,
            Self::High => 4,
        }
    }

    pub fn from_win32_value(v: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.win32_value() == v)
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::BelowNormal => "低于正常",
            Self::Normal => "正常",
            Self::AboveNormal => "高于正常",
            Self::High => "高",
        }
    }

    pub const fn label_en(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::BelowNormal => "Below Normal",
            Self::Normal => "Normal",
            Self::AboveNormal => "Above Normal",
            Self::High => "High",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThrottleLevel {
    #[default]
    Moderate,
    Highest,
    High,
    Low,
    Lowest,
}

impl ThrottleLevel {
    pub const ALL: [Self; 5] = [
        Self::Highest,
        Self::High,
        Self::Moderate,
        Self::Low,
        Self::Lowest,
    ];

    /// Hard CPU cap as a percentage of total machine capacity.
    pub const fn rate_percent(self) -> f64 {
        match self {
            Self::Highest => 15.0,
            Self::High => 30.0,
            Self::Moderate => 50.0,
            Self::Low => 70.0,
            Self::Lowest => 85.0,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Highest => "最高（允许最少 CPU）",
            Self::High => "高（允许很少 CPU）",
            Self::Moderate => "中（允许部分 CPU）",
            Self::Low => "低（允许较多 CPU）",
            Self::Lowest => "最低（几乎不限制）",
        }
    }

    pub const fn label_en(self) -> &'static str {
        match self {
            Self::Highest => "Highest (least CPU)",
            Self::High => "High (very little CPU)",
            Self::Moderate => "Moderate (balanced)",
            Self::Low => "Low (more CPU)",
            Self::Lowest => "Lowest (barely limited)",
        }
    }
}

// --- wildcard matcher --------------------------------------------------------

/// Case-insensitive glob match supporting `*` and `?`.
pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star, mut mark) = (usize::MAX, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = pi;
            mark = ti;
            pi += 1;
        } else if star != usize::MAX {
            pi = star + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// A process matcher: wildcard on image name and full path, optionally on the
/// command line as well (the reference tool's "Include command lines").
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Matcher {
    pub pattern: String,
    pub include_cmdline: bool,
}

impl Matcher {
    pub fn new(pattern: impl Into<String>) -> Self {
        Self {
            pattern: pattern.into(),
            include_cmdline: false,
        }
    }

    pub fn matches(&self, name: &str, path: Option<&str>, cmdline: Option<&str>) -> bool {
        let pat = self.pattern.trim();
        if pat.is_empty() {
            return false;
        }
        if wildcard_match(pat, name) {
            return true;
        }
        if let Some(p) = path
            && wildcard_match(pat, p)
        {
            return true;
        }
        if self.include_cmdline
            && let Some(c) = cmdline
            && wildcard_match(pat, c)
        {
            return true;
        }
        false
    }
}

/// Which "default rule" family a value belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RuleFamily {
    Priority,
    Affinity,
    CpuSets,
    ReservedCpuSets,
    Efficiency,
    Io,
    Gpu,
    Memory,
    ThreadBoost,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum RuleValue {
    Priority(PriorityClass),
    Affinity(u64),
    CpuSets(u64),
    /// CPUs (bitmask) that must NOT be used by the process — stored as the
    /// default CPU sets of every other logical CPU.
    ReservedCpuSets(u64),
    Efficiency(bool),
    Io(IoPriority),
    Gpu(GpuPriority),
    Memory(MemoryPriority),
    ThreadBoost(bool),
}

impl RuleValue {
    pub fn family(&self) -> RuleFamily {
        match self {
            Self::Priority(_) => RuleFamily::Priority,
            Self::Affinity(_) => RuleFamily::Affinity,
            Self::CpuSets(_) => RuleFamily::CpuSets,
            Self::ReservedCpuSets(_) => RuleFamily::ReservedCpuSets,
            Self::Efficiency(_) => RuleFamily::Efficiency,
            Self::Io(_) => RuleFamily::Io,
            Self::Gpu(_) => RuleFamily::Gpu,
            Self::Memory(_) => RuleFamily::Memory,
            Self::ThreadBoost(_) => RuleFamily::ThreadBoost,
        }
    }

    pub fn describe_zh(&self) -> String {
        match self {
            Self::Priority(c) => c.label_zh().to_string(),
            Self::Affinity(m) => format!("{m:#x}"),
            Self::CpuSets(m) => format!("{m:#x}"),
            Self::ReservedCpuSets(m) => format!("保留 {m:#x}"),
            Self::Efficiency(true) => "开启".into(),
            Self::Efficiency(false) => "关闭".into(),
            Self::Io(p) => p.label_zh().to_string(),
            Self::Gpu(p) => p.label_zh().to_string(),
            Self::Memory(p) => p.label_zh().to_string(),
            Self::ThreadBoost(true) => "禁用动态提升".into(),
            Self::ThreadBoost(false) => "启用动态提升".into(),
        }
    }

    pub fn describe_en(&self) -> String {
        match self {
            Self::Priority(c) => c.label_en().to_string(),
            Self::Affinity(m) => format!("{m:#x}"),
            Self::CpuSets(m) => format!("{m:#x}"),
            Self::ReservedCpuSets(m) => format!("Reserve {m:#x}"),
            Self::Efficiency(true) => "On".into(),
            Self::Efficiency(false) => "Off".into(),
            Self::Io(p) => p.label_en().to_string(),
            Self::Gpu(p) => p.label_en().to_string(),
            Self::Memory(p) => p.label_en().to_string(),
            Self::ThreadBoost(true) => "Disable boost".into(),
            Self::ThreadBoost(false) => "Enable boost".into(),
        }
    }
}

// --- default rule families ---------------------------------------------------

/// A persistent "default rule": apply one attribute to every process matching
/// the pattern. `always` = keep enforcing (re-apply if something changes it);
/// otherwise it is applied once per process instance.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DefaultRule {
    pub id: u64,
    pub enabled: bool,
    pub matcher: Matcher,
    pub always: bool,
    pub value: RuleValue,
}

impl Default for DefaultRule {
    fn default() -> Self {
        Self {
            id: 0,
            enabled: true,
            matcher: Matcher::default(),
            always: true,
            value: RuleValue::Priority(PriorityClass::BelowNormal),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisallowRule {
    pub id: u64,
    pub enabled: bool,
    pub matcher: Matcher,
}

impl Default for DisallowRule {
    fn default() -> Self {
        Self {
            id: 0,
            enabled: true,
            matcher: Matcher::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct InstanceLimitRule {
    pub id: u64,
    pub enabled: bool,
    pub matcher: Matcher,
    pub max_instances: u32,
}

impl Default for InstanceLimitRule {
    fn default() -> Self {
        Self {
            id: 0,
            enabled: true,
            matcher: Matcher::default(),
            max_instances: 1,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeepRunningRule {
    pub id: u64,
    pub enabled: bool,
    /// Process path (or wildcard pattern) to watch.
    pub pattern: String,
    /// Optional command line used when re-launching.
    pub command_line: String,
}

impl Default for KeepRunningRule {
    fn default() -> Self {
        Self {
            id: 0,
            enabled: true,
            pattern: String::new(),
            command_line: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CpuLimitRule {
    pub id: u64,
    pub enabled: bool,
    pub matcher: Matcher,
    /// Per-process CPU% above which the rule triggers.
    pub threshold_pct: f32,
    pub threshold_secs: u64,
    /// Job-object hard cap as percent of total machine CPU.
    pub limit_percent: f64,
    pub duration_secs: u64,
}

impl Default for CpuLimitRule {
    fn default() -> Self {
        Self {
            id: 0,
            enabled: true,
            matcher: Matcher::default(),
            threshold_pct: 50.0,
            threshold_secs: 2,
            limit_percent: 25.0,
            duration_secs: 10,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BalancerRule {
    pub id: u64,
    pub enabled: bool,
    pub matcher: Matcher,
    pub cores_per_instance: u32,
    pub reserved_cores: u32,
    pub randomize: bool,
}

impl Default for BalancerRule {
    fn default() -> Self {
        Self {
            id: 0,
            enabled: true,
            matcher: Matcher::default(),
            cores_per_instance: 2,
            reserved_cores: 0,
            randomize: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StartupBoostRule {
    pub id: u64,
    pub enabled: bool,
    pub matcher: Matcher,
    pub boost: PriorityClass,
    pub duration_secs: u64,
    pub disable_eco: bool,
}

impl Default for StartupBoostRule {
    fn default() -> Self {
        Self {
            id: 0,
            enabled: true,
            matcher: Matcher::default(),
            boost: PriorityClass::AboveNormal,
            duration_secs: 10,
            disable_eco: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HardThrottleRule {
    pub id: u64,
    pub enabled: bool,
    /// Exact process name (no wildcards), as in the reference tool.
    pub name: String,
    pub level: ThrottleLevel,
}

impl Default for HardThrottleRule {
    fn default() -> Self {
        Self {
            id: 0,
            enabled: true,
            name: String::new(),
            level: ThrottleLevel::Moderate,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatchdogMetric {
    CpuPercent,
    WorkingSetMb,
    Threads,
}

impl WatchdogMetric {
    pub const ALL: [Self; 3] = [Self::CpuPercent, Self::WorkingSetMb, Self::Threads];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::CpuPercent => "CPU 占用 %",
            Self::WorkingSetMb => "工作集 MB",
            Self::Threads => "线程数",
        }
    }

    pub const fn label_en(self) -> &'static str {
        match self {
            Self::CpuPercent => "CPU %",
            Self::WorkingSetMb => "Working Set MB",
            Self::Threads => "Threads",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum WatchdogAction {
    Priority(PriorityClass),
    Affinity(u64),
    Terminate,
    Restart,
}

impl WatchdogAction {
    pub fn describe_zh(&self) -> String {
        match self {
            Self::Priority(c) => format!("设置优先级为 {}", c.label_zh()),
            Self::Affinity(m) => format!("设置亲和性为 {m:#x}"),
            Self::Terminate => "结束进程".into(),
            Self::Restart => "重启进程".into(),
        }
    }

    pub fn describe_en(&self) -> String {
        match self {
            Self::Priority(c) => format!("Set priority to {}", c.label_en()),
            Self::Affinity(m) => format!("Set affinity to {m:#x}"),
            Self::Terminate => "Terminate".into(),
            Self::Restart => "Restart".into(),
        }
    }
}

/// Watchdog 2.0-style rule ("if this, then that", with optional undo).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WatchdogRule {
    pub id: u64,
    pub enabled: bool,
    pub name: String,
    pub matcher: Matcher,
    pub metric: WatchdogMetric,
    pub threshold: u64,
    pub duration_secs: u64,
    pub action: WatchdogAction,
    /// Restore the original value after the condition has been clear this long.
    pub undo_after_secs: u64,
}

impl Default for WatchdogRule {
    fn default() -> Self {
        Self {
            id: 0,
            enabled: true,
            name: String::new(),
            matcher: Matcher::default(),
            metric: WatchdogMetric::CpuPercent,
            threshold: 80,
            duration_secs: 5,
            action: WatchdogAction::Priority(PriorityClass::BelowNormal),
            undo_after_secs: 30,
        }
    }
}

/// Per-application power configuration ("应用电源配置"): while a process
/// matching `matcher` runs, switch the active Windows power plan to
/// `power_guid` (a GUID or one of the aliases high/balanced/saver); restore
/// the previous plan when no matching process remains.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PowerProfileRule {
    pub id: u64,
    pub enabled: bool,
    pub matcher: Matcher,
    pub power_guid: String,
}

impl Default for PowerProfileRule {
    fn default() -> Self {
        Self {
            id: 0,
            enabled: true,
            matcher: Matcher::default(),
            power_guid: "high".to_string(),
        }
    }
}

impl PowerProfileRule {
    /// Resolve aliases (`high`, `balanced`, `saver` / `powersaver`) or return
    /// the trimmed raw GUID.
    pub fn resolved_guid(&self) -> String {
        resolve_power_guid(&self.power_guid)
    }
}

/// Resolve a user-typed power plan name/alias to a GUID string.
pub fn resolve_power_guid(input: &str) -> String {
    let t = input.trim().to_ascii_lowercase();
    match t.as_str() {
        "" | "high" | "performance" | "高性能" => POWER_GUID_HIGH_PERF.to_string(),
        "balanced" | "balance" | "平衡" | "均衡" => POWER_GUID_BALANCED.to_string(),
        "saver" | "powersaver" | "power_saver" | "节能" | "省电" => {
            POWER_GUID_POWER_SAVER.to_string()
        }
        _ => input.trim().to_string(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SleepRule {
    pub id: u64,
    pub enabled: bool,
    pub matcher: Matcher,
    /// Also keep the display on (not only the system).
    pub display: bool,
}

impl Default for SleepRule {
    fn default() -> Self {
        Self {
            id: 0,
            enabled: true,
            matcher: Matcher::default(),
            display: false,
        }
    }
}

/// The complete persistent rule book, stored in `data\rules.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RuleBook {
    pub version: u32,
    pub default_rules: Vec<DefaultRule>,
    pub disallowed: Vec<DisallowRule>,
    /// Exceptions to the disallowed list (patterns).
    pub allowed: Vec<String>,
    pub instance_limits: Vec<InstanceLimitRule>,
    pub keep_running: Vec<KeepRunningRule>,
    pub cpu_limits: Vec<CpuLimitRule>,
    pub instance_balancer: Vec<BalancerRule>,
    pub startup_boost: Vec<StartupBoostRule>,
    pub hard_throttles: Vec<HardThrottleRule>,
    pub watchdog: Vec<WatchdogRule>,
    pub perf_mode_processes: Vec<String>,
    pub perf_mode_exclusions: Vec<String>,
    pub prevent_sleep: Vec<SleepRule>,
    /// Patterns whose processes must not run on SMT sibling threads.
    pub disable_smt: Vec<String>,
    /// Patterns whose processes should be spread across all processor groups.
    pub group_extender: Vec<String>,
    /// Per-application power plans.
    pub power_profiles: Vec<PowerProfileRule>,
    pub probalance_exclusions: Vec<String>,
    pub smarttrim_exclusions: Vec<String>,
    pub foreground_boost_exclusions: Vec<String>,
    pub idle_saver_exclusions: Vec<String>,
}

impl Default for RuleBook {
    fn default() -> Self {
        Self {
            version: 1,
            default_rules: Vec::new(),
            disallowed: Vec::new(),
            allowed: Vec::new(),
            instance_limits: Vec::new(),
            keep_running: Vec::new(),
            cpu_limits: Vec::new(),
            instance_balancer: Vec::new(),
            startup_boost: Vec::new(),
            hard_throttles: Vec::new(),
            watchdog: Vec::new(),
            perf_mode_processes: Vec::new(),
            perf_mode_exclusions: Vec::new(),
            prevent_sleep: Vec::new(),
            disable_smt: Vec::new(),
            group_extender: Vec::new(),
            power_profiles: Vec::new(),
            probalance_exclusions: Vec::new(),
            smarttrim_exclusions: Vec::new(),
            foreground_boost_exclusions: Vec::new(),
            idle_saver_exclusions: Vec::new(),
        }
    }
}

impl RuleBook {
    /// Next free rule id across every family.
    pub fn alloc_id(&self) -> u64 {
        let mut max = 0u64;
        let mut bump = |v: u64| max = max.max(v);
        for r in &self.default_rules {
            bump(r.id);
        }
        for r in &self.disallowed {
            bump(r.id);
        }
        for r in &self.instance_limits {
            bump(r.id);
        }
        for r in &self.keep_running {
            bump(r.id);
        }
        for r in &self.cpu_limits {
            bump(r.id);
        }
        for r in &self.instance_balancer {
            bump(r.id);
        }
        for r in &self.startup_boost {
            bump(r.id);
        }
        for r in &self.hard_throttles {
            bump(r.id);
        }
        for r in &self.watchdog {
            bump(r.id);
        }
        for r in &self.prevent_sleep {
            bump(r.id);
        }
        for r in &self.power_profiles {
            bump(r.id);
        }
        max + 1
    }

    /// Total number of entries across every rule family (used by import/export
    /// summaries and the rule-centre counter).
    pub fn total_count(&self) -> usize {
        self.default_rules.len()
            + self.disallowed.len()
            + self.allowed.len()
            + self.instance_limits.len()
            + self.keep_running.len()
            + self.cpu_limits.len()
            + self.instance_balancer.len()
            + self.startup_boost.len()
            + self.hard_throttles.len()
            + self.watchdog.len()
            + self.perf_mode_processes.len()
            + self.perf_mode_exclusions.len()
            + self.prevent_sleep.len()
            + self.disable_smt.len()
            + self.group_extender.len()
            + self.power_profiles.len()
            + self.probalance_exclusions.len()
            + self.smarttrim_exclusions.len()
            + self.foreground_boost_exclusions.len()
            + self.idle_saver_exclusions.len()
    }

    /// True when at least one autonomous rule exists (used to hint the engine).
    pub fn has_autonomous_rules(&self) -> bool {
        !self.default_rules.is_empty()
            || !self.disallowed.is_empty()
            || !self.instance_limits.is_empty()
            || !self.keep_running.is_empty()
            || !self.cpu_limits.is_empty()
            || !self.instance_balancer.is_empty()
            || !self.startup_boost.is_empty()
            || !self.hard_throttles.is_empty()
            || !self.watchdog.is_empty()
            || !self.prevent_sleep.is_empty()
            || !self.disable_smt.is_empty()
            || !self.group_extender.is_empty()
            || !self.power_profiles.is_empty()
    }
}

// --- engine configuration ----------------------------------------------------

pub const POWER_GUID_HIGH_PERF: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
pub const POWER_GUID_BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
pub const POWER_GUID_POWER_SAVER: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProBalanceConfig {
    pub enabled: bool,
    /// Machine-wide CPU% that arms the restraint logic.
    pub total_cpu_pct: f32,
    /// Per-process CPU% that makes a process a candidate.
    pub per_process_pct: f32,
    /// Per-process CPU% under which the process counts as "recovered".
    pub restore_below_pct: f32,
    pub time_over_quota_ms: u64,
    pub min_restraint_ms: u64,
    pub max_restraint_ms: u64,
    pub lower_to_idle: bool,
    pub exclude_foreground: bool,
    pub exclude_children_of_foreground: bool,
    pub tame_only_normal: bool,
    pub exclude_services: bool,
    pub use_efficiency_mode: bool,
    pub lower_io: bool,
    pub drop_one_core: bool,
    pub change_affinity: bool,
    pub disable_when_idle: bool,
}

impl Default for ProBalanceConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            total_cpu_pct: 75.0,
            per_process_pct: 10.0,
            restore_below_pct: 5.0,
            time_over_quota_ms: 500,
            min_restraint_ms: 1000,
            max_restraint_ms: 8000,
            lower_to_idle: false,
            exclude_foreground: true,
            exclude_children_of_foreground: true,
            tame_only_normal: true,
            exclude_services: true,
            use_efficiency_mode: false,
            lower_io: false,
            drop_one_core: false,
            change_affinity: false,
            disable_when_idle: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SmartTrimConfig {
    pub enabled: bool,
    pub interval_mins: u64,
    pub min_ram_load_pct: u32,
    pub min_ws_mb: u64,
    pub clear_standby: bool,
}

impl Default for SmartTrimConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            interval_mins: 5,
            min_ram_load_pct: 60,
            min_ws_mb: 100,
            clear_standby: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PerfModeConfig {
    /// Manual "Performance Mode" switch.
    pub engaged: bool,
    /// Treat processes in `RuleBook::perf_mode_processes` as triggers.
    pub auto_detect: bool,
    pub change_power: bool,
    pub power_guid: String,
}

impl Default for PerfModeConfig {
    fn default() -> Self {
        Self {
            engaged: false,
            auto_detect: false,
            change_power: false,
            power_guid: POWER_GUID_HIGH_PERF.to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IdleSaverConfig {
    pub enabled: bool,
    pub idle_minutes: u64,
    pub cpu_threshold_pct: f32,
    pub target_power_guid: String,
    pub disable_during_perf_mode: bool,
}

impl Default for IdleSaverConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            idle_minutes: 5,
            cpu_threshold_pct: 5.0,
            target_power_guid: POWER_GUID_POWER_SAVER.to_string(),
            disable_during_perf_mode: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ForegroundBoostConfig {
    pub enabled: bool,
    pub target: PriorityClass,
    pub only_normal: bool,
    pub gpu_boost: bool,
}

impl Default for ForegroundBoostConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            target: PriorityClass::AboveNormal,
            only_normal: true,
            gpu_boost: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TimerResolutionConfig {
    pub enabled: bool,
}

/// Everything the background engine needs, stored in `data\config.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineConfig {
    pub version: u32,
    pub engine_enabled: bool,
    pub tick_ms: u64,
    pub probalance: ProBalanceConfig,
    pub smarttrim: SmartTrimConfig,
    pub perf_mode: PerfModeConfig,
    pub idle_saver: IdleSaverConfig,
    pub foreground_boost: ForegroundBoostConfig,
    pub timer_resolution: TimerResolutionConfig,
    pub log_enabled: bool,
    pub log_max_bytes: u64,
    pub active_profile: String,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            version: 1,
            engine_enabled: false,
            tick_ms: 1000,
            probalance: ProBalanceConfig::default(),
            smarttrim: SmartTrimConfig::default(),
            perf_mode: PerfModeConfig::default(),
            idle_saver: IdleSaverConfig::default(),
            foreground_boost: ForegroundBoostConfig::default(),
            timer_resolution: TimerResolutionConfig::default(),
            log_enabled: true,
            log_max_bytes: 1_048_576,
            active_profile: "默认".to_string(),
        }
    }
}

impl EngineConfig {
    pub fn sanitize(&mut self) {
        self.tick_ms = self.tick_ms.clamp(250, 10_000);
        self.smarttrim.interval_mins = self.smarttrim.interval_mins.clamp(1, 1440);
        self.idle_saver.idle_minutes = self.idle_saver.idle_minutes.clamp(1, 1440);
        self.probalance.total_cpu_pct = self.probalance.total_cpu_pct.clamp(5.0, 100.0);
        self.probalance.per_process_pct = self.probalance.per_process_pct.clamp(1.0, 100.0);
        self.log_max_bytes = self.log_max_bytes.max(4096);
    }

    /// True when some autonomous feature needs the engine thread to poll.
    pub fn wants_engine(&self) -> bool {
        self.engine_enabled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcard_basics() {
        assert!(wildcard_match("*.exe", "notepad.exe"));
        assert!(wildcard_match("prog?.exe", "PROG1.EXE"));
        assert!(!wildcard_match("prog?.exe", "prog12.exe"));
        assert!(wildcard_match(
            "*chrome*",
            "C:\\Program Files\\Google\\chrome.exe"
        ));
        assert!(wildcard_match("a*b*c", "aXXbYYc"));
        assert!(!wildcard_match("abc", "abcd"));
    }

    #[test]
    fn matcher_name_path_cmdline() {
        let mut m = Matcher::new("notepad.exe");
        assert!(m.matches("notepad.exe", None, None));
        assert!(!m.matches("calc.exe", Some("C:\\Windows\\calc.exe"), None));
        m.pattern = "*\\tools\\*.exe".into();
        assert!(m.matches("tool.exe", Some("D:\\tools\\tool.exe"), None));
        m.pattern = "*-profile".into();
        m.include_cmdline = true;
        assert!(m.matches("app.exe", None, Some("app.exe --profile")));
        assert!(!m.matches("app.exe", None, Some("app.exe")));
        assert!(!Matcher::new("").matches("app.exe", None, None));
    }

    #[test]
    fn rulebook_json_roundtrip_and_ids() {
        let mut rb = RuleBook::default();
        rb.default_rules.push(DefaultRule {
            id: 3,
            matcher: Matcher::new("game.exe"),
            value: RuleValue::Priority(PriorityClass::High),
            ..Default::default()
        });
        rb.disallowed.push(DisallowRule {
            id: 7,
            matcher: Matcher::new("bad.exe"),
            ..Default::default()
        });
        assert_eq!(rb.alloc_id(), 8);
        assert!(rb.has_autonomous_rules());
        let json = serde_json::to_string(&rb).unwrap();
        let back: RuleBook = serde_json::from_str(&json).unwrap();
        assert_eq!(back, rb);
        // Unknown fields / missing fields must load (forward compatible).
        let partial: RuleBook = serde_json::from_str(r#"{"version":1}"#).unwrap();
        assert!(partial.default_rules.is_empty());
    }

    #[test]
    fn pro_rule_families_roundtrip_and_aliases() {
        let mut rb = RuleBook::default();
        rb.default_rules.push(DefaultRule {
            id: 1,
            matcher: Matcher::new("vm.exe"),
            value: RuleValue::ReservedCpuSets(0x1),
            ..Default::default()
        });
        rb.disable_smt.push("render.exe".into());
        rb.group_extender.push("sim.exe".into());
        rb.power_profiles.push(PowerProfileRule {
            id: 2,
            matcher: Matcher::new("game.exe"),
            power_guid: "high".into(),
            ..Default::default()
        });
        assert_eq!(rb.alloc_id(), 3);
        assert!(rb.has_autonomous_rules());
        assert_eq!(rb.total_count(), 4);
        let back: RuleBook = serde_json::from_str(&serde_json::to_string(&rb).unwrap()).unwrap();
        assert_eq!(back, rb);
        assert_eq!(back.power_profiles[0].resolved_guid(), POWER_GUID_HIGH_PERF);
        assert_eq!(resolve_power_guid("Saver"), POWER_GUID_POWER_SAVER);
        assert_eq!(
            resolve_power_guid("381b4222-f694-41f0-9685-ff5bb260df2e"),
            "381b4222-f694-41f0-9685-ff5bb260df2e"
        );
        assert_eq!(RuleValue::ReservedCpuSets(0x3).describe_zh(), "保留 0x3");
        assert_eq!(
            RuleValue::ReservedCpuSets(0x3).family(),
            RuleFamily::ReservedCpuSets
        );
    }

    #[test]
    fn config_defaults_and_sanitize() {
        let mut cfg = EngineConfig::default();
        assert!(!cfg.engine_enabled);
        assert!(!cfg.probalance.enabled);
        cfg.tick_ms = 1;
        cfg.sanitize();
        assert_eq!(cfg.tick_ms, 250);
        let back: EngineConfig = serde_json::from_str(r#"{"engine_enabled":true}"#).unwrap();
        assert!(back.engine_enabled);
        assert_eq!(back.tick_ms, 1000);
        assert_eq!(ThrottleLevel::Moderate.rate_percent(), 50.0);
        assert_eq!(IoPriority::High.win32_value(), 3);
        assert_eq!(MemoryPriority::Normal.win32_value(), 5);
        assert_eq!(GpuPriority::High.win32_value(), 4);
    }
}

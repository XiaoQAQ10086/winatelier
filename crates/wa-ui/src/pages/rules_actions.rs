//! Rules Center state mutation, validation, persistence, and preview helpers
//! split out of `pages/rules.rs` to keep UI modules compact and maintainable.

use gpui_kit::*;
use wa_core::{
    BalancerRule, CpuLimitRule, DefaultRule, DisallowRule, HardThrottleRule, InstanceLimitRule,
    KeepRunningRule, Matcher, PowerProfileRule, PriorityClass, RuleValue, SleepRule,
    StartupBoostRule, ThrottleLevel, WatchdogAction, WatchdogMetric, WatchdogRule,
};

use super::rules_meta::AdvRuleCat;
use crate::WinAtelierApp;
use crate::i18n::{self, tr};

impl WinAtelierApp {
    pub(super) fn adv_count_of(&self, cat: AdvRuleCat) -> usize {
        let rb = self.ctx.rules();
        match cat {
            AdvRuleCat::CpuLimiter => rb.cpu_limits.len(),
            AdvRuleCat::HardThrottle => rb.hard_throttles.len(),
            AdvRuleCat::Balancer => rb.instance_balancer.len(),
            AdvRuleCat::InstanceLimit => rb.instance_limits.len(),
            AdvRuleCat::StartupBoost => rb.startup_boost.len(),
            AdvRuleCat::Watchdog => rb.watchdog.len(),
            AdvRuleCat::KeepRunning => rb.keep_running.len(),
            AdvRuleCat::PreventSleep => rb.prevent_sleep.len(),
            AdvRuleCat::PowerProfile => rb.power_profiles.len(),
            AdvRuleCat::DisableSmt => rb.disable_smt.len(),
            AdvRuleCat::GroupExtender => rb.group_extender.len(),
            AdvRuleCat::Disallowed => rb.disallowed.len(),
            AdvRuleCat::Allowed => rb.allowed.len(),
        }
    }

    pub(super) fn load_process_rules_into_form(&mut self, pat: &str) {
        self.proc_rule_priority = None;
        self.proc_rule_aff_mask = None;
        self.proc_rule_io = None;
        self.proc_rule_mem = None;
        self.proc_rule_gpu = None;
        self.proc_rule_eco = None;
        self.proc_rule_boost = None;
        let mut found_always = None;
        for r in &self.ctx.rules().default_rules {
            if !r.matcher.pattern.eq_ignore_ascii_case(pat) {
                continue;
            }
            found_always = Some(r.always);
            match r.value {
                RuleValue::Priority(v) => self.proc_rule_priority = Some(v),
                RuleValue::Affinity(m) => self.proc_rule_aff_mask = Some(m),
                RuleValue::Io(v) => self.proc_rule_io = Some(v),
                RuleValue::Memory(v) => self.proc_rule_mem = Some(v),
                RuleValue::Gpu(v) => self.proc_rule_gpu = Some(v),
                RuleValue::Efficiency(v) => self.proc_rule_eco = Some(v),
                RuleValue::ThreadBoost(v) => self.proc_rule_boost = Some(v),
                _ => {}
            }
        }
        if let Some(alw) = found_always {
            self.proc_rule_always = alw;
        }
    }

    pub(super) fn delete_all_rules_for_process(&mut self, pat: &str) {
        let pat = pat.trim().to_string();
        if pat.is_empty() {
            return;
        }
        let rb = self.ctx.rules_mut();
        let before = rb.default_rules.len()
            + rb.disallowed.len()
            + rb.cpu_limits.len()
            + rb.hard_throttles.len()
            + rb.instance_balancer.len()
            + rb.instance_limits.len()
            + rb.startup_boost.len()
            + rb.watchdog.len()
            + rb.keep_running.len()
            + rb.prevent_sleep.len()
            + rb.power_profiles.len()
            + rb.disable_smt.len()
            + rb.group_extender.len()
            + rb.allowed.len();

        rb.default_rules
            .retain(|r| !r.matcher.pattern.eq_ignore_ascii_case(&pat));
        rb.disallowed
            .retain(|r| !r.matcher.pattern.eq_ignore_ascii_case(&pat));
        rb.cpu_limits
            .retain(|r| !r.matcher.pattern.eq_ignore_ascii_case(&pat));
        rb.hard_throttles
            .retain(|r| !r.name.eq_ignore_ascii_case(&pat));
        rb.instance_balancer
            .retain(|r| !r.matcher.pattern.eq_ignore_ascii_case(&pat));
        rb.instance_limits
            .retain(|r| !r.matcher.pattern.eq_ignore_ascii_case(&pat));
        rb.startup_boost
            .retain(|r| !r.matcher.pattern.eq_ignore_ascii_case(&pat));
        rb.watchdog
            .retain(|r| !r.matcher.pattern.eq_ignore_ascii_case(&pat));
        rb.keep_running
            .retain(|r| !r.pattern.eq_ignore_ascii_case(&pat));
        rb.prevent_sleep
            .retain(|r| !r.matcher.pattern.eq_ignore_ascii_case(&pat));
        rb.power_profiles
            .retain(|r| !r.matcher.pattern.eq_ignore_ascii_case(&pat));
        rb.disable_smt.retain(|s| !s.eq_ignore_ascii_case(&pat));
        rb.group_extender.retain(|s| !s.eq_ignore_ascii_case(&pat));
        rb.allowed.retain(|s| !s.eq_ignore_ascii_case(&pat));

        let after = rb.default_rules.len()
            + rb.disallowed.len()
            + rb.cpu_limits.len()
            + rb.hard_throttles.len()
            + rb.instance_balancer.len()
            + rb.instance_limits.len()
            + rb.startup_boost.len()
            + rb.watchdog.len()
            + rb.keep_running.len()
            + rb.prevent_sleep.len()
            + rb.power_profiles.len()
            + rb.disable_smt.len()
            + rb.group_extender.len()
            + rb.allowed.len();

        let removed = before.saturating_sub(after);
        if self.proc_rule_pattern.eq_ignore_ascii_case(&pat) {
            self.proc_rule_priority = None;
            self.proc_rule_aff_mask = None;
            self.proc_rule_io = None;
            self.proc_rule_mem = None;
            self.proc_rule_gpu = None;
            self.proc_rule_eco = None;
            self.proc_rule_boost = None;
        }
        match self.ctx.save_rules() {
            Ok(()) => self.set_notice(true, format!("已移除 {pat} 的全部 {removed} 条规则")),
            Err(e) => self.set_notice(false, e),
        }
    }

    pub(super) fn save_per_process_rules(&mut self) {
        let pat = self.proc_rule_pattern.trim().to_string();
        if pat.is_empty() {
            self.set_notice(
                false,
                tr("请先选择或输入进程名", "Enter a process name first"),
            );
            return;
        }
        let aff_val = self.proc_rule_aff_mask.filter(|&m| m != 0);

        let mut values: Vec<RuleValue> = Vec::new();
        if let Some(pri) = self.proc_rule_priority {
            values.push(RuleValue::Priority(pri));
        }
        if let Some(m) = aff_val {
            values.push(RuleValue::Affinity(m));
        }
        if let Some(io) = self.proc_rule_io {
            values.push(RuleValue::Io(io));
        }
        if let Some(mem) = self.proc_rule_mem {
            values.push(RuleValue::Memory(mem));
        }
        if let Some(gpu) = self.proc_rule_gpu {
            values.push(RuleValue::Gpu(gpu));
        }
        if let Some(eco) = self.proc_rule_eco {
            values.push(RuleValue::Efficiency(eco));
        }
        if let Some(boost) = self.proc_rule_boost {
            values.push(RuleValue::ThreadBoost(boost));
        }

        if values.is_empty() {
            self.set_notice(
                false,
                tr(
                    "请至少选择一项要修改的属性",
                    "Select at least one property to configure",
                ),
            );
            return;
        }

        let always = self.proc_rule_always;
        let mut added = 0usize;
        for val in values {
            let fam = val.family();
            self.ctx.rules_mut().default_rules.retain(|r| {
                !(r.matcher.pattern.eq_ignore_ascii_case(&pat) && r.value.family() == fam)
            });
            let id = self.ctx.rules().alloc_id();
            self.ctx.rules_mut().default_rules.push(DefaultRule {
                id,
                matcher: Matcher::new(pat.clone()),
                value: val,
                always,
                enabled: true,
            });
            added += 1;
        }
        match self.ctx.save_rules() {
            Ok(()) => self.set_notice(true, format!("已保存 {pat} 的 {added} 条进程规则")),
            Err(e) => self.set_notice(false, e),
        }
    }

    pub(super) fn select_adv_cat(
        &mut self,
        cat: AdvRuleCat,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.adv_cat = cat;
        let (n1, n2, n3, n4) = match cat {
            AdvRuleCat::CpuLimiter => ("50", "2", "25", "10"),
            AdvRuleCat::Balancer => ("2", "0", "", ""),
            AdvRuleCat::InstanceLimit => ("1", "", "", ""),
            AdvRuleCat::StartupBoost => ("10", "", "", ""),
            AdvRuleCat::Watchdog => ("80", "5", "30", ""),
            _ => ("", "", "", ""),
        };
        self.adv_num = n1.to_string();
        self.adv_num2 = n2.to_string();
        self.adv_num3 = n3.to_string();
        self.adv_num4 = n4.to_string();
        self.adv_metric_idx = 0;
        self.adv_action_idx = 0;
        self.adv_disable_eco = true;
        self.adv_num_input
            .update(cx, |s, cx| s.set_value(n1, window, cx));
        self.adv_num2_input
            .update(cx, |s, cx| s.set_value(n2, window, cx));
        self.adv_num3_input
            .update(cx, |s, cx| s.set_value(n3, window, cx));
        self.adv_num4_input
            .update(cx, |s, cx| s.set_value(n4, window, cx));
    }

    pub(super) fn startup_boost_priority(&self) -> PriorityClass {
        match self.adv_action_idx {
            1 => PriorityClass::High,
            2 => PriorityClass::Normal,
            _ => PriorityClass::AboveNormal,
        }
    }

    pub(super) fn watchdog_metric(&self) -> WatchdogMetric {
        WatchdogMetric::ALL
            .get(self.adv_metric_idx)
            .copied()
            .unwrap_or(WatchdogMetric::CpuPercent)
    }

    pub(super) fn watchdog_action(&self) -> WatchdogAction {
        match self.adv_action_idx {
            1 => WatchdogAction::Priority(PriorityClass::Idle),
            2 => WatchdogAction::Terminate,
            3 => WatchdogAction::Restart,
            _ => WatchdogAction::Priority(PriorityClass::BelowNormal),
        }
    }

    pub(super) fn add_advanced_rule(&mut self) {
        let pat = self.adv_pattern.trim().to_string();
        if pat.is_empty() {
            self.set_notice(
                false,
                tr("请先填写进程匹配模式", "Enter a process pattern first"),
            );
            return;
        }
        let cpu_max = (self.ctx.processes().cpu_count()).max(1);
        let id = self.ctx.rules().alloc_id();
        match self.adv_cat {
            AdvRuleCat::CpuLimiter => {
                let Some(th_pct) = self
                    .adv_num
                    .trim()
                    .parse::<f32>()
                    .ok()
                    .filter(|v| *v >= 1.0 && *v <= 100.0)
                else {
                    self.set_notice(
                        false,
                        tr("触发阈值请填写 1–100 之间的数字", "Trigger % must be 1–100"),
                    );
                    return;
                };
                let Some(th_secs) = self
                    .adv_num2
                    .trim()
                    .parse::<u64>()
                    .ok()
                    .filter(|v| *v >= 1 && *v <= 86400)
                else {
                    self.set_notice(
                        false,
                        tr(
                            "触发持续时长请填写 ≥ 1 的秒数",
                            "Trigger duration must be >= 1s",
                        ),
                    );
                    return;
                };
                let Some(lim_pct) = self
                    .adv_num3
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|v| *v >= 1.0 && *v <= 100.0)
                else {
                    self.set_notice(
                        false,
                        tr("限制上限请填写 1–100 之间的数字", "Cap % must be 1–100"),
                    );
                    return;
                };
                let Some(dur_secs) = self
                    .adv_num4
                    .trim()
                    .parse::<u64>()
                    .ok()
                    .filter(|v| *v >= 1 && *v <= 86400)
                else {
                    self.set_notice(
                        false,
                        tr(
                            "限流持续时长请填写 ≥ 1 的秒数",
                            "Cap duration must be >= 1s",
                        ),
                    );
                    return;
                };
                self.ctx.rules_mut().cpu_limits.push(CpuLimitRule {
                    id,
                    enabled: true,
                    matcher: Matcher::new(pat.clone()),
                    threshold_pct: th_pct,
                    threshold_secs: th_secs,
                    limit_percent: lim_pct,
                    duration_secs: dur_secs,
                });
            }
            AdvRuleCat::HardThrottle => {
                let level = ThrottleLevel::ALL
                    .get(self.adv_option)
                    .copied()
                    .unwrap_or(ThrottleLevel::Moderate);
                self.ctx.rules_mut().hard_throttles.push(HardThrottleRule {
                    id,
                    name: pat.clone(),
                    level,
                    enabled: true,
                });
            }
            AdvRuleCat::Balancer => {
                let Some(cores) = self
                    .adv_num
                    .trim()
                    .parse::<u32>()
                    .ok()
                    .filter(|v| *v >= 1 && *v <= cpu_max)
                else {
                    self.set_notice(false, format!("每实例核数请填写 1–{cpu_max} 之间的整数"));
                    return;
                };
                let Some(reserved) = self
                    .adv_num2
                    .trim()
                    .parse::<u32>()
                    .ok()
                    .filter(|v| *v < cpu_max)
                else {
                    self.set_notice(
                        false,
                        format!("保留核数请填写 0–{} 之间的整数", cpu_max.saturating_sub(1)),
                    );
                    return;
                };
                self.ctx.rules_mut().instance_balancer.push(BalancerRule {
                    id,
                    enabled: true,
                    matcher: Matcher::new(pat.clone()),
                    cores_per_instance: cores,
                    reserved_cores: reserved,
                    randomize: false,
                });
            }
            AdvRuleCat::InstanceLimit => {
                let Some(max) = self.adv_num.trim().parse::<u32>().ok().filter(|v| *v >= 1) else {
                    self.set_notice(
                        false,
                        tr("最大实例数请填写 ≥ 1 的整数", "Max instances must be >= 1"),
                    );
                    return;
                };
                self.ctx
                    .rules_mut()
                    .instance_limits
                    .push(InstanceLimitRule {
                        id,
                        matcher: Matcher::new(pat.clone()),
                        max_instances: max,
                        enabled: true,
                    });
            }
            AdvRuleCat::StartupBoost => {
                let Some(dur_secs) = self
                    .adv_num
                    .trim()
                    .parse::<u64>()
                    .ok()
                    .filter(|v| *v >= 1 && *v <= 86400)
                else {
                    self.set_notice(
                        false,
                        tr(
                            "加速持续时长请填写 ≥ 1 的秒数",
                            "Boost duration must be >= 1s",
                        ),
                    );
                    return;
                };
                let boost = self.startup_boost_priority();
                let disable_eco = self.adv_disable_eco;
                self.ctx.rules_mut().startup_boost.push(StartupBoostRule {
                    id,
                    enabled: true,
                    matcher: Matcher::new(pat.clone()),
                    boost,
                    duration_secs: dur_secs,
                    disable_eco,
                });
            }
            AdvRuleCat::Watchdog => {
                let metric = self.watchdog_metric();
                let max_th = if metric == WatchdogMetric::CpuPercent {
                    100
                } else {
                    u64::MAX
                };
                let Some(threshold) = self
                    .adv_num
                    .trim()
                    .parse::<u64>()
                    .ok()
                    .filter(|v| *v >= 1 && *v <= max_th)
                else {
                    self.set_notice(
                        false,
                        if metric == WatchdogMetric::CpuPercent {
                            tr("触发阈值请填写 1–100 的百分比", "Threshold must be 1–100%")
                        } else {
                            tr("触发阈值请填写 ≥ 1 的正整数", "Threshold must be >= 1")
                        },
                    );
                    return;
                };
                let Some(dur_secs) = self
                    .adv_num2
                    .trim()
                    .parse::<u64>()
                    .ok()
                    .filter(|v| *v >= 1 && *v <= 86400)
                else {
                    self.set_notice(
                        false,
                        tr("持续时长请填写 ≥ 1 的秒数", "Duration must be >= 1s"),
                    );
                    return;
                };
                let Some(undo_secs) = self
                    .adv_num3
                    .trim()
                    .parse::<u64>()
                    .ok()
                    .filter(|v| *v <= 86400)
                else {
                    self.set_notice(
                        false,
                        tr(
                            "恢复撤销时长请填写 ≥ 0 的秒数（0 表示不自动撤销）",
                            "Undo wait must be >= 0s",
                        ),
                    );
                    return;
                };
                let action = self.watchdog_action();
                self.ctx.rules_mut().watchdog.push(WatchdogRule {
                    id,
                    name: pat.clone(),
                    matcher: Matcher::new(pat.clone()),
                    metric,
                    threshold,
                    duration_secs: dur_secs,
                    action,
                    undo_after_secs: undo_secs,
                    enabled: true,
                });
            }
            AdvRuleCat::KeepRunning => {
                let cmd = self.adv_aux.trim().to_string();
                self.ctx.rules_mut().keep_running.push(KeepRunningRule {
                    id,
                    pattern: pat.clone(),
                    command_line: cmd,
                    enabled: true,
                });
            }
            AdvRuleCat::PreventSleep => {
                let disp = self.adv_keep_display;
                self.ctx.rules_mut().prevent_sleep.push(SleepRule {
                    id,
                    matcher: Matcher::new(pat.clone()),
                    display: disp,
                    enabled: true,
                });
            }
            AdvRuleCat::PowerProfile => {
                let power_guid = if self.adv_aux.trim().is_empty() {
                    "high".to_string()
                } else {
                    self.adv_aux.trim().to_string()
                };
                self.ctx.rules_mut().power_profiles.push(PowerProfileRule {
                    id,
                    matcher: Matcher::new(pat.clone()),
                    power_guid,
                    enabled: true,
                });
            }
            AdvRuleCat::DisableSmt => {
                let rb = self.ctx.rules_mut();
                if !rb.disable_smt.iter().any(|s| s.eq_ignore_ascii_case(&pat)) {
                    rb.disable_smt.push(pat.clone());
                }
            }
            AdvRuleCat::GroupExtender => {
                let rb = self.ctx.rules_mut();
                if !rb
                    .group_extender
                    .iter()
                    .any(|s| s.eq_ignore_ascii_case(&pat))
                {
                    rb.group_extender.push(pat.clone());
                }
            }
            AdvRuleCat::Disallowed => {
                self.ctx.rules_mut().disallowed.push(DisallowRule {
                    id,
                    enabled: true,
                    matcher: Matcher::new(pat.clone()),
                });
            }
            AdvRuleCat::Allowed => {
                let rb = self.ctx.rules_mut();
                if !rb.allowed.iter().any(|s| s.eq_ignore_ascii_case(&pat)) {
                    rb.allowed.push(pat.clone());
                }
            }
        }
        match self.ctx.save_rules() {
            Ok(()) => self.set_notice(true, format!("已添加 {} 规则：{pat}", self.adv_cat.label())),
            Err(e) => self.set_notice(false, e),
        }
    }

    pub(super) fn toggle_rule_enabled(&mut self, id: u64) {
        let rb = self.ctx.rules_mut();
        let mut flipped = None;
        for r in &mut rb.default_rules {
            if r.id == id {
                r.enabled = !r.enabled;
                flipped = Some(r.enabled);
            }
        }
        for r in &mut rb.disallowed {
            if r.id == id {
                r.enabled = !r.enabled;
                flipped = Some(r.enabled);
            }
        }
        for r in &mut rb.cpu_limits {
            if r.id == id {
                r.enabled = !r.enabled;
                flipped = Some(r.enabled);
            }
        }
        for r in &mut rb.hard_throttles {
            if r.id == id {
                r.enabled = !r.enabled;
                flipped = Some(r.enabled);
            }
        }
        for r in &mut rb.instance_balancer {
            if r.id == id {
                r.enabled = !r.enabled;
                flipped = Some(r.enabled);
            }
        }
        for r in &mut rb.instance_limits {
            if r.id == id {
                r.enabled = !r.enabled;
                flipped = Some(r.enabled);
            }
        }
        for r in &mut rb.startup_boost {
            if r.id == id {
                r.enabled = !r.enabled;
                flipped = Some(r.enabled);
            }
        }
        for r in &mut rb.watchdog {
            if r.id == id {
                r.enabled = !r.enabled;
                flipped = Some(r.enabled);
            }
        }
        for r in &mut rb.keep_running {
            if r.id == id {
                r.enabled = !r.enabled;
                flipped = Some(r.enabled);
            }
        }
        for r in &mut rb.prevent_sleep {
            if r.id == id {
                r.enabled = !r.enabled;
                flipped = Some(r.enabled);
            }
        }
        for r in &mut rb.power_profiles {
            if r.id == id {
                r.enabled = !r.enabled;
                flipped = Some(r.enabled);
            }
        }
        if let Some(en) = flipped {
            let _ = self.ctx.save_rules();
            self.set_notice(
                true,
                if en {
                    format!("已启用规则 #{id}")
                } else {
                    format!("已停用规则 #{id}")
                },
            );
        }
    }

    pub(super) fn delete_rule_by_id(&mut self, id: u64) {
        let rb = self.ctx.rules_mut();
        rb.default_rules.retain(|r| r.id != id);
        rb.disallowed.retain(|r| r.id != id);
        rb.cpu_limits.retain(|r| r.id != id);
        rb.hard_throttles.retain(|r| r.id != id);
        rb.instance_balancer.retain(|r| r.id != id);
        rb.instance_limits.retain(|r| r.id != id);
        rb.startup_boost.retain(|r| r.id != id);
        rb.watchdog.retain(|r| r.id != id);
        rb.keep_running.retain(|r| r.id != id);
        rb.prevent_sleep.retain(|r| r.id != id);
        rb.power_profiles.retain(|r| r.id != id);
        let _ = self.ctx.save_rules();
        self.set_notice(true, format!("已删除规则 #{id}"));
    }

    pub(super) fn delete_pattern_rule(&mut self, cat: AdvRuleCat, pat: &str) {
        let rb = self.ctx.rules_mut();
        match cat {
            AdvRuleCat::DisableSmt => rb.disable_smt.retain(|s| s != pat),
            AdvRuleCat::GroupExtender => rb.group_extender.retain(|s| s != pat),
            AdvRuleCat::Allowed => rb.allowed.retain(|s| s != pat),
            _ => {}
        }
        let _ = self.ctx.save_rules();
        self.set_notice(true, format!("已移除规则：{pat}"));
    }

    pub(super) fn adv_preview_text(&self) -> String {
        let pat = if self.adv_pattern.trim().is_empty() {
            "<进程名>"
        } else {
            self.adv_pattern.trim()
        };
        match self.adv_cat {
            AdvRuleCat::CpuLimiter => {
                let th_p = self.adv_num.trim();
                let th_s = self.adv_num2.trim();
                let lim_p = self.adv_num3.trim();
                let dur_s = self.adv_num4.trim();
                format!(
                    "当 {pat} 的 CPU ≥ {}% 持续 {} 秒时，自动限流至 {}% 持续 {} 秒",
                    if th_p.is_empty() { "?" } else { th_p },
                    if th_s.is_empty() { "?" } else { th_s },
                    if lim_p.is_empty() { "?" } else { lim_p },
                    if dur_s.is_empty() { "?" } else { dur_s },
                )
            }
            AdvRuleCat::HardThrottle => {
                let lv = ThrottleLevel::ALL
                    .get(self.adv_option)
                    .copied()
                    .unwrap_or(ThrottleLevel::Moderate);
                format!(
                    "对精确进程 {pat} 持续施加 {} CPU 硬上限",
                    i18n::throttle_label(lv)
                )
            }
            AdvRuleCat::Balancer => {
                let c = self.adv_num.trim();
                let r = self.adv_num2.trim();
                format!(
                    "多开 {pat} 时，每个实例自动分配 {} 个互补逻辑核心（系统保留 {} 核）",
                    if c.is_empty() { "?" } else { c },
                    if r.is_empty() { "0" } else { r },
                )
            }
            AdvRuleCat::InstanceLimit => {
                let n = self.adv_num.trim().parse::<u32>().unwrap_or(1).max(1);
                format!("{pat} 最多允许同时运行 {n} 个实例，超出将自动结束最新多余实例")
            }
            AdvRuleCat::StartupBoost => {
                let dur = self.adv_num.trim();
                let pri = i18n::priority_label(self.startup_boost_priority());
                let eco = if self.adv_disable_eco {
                    "并临时关闭效能模式"
                } else {
                    "（保持原效能模式）"
                };
                format!(
                    "{pat} 新启动时临时提升至「{pri}」持续 {} 秒{eco}",
                    if dur.is_empty() { "?" } else { dur }
                )
            }
            AdvRuleCat::Watchdog => {
                let metric = self.watchdog_metric();
                let unit = match metric {
                    WatchdogMetric::CpuPercent => "%",
                    WatchdogMetric::WorkingSetMb => " MB",
                    WatchdogMetric::Threads => " 个线程",
                };
                let th = self.adv_num.trim();
                let dur = self.adv_num2.trim();
                let undo = self.adv_num3.trim().parse::<u64>().unwrap_or(0);
                let act = i18n::watchdog_action_desc(&self.watchdog_action());
                let undo_txt = if undo > 0 {
                    format!("，恢复 {undo} 秒后自动撤销")
                } else {
                    "（不自动撤销）".into()
                };
                format!(
                    "{pat} {} > {}{unit} 持续 {} 秒时执行「{act}」{undo_txt}",
                    i18n::watchdog_metric_label(metric),
                    if th.is_empty() { "?" } else { th },
                    if dur.is_empty() { "?" } else { dur },
                )
            }
            AdvRuleCat::KeepRunning => {
                if self.adv_aux.trim().is_empty() {
                    format!("检测到 {pat} 未运行时自动重新启动")
                } else {
                    format!("检测到 {pat} 未运行时自动运行：{}", self.adv_aux.trim())
                }
            }
            AdvRuleCat::PreventSleep => {
                if self.adv_keep_display {
                    format!("{pat} 运行期间阻止系统睡眠并保持显示器常亮")
                } else {
                    format!("{pat} 运行期间阻止系统自动睡眠")
                }
            }
            AdvRuleCat::PowerProfile => {
                let plan = if self.adv_aux.trim().is_empty() {
                    "high"
                } else {
                    self.adv_aux.trim()
                };
                format!("{pat} 运行时切换到电源计划「{plan}」，退出后恢复原计划")
            }
            AdvRuleCat::DisableSmt => format!("为 {pat} 禁用超线程（仅保留物理核）"),
            AdvRuleCat::GroupExtender => format!("将 {pat} 的线程分布到全部处理器组"),
            AdvRuleCat::Disallowed => format!("检测到 {pat} 启动时立即结束该进程"),
            AdvRuleCat::Allowed => format!("允许 {pat} 绕过「禁止进程」拦截名单"),
        }
    }
}

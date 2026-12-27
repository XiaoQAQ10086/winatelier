//! Rules Center page — 100% parity with `crates/wa-ui/src/pages/rules.rs`.
//!
//! - Left column (`248px`): live running-process picker with filter
//! - Top right: Per-process rule configuration (Priority, Affinity, I/O, Memory, GPU,
//!   Efficiency Mode, Thread Boost, Always enforce) + Configured Process Rules list
//! - Bottom right: 3 groups × 13 categories of Advanced & Limit Rules, `?` help badges,
//!   live "添加后的效果" preview, and merged per-category rule list with enable/disable & delete
//!   (no Import/Export buttons per user requirement)

use std::collections::{HashMap, HashSet};

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use wa_core::{
    BalancerRule, CpuLimitRule, DefaultRule, DisallowRule, GpuPriority, HardThrottleRule,
    InstanceLimitRule, IoPriority, KeepRunningRule, Matcher, MemoryPriority, PowerProfileRule,
    PriorityClass, RuleValue, SleepRule, StartupBoostRule, ThrottleLevel, WatchdogAction,
    WatchdogMetric, WatchdogRule,
};

use crate::i18n::{self, tr};
use crate::icons::{Glyph, icon, sliding_segmented_toned, switch_toggle};
use crate::process_model::cached_exe_icon;
use crate::theme::{hex, pal, with_alpha};
use crate::widgets::{action_button, card, divider, help_badge, inset_card, pill, small_button};
use crate::{GAP, WinAtelierApp};

pub use super::rules_meta::{ADV_GROUPS, AdvRuleCat};

impl WinAtelierApp {
    fn adv_count_of(&self, cat: AdvRuleCat) -> usize {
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

    fn save_per_process_rules(&mut self) {
        let pat = self.proc_rule_pattern.trim().to_string();
        if pat.is_empty() {
            self.set_notice(
                false,
                tr("请先选择或输入进程名", "Enter a process name first"),
            );
            return;
        }
        let cpu_count = (self.ctx.processes().cpu_count() as usize).min(64);
        let full = if cpu_count == 0 || cpu_count >= 64 {
            u64::MAX
        } else {
            (1u64 << cpu_count) - 1
        };
        let (p_mask, e_mask, is_hybrid) = self.hybrid_cpu;
        let smt_mask = self.smt_mask;
        let aff_val = match self.proc_rule_aff_idx {
            1 => Some(full),
            2 if p_mask != 0 => Some(p_mask),
            3 if is_hybrid && e_mask != 0 => Some(e_mask),
            4 if smt_mask != 0 => Some(smt_mask),
            _ => None,
        };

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

    fn select_adv_cat(&mut self, cat: AdvRuleCat, window: &mut Window, cx: &mut Context<Self>) {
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

    fn startup_boost_priority(&self) -> PriorityClass {
        match self.adv_action_idx {
            1 => PriorityClass::High,
            2 => PriorityClass::Normal,
            _ => PriorityClass::AboveNormal,
        }
    }

    fn watchdog_metric(&self) -> WatchdogMetric {
        WatchdogMetric::ALL
            .get(self.adv_metric_idx)
            .copied()
            .unwrap_or(WatchdogMetric::CpuPercent)
    }

    fn watchdog_action(&self) -> WatchdogAction {
        match self.adv_action_idx {
            1 => WatchdogAction::Priority(PriorityClass::Idle),
            2 => WatchdogAction::Terminate,
            3 => WatchdogAction::Restart,
            _ => WatchdogAction::Priority(PriorityClass::BelowNormal),
        }
    }

    fn add_advanced_rule(&mut self) {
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

    fn toggle_rule_enabled(&mut self, id: u64) {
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

    fn delete_rule_by_id(&mut self, id: u64) {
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

    fn delete_pattern_rule(&mut self, cat: AdvRuleCat, pat: &str) {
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

    fn adv_preview_text(&self) -> String {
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

    pub fn render_rules_page(&self, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let rb = self.ctx.rules();
        let total = rb.total_count();
        let track_off = if p.dark { p.surface_3 } else { hex(0xadbdd2) };

        let header = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(tr("规则中心", "Rule Centre")),
                    )
                    .child(pill(
                        if i18n::is_english() {
                            format!("{total} rules")
                        } else {
                            format!("{total} 条规则")
                        },
                        p.accent,
                        p.accent_tint,
                    )),
            )
            .child(div().text_size(px(12.5)).text_color(p.muted).child(tr(
                "规则保存于 data\\rules.json，存在生效规则时后台自动监听并应用",
                "Saved to data\\rules.json; applied automatically while active rules exist",
            )));

        // Collect real .exe paths for running processes + unified list of ALL advanced rules
        let mut exe_paths: HashMap<String, String> = HashMap::new();
        for r in self.ctx.processes().rows() {
            if r.key.pid > 4
                && let Some(ref pt) = r.path
                && !pt.is_empty()
            {
                exe_paths
                    .entry(r.name.to_lowercase())
                    .or_insert_with(|| pt.clone());
            }
        }

        struct AdvRuleRow {
            cat: AdvRuleCat,
            pattern: String,
            summary: String,
            id: Option<u64>,
            enabled: bool,
        }
        let mut all_adv_rules: Vec<AdvRuleRow> = Vec::new();
        for r in &rb.cpu_limits {
            all_adv_rules.push(AdvRuleRow {
                cat: AdvRuleCat::CpuLimiter,
                pattern: r.matcher.pattern.clone(),
                summary: format!(
                    "CPU ≥ {:.0}% 持续 {}s → 限流 {:.0}% ({}s)",
                    r.threshold_pct, r.threshold_secs, r.limit_percent, r.duration_secs
                ),
                id: Some(r.id),
                enabled: r.enabled,
            });
        }
        for r in &rb.hard_throttles {
            all_adv_rules.push(AdvRuleRow {
                cat: AdvRuleCat::HardThrottle,
                pattern: r.name.clone(),
                summary: format!("硬上限：{}", i18n::throttle_label(r.level)),
                id: Some(r.id),
                enabled: r.enabled,
            });
        }
        for r in &rb.instance_balancer {
            all_adv_rules.push(AdvRuleRow {
                cat: AdvRuleCat::Balancer,
                pattern: r.matcher.pattern.clone(),
                summary: format!(
                    "每实例 {} 核 · 保留 {} 核",
                    r.cores_per_instance, r.reserved_cores
                ),
                id: Some(r.id),
                enabled: r.enabled,
            });
        }
        for r in &rb.instance_limits {
            all_adv_rules.push(AdvRuleRow {
                cat: AdvRuleCat::InstanceLimit,
                pattern: r.matcher.pattern.clone(),
                summary: format!("最大同时实例数：{}", r.max_instances),
                id: Some(r.id),
                enabled: r.enabled,
            });
        }
        for r in &rb.startup_boost {
            all_adv_rules.push(AdvRuleRow {
                cat: AdvRuleCat::StartupBoost,
                pattern: r.matcher.pattern.clone(),
                summary: format!(
                    "启动提升至 {}（{}s）",
                    i18n::priority_label(r.boost),
                    r.duration_secs
                ),
                id: Some(r.id),
                enabled: r.enabled,
            });
        }
        for r in &rb.watchdog {
            all_adv_rules.push(AdvRuleRow {
                cat: AdvRuleCat::Watchdog,
                pattern: r.matcher.pattern.clone(),
                summary: format!(
                    "{} > {} ({}s) → {}",
                    i18n::watchdog_metric_label(r.metric),
                    r.threshold,
                    r.duration_secs,
                    i18n::watchdog_action_desc(&r.action)
                ),
                id: Some(r.id),
                enabled: r.enabled,
            });
        }
        for r in &rb.keep_running {
            all_adv_rules.push(AdvRuleRow {
                cat: AdvRuleCat::KeepRunning,
                pattern: r.pattern.clone(),
                summary: if r.command_line.is_empty() {
                    "未运行时自动重启".into()
                } else {
                    r.command_line.clone()
                },
                id: Some(r.id),
                enabled: r.enabled,
            });
        }
        for r in &rb.prevent_sleep {
            all_adv_rules.push(AdvRuleRow {
                cat: AdvRuleCat::PreventSleep,
                pattern: r.matcher.pattern.clone(),
                summary: if r.display {
                    "阻止睡眠 + 保持亮屏".into()
                } else {
                    "阻止系统自动睡眠".into()
                },
                id: Some(r.id),
                enabled: r.enabled,
            });
        }
        for r in &rb.power_profiles {
            all_adv_rules.push(AdvRuleRow {
                cat: AdvRuleCat::PowerProfile,
                pattern: r.matcher.pattern.clone(),
                summary: format!("电源计划：{}", r.power_guid),
                id: Some(r.id),
                enabled: r.enabled,
            });
        }
        for s in &rb.disable_smt {
            all_adv_rules.push(AdvRuleRow {
                cat: AdvRuleCat::DisableSmt,
                pattern: s.clone(),
                summary: "仅保留物理核心（禁用超线程）".into(),
                id: None,
                enabled: true,
            });
        }
        for s in &rb.group_extender {
            all_adv_rules.push(AdvRuleRow {
                cat: AdvRuleCat::GroupExtender,
                pattern: s.clone(),
                summary: "分布线程至全部处理器组".into(),
                id: None,
                enabled: true,
            });
        }
        for r in &rb.disallowed {
            all_adv_rules.push(AdvRuleRow {
                cat: AdvRuleCat::Disallowed,
                pattern: r.matcher.pattern.clone(),
                summary: "命中即结束进程".into(),
                id: Some(r.id),
                enabled: r.enabled,
            });
        }
        for s in &rb.allowed {
            all_adv_rules.push(AdvRuleRow {
                cat: AdvRuleCat::Allowed,
                pattern: s.clone(),
                summary: "禁止进程放行例外".into(),
                id: None,
                enabled: true,
            });
        }

        // Count rules per process pattern (basic + advanced) so left picker surfaces ruled processes first
        let mut rule_counts: HashMap<String, usize> = HashMap::new();
        let mut ruled_display_names: HashMap<String, String> = HashMap::new();
        for r in &rb.default_rules {
            let k = r.matcher.pattern.to_lowercase();
            *rule_counts.entry(k.clone()).or_insert(0) += 1;
            ruled_display_names
                .entry(k)
                .or_insert_with(|| r.matcher.pattern.clone());
        }
        for r in &all_adv_rules {
            let k = r.pattern.to_lowercase();
            *rule_counts.entry(k.clone()).or_insert(0) += 1;
            ruled_display_names
                .entry(k)
                .or_insert_with(|| r.pattern.clone());
        }

        let q = self.proc_rule_filter.trim().to_lowercase();
        let mut ruled_procs: Vec<(String, usize, bool)> = ruled_display_names
            .into_iter()
            .filter(|(k, _)| q.is_empty() || k.contains(&q))
            .map(|(k, name)| {
                let cnt = rule_counts.get(&k).copied().unwrap_or(0);
                let running = exe_paths.contains_key(&k);
                (name, cnt, running)
            })
            .collect();
        ruled_procs.sort_by_key(|(n, _, _)| n.to_lowercase());

        let mut seen: HashSet<String> = ruled_procs
            .iter()
            .map(|(n, _, _)| n.to_lowercase())
            .collect();
        let mut running_procs: Vec<String> = self
            .ctx
            .processes()
            .rows()
            .iter()
            .filter_map(|r| {
                let lower = r.name.to_lowercase();
                if r.key.pid <= 4 || !seen.insert(lower.clone()) {
                    return None;
                }
                if !q.is_empty() && !lower.contains(&q) {
                    return None;
                }
                Some(r.name.clone())
            })
            .collect();
        running_procs.sort_by_key(|n| n.to_lowercase());
        running_procs.truncate(120);

        let hover_bg = if p.dark { p.surface_2 } else { hex(0xf4f4f8) };
        let render_proc_icon = |name: &str| -> AnyElement {
            let lower = name.to_lowercase();
            if let Some(pt) = exe_paths.get(&lower)
                && let Some(ri) = cached_exe_icon(pt, 16)
            {
                return img(ri)
                    .w(px(16.))
                    .h(px(16.))
                    .rounded(px(3.))
                    .flex_shrink_0()
                    .into_any_element();
            }
            div()
                .w(px(16.))
                .h(px(16.))
                .rounded(px(4.))
                .bg(p.surface_2)
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .child(icon(Glyph::Process, 11.0, p.muted))
                .into_any_element()
        };

        let mut proc_list = div().w_full().flex().flex_col().gap(px(2.));
        if !ruled_procs.is_empty() {
            proc_list = proc_list.child(
                div()
                    .px(px(8.))
                    .py(px(4.))
                    .text_size(px(11.5))
                    .font_semibold()
                    .text_color(p.accent)
                    .child(format!(
                        "{} ({})",
                        tr("已配置规则的进程", "Configured Processes"),
                        ruled_procs.len()
                    )),
            );
            for (idx, (name, cnt, _running)) in ruled_procs.into_iter().enumerate() {
                let active = self.proc_rule_pattern.eq_ignore_ascii_case(&name);
                let n_click = name.clone();
                let ic = render_proc_icon(&name);
                proc_list = proc_list.child(
                    div()
                        .id(ElementId::Name(format!("rule-cfg-pick-{idx}").into()))
                        .w_full()
                        .h(px(30.))
                        .px(px(8.))
                        .rounded(px(7.))
                        .bg(if active {
                            p.accent_tint
                        } else {
                            with_alpha(p.surface, 0.0)
                        })
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(7.))
                        .cursor_pointer()
                        .when(!active, |el| el.hover(move |s| s.bg(hover_bg)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.proc_rule_pattern = n_click.clone();
                            this.proc_rule_pat_input
                                .update(cx, |s, cx| s.set_value(n_click.clone(), window, cx));
                            this.adv_pattern = n_click.clone();
                            this.adv_pattern_input
                                .update(cx, |s, cx| s.set_value(n_click.clone(), window, cx));
                            cx.notify();
                        }))
                        .child(ic)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(12.5))
                                .font_semibold()
                                .text_color(if active { p.accent } else { p.fg })
                                .truncate()
                                .child(name),
                        )
                        .child(pill(format!("{cnt}"), p.accent, p.accent_tint)),
                );
            }
            proc_list = proc_list.child(div().py(px(4.)).child(divider()));
        }

        proc_list = proc_list.child(
            div()
                .px(px(8.))
                .py(px(4.))
                .text_size(px(11.5))
                .font_semibold()
                .text_color(p.muted)
                .child(format!(
                    "{} ({})",
                    tr("运行中进程", "Running Processes"),
                    running_procs.len()
                )),
        );
        for (idx, name) in running_procs.into_iter().enumerate() {
            let active = self.proc_rule_pattern.eq_ignore_ascii_case(&name);
            let n_click = name.clone();
            let ic = render_proc_icon(&name);
            proc_list = proc_list.child(
                div()
                    .id(ElementId::Name(format!("rule-pick-{idx}").into()))
                    .w_full()
                    .h(px(30.))
                    .px(px(8.))
                    .rounded(px(7.))
                    .bg(if active {
                        p.accent_tint
                    } else {
                        with_alpha(p.surface, 0.0)
                    })
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(7.))
                    .cursor_pointer()
                    .when(!active, |el| el.hover(move |s| s.bg(hover_bg)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.proc_rule_pattern = n_click.clone();
                        this.proc_rule_pat_input
                            .update(cx, |s, cx| s.set_value(n_click.clone(), window, cx));
                        this.adv_pattern = n_click.clone();
                        this.adv_pattern_input
                            .update(cx, |s, cx| s.set_value(n_click.clone(), window, cx));
                        cx.notify();
                    }))
                    .child(ic)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.5))
                            .when(active, |el| el.font_semibold())
                            .text_color(if active { p.accent } else { p.body })
                            .truncate()
                            .child(name),
                    ),
            );
        }

        let picker_card = card()
            .w(px(264.))
            .h_full()
            .p(px(12.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(13.))
                    .font_semibold()
                    .text_color(p.fg)
                    .child(tr("进程与规则定位", "Processes & Ruled Items")),
            )
            .child(Input::new(&self.proc_rule_filter_input))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .overflow_y_scrollbar()
                    .pr(px(14.))
                    .child(proc_list),
            );

        // Right top: Per-process rule config card
        let mut pri_items = vec![(tr("不修改", "Keep").to_string(), true)];
        for c in PriorityClass::ALL {
            pri_items.push((i18n::priority_label(c).to_string(), true));
        }
        let pri_idx = self
            .proc_rule_priority
            .and_then(|c| {
                PriorityClass::ALL
                    .iter()
                    .position(|&x| x == c)
                    .map(|i| i + 1)
            })
            .unwrap_or(0);

        let (_, _, is_hybrid) = self.hybrid_cpu;
        let aff_items = vec![
            (tr("不修改", "Keep").into(), true),
            (tr("全部核心", "All").into(), true),
            (tr("仅大核心", "P-Cores").into(), self.hybrid_cpu.0 != 0),
            (
                tr("仅小核心", "E-Cores").into(),
                is_hybrid && self.hybrid_cpu.1 != 0,
            ),
            (tr("关超线程", "No SMT").into(), self.smt_mask != 0),
        ];

        let mut io_items = vec![(tr("不修改", "Keep").to_string(), true)];
        for v in IoPriority::ALL {
            io_items.push((i18n::io_label(v).to_string(), true));
        }
        let io_idx = self
            .proc_rule_io
            .and_then(|v| IoPriority::ALL.iter().position(|&x| x == v).map(|i| i + 1))
            .unwrap_or(0);

        let mut mem_items = vec![(tr("不修改", "Keep").to_string(), true)];
        for v in MemoryPriority::ALL {
            mem_items.push((i18n::mem_label(v).to_string(), true));
        }
        let mem_idx = self
            .proc_rule_mem
            .and_then(|v| {
                MemoryPriority::ALL
                    .iter()
                    .position(|&x| x == v)
                    .map(|i| i + 1)
            })
            .unwrap_or(0);

        let mut gpu_items = vec![(tr("不修改", "Keep").to_string(), true)];
        for v in GpuPriority::ALL {
            gpu_items.push((i18n::gpu_label(v).to_string(), true));
        }
        let gpu_idx = self
            .proc_rule_gpu
            .and_then(|v| GpuPriority::ALL.iter().position(|&x| x == v).map(|i| i + 1))
            .unwrap_or(0);

        let eco_idx = match self.proc_rule_eco {
            None => 0,
            Some(true) => 1,
            Some(false) => 2,
        };
        let boost_idx = match self.proc_rule_boost {
            None => 0,
            Some(false) => 1,
            Some(true) => 2,
        };

        let save_proc_btn = action_button(
            "rule-save-proc",
            tr("保存进程规则", "Save Process Rules"),
            None,
            true,
            Some({
                let entity = cx.entity();
                move |_w: &mut Window, cx: &mut App| {
                    entity.update(cx, |this, cx| {
                        this.save_per_process_rules();
                        cx.notify();
                    });
                }
            }),
        );

        let per_proc_card = card()
            .w_full()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(tr("进程规则配置", "Per-Process Rule Config")),
                    )
                    .child(save_proc_btn),
            )
            .child(Input::new(&self.proc_rule_pat_input))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_semibold()
                            .text_color(p.muted)
                            .child(tr("CPU 优先级（含实时）", "CPU Priority")),
                    )
                    .child(sliding_segmented_toned(
                        "rule-pri-seg",
                        pri_items,
                        Some(pri_idx),
                        Some(6),
                        28.0,
                        cx.listener(|this, idx: &usize, _, cx| {
                            this.proc_rule_priority = if *idx == 0 {
                                None
                            } else {
                                PriorityClass::ALL.get(*idx - 1).copied()
                            };
                            cx.notify();
                        }),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_semibold()
                            .text_color(p.muted)
                            .child(tr("CPU 亲和性", "CPU Affinity")),
                    )
                    .child(sliding_segmented_toned(
                        "rule-aff-seg",
                        aff_items,
                        Some(self.proc_rule_aff_idx),
                        None,
                        28.0,
                        cx.listener(|this, idx: &usize, _, cx| {
                            this.proc_rule_aff_idx = *idx;
                            cx.notify();
                        }),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_semibold()
                            .text_color(p.muted)
                            .child(tr("I/O 优先级", "I/O Priority")),
                    )
                    .child(sliding_segmented_toned(
                        "rule-io-seg",
                        io_items,
                        Some(io_idx),
                        None,
                        28.0,
                        cx.listener(|this, idx: &usize, _, cx| {
                            this.proc_rule_io = if *idx == 0 {
                                None
                            } else {
                                IoPriority::ALL.get(*idx - 1).copied()
                            };
                            cx.notify();
                        }),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_semibold()
                            .text_color(p.muted)
                            .child(tr("内存优先级", "Memory Priority")),
                    )
                    .child(sliding_segmented_toned(
                        "rule-mem-seg",
                        mem_items,
                        Some(mem_idx),
                        None,
                        28.0,
                        cx.listener(|this, idx: &usize, _, cx| {
                            this.proc_rule_mem = if *idx == 0 {
                                None
                            } else {
                                MemoryPriority::ALL.get(*idx - 1).copied()
                            };
                            cx.notify();
                        }),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_semibold()
                            .text_color(p.muted)
                            .child(tr("GPU 优先级", "GPU Priority")),
                    )
                    .child(sliding_segmented_toned(
                        "rule-gpu-seg",
                        gpu_items,
                        Some(gpu_idx),
                        None,
                        28.0,
                        cx.listener(|this, idx: &usize, _, cx| {
                            this.proc_rule_gpu = if *idx == 0 {
                                None
                            } else {
                                GpuPriority::ALL.get(*idx - 1).copied()
                            };
                            cx.notify();
                        }),
                    )),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_semibold()
                                    .text_color(p.muted)
                                    .child(tr("效能模式", "Efficiency Mode")),
                            )
                            .child(sliding_segmented_toned(
                                "rule-eco-seg",
                                vec![
                                    (tr("不修改", "Keep").into(), true),
                                    (tr("开启", "On").into(), true),
                                    (tr("关闭", "Off").into(), true),
                                ],
                                Some(eco_idx),
                                None,
                                28.0,
                                cx.listener(|this, idx: &usize, _, cx| {
                                    this.proc_rule_eco = match *idx {
                                        1 => Some(true),
                                        2 => Some(false),
                                        _ => None,
                                    };
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_semibold()
                                    .text_color(p.muted)
                                    .child(tr("线程动态提升", "Thread Boost")),
                            )
                            .child(sliding_segmented_toned(
                                "rule-boost-seg",
                                vec![
                                    (tr("不修改", "Keep").into(), true),
                                    (tr("允许", "Allow").into(), true),
                                    (tr("禁用", "Disable").into(), true),
                                ],
                                Some(boost_idx),
                                None,
                                28.0,
                                cx.listener(|this, idx: &usize, _, cx| {
                                    this.proc_rule_boost = match *idx {
                                        1 => Some(false),
                                        2 => Some(true),
                                        _ => None,
                                    };
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(div().text_size(px(13.)).text_color(p.body).child(tr(
                        "持续维持（Always：被程序改回后自动恢复）",
                        "Always enforce (re-apply if modified)",
                    )))
                    .child(switch_toggle(
                        "rule-sw-always",
                        self.proc_rule_always,
                        p.accent,
                        track_off,
                        Some({
                            let entity = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                entity.update(cx, |this, cx| {
                                    this.proc_rule_always = !this.proc_rule_always;
                                    cx.notify();
                                });
                            }
                        }),
                    )),
            );

        // Configured default rules list card
        let mut def_list = div().w_full().flex().flex_col().gap(px(6.));
        if rb.default_rules.is_empty() {
            def_list = def_list.child(
                div()
                    .text_size(px(12.5))
                    .text_color(p.muted)
                    .child(tr("暂无已配置的进程基础规则", "No per-process rules yet")),
            );
        } else {
            for r in &rb.default_rules {
                let rid = r.id;
                let en = r.enabled;
                def_list = def_list.child(
                    inset_card()
                        .w_full()
                        .px(px(12.))
                        .py(px(8.))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_semibold()
                                        .text_color(if en { p.fg } else { p.muted })
                                        .child(r.matcher.pattern.clone()),
                                )
                                .child(pill(
                                    i18n::rule_value_desc(&r.value),
                                    if en { p.accent } else { p.muted },
                                    if en { p.accent_tint } else { p.surface },
                                )),
                        )
                        .child(switch_toggle(
                            ElementId::Name(format!("rule-en-{rid}").into()),
                            en,
                            p.accent,
                            track_off,
                            Some({
                                let entity = cx.entity();
                                move |_w: &mut Window, cx: &mut App| {
                                    entity.update(cx, |this, cx| {
                                        this.toggle_rule_enabled(rid);
                                        cx.notify();
                                    });
                                }
                            }),
                        ))
                        .child(small_button(
                            ElementId::Name(format!("rule-del-{rid}").into()),
                            tr("删除", "Delete"),
                            64.0,
                            Some({
                                let entity = cx.entity();
                                move |_w: &mut Window, cx: &mut App| {
                                    entity.update(cx, |this, cx| {
                                        this.delete_rule_by_id(rid);
                                        cx.notify();
                                    });
                                }
                            }),
                        )),
                );
            }
        }
        let configured_card = card()
            .w_full()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .text_size(px(15.))
                    .font_semibold()
                    .text_color(p.fg)
                    .child(format!(
                        "{} ({})",
                        tr("已配置进程规则", "Configured Process Rules"),
                        rb.default_rules.len()
                    )),
            )
            .child(def_list);

        // Bottom: Advanced & Limit Rules (3 groups × 13 categories + merged list)
        let active_grp = ADV_GROUPS
            .iter()
            .position(|g| g.cats.contains(&self.adv_cat))
            .unwrap_or(0);
        let grp_items: Vec<(String, bool)> = ADV_GROUPS
            .iter()
            .map(|g| {
                let c: usize = g.cats.iter().map(|&cat| self.adv_count_of(cat)).sum();
                let title = if i18n::is_english() { g.en } else { g.zh };
                let lbl = if c > 0 {
                    format!("{title} ({c})")
                } else {
                    title.to_string()
                };
                (lbl, true)
            })
            .collect();
        let grp_tabs = sliding_segmented_toned(
            "adv-grp-tabs",
            grp_items,
            Some(active_grp),
            None,
            30.0,
            cx.listener(|this, idx: &usize, window, cx| {
                if let Some(g) = ADV_GROUPS.get(*idx) {
                    this.select_adv_cat(g.cats[0], window, cx);
                    cx.notify();
                }
            }),
        );

        let mut cat_grid = div().w_full().flex().flex_col().gap(px(6.));
        for chunk in ADV_GROUPS[active_grp].cats.chunks(2) {
            let mut r = div().w_full().flex().flex_row().gap(px(6.));
            for &cat in chunk {
                let sel = cat == self.adv_cat;
                let cnt = self.adv_count_of(cat);
                let lbl = if cnt > 0 {
                    format!("{} ({cnt})", cat.label())
                } else {
                    cat.label().to_string()
                };
                let bg = if sel { p.accent } else { p.surface_2 };
                let fg = if sel { p.on_accent } else { p.fg };
                let sub = if sel {
                    with_alpha(p.on_accent, 0.85)
                } else {
                    p.muted
                };
                r = r.child(
                    div()
                        .id(ElementId::Name(format!("adv-cat-{cat:?}").into()))
                        .flex_1()
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(px(10.))
                        .bg(bg)
                        .border_1()
                        .border_color(if sel { p.accent } else { p.border })
                        .cursor_pointer()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.select_adv_cat(cat, window, cx);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_semibold()
                                .text_color(fg)
                                .child(lbl),
                        )
                        .child(div().text_size(px(11.5)).text_color(sub).child(cat.short())),
                );
            }
            if chunk.len() == 1 {
                r = r.child(div().flex_1());
            }
            cat_grid = cat_grid.child(r);
        }

        // Per-category existing rules list (reuses unified `all_adv_rules` — zero duplication)
        let mut cur_rows = div().w_full().flex().flex_col().gap(px(6.));
        let cat_rules: Vec<&AdvRuleRow> = all_adv_rules
            .iter()
            .filter(|r| r.cat == self.adv_cat)
            .collect();
        let cur_cat_count = cat_rules.len();
        if cur_cat_count == 0 {
            cur_rows = cur_rows.child(
                div()
                    .text_size(px(12.5))
                    .text_color(p.muted)
                    .child(tr("本类暂无规则", "No rules in this category")),
            );
        } else {
            for (i, r) in cat_rules.into_iter().enumerate() {
                let ic = render_proc_icon(&r.pattern);
                let mut row_el = inset_card()
                    .w_full()
                    .px(px(12.))
                    .py(px(8.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.))
                    .child(ic)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_semibold()
                                    .text_color(if r.enabled { p.fg } else { p.muted })
                                    .truncate()
                                    .child(r.pattern.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(p.muted)
                                    .truncate()
                                    .child(r.summary.clone()),
                            ),
                    );
                if let Some(rid) = r.id {
                    row_el = row_el
                        .child(switch_toggle(
                            ElementId::Name(format!("adv-en-{rid}").into()),
                            r.enabled,
                            p.accent,
                            track_off,
                            Some({
                                let entity = cx.entity();
                                move |_w: &mut Window, cx: &mut App| {
                                    entity.update(cx, |this, cx| {
                                        this.toggle_rule_enabled(rid);
                                        cx.notify();
                                    });
                                }
                            }),
                        ))
                        .child(small_button(
                            ElementId::Name(format!("adv-del-{rid}").into()),
                            tr("删除", "Delete"),
                            64.0,
                            Some({
                                let entity = cx.entity();
                                move |_w: &mut Window, cx: &mut App| {
                                    entity.update(cx, |this, cx| {
                                        this.delete_rule_by_id(rid);
                                        cx.notify();
                                    });
                                }
                            }),
                        ));
                } else {
                    let pat_del = r.pattern.clone();
                    let cat_del = r.cat;
                    row_el = row_el.child(small_button(
                        ElementId::Name(format!("adv-pdel-{cat_del:?}-{i}").into()),
                        tr("删除", "Delete"),
                        64.0,
                        Some({
                            let entity = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                entity.update(cx, |this, cx| {
                                    this.delete_pattern_rule(cat_del, &pat_del);
                                    cx.notify();
                                });
                            }
                        }),
                    ));
                }
                cur_rows = cur_rows.child(row_el);
            }
        }

        let add_adv_btn = action_button(
            "adv-add-rule",
            format!("添加{}规则", self.adv_cat.label()),
            None,
            true,
            Some({
                let entity = cx.entity();
                move |_w: &mut Window, cx: &mut App| {
                    entity.update(cx, |this, cx| {
                        this.add_advanced_rule();
                        cx.notify();
                    });
                }
            }),
        );

        let mut adv_card = card()
            .w_full()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(tr("高级与限制规则", "Advanced Rules")),
                    )
                    .child(help_badge(
                        "tip-adv-main",
                        tr("高级与限制规则说明", "About Advanced Rules"),
                        tr(
                            "每条高级规则 = 进程匹配模式 + 一种自动动作，由后台引擎持续执行。支持 * 通配符，如 notepad.exe、*chrome*。",
                            "Each advanced rule pairs a process pattern with an automatic background engine action.",
                        ),
                    ))
                    .child(div().flex_1())
                    .child(pill(format!("共 {total} 条"), p.body, p.surface_2)),
            )
            .child(grp_tabs)
            .child(cat_grid)
            .child(divider())
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(self.adv_cat.label()),
                    )
                    .child(help_badge(
                        "tip-adv-cat",
                        self.adv_cat.label(),
                        self.adv_cat.help(),
                    )),
            )
            .child(Input::new(&self.adv_pattern_input));

        if matches!(
            self.adv_cat,
            AdvRuleCat::KeepRunning | AdvRuleCat::PowerProfile
        ) {
            adv_card = adv_card.child(Input::new(&self.adv_aux_input));
        }
        let num_field = |lbl: &'static str,
                         input: &Entity<gpui_kit::component::input::InputState>,
                         unit: &'static str| {
            div()
                .flex_1()
                .min_w(px(140.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_semibold()
                        .text_color(p.muted)
                        .child(lbl),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.))
                        .child(div().flex_1().child(Input::new(input)))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(p.muted)
                                .flex_shrink_0()
                                .child(unit),
                        ),
                )
        };

        if self.adv_cat == AdvRuleCat::CpuLimiter {
            adv_card = adv_card
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(px(10.))
                        .child(num_field(
                            tr("触发 CPU 阈值", "Trigger CPU %"),
                            &self.adv_num_input,
                            "%",
                        ))
                        .child(num_field(
                            tr("触发持续时长", "Trigger Duration"),
                            &self.adv_num2_input,
                            tr("秒", "s"),
                        )),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(px(10.))
                        .child(num_field(
                            tr("限流后 CPU 上限", "CPU Cap %"),
                            &self.adv_num3_input,
                            "%",
                        ))
                        .child(num_field(
                            tr("限流持续时长", "Cap Duration"),
                            &self.adv_num4_input,
                            tr("秒", "s"),
                        )),
                );
        }
        if self.adv_cat == AdvRuleCat::Balancer {
            adv_card = adv_card.child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(10.))
                    .child(num_field(
                        tr("每实例分配核数", "Cores / Instance"),
                        &self.adv_num_input,
                        tr("核", "cores"),
                    ))
                    .child(num_field(
                        tr("系统保留核数", "Reserved Cores"),
                        &self.adv_num2_input,
                        tr("核", "cores"),
                    )),
            );
        }
        if self.adv_cat == AdvRuleCat::StartupBoost {
            adv_card = adv_card
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_semibold()
                                .text_color(p.muted)
                                .child(tr("启动时临时提升至优先级", "Boost Target Priority")),
                        )
                        .child(sliding_segmented_toned(
                            "adv-boost-pri",
                            vec![
                                (tr("高于正常", "Above Normal").into(), true),
                                (tr("高", "High").into(), true),
                                (tr("正常", "Normal").into(), true),
                            ],
                            Some(self.adv_action_idx.min(2)),
                            None,
                            28.0,
                            cx.listener(|this, idx: &usize, _, cx| {
                                this.adv_action_idx = *idx;
                                cx.notify();
                            }),
                        )),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_end()
                        .gap(px(12.))
                        .child(num_field(
                            tr("加速持续时长", "Boost Duration"),
                            &self.adv_num_input,
                            tr("秒", "s"),
                        ))
                        .child(
                            div()
                                .flex_1()
                                .h(px(34.))
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(div().text_size(px(12.5)).text_color(p.body).child(tr(
                                    "加速期间关闭效能模式",
                                    "Disable EcoQoS during boost",
                                )))
                                .child(switch_toggle(
                                    "adv-sw-boost-eco",
                                    self.adv_disable_eco,
                                    p.accent,
                                    track_off,
                                    Some({
                                        let entity = cx.entity();
                                        move |_w: &mut Window, cx: &mut App| {
                                            entity.update(cx, |this, cx| {
                                                this.adv_disable_eco = !this.adv_disable_eco;
                                                cx.notify();
                                            });
                                        }
                                    }),
                                )),
                        ),
                );
        }
        if self.adv_cat == AdvRuleCat::Watchdog {
            let m_unit = match self.watchdog_metric() {
                WatchdogMetric::CpuPercent => "%",
                WatchdogMetric::WorkingSetMb => "MB",
                WatchdogMetric::Threads => tr("个", "thr"),
            };
            adv_card = adv_card
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_semibold()
                                .text_color(p.muted)
                                .child(tr("监控指标", "Monitored Metric")),
                        )
                        .child(sliding_segmented_toned(
                            "adv-wd-metric",
                            WatchdogMetric::ALL
                                .iter()
                                .map(|&m| (i18n::watchdog_metric_label(m).to_string(), true))
                                .collect(),
                            Some(self.adv_metric_idx.min(2)),
                            None,
                            28.0,
                            cx.listener(|this, idx: &usize, _, cx| {
                                this.adv_metric_idx = *idx;
                                cx.notify();
                            }),
                        )),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(px(10.))
                        .child(num_field(
                            tr("触发阈值", "Threshold"),
                            &self.adv_num_input,
                            m_unit,
                        ))
                        .child(num_field(
                            tr("持续超过时长", "Sustained For"),
                            &self.adv_num2_input,
                            tr("秒", "s"),
                        ))
                        .child(num_field(
                            tr("恢复后撤销（0=不撤销）", "Undo Wait (0=never)"),
                            &self.adv_num3_input,
                            tr("秒", "s"),
                        )),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_semibold()
                                .text_color(p.muted)
                                .child(tr("触发后执行动作", "Action on Trigger")),
                        )
                        .child(sliding_segmented_toned(
                            "adv-wd-action",
                            vec![
                                (tr("降为低于正常", "Below Normal").into(), true),
                                (tr("降为空闲", "Idle").into(), true),
                                (tr("结束进程", "Terminate").into(), true),
                                (tr("重启进程", "Restart").into(), true),
                            ],
                            Some(self.adv_action_idx.min(3)),
                            Some(2),
                            28.0,
                            cx.listener(|this, idx: &usize, _, cx| {
                                this.adv_action_idx = *idx;
                                cx.notify();
                            }),
                        )),
                );
        }
        if self.adv_cat == AdvRuleCat::InstanceLimit {
            adv_card = adv_card.child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.))
                    .child(num_field(
                        tr("最大同时实例数", "Max Concurrent Instances"),
                        &self.adv_num_input,
                        tr("个", "max"),
                    )),
            );
        }
        if self.adv_cat == AdvRuleCat::HardThrottle {
            adv_card = adv_card.child(sliding_segmented_toned(
                "adv-throttle-seg",
                ThrottleLevel::ALL
                    .iter()
                    .map(|&l| (i18n::throttle_label(l).to_string(), true))
                    .collect(),
                Some(self.adv_option),
                None,
                28.0,
                cx.listener(|this, idx: &usize, _, cx| {
                    this.adv_option = *idx;
                    cx.notify();
                }),
            ));
        }
        if self.adv_cat == AdvRuleCat::PreventSleep {
            adv_card = adv_card.child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(p.body)
                            .child(tr("同时保持显示器常亮", "Keep display awake as well")),
                    )
                    .child(switch_toggle(
                        "adv-sw-disp",
                        self.adv_keep_display,
                        p.accent,
                        track_off,
                        Some({
                            let entity = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                entity.update(cx, |this, cx| {
                                    this.adv_keep_display = !this.adv_keep_display;
                                    cx.notify();
                                });
                            }
                        }),
                    )),
            );
        }

        adv_card = adv_card
            .child(
                inset_card()
                    .w_full()
                    .p(px(10.))
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_semibold()
                            .text_color(p.muted)
                            .child(tr("添加后的效果", "Result after adding")),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(p.body)
                            .child(self.adv_preview_text()),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .justify_end()
                    .child(add_adv_btn),
            )
            .child(divider())
            .child(
                div()
                    .text_size(px(13.))
                    .font_semibold()
                    .text_color(p.fg)
                    .child(format!(
                        "{} ({cur_cat_count})",
                        tr("本类现有规则", "Rules in this category")
                    )),
            )
            .child(cur_rows);

        // Unified overview of ALL configured advanced rules across all 13 categories
        let sel_pat = self.proc_rule_pattern.trim().to_lowercase();
        let filtered_adv: Vec<&AdvRuleRow> = all_adv_rules
            .iter()
            .filter(|r| {
                !self.adv_overview_only_selected
                    || sel_pat.is_empty()
                    || r.pattern.to_lowercase().contains(&sel_pat)
                    || sel_pat.contains(&r.pattern.to_lowercase())
            })
            .collect();
        let mut ov_list = div().w_full().flex().flex_col().gap(px(6.));
        if filtered_adv.is_empty() {
            ov_list = ov_list.child(div().text_size(px(12.5)).text_color(p.muted).child(
                if self.adv_overview_only_selected && !sel_pat.is_empty() {
                    tr(
                        "当前选中的进程尚未配置高级规则",
                        "No advanced rules for the selected process",
                    )
                } else {
                    tr("暂无已配置的高级规则", "No advanced rules configured yet")
                },
            ));
        } else {
            for (idx, r) in filtered_adv.into_iter().enumerate() {
                let ic = render_proc_icon(&r.pattern);
                let pat_jump = r.pattern.clone();
                let cat_jump = r.cat;
                let en = r.enabled;
                let mut row_el = inset_card()
                    .w_full()
                    .px(px(12.))
                    .py(px(8.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .id(ElementId::Name(format!("adv-ov-jump-{idx}").into()))
                            .flex_1()
                            .min_w_0()
                            .cursor_pointer()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.proc_rule_pattern = pat_jump.clone();
                                this.proc_rule_pat_input
                                    .update(cx, |s, cx| s.set_value(pat_jump.clone(), window, cx));
                                this.adv_pattern = pat_jump.clone();
                                this.adv_pattern_input
                                    .update(cx, |s, cx| s.set_value(pat_jump.clone(), window, cx));
                                this.select_adv_cat(cat_jump, window, cx);
                                cx.notify();
                            }))
                            .child(ic)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(
                                                div()
                                                    .text_size(px(13.))
                                                    .font_semibold()
                                                    .text_color(if en { p.fg } else { p.muted })
                                                    .truncate()
                                                    .child(r.pattern.clone()),
                                            )
                                            .child(pill(
                                                r.cat.label(),
                                                if en { p.accent } else { p.muted },
                                                if en { p.accent_tint } else { p.surface },
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(p.muted)
                                            .truncate()
                                            .child(r.summary.clone()),
                                    ),
                            ),
                    );
                if let Some(rid) = r.id {
                    row_el = row_el
                        .child(switch_toggle(
                            ElementId::Name(format!("adv-ov-en-{rid}").into()),
                            en,
                            p.accent,
                            track_off,
                            Some({
                                let entity = cx.entity();
                                move |_w: &mut Window, cx: &mut App| {
                                    entity.update(cx, |this, cx| {
                                        this.toggle_rule_enabled(rid);
                                        cx.notify();
                                    });
                                }
                            }),
                        ))
                        .child(small_button(
                            ElementId::Name(format!("adv-ov-del-{rid}").into()),
                            tr("删除", "Delete"),
                            64.0,
                            Some({
                                let entity = cx.entity();
                                move |_w: &mut Window, cx: &mut App| {
                                    entity.update(cx, |this, cx| {
                                        this.delete_rule_by_id(rid);
                                        cx.notify();
                                    });
                                }
                            }),
                        ));
                } else {
                    let pat_del = r.pattern.clone();
                    let cat_del = r.cat;
                    row_el = row_el.child(small_button(
                        ElementId::Name(format!("adv-ov-pdel-{idx}").into()),
                        tr("删除", "Delete"),
                        64.0,
                        Some({
                            let entity = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                entity.update(cx, |this, cx| {
                                    this.delete_pattern_rule(cat_del, &pat_del);
                                    cx.notify();
                                });
                            }
                        }),
                    ));
                }
                ov_list = ov_list.child(row_el);
            }
        }
        let adv_overview_card = card()
            .w_full()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(format!(
                                "{} ({})",
                                tr("已配置高级规则总览", "Configured Advanced Rules"),
                                all_adv_rules.len()
                            )),
                    )
                    .child(div().w(px(260.)).child(sliding_segmented_toned(
                        "adv-ov-filter",
                        vec![
                            (tr("全部高级规则", "All Rules").into(), true),
                            (tr("仅看当前进程", "Selected Only").into(), true),
                        ],
                        Some(usize::from(self.adv_overview_only_selected)),
                        None,
                        26.0,
                        cx.listener(|this, idx: &usize, _, cx| {
                            this.adv_overview_only_selected = *idx == 1;
                            cx.notify();
                        }),
                    ))),
            )
            .child(ov_list);

        div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .gap(px(GAP))
                    .child(picker_card)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_y_scrollbar()
                            .child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .pr(px(16.))
                                    .flex()
                                    .flex_col()
                                    .gap(px(GAP))
                                    .child(per_proc_card)
                                    .child(configured_card)
                                    .child(adv_overview_card)
                                    .child(adv_card),
                            ),
                    ),
            )
    }
}

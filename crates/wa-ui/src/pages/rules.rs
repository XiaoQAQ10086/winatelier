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
    GpuPriority, IoPriority, MemoryPriority, PriorityClass, ThrottleLevel, WatchdogMetric,
};

use crate::i18n::{self, tr};
use crate::icons::{Glyph, icon, sliding_segmented_toned, switch_toggle};
use crate::process_model::cached_exe_icon;
use crate::theme::{
    hex, mix, pal, row_hover_bg, row_press_bg, subtle_hover_bg, subtle_press_bg, switch_track_off,
    with_alpha,
};
use crate::widgets::{
    action_button, card, divider, help_badge, inset_card, pill, small_button, trash_label_button,
};
use crate::{GAP, WinAtelierApp};

pub use super::rules_meta::{ADV_GROUPS, AdvRuleCat};

impl WinAtelierApp {
    pub fn render_rules_page(&self, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let rb = self.ctx.rules();
        let total = rb.total_count();
        let track_off = switch_track_off(p);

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
                let n_del = name.clone();
                let ic = render_proc_icon(&name);
                let del_hover = with_alpha(p.danger, 0.14);
                let del_press = with_alpha(p.danger, 0.24);
                let row_press = row_press_bg(p);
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
                        .gap(px(6.))
                        .cursor_pointer()
                        .when(!active, |el| el.hover(move |s| s.bg(hover_bg)))
                        .active(move |s| s.bg(row_press))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.proc_rule_pattern = n_click.clone();
                            this.proc_rule_pat_input
                                .update(cx, |s, cx| s.set_value(n_click.clone(), window, cx));
                            this.adv_pattern = n_click.clone();
                            this.adv_pattern_input
                                .update(cx, |s, cx| s.set_value(n_click.clone(), window, cx));
                            this.load_process_rules_into_form(&n_click);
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
                        .child(pill(format!("{cnt}"), p.accent, p.accent_tint))
                        .child(
                            div()
                                .id(ElementId::Name(format!("rule-cfg-del-{idx}").into()))
                                .w(px(20.))
                                .h(px(20.))
                                .rounded(px(5.))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .text_size(px(12.))
                                .text_color(p.danger)
                                .hover(move |s| s.bg(del_hover))
                                .active(move |s| s.bg(del_press))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.delete_all_rules_for_process(&n_del);
                                    cx.notify();
                                }))
                                .child("×"),
                        ),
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
            let row_press = row_press_bg(p);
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
                    .active(move |s| s.bg(row_press))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.proc_rule_pattern = n_click.clone();
                        this.proc_rule_pat_input
                            .update(cx, |s, cx| s.set_value(n_click.clone(), window, cx));
                        this.adv_pattern = n_click.clone();
                        this.adv_pattern_input
                            .update(cx, |s, cx| s.set_value(n_click.clone(), window, cx));
                        this.load_process_rules_into_form(&n_click);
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
                    .child(proc_list.pr(px(14.))),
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

        let cpu_count = (self.ctx.processes().cpu_count() as usize).clamp(1, 64);
        let full_mask = if cpu_count >= 64 {
            u64::MAX
        } else {
            (1u64 << cpu_count) - 1
        };
        let (p_mask, e_mask, is_hybrid) = self.hybrid_cpu;
        let smt_mask = self.smt_mask;
        let has_smt = smt_mask != 0 && smt_mask != full_mask;
        let aff_items = vec![
            (tr("不修改", "Keep").into(), true),
            (tr("全部核心", "All").into(), true),
            (tr("仅大核心", "P-Cores").into(), p_mask != 0),
            (tr("仅小核心", "E-Cores").into(), is_hybrid && e_mask != 0),
            (tr("关超线程", "No SMT").into(), has_smt),
            (tr("自定义核心", "Custom").into(), true),
        ];
        let aff_preset_idx = match self.proc_rule_aff_mask {
            None => 0,
            Some(m) if m == full_mask => 1,
            Some(m) if is_hybrid && p_mask != 0 && m == p_mask => 2,
            Some(m) if is_hybrid && e_mask != 0 && m == e_mask => 3,
            Some(m) if has_smt && m == smt_mask => 4,
            Some(_) => 5,
        };
        let aff_summary = match self.proc_rule_aff_mask {
            Some(m) => format!("{m:#x} · {} 核", m.count_ones()),
            None => tr("不修改", "Keep").to_string(),
        };

        let mut rule_core_grid = div().w_full().flex().flex_col().gap(px(4.));
        let core_cols = if cpu_count > 8 { 8usize } else { 4usize };
        let sel_mask = self.proc_rule_aff_mask.unwrap_or(0);
        for start in (0..cpu_count).step_by(core_cols) {
            let mut crow = div().w_full().flex().flex_row().gap(px(4.));
            let end = (start + core_cols).min(cpu_count);
            for idx in start..end {
                let bit = 1u64 << idx;
                let checked = (sel_mask & bit) != 0;
                let is_ht = has_smt && (smt_mask & bit) == 0;
                let is_e_core = is_hybrid && (e_mask & bit) != 0;
                let is_p_core = is_hybrid && (p_mask & bit) != 0;
                let role_tag: &'static str = if is_hybrid {
                    if is_e_core {
                        tr("小核", "E")
                    } else if is_p_core && is_ht {
                        tr("大·超", "P·HT")
                    } else if is_p_core {
                        tr("大·物", "P")
                    } else if is_ht {
                        tr("超线程", "HT")
                    } else {
                        tr("物理", "Phys")
                    }
                } else if is_ht {
                    tr("超线程", "HT")
                } else {
                    tr("物理", "Phys")
                };
                let tile_bg = if checked { p.accent } else { p.surface };
                let tile_bd = if checked { p.accent } else { p.border };
                let tile_fg = if checked { p.on_accent } else { p.fg };
                let tag_fg = if checked {
                    with_alpha(p.on_accent, 0.85)
                } else {
                    p.muted
                };
                let tile_hover = if checked {
                    mix(p.accent, hex(0xffffff), 0.12)
                } else if p.dark {
                    p.surface_3
                } else {
                    hex(0xf0f0f5)
                };
                let tile_press = if checked {
                    p.accent_pressed
                } else if p.dark {
                    p.surface_2
                } else {
                    hex(0xe4e4ec)
                };
                crow = crow.child(
                    div()
                        .id(ElementId::Name(format!("rule-core-{idx}").into()))
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .h(px(34.))
                        .rounded(px(7.))
                        .bg(tile_bg)
                        .border_1()
                        .border_color(tile_bd)
                        .cursor_pointer()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .hover(move |s| s.bg(tile_hover))
                        .active(move |s| s.bg(tile_press).top(px(1.)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let base = this.proc_rule_aff_mask.unwrap_or(full_mask);
                            let next = base ^ bit;
                            if next == 0 {
                                this.set_notice(
                                    false,
                                    tr("至少保留 1 个逻辑核心", "Keep at least 1 core selected"),
                                );
                            } else {
                                this.proc_rule_aff_mask = Some(next);
                            }
                            cx.notify();
                        }))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_semibold()
                                .line_height(px(13.))
                                .text_color(tile_fg)
                                .child(format!("C{idx}")),
                        )
                        .child(
                            div()
                                .text_size(px(9.5))
                                .line_height(px(11.))
                                .text_color(tag_fg)
                                .child(role_tag),
                        ),
                );
            }
            for _ in (end - start)..core_cols {
                crow = crow.child(div().flex_1().min_w_0());
            }
            rule_core_grid = rule_core_grid.child(crow);
        }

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

        let cur_pat_key = self.proc_rule_pattern.trim().to_lowercase();
        let existing_rule_cnt = if cur_pat_key.is_empty() {
            0
        } else {
            rule_counts.get(&cur_pat_key).copied().unwrap_or(0)
        };
        let cur_pat_rm = self.proc_rule_pattern.trim().to_string();

        let save_proc_btn = action_button(
            "rule-save-proc",
            if existing_rule_cnt > 0 {
                tr("更新进程规则", "Update Rules")
            } else {
                tr("保存进程规则", "Save Process Rules")
            },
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
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_semibold()
                                    .text_color(p.fg)
                                    .child(tr("进程规则配置", "Per-Process Rule Config")),
                            )
                            .when(existing_rule_cnt > 0, |el| {
                                el.child(pill(
                                    format!("已配置 {existing_rule_cnt} 条"),
                                    p.ok,
                                    with_alpha(p.ok, 0.14),
                                ))
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.))
                            .when(existing_rule_cnt > 0, |el| {
                                el.child(trash_label_button(
                                    "rule-rm-proc",
                                    tr("移除规则", "Remove"),
                                    "从规则中心删除该进程的全部规则",
                                    86.0,
                                    Some({
                                        let entity = cx.entity();
                                        let rm = cur_pat_rm.clone();
                                        move |_w: &mut Window, cx: &mut App| {
                                            let rm = rm.clone();
                                            entity.update(cx, |this, cx| {
                                                this.delete_all_rules_for_process(&rm);
                                                cx.notify();
                                            });
                                        }
                                    }),
                                ))
                            })
                            .child(save_proc_btn),
                    ),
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
                    .gap(px(6.))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_semibold()
                                    .text_color(p.muted)
                                    .child(tr(
                                        "CPU 亲和性（可直接点击下方核心自由勾选）",
                                        "CPU Affinity (click cores below to customize)",
                                    )),
                            )
                            .child(pill(aff_summary, p.accent, p.accent_tint)),
                    )
                    .child(sliding_segmented_toned(
                        "rule-aff-seg",
                        aff_items,
                        Some(aff_preset_idx),
                        None,
                        28.0,
                        cx.listener(move |this, idx: &usize, _, cx| {
                            this.proc_rule_aff_mask = match *idx {
                                0 => None,
                                1 => Some(full_mask),
                                2 if p_mask != 0 => Some(p_mask),
                                3 if is_hybrid && e_mask != 0 => Some(e_mask),
                                4 if has_smt => Some(smt_mask),
                                5 => Some(this.proc_rule_aff_mask.unwrap_or(full_mask)),
                                _ => None,
                            };
                            cx.notify();
                        }),
                    ))
                    .child(rule_core_grid),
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
                let cat_hover = if sel {
                    p.accent_hover
                } else {
                    subtle_hover_bg(p)
                };
                let cat_press = if sel {
                    p.accent_pressed
                } else {
                    subtle_press_bg(p)
                };
                r = r.child(
                    div()
                        .id(ElementId::Name(format!("adv-cat-{cat:?}").into()))
                        .relative()
                        .flex_1()
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(px(10.))
                        .bg(bg)
                        .border_1()
                        .border_color(if sel { p.accent } else { p.border })
                        .cursor_pointer()
                        .hover(move |s| s.bg(cat_hover))
                        .active(move |s| s.bg(cat_press).top(px(1.)))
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
                let ov_hover = row_hover_bg(p);
                let ov_press = row_press_bg(p);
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
                            .px(px(4.))
                            .py(px(2.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .hover(move |s| s.bg(ov_hover))
                            .active(move |s| s.bg(ov_press))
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

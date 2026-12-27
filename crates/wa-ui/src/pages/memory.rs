//! Dedicated "内存整理" (Memory Cleaner) sidebar page — 1:1 native Rust
//! implementation of Mem Reduct's 8 kernel-level memory cleaning regions,
//! real-time physical/commit/cache telemetry, 3 scenario presets, auto-clean
//! triggers, and session history.

use std::time::Instant;

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::*;
use wa_app::{
    CleanRisk, MemoryCleanReport, MemoryRegion, MemorySnapshot, PRESET_BALANCED, PRESET_DEEP,
    PRESET_GAMING,
};

use crate::i18n::tr;
use crate::icons::{Glyph, meter, sliding_segmented_toned, switch_toggle};
use crate::theme::{pal, with_alpha};
use crate::widgets::{action_button, card, divider, help_badge, inset_card, pill};
use crate::{GAP, WinAtelierApp};

#[derive(Clone, Debug)]
pub struct MemoryCleanHistoryItem {
    pub source: &'static str,
    pub report: MemoryCleanReport,
}

pub struct MemoryCleanerUiState {
    pub snap: MemorySnapshot,
    pub busy: bool,
    pub last_report: Option<MemoryCleanReport>,
    pub history: Vec<MemoryCleanHistoryItem>,
    pub last_auto_clean: Option<Instant>,
    pub last_interval_tick: Instant,
    /// Last user-selected custom region mask (preserved when switching presets).
    pub custom_mask: Option<u32>,
}

impl MemoryCleanerUiState {
    pub fn new() -> Self {
        Self {
            snap: wa_app::query_memory_snapshot(),
            busy: false,
            last_report: None,
            history: Vec::new(),
            last_auto_clean: None,
            last_interval_tick: Instant::now(),
            custom_mask: None,
        }
    }
}

fn fmt_gb_or_mb(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else if mb >= 10.0 {
        format!("{mb:.0} MB")
    } else {
        format!("{mb:.1} MB")
    }
}

fn fmt_freed_mb(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else {
        format!("{mb:.0} MB")
    }
}

impl WinAtelierApp {
    /// Execute Mem Reduct kernel memory cleaning on `background_executor` and
    /// update live telemetry, history, session log, and notice banner.
    pub fn trigger_memory_clean(
        &mut self,
        override_mask: Option<u32>,
        source: &'static str,
        cx: &mut Context<Self>,
    ) {
        if self.mem_ui.busy {
            return;
        }
        let mask = override_mask.unwrap_or(self.ctx.settings().mem_clean_mask);
        if mask == 0 {
            self.set_notice(false, "请至少勾选一项要清理的内存区域");
            cx.notify();
            return;
        }
        self.mem_ui.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let report = cx
                .background_executor()
                .spawn(async move { wa_app::clean_memory(mask) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.mem_ui.busy = false;
                app.mem_ui.snap = report.after;
                app.mem_stats = (
                    report.after.phys_load_pct,
                    report.after.phys_used,
                    report.after.phys_total,
                );
                let freed_str = fmt_freed_mb(report.freed_bytes);
                let ok_n = report.succeeded_count();
                let total_n = report.outcomes.len();
                let combined_note = if report.pages_combined > 0 {
                    format!(
                        "，合并 {} 页（{}）",
                        report.pages_combined,
                        fmt_gb_or_mb(report.combined_bytes())
                    )
                } else {
                    String::new()
                };
                let summary = format!(
                    "内存整理完成（{source}）：释放 {freed_str}{combined_note} · 物理占用 {}% → {}%（{ok_n}/{total_n} 项成功）",
                    report.before.phys_load_pct, report.after.phys_load_pct
                );
                app.ctx.log_event("内存整理", &summary);
                if source != "自动阈值" && source != "自动定时" {
                    app.set_notice(ok_n > 0, summary);
                }
                app.mem_ui.last_report = Some(report.clone());
                app.mem_ui.history.insert(
                    0,
                    MemoryCleanHistoryItem {
                        source,
                        report,
                    },
                );
                app.mem_ui.history.truncate(8);
                cx.notify();
            });
        })
        .detach();
    }

    /// Evaluated from the background 1.2s timer (even while minimized to tray)
    /// with a hard 60-second anti-thrash cooldown.
    pub fn maybe_run_auto_memory_clean(&mut self, cx: &mut Context<Self>) {
        if self.mem_ui.busy {
            return;
        }
        let s = self.ctx.settings().clone();
        if s.mem_clean_mask == 0 {
            return;
        }
        let cooldown_ok = self
            .mem_ui
            .last_auto_clean
            .is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(60));
        if !cooldown_ok {
            return;
        }

        if s.mem_auto_threshold_enabled {
            let snap = wa_app::query_memory_snapshot();
            self.mem_ui.snap = snap;
            let trigger = s.mem_auto_threshold_pct.clamp(50, 98);
            if snap.phys_load_pct >= trigger {
                self.mem_ui.last_auto_clean = Some(Instant::now());
                self.mem_ui.last_interval_tick = Instant::now();
                self.trigger_memory_clean(None, "自动阈值", cx);
                return;
            }
        }

        if s.mem_auto_interval_enabled {
            let mins = s.mem_auto_interval_mins.clamp(5, 720) as u64;
            if self.mem_ui.last_interval_tick.elapsed() >= std::time::Duration::from_secs(mins * 60)
            {
                self.mem_ui.last_auto_clean = Some(Instant::now());
                self.mem_ui.last_interval_tick = Instant::now();
                self.trigger_memory_clean(None, "自动定时", cx);
            }
        }
    }

    pub fn render_memory_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let snap = self.mem_ui.snap;
        let settings = self.ctx.settings();
        let mask = settings.mem_clean_mask;
        let busy = self.mem_ui.busy;

        // Header bar
        let header = div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(tr("内存整理", "Memory Cleaner")),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(p.muted)
                            .child(tr(
                                "调用 Windows 内核内存管理接口释放工作集、备用列表与系统缓存，托盘右键整理内存与自动清理均按当前勾选执行",
                                "Release working sets, standby list, and system cache via native Windows NT APIs; tray and auto-clean follow current selections",
                            )),
                    ),
            )
            .child(action_button(
                "mem-gaming-quick",
                tr("游戏清备用", "Gaming Quick"),
                None,
                false,
                (!busy).then(|| {
                    let e = cx.entity();
                    move |_w: &mut Window, cx: &mut App| {
                        e.update(cx, |this, cx| {
                            this.trigger_memory_clean(Some(PRESET_GAMING), "游戏快清", cx);
                        });
                    }
                }),
            ))
            .child(action_button(
                "mem-clean-now",
                if busy {
                    tr("正在清理…", "Cleaning…")
                } else {
                    tr("立即清理内存", "Clean Memory")
                },
                Some(Glyph::Memory),
                true,
                (!busy && mask != 0).then(|| {
                    let e = cx.entity();
                    move |_w: &mut Window, cx: &mut App| {
                        e.update(cx, |this, cx| {
                            this.trigger_memory_clean(None, "手动", cx);
                        });
                    }
                }),
            ));

        // 3-card live telemetry dashboard
        let phys_tone = if snap.phys_load_pct >= 85 {
            p.danger
        } else if snap.phys_load_pct >= 70 {
            p.warn
        } else {
            p.ok
        };
        let commit_tone = if snap.commit_load_pct >= 85 {
            p.danger
        } else if snap.commit_load_pct >= 70 {
            p.warn
        } else {
            p.accent
        };
        let cache_ratio = if snap.phys_total > 0 {
            (snap.system_cache as f32 / snap.phys_total as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let cache_pct = (cache_ratio * 100.0).round() as u32;

        let telemetry_card = |id: &'static str,
                              title: &'static str,
                              main_val: String,
                              badge: String,
                              sub: String,
                              ratio: f32,
                              tone: Hsla| {
            card()
                .flex_1()
                .min_w_0()
                .p(px(14.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_semibold()
                                .text_color(p.muted)
                                .child(title),
                        )
                        .child(pill(badge, tone, with_alpha(tone, 0.14))),
                )
                .child(
                    div()
                        .text_size(px(18.))
                        .font_semibold()
                        .text_color(p.fg)
                        .truncate()
                        .child(main_val),
                )
                .child(meter(id, ratio, 6.0, p.surface_2, tone))
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(p.muted)
                        .truncate()
                        .child(sub),
                )
        };

        let dashboard = div()
            .w_full()
            .flex()
            .flex_row()
            .gap(px(10.))
            .child(telemetry_card(
                "mem-meter-phys",
                tr("物理内存（RAM）", "Physical RAM"),
                format!(
                    "{} / {}",
                    fmt_gb_or_mb(snap.phys_used),
                    fmt_gb_or_mb(snap.phys_total)
                ),
                format!("{}%", snap.phys_load_pct),
                format!("当前可用 {}", fmt_gb_or_mb(snap.phys_avail)),
                snap.phys_load_pct as f32 / 100.0,
                phys_tone,
            ))
            .child(telemetry_card(
                "mem-meter-commit",
                tr("提交 / 虚拟页面文件", "Commit / Pagefile"),
                format!(
                    "{} / {}",
                    fmt_gb_or_mb(snap.commit_total),
                    fmt_gb_or_mb(snap.commit_limit)
                ),
                format!("{}%", snap.commit_load_pct),
                format!(
                    "剩余可提交 {}",
                    fmt_gb_or_mb(snap.commit_limit.saturating_sub(snap.commit_total))
                ),
                snap.commit_load_pct as f32 / 100.0,
                commit_tone,
            ))
            .child(telemetry_card(
                "mem-meter-cache",
                tr("系统文件缓存与内核池", "System File Cache"),
                fmt_gb_or_mb(snap.system_cache),
                format!("占物理 {cache_pct}%"),
                format!(
                    "分页池 {} · 非分页池 {}",
                    fmt_gb_or_mb(snap.kernel_paged),
                    fmt_gb_or_mb(snap.kernel_nonpaged)
                ),
                cache_ratio,
                p.accent,
            ));

        // Preset selector card (3 presets + Custom)
        let preset_idx = if mask == PRESET_GAMING {
            Some(0)
        } else if mask == PRESET_BALANCED {
            Some(1)
        } else if mask == PRESET_DEEP {
            Some(2)
        } else {
            Some(3)
        };
        let preset_bar = sliding_segmented_toned(
            "mem-presets",
            vec![
                (tr("游戏防卡顿", "Gaming").into(), true),
                (tr("日常均衡", "Balanced").into(), true),
                (tr("深度释放", "Deep Clean").into(), true),
                (tr("自定义", "Custom").into(), true),
            ],
            preset_idx,
            Some(2),
            32.0,
            cx.listener(|this, idx: &usize, _, cx| {
                let new_mask = match *idx {
                    0 => PRESET_GAMING,
                    1 => PRESET_BALANCED,
                    2 => PRESET_DEEP,
                    _ => this
                        .mem_ui
                        .custom_mask
                        .unwrap_or(this.ctx.settings().mem_clean_mask),
                };
                this.ctx.settings_mut().mem_clean_mask = new_mask;
                let _ = this.ctx.save_settings();
                cx.notify();
            }),
        );

        let selected_count = MemoryRegion::ALL
            .iter()
            .filter(|r| (mask & r.bit()) != 0)
            .count();

        let preset_card = card()
            .w_full()
            .p(px(14.))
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
                                    .text_size(px(14.))
                                    .font_semibold()
                                    .text_color(p.fg)
                                    .child(tr("清理策略预设", "Cleaning Presets")),
                            )
                            .child(pill(
                                format!("已选 {selected_count} / 8 项"),
                                p.accent,
                                p.accent_tint,
                            )),
                    )
                    .child(div().text_size(px(12.)).text_color(p.muted).child(tr(
                        "托盘右键「整理内存」与自动清理均同步使用此处策略",
                        "Tray right-click & auto-clean both use this strategy",
                    ))),
            )
            .child(preset_bar);

        // 8 kernel regions in a 2-column grid
        let mut region_rows = div().w_full().flex().flex_col().gap(px(10.));
        for pair in MemoryRegion::ALL.chunks(2) {
            let mut row = div().w_full().flex().flex_row().gap(px(10.));
            for &region in pair {
                let bit = region.bit();
                let on = (mask & bit) != 0;
                let risk = region.risk();
                let risk_color = match risk {
                    CleanRisk::Low => p.ok,
                    CleanRisk::Medium => p.accent,
                    CleanRisk::High => p.warn,
                };
                let sw_id = format!("mem-reg-{bit}");
                let help_id = format!("mem-help-{bit}");
                let e = cx.entity();
                let tile = inset_card()
                    .flex_1()
                    .min_w_0()
                    .p(px(12.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .text_size(px(13.5))
                                            .font_semibold()
                                            .text_color(p.fg)
                                            .truncate()
                                            .child(region.title_zh()),
                                    )
                                    .child(pill(
                                        risk.label_zh(),
                                        risk_color,
                                        with_alpha(risk_color, 0.13),
                                    ))
                                    .child(help_badge(
                                        help_id,
                                        region.title_zh(),
                                        region.tooltip_zh(),
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(p.muted)
                                    .child(region.summary_zh()),
                            ),
                    )
                    .child(div().flex_shrink_0().child(switch_toggle(
                        sw_id,
                        on,
                        if risk == CleanRisk::High {
                            p.warn
                        } else {
                            p.accent
                        },
                        p.surface_2,
                        Some(move |_w: &mut Window, cx: &mut App| {
                            e.update(cx, |this, cx| {
                                let cur = this.ctx.settings().mem_clean_mask;
                                let next = cur ^ bit;
                                this.ctx.settings_mut().mem_clean_mask = next;
                                if next != PRESET_GAMING
                                    && next != PRESET_BALANCED
                                    && next != PRESET_DEEP
                                {
                                    this.mem_ui.custom_mask = Some(next);
                                }
                                let _ = this.ctx.save_settings();
                                cx.notify();
                            });
                        }),
                    )));
                row = row.child(tile);
            }
            region_rows = region_rows.child(row);
        }

        let regions_card = card()
            .w_full()
            .p(px(14.))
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
                            .text_size(px(14.))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(tr("清理区域（共 8 项）", "Memory Regions")),
                    )
                    .child(div().text_size(px(12.)).text_color(p.muted).child(tr(
                        "鼠标悬停 ? 可查看对应 NT 内核调用与性能影响说明",
                        "Hover ? to inspect the NT syscall and trade-off",
                    ))),
            )
            .child(region_rows);

        // Auto-clean card
        let thresh_opts = [70u32, 75, 80, 85, 90];
        let thresh_idx = thresh_opts
            .iter()
            .position(|&v| v == settings.mem_auto_threshold_pct)
            .or(Some(2));
        let thresh_on = settings.mem_auto_threshold_enabled;
        let e_th = cx.entity();

        let interval_opts = [15u32, 30, 60, 120];
        let interval_idx = interval_opts
            .iter()
            .position(|&v| v == settings.mem_auto_interval_mins)
            .or(Some(1));
        let interval_on = settings.mem_auto_interval_enabled;
        let e_iv = cx.entity();

        let auto_card = card()
            .w_full()
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(tr("自动清理", "Automatic Cleaning")),
                    )
                    .child(pill("60 秒冷却防抖", p.muted, p.surface_2)),
            )
            .child(
                inset_card()
                    .w_full()
                    .p(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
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
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_semibold()
                                            .text_color(p.fg)
                                            .child(tr(
                                                "物理内存占用超过阈值时自动清理",
                                                "Auto-clean when RAM exceeds threshold",
                                            )),
                                    )
                                    .child(help_badge(
                                        "mem-auto-th-help",
                                        "阈值自动清理",
                                        "当系统物理内存占用百分比达到或超过设定值时，后台自动按当前策略清理一次（内置 60 秒最小间隔防止频繁反复触发）。最小化到托盘后依然生效。",
                                    )),
                            )
                            .child(switch_toggle(
                                "mem-auto-th-sw",
                                thresh_on,
                                p.accent,
                                p.surface_2,
                                Some(move |_w: &mut Window, cx: &mut App| {
                                    e_th.update(cx, |this, cx| {
                                        let cur = this.ctx.settings().mem_auto_threshold_enabled;
                                        this.ctx.settings_mut().mem_auto_threshold_enabled = !cur;
                                        let _ = this.ctx.save_settings();
                                        cx.notify();
                                    });
                                }),
                            )),
                    )
                    .child(sliding_segmented_toned(
                        "mem-auto-th-seg",
                        thresh_opts
                            .iter()
                            .map(|v| (format!("{v}%"), thresh_on))
                            .collect(),
                        thresh_idx,
                        None,
                        28.0,
                        cx.listener(move |this, idx: &usize, _, cx| {
                            if let Some(&v) = thresh_opts.get(*idx) {
                                this.ctx.settings_mut().mem_auto_threshold_pct = v;
                                let _ = this.ctx.save_settings();
                                cx.notify();
                            }
                        }),
                    )),
            )
            .child(
                inset_card()
                    .w_full()
                    .p(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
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
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_semibold()
                                            .text_color(p.fg)
                                            .child(tr(
                                                "按固定时间间隔定期清理",
                                                "Auto-clean on fixed interval",
                                            )),
                                    )
                                    .child(help_badge(
                                        "mem-auto-iv-help",
                                        "定时自动清理",
                                        "每隔选定的分钟数自动按当前策略清理一次内存。玩大型游戏时配合「游戏防卡顿」预设可长效清除备用内存积压。",
                                    )),
                            )
                            .child(switch_toggle(
                                "mem-auto-iv-sw",
                                interval_on,
                                p.accent,
                                p.surface_2,
                                Some(move |_w: &mut Window, cx: &mut App| {
                                    e_iv.update(cx, |this, cx| {
                                        let cur = this.ctx.settings().mem_auto_interval_enabled;
                                        this.ctx.settings_mut().mem_auto_interval_enabled = !cur;
                                        this.mem_ui.last_interval_tick = Instant::now();
                                        let _ = this.ctx.save_settings();
                                        cx.notify();
                                    });
                                }),
                            )),
                    )
                    .child(sliding_segmented_toned(
                        "mem-auto-iv-seg",
                        interval_opts
                            .iter()
                            .map(|v| (format!("每 {v} 分钟"), interval_on))
                            .collect(),
                        interval_idx,
                        None,
                        28.0,
                        cx.listener(move |this, idx: &usize, _, cx| {
                            if let Some(&v) = interval_opts.get(*idx) {
                                this.ctx.settings_mut().mem_auto_interval_mins = v;
                                this.mem_ui.last_interval_tick = Instant::now();
                                let _ = this.ctx.save_settings();
                                cx.notify();
                            }
                        }),
                    )),
            );

        // Last report + session history card
        let mut body = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(dashboard);

        if let Some(ref rep) = self.mem_ui.last_report {
            let mut pills_row = div().w_full().flex().flex_row().flex_wrap().gap(px(6.));
            for o in &rep.outcomes {
                let c = if o.ok { p.ok } else { p.danger };
                let mark = if o.ok { "✓" } else { "✕" };
                let label = if o.region == MemoryRegion::CombineMemoryLists && o.ok {
                    format!("{mark} {} · {}", o.region.title_zh(), o.detail)
                } else if o.ok {
                    format!("{mark} {}", o.region.title_zh())
                } else {
                    format!("{mark} {} ({})", o.region.title_zh(), o.detail)
                };
                pills_row = pills_row.child(pill(label, c, with_alpha(c, 0.12)));
            }
            body = body.child(
                card()
                    .w_full()
                    .p(px(14.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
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
                                    .text_size(px(13.5))
                                    .font_semibold()
                                    .text_color(p.fg)
                                    .child(format!(
                                        "上次清理结果（{}）· 释放 {}",
                                        rep.timestamp,
                                        fmt_freed_mb(rep.freed_bytes)
                                    )),
                            )
                            .child(pill(
                                format!(
                                    "物理内存 {}% → {}%",
                                    rep.before.phys_load_pct, rep.after.phys_load_pct
                                ),
                                p.ok,
                                with_alpha(p.ok, 0.14),
                            )),
                    )
                    .child(pills_row),
            );
        }

        body = body.child(preset_card).child(regions_card).child(auto_card);

        if !self.mem_ui.history.is_empty() {
            let mut hlist = div().w_full().flex().flex_col().gap(px(6.));
            for item in &self.mem_ui.history {
                let r = &item.report;
                let extra = if r.pages_combined > 0 {
                    format!(" · 合并 {} 页", r.pages_combined)
                } else {
                    String::new()
                };
                hlist = hlist.child(
                    inset_card()
                        .w_full()
                        .px(px(12.))
                        .py(px(8.))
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
                                .min_w_0()
                                .child(pill(item.source, p.accent, p.accent_tint))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(p.muted)
                                        .child(r.timestamp.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_semibold()
                                        .text_color(p.fg)
                                        .truncate()
                                        .child(format!(
                                            "释放 {}{extra}",
                                            fmt_freed_mb(r.freed_bytes)
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(p.muted)
                                .flex_shrink_0()
                                .child(format!(
                                    "{}% → {}%（可用 {}）",
                                    r.before.phys_load_pct,
                                    r.after.phys_load_pct,
                                    fmt_gb_or_mb(r.after.phys_avail)
                                )),
                        ),
                );
            }
            body = body.child(
                card()
                    .w_full()
                    .p(px(14.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(tr("本次会话清理记录", "Session Clean History")),
                    )
                    .child(hlist),
            );
        }

        div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(header)
            .child(divider())
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .overflow_y_scrollbar()
                    .pr(px(14.))
                    .child(body),
            )
            .into_any_element()
    }
}

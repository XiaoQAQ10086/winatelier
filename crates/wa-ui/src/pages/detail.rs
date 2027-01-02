//! Right-hand Process Detail Panel (`372px`) — 100% parity with `crates/wa-ui/src/detail.rs`.
//!
//! Includes process icon, PID/threads/path/cmdline, CPU Priority 6-level grid,
//! CPU Affinity instant per-core toggles + All / Disable SMT / P-cores / E-cores /
//! Sync CPU Sets, I/O / Memory / GPU Priority segmented bars, Win11 Efficiency Mode
//! (EcoQoS) + Thread Dynamic Boost + `?` floating tooltips, and Process Actions.

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use wa_core::{GpuPriority, IoPriority, MemoryPriority, PriorityClass};

use crate::WinAtelierApp;
use crate::i18n::{self, tr};
use crate::icons::{Glyph, icon, sliding_segmented_toned};
use crate::process_model::cached_exe_icon;
use crate::theme::{hex, mix, pal, with_alpha};
use crate::widgets::{divider, help_badge, inset_card, pill, tooltip_view};

fn full_mask(cpu_count: usize) -> u64 {
    if cpu_count == 0 || cpu_count >= 64 {
        u64::MAX
    } else {
        (1u64 << cpu_count) - 1
    }
}

fn eco_control_label(eco_native: bool) -> &'static str {
    if eco_native {
        tr("效能模式", "Efficiency")
    } else {
        tr("软节流", "Soft throttle")
    }
}

impl WinAtelierApp {
    pub fn render_detail_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let Some(row) = self.selected_row().cloned() else {
            return div()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .w_full()
                .overflow_hidden()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .child(icon(Glyph::Process, 28.0, p.muted))
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_semibold()
                        .text_color(p.body)
                        .child(tr("选择一个进程", "Select a process")),
                )
                .child(div().text_size(px(12.5)).text_color(p.muted).child(tr(
                    "点击左侧列表中的任意进程即可查看并实时调优",
                    "Click any process on the left to inspect and tune it",
                )))
                .into_any_element();
        };

        let key = row.key;
        let path = row.path.clone().unwrap_or_default();
        let cmdline = self.ctx.processes().detail_cmdline().map(|c| c.to_string());
        let cpu_count = (self.ctx.processes().cpu_count() as usize).min(64);
        let full = full_mask(cpu_count);
        let (p_mask, e_mask, is_hybrid) = self.hybrid_cpu;
        let smt_mask = self.smt_mask;
        let has_smt = smt_mask != 0 && (smt_mask & full) != full;
        let eco_native = wa_app::efficiency_mode_native();

        let icon_el: AnyElement = if let Some(ri) = cached_exe_icon(&path, 32) {
            img(ri)
                .w(px(32.))
                .h(px(32.))
                .rounded(px(6.))
                .into_any_element()
        } else {
            div()
                .w(px(32.))
                .h(px(32.))
                .rounded(px(8.))
                .bg(p.accent_tint)
                .flex()
                .items_center()
                .justify_center()
                .child(icon(Glyph::Process, 18.0, p.accent))
                .into_any_element()
        };

        // 1. Header
        let mut header_box = div().w_full().flex().flex_col().gap(px(6.)).child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.))
                .child(icon_el)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(14.5))
                                .font_semibold()
                                .text_color(p.fg)
                                .truncate()
                                .child(row.name.clone()),
                        )
                        .child(div().text_size(px(12.5)).text_color(p.muted).child(
                            if i18n::is_english() {
                                format!("PID {} · {} threads", key.pid, row.threads)
                            } else {
                                format!("PID {} · {} 线程", key.pid, row.threads)
                            },
                        )),
                ),
        );
        if !path.is_empty() {
            header_box = header_box.child(
                div()
                    .text_size(px(12.))
                    .text_color(p.muted)
                    .truncate()
                    .child(path.clone()),
            );
        }
        if let Some(cmd) = cmdline
            && !cmd.is_empty()
        {
            header_box = header_box.child(
                div()
                    .text_size(px(11.5))
                    .text_color(p.muted)
                    .truncate()
                    .child(cmd),
            );
        }

        // 2. CPU Priority (3x2 grid)
        let pri_text = row
            .priority
            .map(|c| i18n::priority_label(c).to_string())
            .unwrap_or_else(|| tr("未知", "Unknown").to_string());
        let pri_enabled = row.priority.is_some();
        let mut pri_rows = div().w_full().flex().flex_col().gap(px(4.));
        for chunk in PriorityClass::ALL.chunks(3) {
            let mut r = div().w_full().flex().flex_row().gap(px(4.));
            for &cls in chunk {
                let sel = row.priority == Some(cls);
                let is_rt = cls == PriorityClass::Realtime;
                let bg = if sel {
                    if is_rt { p.danger } else { p.accent }
                } else {
                    p.surface
                };
                let fg = if sel {
                    if is_rt { p.on_danger } else { p.on_accent }
                } else if !pri_enabled {
                    p.muted
                } else if is_rt {
                    p.danger
                } else {
                    p.fg
                };
                let hover_bg = if p.dark { p.surface_3 } else { hex(0xf0f0f5) };
                let active_bg = if sel {
                    mix(bg, hex(0x000000), 0.14)
                } else if p.dark {
                    p.surface_2
                } else {
                    hex(0xe4e4ec)
                };
                r = r.child(
                    div()
                        .id(ElementId::Name(format!("det-pri-{cls:?}").into()))
                        .relative()
                        .flex_1()
                        .h(px(30.))
                        .rounded(px(8.))
                        .bg(bg)
                        .border_1()
                        .border_color(if sel { bg } else { p.border })
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.5))
                        .font_semibold()
                        .text_color(fg)
                        .when(pri_enabled && !sel, |el| {
                            el.cursor_pointer().hover(move |s| s.bg(hover_bg))
                        })
                        .when(pri_enabled, |el| {
                            el.cursor_pointer()
                                .active(move |s| s.bg(active_bg).top(px(1.)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.apply_priority(key, cls);
                                    cx.notify();
                                }))
                        })
                        .child(i18n::priority_label(cls)),
                );
            }
            pri_rows = pri_rows.child(r);
        }

        let pri_card = inset_card()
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
                                    .child(tr("CPU 优先级", "CPU Priority")),
                            )
                            .child(help_badge(
                                "tip-det-pri",
                                tr("CPU 优先级", "CPU Priority"),
                                tr(
                                    "决定系统繁忙时该进程抢占 CPU 时间片的权重；修改立即生效。「实时」需管理员权限，请谨慎用于高占用任务",
                                    "Controls CPU scheduling weight when busy. Changes apply immediately.",
                                ),
                            )),
                    )
                    .child(pill(pri_text, p.accent, p.accent_tint)),
            )
            .child(pri_rows);

        // 3. CPU Affinity Card
        let aff_enabled = row.affinity_mask.is_some();
        let active_mask = row.affinity_mask.unwrap_or(self.pending_mask);
        let aff_text = row
            .affinity_mask
            .map(|m| {
                if i18n::is_english() {
                    format!("{m:#x} · {} cores", m.count_ones())
                } else {
                    format!("{m:#x} · {} 核", m.count_ones())
                }
            })
            .unwrap_or_else(|| tr("未知", "Unknown").to_string());

        let mini_btn = |id: &'static str,
                        label: &'static str,
                        enabled: bool,
                        active: bool,
                        disabled_tip: Option<(&'static str, &'static str)>,
                        cb: Box<dyn Fn(&mut WinAtelierApp)>|
         -> AnyElement {
            let bg = if !enabled {
                if p.dark {
                    with_alpha(p.surface, 0.35)
                } else {
                    hex(0xe7ecf4)
                }
            } else if active {
                p.accent
            } else {
                p.surface
            };
            let border = if !enabled {
                with_alpha(p.border, 0.55)
            } else if active {
                p.accent
            } else {
                p.border
            };
            let fg = if !enabled {
                with_alpha(p.muted, 0.72)
            } else if active {
                p.on_accent
            } else {
                p.fg
            };
            let hover_bg = if p.dark { p.surface_3 } else { hex(0xf0f0f5) };
            let active_bg = if active {
                p.accent_pressed
            } else if p.dark {
                p.surface_2
            } else {
                hex(0xe4e4ec)
            };
            div()
                .id(id)
                .relative()
                .flex_1()
                .h(px(28.))
                .rounded(px(7.))
                .bg(bg)
                .border_1()
                .border_color(border)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.))
                .font_semibold()
                .text_color(fg)
                .when(!enabled, |el| {
                    el.opacity(0.62).cursor_default().when_some(
                        disabled_tip,
                        |el, (tip_t, tip_b)| {
                            el.tooltip(move |_w, cx| tooltip_view(tip_t, tip_b, cx))
                        },
                    )
                })
                .when(enabled && !active, |el| {
                    el.cursor_pointer().hover(move |s| s.bg(hover_bg))
                })
                .when(enabled, |el| {
                    el.cursor_pointer()
                        .active(move |s| s.bg(active_bg).top(px(1.)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cb(this);
                            cx.notify();
                        }))
                })
                .child(label)
                .into_any_element()
        };

        // Uniform ON/OFF color coding so checked state is 100% unambiguous;
        // Physical vs Hyper-Threading (and P/E) are distinguished via clear text tags & tooltips.
        let core_legend = (has_smt || is_hybrid).then(|| {
            div()
                .w_full()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(4.))
                        .child(div().w(px(9.)).h(px(9.)).rounded(px(3.)).bg(p.accent))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(p.muted)
                                .child(tr("已启用", "Enabled")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(4.))
                        .child(
                            div()
                                .w(px(9.))
                                .h(px(9.))
                                .rounded(px(3.))
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(p.muted)
                                .child(tr("未启用", "Disabled")),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(p.muted)
                        .child(if is_hybrid {
                            tr(
                                "卡片下标区分：大·物理 / 大·超线程 / 小核",
                                "Labels: P·Phys / P·HT / E-Core",
                            )
                        } else {
                            tr("卡片下标区分：物理 / 超线程", "Labels: Phys / HT")
                        }),
                )
        });

        let mut core_grid = div().w_full().flex().flex_col().gap(px(4.));
        let cols = 4usize;
        for start in (0..cpu_count).step_by(cols) {
            let mut crow = div().w_full().flex().flex_row().gap(px(4.));
            let end = (start + cols).min(cpu_count);
            for idx in start..end {
                let bit = 1u64 << idx;
                let checked = (active_mask & bit) != 0;
                let is_ht = has_smt && (smt_mask & bit) == 0;
                let is_e_core = is_hybrid && (e_mask & bit) != 0;
                let is_p_core = is_hybrid && (p_mask & bit) != 0;

                let role_tag: &'static str = if is_hybrid {
                    if is_e_core {
                        tr("小核", "E-Core")
                    } else if is_p_core && is_ht {
                        tr("大·超线程", "P·HT")
                    } else if is_p_core {
                        tr("大·物理", "P·Phys")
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

                let tip_title: SharedString = if is_hybrid {
                    if is_e_core {
                        format!(
                            "{} #{idx}（{}）",
                            tr("核心", "Core"),
                            tr("小核心 / 能效核", "Efficiency Core")
                        )
                        .into()
                    } else if is_ht {
                        format!(
                            "{} #{idx}（{}）",
                            tr("逻辑核心", "Logical Core"),
                            tr("大核超线程 HT", "P-Core Hyper-Thread")
                        )
                        .into()
                    } else {
                        format!(
                            "{} #{idx}（{}）",
                            tr("物理核心", "Physical Core"),
                            tr("大核 / 性能核", "Performance Core")
                        )
                        .into()
                    }
                } else if is_ht {
                    format!(
                        "{} #{idx}（{}）",
                        tr("逻辑核心", "Logical Core"),
                        tr("超线程 HT", "Hyper-Thread")
                    )
                    .into()
                } else {
                    format!(
                        "{} #{idx}（{}）",
                        tr("物理核心", "Physical Core"),
                        tr("物理核", "Physical")
                    )
                    .into()
                };
                let tip_body: SharedString = if !aff_enabled {
                    tr(
                        "当前进程受系统保护，无法修改核心亲和性",
                        "Cannot modify affinity for this protected process",
                    )
                    .into()
                } else if checked {
                    tr(
                        "当前已启用该核心，点击即可取消勾选并实时生效",
                        "Enabled — click to uncheck immediately",
                    )
                    .into()
                } else {
                    tr(
                        "当前未启用该核心，点击即可勾选并实时生效",
                        "Disabled — click to enable immediately",
                    )
                    .into()
                };

                let (bg, border, fg, sub_fg) = if checked {
                    (
                        p.accent,
                        p.accent,
                        p.on_accent,
                        with_alpha(p.on_accent, 0.86),
                    )
                } else {
                    (
                        p.surface,
                        p.border,
                        if aff_enabled { p.fg } else { p.muted },
                        p.muted,
                    )
                };
                let hover_bg = if checked {
                    mix(p.accent, hex(0xffffff), 0.12)
                } else if p.dark {
                    p.surface_3
                } else {
                    hex(0xf0f0f5)
                };
                let active_bg = if checked {
                    p.accent_pressed
                } else if p.dark {
                    p.surface_2
                } else {
                    hex(0xe4e4ec)
                };
                crow = crow.child(
                    div()
                        .id(ElementId::Name(format!("det-cpu-{idx}").into()))
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .h(px(36.))
                        .rounded(px(8.))
                        .bg(bg)
                        .border_1()
                        .border_color(border)
                        .when(checked, |el| el.shadow_xs())
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(1.))
                        .tooltip(move |_w, cx| {
                            tooltip_view(tip_title.clone(), tip_body.clone(), cx)
                        })
                        .when(aff_enabled, |el| {
                            el.cursor_pointer()
                                .hover(move |s| s.bg(hover_bg))
                                .active(move |s| s.bg(active_bg).shadow(Vec::new()).top(px(1.)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.toggle_cpu_bit(key, idx);
                                    cx.notify();
                                }))
                        })
                        .child(
                            div()
                                .text_size(px(11.5))
                                .line_height(px(13.))
                                .font_semibold()
                                .text_color(fg)
                                .child(format!("{idx}")),
                        )
                        .child(
                            div()
                                .text_size(px(9.5))
                                .line_height(px(11.))
                                .font_semibold()
                                .text_color(sub_fg)
                                .child(role_tag),
                        ),
                );
            }
            for _ in end..(start + cols) {
                crow = crow.child(div().flex_1());
            }
            core_grid = core_grid.child(crow);
        }

        let aff_card = inset_card()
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
                                    .child(tr("CPU 亲和性", "CPU Affinity")),
                            )
                            .child(help_badge(
                                "tip-det-aff",
                                tr("CPU 亲和性（点击即生效）", "CPU Affinity (instant)"),
                                tr(
                                    "勾选具体核心即可实时生效：蓝色表示已启用，卡片下标标明「物理」或「超线程」。「同步核心集」会同时下发软亲和性（CPU Sets），适合部分抗硬亲和性限制的游戏。",
                                    "Toggle cores directly with instant effect. Accent fill always means enabled; tile labels show Physical vs HT. Sync CPU Sets applies soft affinity too.",
                                ),
                            )),
                    )
                    .child(pill(aff_text, p.accent, p.accent_tint)),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(px(4.))
                    .child(mini_btn(
                        "det-aff-all",
                        tr("全部核心", "All Cores"),
                        aff_enabled,
                        aff_enabled && active_mask == full,
                        None,
                        Box::new(move |app| app.apply_affinity_mask(key, full)),
                    ))
                    .child(mini_btn(
                        "det-aff-smt",
                        tr("关超线程", "No SMT"),
                        aff_enabled && has_smt,
                        aff_enabled && has_smt && active_mask == smt_mask,
                        (!has_smt).then_some((
                            tr("当前不可用", "Unavailable"),
                            tr(
                                "本机处理器未开启超线程（无 HT 逻辑核），无需关闭超线程",
                                "This CPU has no active SMT / Hyper-Threading threads",
                            ),
                        )),
                        Box::new(move |app| app.apply_affinity_mask(key, smt_mask)),
                    ))
                    .child(mini_btn(
                        "det-aff-sets",
                        tr("同步核心集", "Sync Sets"),
                        aff_enabled,
                        false,
                        None,
                        Box::new(move |app| app.apply_cpu_sets(key)),
                    )),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(px(4.))
                    .child(mini_btn(
                        "det-aff-p",
                        tr("仅大核心", "P-Cores"),
                        aff_enabled && p_mask != 0,
                        aff_enabled && p_mask != 0 && active_mask == p_mask,
                        None,
                        Box::new(move |app| app.apply_affinity_mask(key, p_mask)),
                    ))
                    .child(mini_btn(
                        "det-aff-e",
                        tr("仅小核心", "E-Cores"),
                        aff_enabled && is_hybrid && e_mask != 0,
                        aff_enabled && is_hybrid && e_mask != 0 && active_mask == e_mask,
                        (!(is_hybrid && e_mask != 0)).then_some((
                            tr("本机无小核心", "No E-Cores"),
                            tr(
                                "当前处理器为全大核架构，没有能效小核心（E-Core），因此此按钮不可用",
                                "This CPU does not have hybrid Efficiency cores (E-Cores)",
                            ),
                        )),
                        Box::new(move |app| app.apply_affinity_mask(key, e_mask)),
                    )),
            )
            .when_some(core_legend, |el, leg| el.child(leg))
            .child(core_grid);

        // 4. Advanced Tuning Card (I/O, Memory, GPU, EcoQoS, Thread Boost)
        let io_items: Vec<(String, bool)> = IoPriority::ALL
            .iter()
            .map(|&v| (i18n::io_label(v).to_string(), true))
            .collect();
        let io_idx = row
            .io_priority
            .and_then(|v| IoPriority::ALL.iter().position(|&x| x == v));
        let io_seg = sliding_segmented_toned(
            "det-io-seg",
            io_items,
            io_idx,
            None,
            26.0,
            cx.listener(move |this, idx: &usize, _, cx| {
                if let Some(&v) = IoPriority::ALL.get(*idx) {
                    this.apply_io_priority(key, v);
                    cx.notify();
                }
            }),
        );

        let mem_items: Vec<(String, bool)> = MemoryPriority::ALL
            .iter()
            .map(|&v| (i18n::mem_label(v).to_string(), true))
            .collect();
        let mem_idx = row
            .memory_priority
            .and_then(|v| MemoryPriority::ALL.iter().position(|&x| x == v));
        let mem_seg = sliding_segmented_toned(
            "det-mem-seg",
            mem_items,
            mem_idx,
            None,
            26.0,
            cx.listener(move |this, idx: &usize, _, cx| {
                if let Some(&v) = MemoryPriority::ALL.get(*idx) {
                    this.apply_memory_priority(key, v);
                    cx.notify();
                }
            }),
        );

        let gpu_items: Vec<(String, bool)> = GpuPriority::ALL
            .iter()
            .map(|&v| (i18n::gpu_label(v).to_string(), true))
            .collect();
        let gpu_idx = row
            .gpu_priority
            .and_then(|v| GpuPriority::ALL.iter().position(|&x| x == v));
        let gpu_seg = sliding_segmented_toned(
            "det-gpu-seg",
            gpu_items,
            gpu_idx,
            None,
            26.0,
            cx.listener(move |this, idx: &usize, _, cx| {
                if let Some(&v) = GpuPriority::ALL.get(*idx) {
                    this.apply_gpu_priority(key, v);
                    cx.notify();
                }
            }),
        );

        let eco_idx = row.efficiency_mode.map(|on| if on { 1 } else { 0 });
        let eco_seg = sliding_segmented_toned(
            "det-eco-seg",
            vec![
                (tr("关", "Off").into(), true),
                (tr("开", "On").into(), true),
            ],
            eco_idx,
            None,
            26.0,
            cx.listener(move |this, idx: &usize, _, cx| {
                this.apply_efficiency(key, *idx == 1);
                cx.notify();
            }),
        );

        let boost_idx = row.thread_boost_disabled.map(|dis| if dis { 1 } else { 0 });
        let boost_seg = sliding_segmented_toned(
            "det-boost-seg",
            vec![
                (tr("允许", "Allow").into(), true),
                (tr("禁用", "Disable").into(), true),
            ],
            boost_idx,
            None,
            26.0,
            cx.listener(move |this, idx: &usize, _, cx| {
                this.apply_thread_boost(key, *idx == 1);
                cx.notify();
            }),
        );

        let adv_card = inset_card()
            .w_full()
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .text_size(px(13.))
                    .font_semibold()
                    .text_color(p.fg)
                    .child(tr("高级调优", "Advanced Tuning")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_semibold()
                                    .text_color(p.muted)
                                    .child(tr("I/O 优先级", "I/O Priority")),
                            )
                            .child(help_badge(
                                "tip-det-io",
                                tr("I/O 优先级", "I/O Priority"),
                                tr(
                                    "控制进程读写硬盘时的排队权重：极低/低适合后台下载备份；正常为默认；高优先响应磁盘请求。",
                                    "Controls disk I/O queue weight: Very Low/Low for background tasks, Normal default, High for priority disk access.",
                                ),
                            )),
                    )
                    .child(io_seg),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_semibold()
                                    .text_color(p.muted)
                                    .child(tr("内存优先级", "Memory Priority")),
                            )
                            .child(help_badge(
                                "tip-det-mem",
                                tr("内存优先级（1–5 级）", "Memory Priority (1-5)"),
                                tr(
                                    "决定物理内存紧张时该进程页面被换出的先后顺序：1–2 最先换出，5（正常）最久留在内存。",
                                    "Controls page eviction order under memory pressure: 1-2 paged out first, 5 kept longest.",
                                ),
                            )),
                    )
                    .child(mem_seg),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_semibold()
                                    .text_color(p.muted)
                                    .child(tr("GPU 优先级", "GPU Priority")),
                            )
                            .child(help_badge(
                                "tip-det-gpu",
                                tr("GPU 调度优先级", "GPU Scheduling Priority"),
                                tr(
                                    "经 D3DKMT 接口调整显卡命令队列权重（仅对创建了图形上下文的进程生效）。",
                                    "Adjusts GPU command-queue weight via D3DKMT (graphics-capable processes only).",
                                ),
                            )),
                    )
                    .child(gpu_seg),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(5.))
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .font_semibold()
                                            .text_color(p.muted)
                                            .child(eco_control_label(eco_native)),
                                    )
                                    .child(help_badge(
                                        "tip-det-eco",
                                        if eco_native {
                                            tr("效能模式（Win11 EcoQoS）", "Efficiency Mode (EcoQoS)")
                                        } else {
                                            tr("效能模式（本机不可用）", "Efficiency Mode (unavailable)")
                                        },
                                        if eco_native {
                                            tr(
                                                "启用 Windows 11 EcoQoS（与任务管理器绿叶图标一致），降低后台进程能耗与频率占用。",
                                                "Enables Windows 11 EcoQoS (same green-leaf Efficiency Mode as Task Manager).",
                                            )
                                        } else {
                                            tr(
                                                "本机开不了 EcoQoS，开启后只会把进程优先级降为「低」\n任务管理器里同样开不了",
                                                "EcoQoS is unavailable on this OS; enabling lowers priority to Idle instead.",
                                            )
                                        },
                                    )),
                            )
                            .child(eco_seg),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(5.))
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .font_semibold()
                                            .text_color(p.muted)
                                            .child(tr("线程提升", "Thread Boost")),
                                    )
                                    .child(help_badge(
                                        "tip-det-boost",
                                        tr("线程动态优先级提升", "Dynamic Thread Boost"),
                                        tr(
                                            "控制 Windows 在线程从等待唤醒时是否临时抬高其优先级。",
                                            "Controls whether Windows temporarily boosts thread priority on wake.",
                                        ),
                                    )),
                            )
                            .child(boost_seg),
                    ),
            );

        // 5. Actions Card
        type ActCb = Box<dyn Fn(&mut WinAtelierApp, &mut Context<WinAtelierApp>)>;
        let act_btn = |id: &'static str,
                       label: String,
                       danger: bool,
                       enabled: bool,
                       cb: ActCb|
         -> AnyElement {
            let fg = if !enabled {
                p.muted
            } else if danger {
                p.danger
            } else {
                p.fg
            };
            let hover_bg = if danger {
                with_alpha(p.danger, 0.14)
            } else if p.dark {
                p.surface_3
            } else {
                hex(0xf0f0f5)
            };
            let active_bg = if danger {
                with_alpha(p.danger, 0.24)
            } else if p.dark {
                p.surface_2
            } else {
                hex(0xe4e4ec)
            };
            div()
                .id(id)
                .relative()
                .flex_1()
                .h(px(30.))
                .rounded(px(8.))
                .bg(p.surface)
                .border_1()
                .border_color(if danger && enabled {
                    with_alpha(p.danger, 0.45)
                } else {
                    p.border
                })
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.5))
                .font_semibold()
                .text_color(fg)
                .when(enabled, |el| {
                    el.shadow_xs()
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .active(move |s| s.bg(active_bg).shadow(Vec::new()).top(px(1.)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cb(this, cx);
                            cx.notify();
                        }))
                })
                .child(label)
                .into_any_element()
        };

        let acts_card = inset_card()
            .w_full()
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(13.))
                    .font_semibold()
                    .text_color(p.fg)
                    .child(tr("进程操作", "Actions")),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(px(6.))
                    .child(act_btn(
                        "det-act-trim",
                        tr("整理内存", "Trim").into(),
                        false,
                        true,
                        Box::new(move |app, _| app.action_trim(key)),
                    ))
                    .child(act_btn(
                        "det-act-close",
                        tr("关闭窗口", "Close").into(),
                        false,
                        true,
                        Box::new(move |app, cx| app.action_close(key, cx)),
                    ))
                    .child(act_btn(
                        "det-act-kill",
                        tr("结束进程", "Terminate").into(),
                        true,
                        true,
                        Box::new(move |app, _| app.action_terminate(key)),
                    )),
            );

        div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .overflow_hidden()
            .overflow_y_scrollbar()
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .pr(px(16.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(header_box)
                    .child(divider())
                    .child(pri_card)
                    .child(aff_card)
                    .child(adv_card)
                    .child(acts_card),
            )
            .into_any_element()
    }
}

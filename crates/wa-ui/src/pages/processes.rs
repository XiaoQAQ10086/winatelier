//! Processes page — 100% parity with `crates/wa-ui/src/main.rs` + `plist.rs`.
//!
//! Features:
//! - Search bar + Undo History trigger + Grouped/Flat toggle + Multi-select toggle
//! - Multi-select batch action bar (Below Normal / Normal / Efficiency / Trim / Terminate / Clear)
//! - 4 responsive KPI cards (CPU / Memory / Disk Active / Processes & Threads) with spring meters
//! - Virtualized `uniform_list` 3-section process table (Apps / Background / Windows) with
//!   real exe icons, expandable same-name groups, sortable columns, and right-click context menu
//! - Responsive split with `372px` right Detail Panel

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use wa_core::{PriorityClass, ProcessKey};

use crate::i18n::{self, tr};
use crate::icons::{Glyph, icon};
use crate::process_model::{
    DisplayItem, SortCol, build_display_items, cached_exe_icon, format_disk_rate, format_mem_mb,
};
use crate::theme::{pal, with_alpha};
use crate::widgets::{
    CTRL_H, card, divider, inset_card, pill, small_button, stat_card, toolbar_button,
    uniform_list_with_scrollbar,
};
use crate::{DETAIL_W, GAP, SIDEBAR_W, WinAtelierApp};

impl WinAtelierApp {
    pub fn render_processes_page(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let mut col = div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(self.render_proc_toolbar(cx))
            .child(self.render_proc_stats());
        if self.multi_mode {
            col = col.child(self.render_batch_bar(cx));
        }
        col.child(self.render_proc_main(window, cx))
    }

    fn render_proc_toolbar(&self, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let undo_count = self.ctx.processes().active_undo_count();
        let total_history = self.ctx.processes().undo_records().len();
        let undo_label = if undo_count > 0 {
            format!("{} ({undo_count})", tr("撤销", "Undo"))
        } else {
            tr("撤销", "Undo").to_string()
        };

        let search_box = div()
            .flex_1()
            .h(px(CTRL_H))
            .px(px(12.))
            .rounded(px(12.))
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.))
            .child(icon(Glyph::Search, 15.0, p.muted))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.proc_query_input).appearance(false)),
            )
            .when(!self.query.is_empty(), |el| {
                el.child(
                    div()
                        .id("proc-clear-q")
                        .w(px(24.))
                        .h(px(24.))
                        .rounded(px(6.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.surface_2))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.query.clear();
                            this.proc_query_input
                                .update(cx, |s, cx| s.set_value("", window, cx));
                            cx.notify();
                        }))
                        .child(icon(Glyph::Close, 11.0, p.muted)),
                )
            });

        let undo_btn = toolbar_button(
            "tb-undo",
            Glyph::Undo,
            undo_label,
            104.0,
            (total_history > 0 || undo_count > 0).then(|| {
                let entity = cx.entity();
                move |_w: &mut Window, cx: &mut App| {
                    entity.update(cx, |this, cx| {
                        this.undo_modal_open = true;
                        cx.notify();
                    });
                }
            }),
        );

        let group_btn = toolbar_button(
            "tb-group",
            Glyph::Rules,
            if self.grouped_view {
                tr("分组", "Grouped")
            } else {
                tr("平铺", "Flat")
            },
            78.0,
            Some({
                let entity = cx.entity();
                move |_w: &mut Window, cx: &mut App| {
                    entity.update(cx, |this, cx| {
                        this.grouped_view = !this.grouped_view;
                        cx.notify();
                    });
                }
            }),
        );

        let multi_btn = toolbar_button(
            "tb-multi",
            Glyph::Process,
            if self.multi_mode {
                tr("退出多选", "Done")
            } else {
                tr("多选", "Select")
            },
            88.0,
            Some({
                let entity = cx.entity();
                move |_w: &mut Window, cx: &mut App| {
                    entity.update(cx, |this, cx| {
                        this.multi_mode = !this.multi_mode;
                        if !this.multi_mode {
                            this.multi_selected.clear();
                        }
                        cx.notify();
                    });
                }
            }),
        );

        div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.))
            .child(search_box)
            .child(undo_btn)
            .child(group_btn)
            .child(multi_btn)
    }

    fn render_proc_stats(&self) -> Div {
        let p = pal();
        let rows = self.ctx.processes().rows();
        let total_threads: u32 = rows.iter().map(|r| r.threads).sum();
        let total_cpu: f32 = rows.iter().map(|r| r.cpu_percent).sum::<f32>().min(100.0);
        let shown = self.visible_rows().len();
        let cpu_color = if total_cpu >= 85.0 {
            p.danger
        } else {
            p.accent
        };
        let cpu_int = total_cpu.round();
        let (mem_pct, mem_used, mem_total) = self.mem_stats;
        let mem_color = if mem_pct >= 85 { p.danger } else { p.accent };
        let mem_sub = format!(
            "{:.1} / {:.1} GB",
            mem_used as f64 / (1024.0 * 1024.0 * 1024.0),
            mem_total as f64 / (1024.0 * 1024.0 * 1024.0),
        );
        let (disk_pct, disk_r, disk_w) = self.disk_stats;
        let disk_color = if disk_pct >= 90 { p.danger } else { p.accent };
        let disk_sub = if i18n::is_english() {
            format!(
                "R {} · W {}",
                format_disk_rate(disk_r),
                format_disk_rate(disk_w)
            )
        } else {
            format!(
                "读 {} · 写 {}",
                format_disk_rate(disk_r),
                format_disk_rate(disk_w)
            )
        };

        let cpu_card = stat_card(
            "kpi-cpu",
            tr("CPU 使用率", "CPU Usage"),
            format!("{}", cpu_int as u32),
            "%",
            None,
            Some(total_cpu / 100.0),
            cpu_color,
        );
        let mem_card = stat_card(
            "kpi-mem",
            tr("内存占用", "Memory"),
            format!("{mem_pct}"),
            "%",
            Some(mem_sub),
            Some(mem_pct as f32 / 100.0),
            mem_color,
        );
        let disk_card = stat_card(
            "kpi-disk",
            tr("磁盘活动", "Disk Active"),
            format!("{disk_pct}"),
            "%",
            Some(disk_sub),
            Some(disk_pct as f32 / 100.0),
            disk_color,
        );
        let proc_card = stat_card(
            "kpi-proc",
            tr("进程 / 线程", "Processes"),
            rows.len().to_string(),
            tr("个", ""),
            Some(if i18n::is_english() {
                format!("{shown} shown · {total_threads} thr")
            } else {
                format!("显示 {shown} 个 · {total_threads} 线程")
            }),
            None,
            p.accent,
        );

        if self.win_w < 1240.0 {
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(GAP))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .gap(px(GAP))
                        .child(cpu_card)
                        .child(mem_card),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .gap(px(GAP))
                        .child(disk_card)
                        .child(proc_card),
                )
        } else {
            div()
                .w_full()
                .flex()
                .flex_row()
                .gap(px(GAP))
                .child(cpu_card)
                .child(mem_card)
                .child(disk_card)
                .child(proc_card)
        }
    }

    fn render_batch_bar(&self, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let n = self.multi_selected.len();
        let busy = n > 0;
        let mk = |id: &'static str, label: &'static str, w: f32, f: fn(&mut WinAtelierApp)| {
            small_button(
                id,
                label,
                w,
                busy.then(|| {
                    let entity = cx.entity();
                    move |_w: &mut Window, cx: &mut App| {
                        entity.update(cx, |this, cx| {
                            f(this);
                            cx.notify();
                        });
                    }
                }),
            )
        };
        inset_card()
            .w_full()
            .px(px(10.))
            .py(px(6.))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.))
            .child(icon(Glyph::Process, 15.0, p.accent))
            .child(
                div()
                    .flex_1()
                    .text_size(px(13.))
                    .font_semibold()
                    .text_color(p.fg)
                    .child(if i18n::is_english() {
                        format!("Multi-select · {n} selected (click rows to toggle)")
                    } else {
                        format!("多选模式 · 已选 {n} 个进程（点击列表行切换选中）")
                    }),
            )
            .child(mk(
                "batch-below",
                tr("低于正常", "Below Normal"),
                96.0,
                |a| a.batch_priority(PriorityClass::BelowNormal),
            ))
            .child(mk("batch-norm", tr("正常", "Normal"), 68.0, |a| {
                a.batch_priority(PriorityClass::Normal)
            }))
            .child(mk(
                "batch-eco",
                tr("效能模式", "Efficiency"),
                92.0,
                |a| a.batch_efficiency(true),
            ))
            .child(mk("batch-trim", tr("整理工作集", "Trim"), 96.0, |a| {
                a.batch_trim()
            }))
            .child(mk(
                "batch-kill",
                tr("结束进程", "Terminate"),
                88.0,
                |a| a.batch_terminate(),
            ))
            .child(mk("batch-clear", tr("清空选择", "Clear"), 88.0, |a| {
                a.multi_selected.clear()
            }))
    }

    fn render_proc_main(&self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let visible = self.visible_rows();
        let items = build_display_items(
            &visible,
            &self.window_pids,
            self.grouped_view && self.query.trim().is_empty(),
            &self.expanded_groups,
            self.sort_col,
            self.sort_asc,
        );

        let page_w = (self.win_w - (SIDEBAR_W + 32.0 + GAP)).max(300.0);
        let show_detail = page_w >= 700.0;
        let detail_w = (page_w * 0.38)
            .clamp(320.0, DETAIL_W)
            .min((page_w - 380.0 - GAP).max(320.0));
        let list_w = if show_detail {
            page_w - detail_w - GAP
        } else {
            page_w
        };
        let show_pri = list_w >= 540.0;
        let show_disk = list_w >= 620.0;

        // Sortable column header
        let sort_hdr =
            |id: &'static str, label: &'static str, col: SortCol, w: Option<f32>, right: bool| {
                let active = self.sort_col == col;
                let arrow = if active {
                    if self.sort_asc { " ▲" } else { " ▼" }
                } else {
                    ""
                };
                let mut d = div()
                    .id(id)
                    .h(px(34.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .cursor_pointer()
                    .text_size(px(12.5))
                    .font_semibold()
                    .text_color(if active { p.accent } else { p.muted })
                    .hover(move |s| s.text_color(p.fg))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.sort_col == col {
                            this.sort_asc = !this.sort_asc;
                        } else {
                            this.sort_col = col;
                            this.sort_asc = matches!(col, SortCol::Name | SortCol::Pid);
                        }
                        cx.notify();
                    }))
                    .child(format!("{label}{arrow}"));
                if let Some(width) = w {
                    d = d.w(px(width)).flex_shrink_0();
                } else {
                    d = d.flex_1().min_w_0();
                }
                if right {
                    d = d.justify_end();
                }
                d
            };

        let header = div()
            .w_full()
            .h(px(34.))
            .pl(px(12.))
            .pr(px(20.))
            .gap(px(12.))
            .flex()
            .flex_row()
            .items_center()
            .child(sort_hdr(
                "hdr-name",
                tr("名称", "Name"),
                SortCol::Name,
                None,
                false,
            ))
            .child(sort_hdr("hdr-pid", "PID", SortCol::Pid, Some(58.0), true))
            .when(show_pri, |el| {
                el.child(sort_hdr(
                    "hdr-pri",
                    tr("优先级", "Priority"),
                    SortCol::Priority,
                    Some(76.0),
                    false,
                ))
            })
            .child(sort_hdr("hdr-cpu", "CPU", SortCol::Cpu, Some(58.0), true))
            .when(show_disk, |el| {
                el.child(sort_hdr(
                    "hdr-disk",
                    tr("磁盘", "Disk"),
                    SortCol::Disk,
                    Some(78.0),
                    true,
                ))
            })
            .child(sort_hdr(
                "hdr-mem",
                tr("内存", "Memory"),
                SortCol::Memory,
                Some(82.0),
                true,
            ));

        let item_count = items.len();
        let selected = self.selected;
        let multi_mode = self.multi_mode;
        let multi_selected = self.multi_selected.clone();

        let list_body: AnyElement = if item_count == 0 {
            div()
                .flex_1()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .child(icon(Glyph::Search, 22.0, p.muted))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_semibold()
                        .text_color(p.body)
                        .child(tr("没有匹配的进程", "No matching processes")),
                )
                .child(div().text_size(px(12.5)).text_color(p.muted).child(tr(
                    "试试其他名称、PID 或路径",
                    "Try another name, PID, or path",
                )))
                .into_any_element()
        } else {
            let items_arc = std::sync::Arc::new(items);
            uniform_list(
                "wa-proc-list",
                item_count,
                cx.processor(move |_this, range: std::ops::Range<usize>, _window, cx| {
                    let p = pal();
                    let hover_bg = with_alpha(p.accent, if p.dark { 0.14 } else { 0.08 });
                    let mut out = Vec::with_capacity(range.len());
                    for i in range {
                        let item = &items_arc[i];
                        let el: AnyElement = match item {
                            DisplayItem::Section { cat, count } => div()
                                .w_full()
                                .h(px(34.))
                                .pl(px(12.))
                                .pr(px(20.))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.))
                                .bg(with_alpha(p.surface_2, 0.7))
                                .border_b_1()
                                .border_color(p.separator)
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_semibold()
                                        .text_color(p.muted)
                                        .child(format!("{} ({count})", cat.label())),
                                )
                                .into_any_element(),

                            DisplayItem::Group {
                                key: gkey,
                                name,
                                path,
                                count,
                                expanded,
                                total_cpu,
                                total_disk,
                                total_mem,
                                priority_label,
                                first_key,
                            } => {
                                let gkey_click = gkey.clone();
                                let gname_ctx = name.clone();
                                let fk = *first_key;
                                let icon_el: AnyElement = path
                                    .as_deref()
                                    .and_then(|pt| cached_exe_icon(pt, 16))
                                    .map(|ri| img(ri).w(px(16.)).h(px(16.)).into_any_element())
                                    .unwrap_or_else(|| icon(Glyph::Process, 14.0, p.muted));
                                let chev = if *expanded { "▾" } else { "▸" };
                                div()
                                    .id(ElementId::Name(format!("grp-{i}-{gkey}").into()))
                                    .w_full()
                                    .h(px(34.))
                                    .pl(px(12.))
                                    .pr(px(20.))
                                    .gap(px(12.))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .border_b_1()
                                    .border_color(p.separator)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover_bg))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.expanded_groups.contains(&gkey_click) {
                                            this.expanded_groups.remove(&gkey_click);
                                        } else {
                                            this.expanded_groups.insert(gkey_click.clone());
                                        }
                                        this.select_process(fk);
                                        cx.notify();
                                    }))
                                    .on_mouse_down(
                                        MouseButton::Right,
                                        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                            let keys: Vec<ProcessKey> = this
                                                .visible_rows()
                                                .into_iter()
                                                .filter(|r| r.name.eq_ignore_ascii_case(&gname_ctx))
                                                .map(|r| r.key)
                                                .collect();
                                            this.open_group_context_menu(
                                                gname_ctx.clone(),
                                                keys,
                                                f32::from(ev.position.x),
                                                f32::from(ev.position.y),
                                            );
                                            cx.notify();
                                        }),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(
                                                div()
                                                    .w(px(12.))
                                                    .text_size(px(12.))
                                                    .text_color(p.muted)
                                                    .child(chev),
                                            )
                                            .child(icon_el)
                                            .child(
                                                div()
                                                    .text_size(px(13.))
                                                    .font_semibold()
                                                    .text_color(p.fg)
                                                    .truncate()
                                                    .child(format!("{name} ({count})")),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .w(px(58.))
                                            .flex_shrink_0()
                                            .text_right()
                                            .text_size(px(12.5))
                                            .text_color(p.muted)
                                            .child("—"),
                                    )
                                    .when(show_pri, |el| {
                                        el.child(
                                            div()
                                                .w(px(76.))
                                                .flex_shrink_0()
                                                .text_size(px(12.5))
                                                .text_color(p.muted)
                                                .truncate()
                                                .child(priority_label.unwrap_or("—")),
                                        )
                                    })
                                    .child(
                                        div()
                                            .w(px(58.))
                                            .flex_shrink_0()
                                            .text_right()
                                            .text_size(px(12.5))
                                            .text_color(if *total_cpu >= 25.0 {
                                                p.accent
                                            } else {
                                                p.body
                                            })
                                            .child(format!("{total_cpu:.1}%")),
                                    )
                                    .when(show_disk, |el| {
                                        el.child(
                                            div()
                                                .w(px(78.))
                                                .flex_shrink_0()
                                                .text_right()
                                                .text_size(px(12.5))
                                                .text_color(p.muted)
                                                .child(format_disk_rate(*total_disk)),
                                        )
                                    })
                                    .child(
                                        div()
                                            .w(px(82.))
                                            .flex_shrink_0()
                                            .text_right()
                                            .text_size(px(12.5))
                                            .font_semibold()
                                            .text_color(p.fg)
                                            .child(format_mem_mb(*total_mem)),
                                    )
                                    .into_any_element()
                            }

                            DisplayItem::Process { row, indented } => {
                                let key: ProcessKey = row.key;
                                let is_sel = selected == Some(key);
                                let is_multi = multi_selected.contains(&key);
                                let row_bg = if is_sel || is_multi {
                                    p.accent_tint
                                } else {
                                    with_alpha(p.surface, 0.0)
                                };
                                let icon_el: AnyElement = row
                                    .path
                                    .as_deref()
                                    .and_then(|pt| cached_exe_icon(pt, 16))
                                    .map(|ri| img(ri).w(px(16.)).h(px(16.)).into_any_element())
                                    .unwrap_or_else(|| icon(Glyph::Process, 14.0, p.muted));
                                let pri_lbl = row.priority.map(i18n::priority_label).unwrap_or("—");
                                let eco_leaf = row.efficiency_mode == Some(true);
                                div()
                                    .id(ElementId::Name(format!("p-{}-{}", key.pid, i).into()))
                                    .w_full()
                                    .h(px(34.))
                                    .pl(px(12.))
                                    .pr(px(20.))
                                    .gap(px(12.))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .bg(row_bg)
                                    .border_b_1()
                                    .border_color(p.separator)
                                    .cursor_pointer()
                                    .when(!is_sel && !is_multi, |el| {
                                        el.hover(move |s| s.bg(hover_bg))
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.multi_mode && !this.multi_selected.remove(&key) {
                                            this.multi_selected.insert(key);
                                        }
                                        this.select_process(key);
                                        cx.notify();
                                    }))
                                    .on_mouse_down(
                                        MouseButton::Right,
                                        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                            this.open_process_context_menu(
                                                key,
                                                f32::from(ev.position.x),
                                                f32::from(ev.position.y),
                                            );
                                            cx.notify();
                                        }),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .pl(px(if *indented { 18.0 } else { 0.0 }))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(7.))
                                            .when(multi_mode, |el| {
                                                el.child(
                                                    div()
                                                        .w(px(14.))
                                                        .h(px(14.))
                                                        .rounded(px(4.))
                                                        .border_1()
                                                        .border_color(if is_multi {
                                                            p.accent
                                                        } else {
                                                            p.border
                                                        })
                                                        .bg(if is_multi {
                                                            p.accent
                                                        } else {
                                                            p.surface
                                                        })
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .when(is_multi, |el| {
                                                            el.child(icon(
                                                                Glyph::Check,
                                                                10.0,
                                                                p.on_accent,
                                                            ))
                                                        }),
                                                )
                                            })
                                            .child(icon_el)
                                            .child(
                                                div()
                                                    .text_size(px(13.))
                                                    .font_semibold()
                                                    .text_color(if is_sel {
                                                        p.accent
                                                    } else {
                                                        p.fg
                                                    })
                                                    .truncate()
                                                    .child(row.name.clone()),
                                            )
                                            .when(eco_leaf, |el| {
                                                el.child(pill(
                                                    tr("效能", "Eco"),
                                                    p.ok,
                                                    with_alpha(p.ok, 0.14),
                                                ))
                                            }),
                                    )
                                    .child(
                                        div()
                                            .w(px(58.))
                                            .flex_shrink_0()
                                            .text_right()
                                            .text_size(px(12.5))
                                            .text_color(p.muted)
                                            .child(key.pid.to_string()),
                                    )
                                    .when(show_pri, |el| {
                                        el.child(
                                            div()
                                                .w(px(76.))
                                                .flex_shrink_0()
                                                .text_size(px(12.5))
                                                .text_color(p.body)
                                                .truncate()
                                                .child(pri_lbl),
                                        )
                                    })
                                    .child(
                                        div()
                                            .w(px(58.))
                                            .flex_shrink_0()
                                            .text_right()
                                            .text_size(px(12.5))
                                            .text_color(if row.cpu_percent >= 25.0 {
                                                p.accent
                                            } else {
                                                p.body
                                            })
                                            .child(format!("{:.1}%", row.cpu_percent)),
                                    )
                                    .when(show_disk, |el| {
                                        el.child(
                                            div()
                                                .w(px(78.))
                                                .flex_shrink_0()
                                                .text_right()
                                                .text_size(px(12.5))
                                                .text_color(p.muted)
                                                .child(format_disk_rate(row.disk_bytes_per_sec)),
                                        )
                                    })
                                    .child(
                                        div()
                                            .w(px(82.))
                                            .flex_shrink_0()
                                            .text_right()
                                            .text_size(px(12.5))
                                            .font_semibold()
                                            .text_color(p.fg)
                                            .child(format_mem_mb(row.private_bytes)),
                                    )
                                    .into_any_element()
                            }
                        };
                        out.push(el);
                    }
                    out
                }),
            )
            .track_scroll(&self.proc_scroll)
            .size_full()
            .into_any_element()
        };

        let list_card = card()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(header)
            .child(divider())
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .py(px(4.))
                    .flex()
                    .flex_col()
                    .child(uniform_list_with_scrollbar(
                        "wa-proc-sb",
                        list_body,
                        &self.proc_scroll,
                    )),
            );

        let mut split = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_row()
            .gap(px(GAP))
            .child(list_card);

        if show_detail {
            split = split.child(
                card()
                    .w(px(detail_w))
                    .h_full()
                    .p(px(16.))
                    .overflow_hidden()
                    .child(self.render_detail_panel(cx)),
            );
        }
        split
    }
}

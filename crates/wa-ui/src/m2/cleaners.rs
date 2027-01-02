//! M2 System Cleaners tab (HiBit Junk Cleaner + 17 real browser `.exe` icons +
//! Registry Cleaner + live `scan_radar` animation + persistent backup/recycle options).

use std::sync::Arc;

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use wa_app::m2::backup::create_backup;
use wa_app::m2::clean::{CleanOptions, clean_items, write_report};
use wa_app::m2::cleaners::{
    JunkCategory, RegCategory, running_browsers_for_categories, scan_junk_categories,
    scan_registry_categories,
};
use wa_app::m2::data::{DataPaths, now_unix};

use crate::WinAtelierApp;
use crate::i18n::{self, tr};
use crate::icons::{Glyph, icon, scan_radar, sliding_tabs};
use crate::m2::{CleanerKind, cached_browser_icon, format_bytes};
use crate::theme::{pal, row_hover_bg, row_press_bg, subtle_hover_bg, with_alpha};
use crate::widgets::{action_button, card, divider, inset_card, pill, uniform_list_with_scrollbar};

impl WinAtelierApp {
    pub fn run_cleaner_scan(&mut self, kind: CleanerKind, cx: &mut Context<Self>) {
        if self.m2.cleaner_busy {
            return;
        }
        self.m2.cleaner_busy = true;
        self.m2.cleaner_cleaning = false;
        self.m2.cleaner_scanned = false;
        self.m2.cleaner_items.clear();
        self.m2.cleaner_warning = None;

        let junk_sel: Vec<JunkCategory> = self.m2.junk_cats.iter().copied().collect();
        let reg_sel: Vec<RegCategory> = self.m2.reg_cats.iter().copied().collect();

        if kind == CleanerKind::Junk {
            let running = running_browsers_for_categories(&junk_sel);
            if !running.is_empty() {
                self.m2.cleaner_warning = Some(format!(
                    "检测到正在运行的浏览器：{}（部分缓存文件可能被占用跳过，关闭后可彻底清理）",
                    running.join("、")
                ));
            }
        }

        cx.spawn(async move |this, cx| {
            let items = cx
                .background_executor()
                .spawn(async move {
                    match kind {
                        CleanerKind::Junk => scan_junk_categories(&junk_sel, &|| false),
                        CleanerKind::Registry => scan_registry_categories(&reg_sel, &|| false),
                    }
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                let mut items = items;
                for it in &mut items {
                    it.checked = true;
                }
                let n = items.len();
                let bytes: u64 = items.iter().map(|i| i.size_bytes).sum();
                app.m2.cleaner_items = items;
                app.m2.cleaner_busy = false;
                app.m2.cleaner_scanned = true;
                app.set_notice(
                    true,
                    if n == 0 {
                        "扫描完成：未发现可清理项".to_string()
                    } else if bytes > 0 {
                        format!("扫描完成：共发现 {n} 项（{}）", format_bytes(bytes))
                    } else {
                        format!("扫描完成：共发现 {n} 项无效注册表")
                    },
                );
                cx.notify();
            });
        })
        .detach();
    }

    pub fn run_cleaner_clean(&mut self, cx: &mut Context<Self>) {
        if self.m2.cleaner_busy {
            return;
        }
        let selected: Vec<_> = self
            .m2
            .cleaner_items
            .iter()
            .filter(|i| i.checked)
            .cloned()
            .collect();
        if selected.is_empty() {
            self.set_notice(false, "请先勾选要清理的项目");
            return;
        }
        self.m2.cleaner_busy = true;
        self.m2.cleaner_cleaning = true;
        let data_dir = self.ctx.data_dir().to_path_buf();
        let do_backup = self.ctx.settings().m2_backup_before_clean;
        let recycle = self.ctx.settings().m2_recycle_bin;
        let label = match self.m2.cleaner_tab {
            CleanerKind::Junk => "系统垃圾清理",
            CleanerKind::Registry => "注册表清理",
        }
        .to_string();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let paths = DataPaths::new(&data_dir);
                    let mut backup_note = String::new();
                    if do_backup {
                        match create_backup(&paths.backups(), &label, &selected, now_unix()) {
                            Ok(m) => backup_note = format!("（已备份 {}）", m.id),
                            Err(e) => return Err(format!("清理前备份失败，已中止清理：{e}")),
                        }
                    }
                    let opts = CleanOptions {
                        recycle_bin: recycle,
                        ..Default::default()
                    };
                    let results = clean_items(&selected, &opts, &|| false);
                    let _ = write_report(&paths.reports(), &label, &results, now_unix());
                    let ok = results
                        .iter()
                        .filter(|r| {
                            matches!(
                                r.status,
                                wa_app::m2::clean::CleanStatus::Deleted
                                    | wa_app::m2::clean::CleanStatus::ScheduledOnReboot
                            )
                        })
                        .count();
                    let fail = results.len().saturating_sub(ok);
                    Ok((ok, fail, backup_note))
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.m2.cleaner_busy = false;
                app.m2.cleaner_cleaning = false;
                match res {
                    Ok((ok, fail, bk)) => {
                        app.m2.cleaner_items.clear();
                        app.m2.cleaner_scanned = false;
                        app.load_backup_entries(cx);
                        app.set_notice(
                            true,
                            format!("清理完成：成功 {ok} 项，跳过/失败 {fail} 项{bk}"),
                        );
                    }
                    Err(e) => app.set_notice(false, e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn render_m2_cleaners(&self, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let kind = self.m2.cleaner_tab;
        let do_backup = self.ctx.settings().m2_backup_before_clean;
        let recycle = self.ctx.settings().m2_recycle_bin;

        let sub_tabs = sliding_tabs(
            "m2-clean-tabs",
            vec![
                tr("垃圾文件清理", "Junk Cleaner").into(),
                tr("注册表清理", "Registry Cleaner").into(),
            ],
            if kind == CleanerKind::Junk { 0 } else { 1 },
            28.0,
            cx.listener(|this, idx: &usize, _, cx| {
                if this.m2.cleaner_busy {
                    return;
                }
                this.m2.cleaner_tab = if *idx == 0 {
                    CleanerKind::Junk
                } else {
                    CleanerKind::Registry
                };
                this.m2.cleaner_items.clear();
                this.m2.cleaner_scanned = false;
                this.m2.cleaner_warning = None;
                cx.notify();
            }),
        );

        let checked_cnt = self.m2.cleaner_items.iter().filter(|i| i.checked).count();
        let has_selected_cats = match kind {
            CleanerKind::Junk => !self.m2.junk_cats.is_empty(),
            CleanerKind::Registry => !self.m2.reg_cats.is_empty(),
        };
        let can_scan = !self.m2.cleaner_busy
            && !self.m2.cleaner_scanned
            && self.m2.cleaner_items.is_empty()
            && has_selected_cats;
        let scan_btn = action_button(
            "m2-clean-scan",
            if self.m2.cleaner_busy && !self.m2.cleaner_cleaning {
                tr("扫描中…", "Scanning…")
            } else {
                tr("立即扫描", "Scan Now")
            },
            Some(Glyph::Search),
            true,
            can_scan.then(|| {
                let e = cx.entity();
                move |_w: &mut Window, cx: &mut App| {
                    e.update(cx, |this, cx| {
                        let k = this.m2.cleaner_tab;
                        this.run_cleaner_scan(k, cx);
                        cx.notify();
                    });
                }
            }),
        );
        let clean_btn = action_button(
            "m2-clean-go",
            format!("{} ({checked_cnt})", tr("立即清理", "Clean Selected")),
            Some(Glyph::Uninstall),
            false,
            (!self.m2.cleaner_busy && checked_cnt > 0).then(|| {
                let e = cx.entity();
                move |_w: &mut Window, cx: &mut App| {
                    e.update(cx, |this, cx| {
                        this.run_cleaner_clean(cx);
                        cx.notify();
                    });
                }
            }),
        );

        // Persistent backup & recycle bin checkboxes
        let options_bar = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(14.))
                    .child(
                        Checkbox::new("m2-opt-backup")
                            .label(tr("清理前自动备份（可恢复）", "Auto-backup before clean"))
                            .checked(do_backup)
                            .on_change(cx.listener(|this, v, _, cx| {
                                this.ctx.settings_mut().m2_backup_before_clean = *v;
                                let _ = this.ctx.save_settings();
                                cx.notify();
                            })),
                    )
                    .child(
                        Checkbox::new("m2-opt-recycle")
                            .label(tr("文件放入回收站", "Move files to Recycle Bin"))
                            .checked(recycle)
                            .on_change(cx.listener(|this, v, _, cx| {
                                this.ctx.settings_mut().m2_recycle_bin = *v;
                                let _ = this.ctx.save_settings();
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.))
                    .child(scan_btn)
                    .child(clean_btn),
            );

        // Middle area: live radar while scanning/cleaning, results list if scanned, otherwise category selector grid
        let main_area: AnyElement = if self.m2.cleaner_busy {
            div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(14.))
                .child(scan_radar(p.accent, p.surface_2, self.m2.cleaner_cleaning))
                .child(
                    div()
                        .text_size(px(15.))
                        .font_semibold()
                        .text_color(p.fg)
                        .child(if self.m2.cleaner_cleaning {
                            tr(
                                "正在安全清理并备份选中项目…",
                                "Safely cleaning selected items…",
                            )
                        } else {
                            tr(
                                "正在深度扫描系统垃圾与无效项…",
                                "Deep scanning system junk & registry…",
                            )
                        }),
                )
                .into_any_element()
        } else if !self.m2.cleaner_items.is_empty() {
            let total_bytes: u64 = self
                .m2
                .cleaner_items
                .iter()
                .filter(|i| i.checked)
                .map(|i| i.size_bytes)
                .sum();
            let count = self.m2.cleaner_items.len();
            let items_arc = Arc::new(self.m2.cleaner_items.clone());

            let results_bar = div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(13.))
                        .font_semibold()
                        .text_color(p.fg)
                        .child(format!(
                            "已发现 {count} 项 · 已选 {checked_cnt} 项（{}）",
                            format_bytes(total_bytes)
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.))
                        .child(action_button(
                            "m2-res-all",
                            tr("全选", "Select All"),
                            None,
                            false,
                            (checked_cnt < count).then(|| {
                                let e = cx.entity();
                                move |_w: &mut Window, cx: &mut App| {
                                    e.update(cx, |this, cx| {
                                        for it in &mut this.m2.cleaner_items {
                                            it.checked = true;
                                        }
                                        cx.notify();
                                    });
                                }
                            }),
                        ))
                        .child(action_button(
                            "m2-res-none",
                            tr("取消全选", "Deselect"),
                            None,
                            false,
                            (checked_cnt > 0).then(|| {
                                let e = cx.entity();
                                move |_w: &mut Window, cx: &mut App| {
                                    e.update(cx, |this, cx| {
                                        for it in &mut this.m2.cleaner_items {
                                            it.checked = false;
                                        }
                                        cx.notify();
                                    });
                                }
                            }),
                        ))
                        .child(action_button(
                            "m2-clean-back",
                            tr("返回类别选择", "Back to Categories"),
                            None,
                            false,
                            Some({
                                let e = cx.entity();
                                move |_w: &mut Window, cx: &mut App| {
                                    e.update(cx, |this, cx| {
                                        this.m2.cleaner_items.clear();
                                        this.m2.cleaner_scanned = false;
                                        cx.notify();
                                    });
                                }
                            }),
                        )),
                );

            let list = uniform_list(
                "m2-cleaner-results",
                count,
                cx.processor(move |_this, range: std::ops::Range<usize>, _window, cx| {
                    let p = pal();
                    let hover_bg = row_hover_bg(p);
                    let press_bg = row_press_bg(p);
                    let mut out = Vec::with_capacity(range.len());
                    for i in range {
                        let it = &items_arc[i];
                        let checked = it.checked;
                        out.push(
                            div()
                                .id(ElementId::Name(format!("cl-res-{i}").into()))
                                .w_full()
                                .h(px(32.))
                                .pl(px(10.))
                                .pr(px(18.))
                                .gap(px(8.))
                                .flex()
                                .flex_row()
                                .items_center()
                                .border_b_1()
                                .border_color(p.separator)
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover_bg))
                                .active(move |s| s.bg(press_bg))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(entry) = this.m2.cleaner_items.get_mut(i) {
                                        entry.checked = !entry.checked;
                                    }
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .w(px(15.))
                                        .h(px(15.))
                                        .rounded(px(4.))
                                        .border_1()
                                        .border_color(if checked { p.accent } else { p.border })
                                        .bg(if checked { p.accent } else { p.surface })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .when(checked, |el| {
                                            el.child(icon(Glyph::Check, 10.0, p.on_accent))
                                        }),
                                )
                                .child(pill(it.category.clone(), p.muted, p.surface_2))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(12.5))
                                        .text_color(p.body)
                                        .truncate()
                                        .child(it.path.clone()),
                                )
                                .when(it.size_bytes > 0, |el| {
                                    el.child(
                                        div()
                                            .w(px(74.))
                                            .flex_shrink_0()
                                            .text_right()
                                            .text_size(px(12.))
                                            .text_color(p.muted)
                                            .child(format_bytes(it.size_bytes)),
                                    )
                                })
                                .into_any_element(),
                        );
                    }
                    out
                }),
            )
            .track_scroll(&self.m2.cleaner_scroll)
            .size_full();

            div()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(results_bar)
                .child(uniform_list_with_scrollbar(
                    "m2-cleaner-sb",
                    list,
                    &self.m2.cleaner_scroll,
                ))
                .into_any_element()
        } else {
            // Category selector cards (Windows + 17 Web Browsers with real icons, or 16 Registry cats)
            let mut body_col = div()
                .w_full()
                .min_w_0()
                .pr(px(16.))
                .flex()
                .flex_col()
                .gap(px(12.));
            if kind == CleanerKind::Junk {
                let win_sel = JunkCategory::WINDOWS
                    .iter()
                    .filter(|c| self.m2.junk_cats.contains(c))
                    .count();
                let br_sel = JunkCategory::BROWSERS
                    .iter()
                    .filter(|c| self.m2.junk_cats.contains(c))
                    .count();
                let mk_junk_grid = |cats: &[JunkCategory], is_browser: bool| {
                    let mut g = div().w_full().flex().flex_col().gap(px(6.));
                    for chunk in cats.chunks(3) {
                        let mut r = div().w_full().flex().flex_row().gap(px(6.));
                        for &cat in chunk {
                            let sel = self.m2.junk_cats.contains(&cat);
                            let lbl = if i18n::is_english() {
                                cat.label_en()
                            } else {
                                cat.label_zh()
                            };
                            let icon_el: Option<AnyElement> = if is_browser
                                || matches!(
                                    cat,
                                    JunkCategory::IeCache | JunkCategory::LegacyEdgeCache
                                ) {
                                Some(
                                    cached_browser_icon(cat)
                                        .map(|ri| {
                                            img(ri)
                                                .w(px(18.))
                                                .h(px(18.))
                                                .rounded(px(4.))
                                                .into_any_element()
                                        })
                                        .unwrap_or_else(|| icon(Glyph::Browser, 16.0, p.muted)),
                                )
                            } else {
                                None
                            };
                            let tile_hover = if sel {
                                with_alpha(p.accent, if p.dark { 0.24 } else { 0.16 })
                            } else {
                                subtle_hover_bg(p)
                            };
                            let tile_press = row_press_bg(p);
                            r = r.child(
                                div()
                                    .id(ElementId::Name(format!("jcat-{cat:?}").into()))
                                    .relative()
                                    .flex_1()
                                    .min_w_0()
                                    .min_h(px(40.))
                                    .px(px(10.))
                                    .py(px(6.))
                                    .rounded(px(10.))
                                    .bg(if sel { p.accent_tint } else { p.surface_2 })
                                    .border_1()
                                    .border_color(if sel { p.accent } else { p.border })
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(tile_hover))
                                    .active(move |s| s.bg(tile_press).top(px(1.)))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !this.m2.junk_cats.remove(&cat) {
                                            this.m2.junk_cats.insert(cat);
                                        }
                                        this.m2.cleaner_scanned = false;
                                        cx.notify();
                                    }))
                                    .when_some(icon_el, |el, ic| el.child(ic))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(12.5))
                                            .when(sel, |el| el.font_semibold())
                                            .text_color(if sel { p.accent } else { p.fg })
                                            .child(lbl),
                                    ),
                            );
                        }
                        for _ in chunk.len()..3 {
                            r = r.child(div().flex_1());
                        }
                        g = g.child(r);
                    }
                    g
                };

                body_col = body_col
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_semibold()
                                    .text_color(p.fg)
                                    .child(format!(
                                        "Windows 清理 ({win_sel}/{})",
                                        JunkCategory::WINDOWS.len()
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(6.))
                                    .child(action_button(
                                        "j-all",
                                        tr("全选", "All"),
                                        None,
                                        false,
                                        Some({
                                            let e = cx.entity();
                                            move |_w: &mut Window, cx: &mut App| {
                                                e.update(cx, |this, cx| {
                                                    for c in JunkCategory::WINDOWS
                                                        .iter()
                                                        .chain(JunkCategory::BROWSERS.iter())
                                                    {
                                                        this.m2.junk_cats.insert(*c);
                                                    }
                                                    this.m2.cleaner_scanned = false;
                                                    cx.notify();
                                                });
                                            }
                                        }),
                                    ))
                                    .child(action_button(
                                        "j-none",
                                        tr("清空", "None"),
                                        None,
                                        false,
                                        Some({
                                            let e = cx.entity();
                                            move |_w: &mut Window, cx: &mut App| {
                                                e.update(cx, |this, cx| {
                                                    this.m2.junk_cats.clear();
                                                    this.m2.cleaner_scanned = false;
                                                    cx.notify();
                                                });
                                            }
                                        }),
                                    )),
                            ),
                    )
                    .child(mk_junk_grid(&JunkCategory::WINDOWS, false))
                    .child(
                        div()
                            .pt(px(4.))
                            .text_size(px(13.5))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(format!(
                                "Web 浏览器清理 ({br_sel}/{})",
                                JunkCategory::BROWSERS.len()
                            )),
                    )
                    .child(mk_junk_grid(&JunkCategory::BROWSERS, true));
            } else {
                let mut g = div().w_full().flex().flex_col().gap(px(6.));
                for chunk in RegCategory::ALL.chunks(3) {
                    let mut r = div().w_full().flex().flex_row().gap(px(6.));
                    for &cat in chunk {
                        let sel = self.m2.reg_cats.contains(&cat);
                        let lbl = if i18n::is_english() {
                            cat.label_en()
                        } else {
                            cat.label_zh()
                        };
                        let tile_hover = if sel {
                            with_alpha(p.accent, if p.dark { 0.24 } else { 0.16 })
                        } else {
                            subtle_hover_bg(p)
                        };
                        let tile_press = row_press_bg(p);
                        r = r.child(
                            div()
                                .id(ElementId::Name(format!("rcat-{cat:?}").into()))
                                .relative()
                                .flex_1()
                                .min_w_0()
                                .min_h(px(40.))
                                .px(px(10.))
                                .py(px(6.))
                                .rounded(px(10.))
                                .bg(if sel { p.accent_tint } else { p.surface_2 })
                                .border_1()
                                .border_color(if sel { p.accent } else { p.border })
                                .cursor_pointer()
                                .hover(move |s| s.bg(tile_hover))
                                .active(move |s| s.bg(tile_press).top(px(1.)))
                                .flex()
                                .items_center()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if !this.m2.reg_cats.remove(&cat) {
                                        this.m2.reg_cats.insert(cat);
                                    }
                                    this.m2.cleaner_scanned = false;
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(12.5))
                                        .when(sel, |el| el.font_semibold())
                                        .text_color(if sel { p.accent } else { p.fg })
                                        .child(lbl),
                                ),
                        );
                    }
                    for _ in chunk.len()..3 {
                        r = r.child(div().flex_1());
                    }
                    g = g.child(r);
                }
                body_col = body_col
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_semibold()
                                    .text_color(p.fg)
                                    .child(format!(
                                        "注册表失效项类别 ({}/{})",
                                        self.m2.reg_cats.len(),
                                        RegCategory::ALL.len()
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(6.))
                                    .child(action_button(
                                        "r-all",
                                        tr("全选", "All"),
                                        None,
                                        false,
                                        Some({
                                            let e = cx.entity();
                                            move |_w: &mut Window, cx: &mut App| {
                                                e.update(cx, |this, cx| {
                                                    for c in RegCategory::ALL {
                                                        this.m2.reg_cats.insert(c);
                                                    }
                                                    this.m2.cleaner_scanned = false;
                                                    cx.notify();
                                                });
                                            }
                                        }),
                                    ))
                                    .child(action_button(
                                        "r-safe",
                                        tr("默认安全", "Safe Default"),
                                        None,
                                        false,
                                        Some({
                                            let e = cx.entity();
                                            move |_w: &mut Window, cx: &mut App| {
                                                e.update(cx, |this, cx| {
                                                    this.m2.reg_cats.clear();
                                                    for c in RegCategory::ALL {
                                                        if c.default_checked() {
                                                            this.m2.reg_cats.insert(c);
                                                        }
                                                    }
                                                    this.m2.cleaner_scanned = false;
                                                    cx.notify();
                                                });
                                            }
                                        }),
                                    )),
                            ),
                    )
                    .child(g);
            }

            div()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .w_full()
                .overflow_y_scrollbar()
                .child(body_col.pr(px(16.)))
                .into_any_element()
        };

        card()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .overflow_hidden()
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(sub_tabs),
            )
            .child(options_bar)
            .when_some(self.m2.cleaner_warning.clone(), |el, w| {
                el.child(
                    inset_card()
                        .w_full()
                        .min_w_0()
                        .px(px(12.))
                        .py(px(7.))
                        .border_color(with_alpha(p.warn, 0.5))
                        .text_size(px(12.5))
                        .text_color(p.warn)
                        .child(w),
                )
            })
            .child(divider())
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(main_area),
            )
    }
}

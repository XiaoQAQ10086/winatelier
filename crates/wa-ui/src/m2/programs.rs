//! M2 Installed Programs view + v46-rc clickable detail card + Uninstall &
//! Leftover Cleanup Wizard modal.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use wa_app::m2::apps::{self, AppListMode, AppSortColumn};
use wa_app::m2::backup::create_backup;
use wa_app::m2::clean::{CleanOptions, CleanStatus, clean_items, write_report};
use wa_app::m2::data::{DataPaths, now_unix, read_json};
use wa_app::m2::leftover::{ScanOptions, scan_leftovers};
use wa_app::m2::uninstall::{ExecOptions, build_uninstall_plan, execute_plan};
use wa_app::m2::{open_folder, open_regedit_key, open_url};
use wa_core::m2::{InstalledApp, LeftoverRuleSet};

use crate::i18n::tr;
use crate::icons::{Glyph, icon, scan_radar, sliding_segmented_toned, spring_sheet};
use crate::m2::{WizardState, WizardStep, cached_app_icon, format_bytes};
use crate::theme::{
    floating_surface, hairline_border, modal_scrim, modal_shadows, pal, row_hover_bg, row_press_bg,
    with_alpha,
};
use crate::widgets::{
    action_button, card, danger_button, divider, inset_card, pill, small_button,
    uniform_list_with_scrollbar,
};
use crate::{ContextAction, ContextMenuEntry, ContextMenuState, GAP, WinAtelierApp};

impl WinAtelierApp {
    fn filtered_m2_apps(&self) -> Vec<InstalledApp> {
        let mut list = apps::filter_apps(&self.m2.apps, &self.m2.hidden_keys, self.m2.mode);
        let q = self.m2.query.trim().to_lowercase();
        if !q.is_empty() {
            list.retain(|a| {
                a.name.to_lowercase().contains(&q)
                    || a.publisher.to_lowercase().contains(&q)
                    || a.version.to_lowercase().contains(&q)
                    || a.install_path.to_lowercase().contains(&q)
            });
        }
        apps::sort_apps(&mut list, self.m2.sort_col, self.m2.sort_desc);
        list
    }

    pub fn open_m2_wizard(
        &mut self,
        targets: Vec<InstalledApp>,
        leftovers_only: bool,
        cx: &mut Context<Self>,
    ) {
        if targets.is_empty() {
            return;
        }
        let step = if leftovers_only {
            WizardStep::ScanningLeftovers
        } else {
            WizardStep::Confirm
        };
        self.m2.wizard_gen = self.m2.wizard_gen.wrapping_add(1);
        self.m2.wizard = Some(WizardState {
            targets,
            step,
            quiet: false,
            advanced_scan: true,
            leftovers: Vec::new(),
            log_lines: Vec::new(),
            summary: String::new(),
        });
        if leftovers_only {
            self.m2_wizard_scan_leftovers(cx);
        }
    }

    fn m2_wizard_run_uninstaller(&mut self, cx: &mut Context<Self>) {
        let Some(ref mut wiz) = self.m2.wizard else {
            return;
        };
        wiz.step = WizardStep::RunningUninstaller;
        let targets = wiz.targets.clone();
        let quiet = wiz.quiet;
        cx.spawn(async move |this, cx| {
            let (logs, any_failed) = cx
                .background_executor()
                .spawn(async move {
                    let mut out = Vec::new();
                    let mut failed = false;
                    for app in &targets {
                        if let Some(plan) = build_uninstall_plan(app, quiet) {
                            let res = execute_plan(&plan, &ExecOptions::default());
                            let ok = res.started
                                && !res.canceled
                                && !res.timed_out
                                && res.error.is_none()
                                && res
                                    .exit_code
                                    .is_none_or(|c| matches!(c, 0 | 3010 | 1641 | 194));
                            if !ok {
                                failed = true;
                            }
                            let summary = if let Some(ref err) = res.error {
                                format!("失败：{err}")
                            } else if res.canceled {
                                "用户已取消卸载".to_string()
                            } else if res.timed_out {
                                "卸载等待超时".to_string()
                            } else if let Some(code) = res.exit_code {
                                if ok {
                                    format!("卸载完成（退出码 {code}）")
                                } else {
                                    format!("卸载返回非零退出码 {code}")
                                }
                            } else if res.started {
                                "已启动卸载程序".to_string()
                            } else {
                                "未能启动卸载程序".to_string()
                            };
                            out.push(format!("{} → {summary}", app.name));
                        } else {
                            out.push(format!("{} → 未找到卸载命令，将直接扫描残留", app.name));
                        }
                    }
                    (out, failed)
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                if let Some(ref mut wiz) = app.m2.wizard {
                    wiz.log_lines.extend(logs);
                    if any_failed {
                        wiz.log_lines.push(
                            "⚠ 卸载程序未返回正常完成（可能已取消或出错），扫描出的残留将默认不勾选，请谨慎核对".into(),
                        );
                    }
                    wiz.step = WizardStep::ScanningLeftovers;
                }
                app.m2_wizard_scan_leftovers(cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn m2_wizard_scan_leftovers(&mut self, cx: &mut Context<Self>) {
        let Some(ref wiz) = self.m2.wizard else {
            return;
        };
        let targets = wiz.targets.clone();
        let advanced_scan = wiz.advanced_scan;
        let uninst_failed = wiz.log_lines.iter().any(|l| l.starts_with("⚠"));
        let data_dir = self.ctx.data_dir().to_path_buf();
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move {
                    let mut all = Vec::new();
                    let rules_path = DataPaths::new(&data_dir).rules().join("leftovers.json");
                    let rules: LeftoverRuleSet =
                        read_json(&rules_path).unwrap_or(LeftoverRuleSet {
                            schema: 1,
                            apps: Vec::new(),
                        });
                    let opts = ScanOptions {
                        advanced: advanced_scan,
                        ..Default::default()
                    };
                    for app in &targets {
                        let mut items = scan_leftovers(app, &rules, &opts, &|| false);
                        if uninst_failed {
                            for it in &mut items {
                                it.checked = false;
                            }
                        }
                        all.extend(items);
                    }
                    all
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                if let Some(ref mut wiz) = app.m2.wizard {
                    wiz.leftovers = found;
                    wiz.step = WizardStep::ReviewLeftovers;
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn m2_wizard_clean_leftovers(&mut self, cx: &mut Context<Self>) {
        let Some(ref mut wiz) = self.m2.wizard else {
            return;
        };
        let selected: Vec<_> = wiz
            .leftovers
            .iter()
            .filter(|i| i.checked)
            .cloned()
            .collect();
        let label = wiz
            .targets
            .first()
            .map(|a| format!("卸载残留：{}", a.name))
            .unwrap_or_else(|| "卸载残留".into());
        if selected.is_empty() {
            wiz.summary = "未勾选残留项，已完成卸载流程".into();
            wiz.step = WizardStep::Done;
            return;
        }
        wiz.step = WizardStep::Cleaning;
        let data_dir = self.ctx.data_dir().to_path_buf();
        let do_backup = self.ctx.settings().m2_backup_before_clean;
        let recycle = self.ctx.settings().m2_recycle_bin;

        cx.spawn(async move |this, cx| {
            let summary = cx
                .background_executor()
                .spawn(async move {
                    let paths = DataPaths::new(&data_dir);
                    let mut bk = String::new();
                    if do_backup {
                        match create_backup(&paths.backups(), &label, &selected, now_unix()) {
                            Ok(m) => bk = format!("（已备份 {}）", m.id),
                            Err(e) => return format!("备份失败，已跳过残留清理：{e}"),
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
                                CleanStatus::Deleted | CleanStatus::ScheduledOnReboot
                            )
                        })
                        .count();
                    let fail = results.len().saturating_sub(ok);
                    format!("残留清理完成：成功 {ok} 项，跳过/失败 {fail} 项{bk}")
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                if let Some(ref mut wiz) = app.m2.wizard {
                    wiz.summary = summary.clone();
                    wiz.step = WizardStep::Done;
                }
                app.load_backup_entries(cx);
                app.set_notice(true, summary);
                app.m2_load_apps(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_app_context_menu(&mut self, reg_key: String, x: f32, y: f32) {
        self.m2.selected_key = Some(reg_key.clone());
        let Some(app) = self.m2.app_by_key(&reg_key).cloned() else {
            return;
        };
        let is_hidden = self.m2.hidden_keys.contains(&app.reg_key.to_lowercase());
        let app_uninst = app.clone();
        let app_scan = app.clone();
        let rk_open = app.reg_key.clone();
        let rk_hide = app.reg_key.clone();

        let mut entries = vec![
            ContextMenuEntry::Action {
                label: tr("卸载程序", "Uninstall").into(),
                danger: true,
                action: ContextAction::Custom(Rc::new(move |this, _, cx| {
                    this.open_m2_wizard(vec![app_uninst.clone()], false, cx);
                })),
            },
            ContextMenuEntry::Action {
                label: tr("仅扫描残留项", "Scan Leftovers Only").into(),
                danger: false,
                action: ContextAction::Custom(Rc::new(move |this, _, cx| {
                    this.open_m2_wizard(vec![app_scan.clone()], true, cx);
                })),
            },
            ContextMenuEntry::Separator,
        ];
        if !app.install_path.is_empty() {
            let folder = app.install_path.clone();
            entries.push(ContextMenuEntry::Action {
                label: tr("打开安装位置", "Open Install Folder").into(),
                danger: false,
                action: ContextAction::Custom(Rc::new(move |this, _, _| {
                    if let Err(e) = open_folder(&folder) {
                        this.set_notice(false, e);
                    }
                })),
            });
        }
        entries.push(ContextMenuEntry::Action {
            label: tr("打开注册表位置", "Open Registry Location").into(),
            danger: false,
            action: ContextAction::Custom(Rc::new(move |this, _, _| {
                if let Err(e) = open_regedit_key(&rk_open) {
                    this.set_notice(false, e);
                }
            })),
        });
        entries.push(ContextMenuEntry::Action {
            label: if is_hidden {
                tr("恢复显示到主列表", "Show in Main List")
            } else {
                tr("从主列表隐藏", "Hide from Main List")
            }
            .into(),
            danger: false,
            action: ContextAction::Custom(Rc::new(move |this, _, _| {
                let low = rk_hide.to_lowercase();
                if is_hidden {
                    this.m2.hidden_keys.remove(&low);
                } else {
                    this.m2.hidden_keys.insert(low);
                }
                let paths = DataPaths::new(this.ctx.data_dir());
                let _ = apps::save_hidden(&paths.hidden(), &this.m2.hidden_keys);
            })),
        });
        self.context_menu = Some(ContextMenuState {
            x,
            y,
            title: Some(app.name),
            entries,
        });
    }

    pub fn render_m2_programs(&self, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let filtered = self.filtered_m2_apps();
        let count = filtered.len();
        let checked_cnt = self.m2.checked_keys.len();

        let mode_idx = match self.m2.mode {
            AppListMode::Main => 0,
            AppListMode::Components => 1,
            AppListMode::All => 2,
        };
        let mode_seg = div()
            .w(px(260.))
            .flex_shrink_0()
            .child(sliding_segmented_toned(
                "m2-mode-seg",
                vec![
                    (tr("主列表", "Main").into(), true),
                    (tr("组件/隐藏", "Components").into(), true),
                    (tr("全部", "All").into(), true),
                ],
                Some(mode_idx),
                None,
                28.0,
                cx.listener(|this, idx: &usize, _, cx| {
                    this.m2.mode = match *idx {
                        0 => AppListMode::Main,
                        1 => AppListMode::Components,
                        _ => AppListMode::All,
                    };
                    cx.notify();
                }),
            ));

        let toolbar = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.m2_query_input)),
            )
            .child(mode_seg)
            .child(action_button(
                "m2-refresh",
                if self.m2.apps_loading {
                    tr("扫描中…", "Loading…")
                } else {
                    tr("刷新", "Refresh")
                },
                Some(Glyph::Refresh),
                false,
                (!self.m2.apps_loading).then(|| {
                    let e = cx.entity();
                    move |_w: &mut Window, cx: &mut App| {
                        e.update(cx, |this, cx| {
                            this.m2_load_apps(cx);
                            cx.notify();
                        });
                    }
                }),
            ))
            .when(checked_cnt > 0, |el| {
                el.child(danger_button(
                    "m2-batch-uninst",
                    format!("{} ({checked_cnt})", tr("批量卸载", "Batch Uninstall")),
                    Some(Glyph::Uninstall),
                    Some({
                        let e = cx.entity();
                        move |_w: &mut Window, cx: &mut App| {
                            e.update(cx, |this, cx| {
                                let targets: Vec<InstalledApp> = this
                                    .m2
                                    .apps
                                    .iter()
                                    .filter(|a| this.m2.checked_keys.contains(&a.reg_key))
                                    .cloned()
                                    .collect();
                                this.open_m2_wizard(targets, false, cx);
                                cx.notify();
                            });
                        }
                    }),
                ))
            });

        // Sortable column header
        let sort_col = |id: &'static str,
                        lbl: &'static str,
                        col: AppSortColumn,
                        w: Option<f32>,
                        right: bool| {
            let active = self.m2.sort_col == col;
            let arrow = if active {
                if self.m2.sort_desc { " ▼" } else { " ▲" }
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
                .active(move |s| s.text_color(p.accent))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.m2.sort_col == col {
                        this.m2.sort_desc = !this.m2.sort_desc;
                    } else {
                        this.m2.sort_col = col;
                        this.m2.sort_desc =
                            matches!(col, AppSortColumn::Size | AppSortColumn::InstallDate);
                    }
                    cx.notify();
                }))
                .child(format!("{lbl}{arrow}"));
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

        let table_hdr = div()
            .w_full()
            .min_w_0()
            .h(px(34.))
            .pl(px(12.))
            .pr(px(18.))
            .gap(px(10.))
            .flex()
            .flex_row()
            .items_center()
            .child(div().w(px(22.)).flex_shrink_0())
            .child(sort_col(
                "m2h-name",
                tr("程序名称", "Program"),
                AppSortColumn::Name,
                None,
                false,
            ))
            .child(sort_col(
                "m2h-ver",
                tr("版本", "Version"),
                AppSortColumn::Version,
                Some(100.0),
                false,
            ))
            .child(sort_col(
                "m2h-pub",
                tr("发布者", "Publisher"),
                AppSortColumn::Publisher,
                Some(150.0),
                false,
            ))
            .child(sort_col(
                "m2h-size",
                tr("大小", "Size"),
                AppSortColumn::Size,
                Some(84.0),
                true,
            ))
            .child(sort_col(
                "m2h-date",
                tr("安装日期", "Date"),
                AppSortColumn::InstallDate,
                Some(92.0),
                true,
            ));

        let apps_arc = Arc::new(filtered);
        let sel_key = self.m2.selected_key.clone();
        let checked_keys = self.m2.checked_keys.clone();

        let list_body: AnyElement = if self.m2.apps_loading && !self.m2.apps_loaded {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.))
                .text_color(p.muted)
                .child(tr("正在扫描已安装程序…", "Scanning installed programs…"))
                .into_any_element()
        } else {
            uniform_list(
                "m2-apps-list",
                count,
                cx.processor(move |_this, range: std::ops::Range<usize>, _window, cx| {
                    let p = pal();
                    let hover_bg = row_hover_bg(p);
                    let press_bg = row_press_bg(p);
                    let mut out = Vec::with_capacity(range.len());
                    for i in range {
                        let a = &apps_arc[i];
                        let rk = a.reg_key.clone();
                        let rk_chk = rk.clone();
                        let rk_ctx = rk.clone();
                        let is_sel = sel_key
                            .as_deref()
                            .is_some_and(|s| s.eq_ignore_ascii_case(&rk));
                        let is_chk = checked_keys.contains(&rk);
                        let icon_el: AnyElement = cached_app_icon(&a.icon_path, a.icon_index, 32)
                            .map(|ri| {
                                img(ri)
                                    .w(px(20.))
                                    .h(px(20.))
                                    .rounded(px(4.))
                                    .into_any_element()
                            })
                            .unwrap_or_else(|| icon(Glyph::Uninstall, 16.0, p.muted));
                        let size_txt = a
                            .estimated_kb
                            .map(|kb| format_bytes(kb as u64 * 1024))
                            .unwrap_or_else(|| "—".into());
                        let date_txt = if a.install_date.len() == 8 && a.install_date.is_ascii() {
                            format!(
                                "{}-{}-{}",
                                &a.install_date[0..4],
                                &a.install_date[4..6],
                                &a.install_date[6..8]
                            )
                        } else {
                            "—".into()
                        };
                        out.push(
                            div()
                                .id(ElementId::Name(format!("m2a-{i}").into()))
                                .w_full()
                                .min_w_0()
                                .h(px(36.))
                                .pl(px(12.))
                                .pr(px(18.))
                                .gap(px(10.))
                                .flex()
                                .flex_row()
                                .items_center()
                                .bg(if is_sel {
                                    p.accent_tint
                                } else {
                                    with_alpha(p.surface, 0.0)
                                })
                                .border_b_1()
                                .border_color(p.separator)
                                .cursor_pointer()
                                .when(!is_sel, |el| el.hover(move |s| s.bg(hover_bg)))
                                .active(move |s| s.bg(press_bg))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.m2.selected_key = Some(rk.clone());
                                    cx.notify();
                                }))
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                        this.open_app_context_menu(
                                            rk_ctx.clone(),
                                            f32::from(ev.position.x),
                                            f32::from(ev.position.y),
                                        );
                                        cx.notify();
                                    }),
                                )
                                .child(
                                    div()
                                        .id(ElementId::Name(format!("m2a-chk-{i}").into()))
                                        .w(px(22.))
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            if !this.m2.checked_keys.remove(&rk_chk) {
                                                this.m2.checked_keys.insert(rk_chk.clone());
                                            }
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .w(px(15.))
                                                .h(px(15.))
                                                .rounded(px(4.))
                                                .border_1()
                                                .border_color(if is_chk {
                                                    p.accent
                                                } else {
                                                    p.border
                                                })
                                                .bg(if is_chk { p.accent } else { p.surface })
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .when(is_chk, |el| {
                                                    el.child(icon(Glyph::Check, 10.0, p.on_accent))
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(icon_el)
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_semibold()
                                                .text_color(if is_sel { p.accent } else { p.fg })
                                                .truncate()
                                                .child(a.name.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .w(px(100.))
                                        .flex_shrink_0()
                                        .text_size(px(12.))
                                        .text_color(p.muted)
                                        .truncate()
                                        .child(a.version.clone()),
                                )
                                .child(
                                    div()
                                        .w(px(150.))
                                        .flex_shrink_0()
                                        .text_size(px(12.))
                                        .text_color(p.muted)
                                        .truncate()
                                        .child(a.publisher.clone()),
                                )
                                .child(
                                    div()
                                        .w(px(84.))
                                        .flex_shrink_0()
                                        .text_right()
                                        .text_size(px(12.5))
                                        .text_color(p.body)
                                        .child(size_txt),
                                )
                                .child(
                                    div()
                                        .w(px(92.))
                                        .flex_shrink_0()
                                        .text_right()
                                        .text_size(px(12.))
                                        .text_color(p.muted)
                                        .child(date_txt),
                                )
                                .into_any_element(),
                        );
                    }
                    out
                }),
            )
            .track_scroll(&self.m2.app_scroll)
            .size_full()
            .into_any_element()
        };

        // v46-rc bottom Detail Card: 40x40 real icon, arch badge, 3 clickable hyperlinks + Uninstall button
        let detail_card = if let Some(app) = self
            .m2
            .selected_key
            .as_deref()
            .and_then(|k| self.m2.app_by_key(k))
            .cloned()
        {
            let icon_40: AnyElement = cached_app_icon(&app.icon_path, app.icon_index, 32)
                .map(|ri| {
                    img(ri)
                        .w(px(36.))
                        .h(px(36.))
                        .rounded(px(8.))
                        .into_any_element()
                })
                .unwrap_or_else(|| icon(Glyph::Uninstall, 22.0, p.accent));
            let arch = if app.type64 { "64 位" } else { "32 位" };
            let inst_path = app.install_path.clone();
            let reg_key = app.reg_key.clone();
            let web_url = app.url.clone();
            let app_for_uninst = app.clone();

            type AppClickCb = Box<dyn Fn(&mut WinAtelierApp)>;
            let link_row =
                |id: &'static str, k: &'static str, val: String, on_click: Option<AppClickCb>| {
                    let has_val = !val.is_empty();
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .w(px(72.))
                                .flex_shrink_0()
                                .text_size(px(12.))
                                .font_semibold()
                                .text_color(p.muted)
                                .child(k),
                        )
                        .child(
                            div()
                                .id(id)
                                .flex_1()
                                .min_w_0()
                                .text_size(px(12.5))
                                .text_color(if has_val { p.accent } else { p.muted })
                                .truncate()
                                .when(has_val, |el| {
                                    if let Some(cb) = on_click {
                                        el.cursor_pointer()
                                            .hover(move |s| s.text_color(p.accent_hover))
                                            .active(|s| s.opacity(0.75))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cb(this);
                                                cx.notify();
                                            }))
                                    } else {
                                        el
                                    }
                                })
                                .child(if has_val {
                                    format!("{val} ↗")
                                } else {
                                    tr("未记录", "Not recorded").to_string()
                                }),
                        )
                };

            card()
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .p(px(14.))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(14.))
                .child(
                    div()
                        .w(px(44.))
                        .h(px(44.))
                        .rounded(px(10.))
                        .bg(p.surface_2)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .child(icon_40),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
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
                                        .text_size(px(14.))
                                        .font_semibold()
                                        .text_color(p.fg)
                                        .truncate()
                                        .child(app.name.clone()),
                                )
                                .child(pill(arch, p.accent, p.accent_tint))
                                .when(!app.version.is_empty(), |el| {
                                    el.child(pill(app.version.clone(), p.muted, p.surface_2))
                                }),
                        )
                        .child(link_row(
                            "m2d-folder",
                            tr("安装位置", "Location"),
                            inst_path.clone(),
                            (!inst_path.is_empty()).then(|| -> Box<dyn Fn(&mut WinAtelierApp)> {
                                Box::new(move |this| {
                                    if let Err(e) = open_folder(&inst_path) {
                                        this.set_notice(false, e);
                                    }
                                })
                            }),
                        ))
                        .child(link_row(
                            "m2d-reg",
                            tr("注册表项", "Registry"),
                            reg_key.clone(),
                            (!reg_key.is_empty()).then(|| -> Box<dyn Fn(&mut WinAtelierApp)> {
                                Box::new(move |this| {
                                    if let Err(e) = open_regedit_key(&reg_key) {
                                        this.set_notice(false, e);
                                    }
                                })
                            }),
                        ))
                        .child(link_row(
                            "m2d-url",
                            tr("官方网站", "Website"),
                            web_url.clone(),
                            (!web_url.is_empty()).then(|| -> Box<dyn Fn(&mut WinAtelierApp)> {
                                Box::new(move |this| {
                                    let target = if web_url.starts_with("http://")
                                        || web_url.starts_with("https://")
                                    {
                                        web_url.clone()
                                    } else {
                                        format!("https://{web_url}")
                                    };
                                    if let Err(e) = open_url(&target) {
                                        this.set_notice(false, e);
                                    }
                                })
                            }),
                        )),
                )
                .child(danger_button(
                    "m2d-uninstall",
                    tr("卸载程序", "Uninstall"),
                    Some(Glyph::Uninstall),
                    Some({
                        let e = cx.entity();
                        move |_w: &mut Window, cx: &mut App| {
                            e.update(cx, |this, cx| {
                                this.open_m2_wizard(vec![app_for_uninst.clone()], false, cx);
                                cx.notify();
                            });
                        }
                    }),
                ))
        } else {
            card()
                .w_full()
                .p(px(14.))
                .text_size(px(12.5))
                .text_color(p.muted)
                .child(tr(
                    "点击上方任意程序查看图标、安装位置、注册表项与官网；右键程序可卸载或仅扫描残留",
                    "Select a program above for details; right-click for uninstall or leftover scan",
                ))
        };

        div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(toolbar)
            .child(
                card()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(table_hdr)
                    .child(divider())
                    .child(uniform_list_with_scrollbar(
                        "m2-apps-sb",
                        list_body,
                        &self.m2.app_scroll,
                    )),
            )
            .child(detail_card)
    }

    pub fn render_m2_wizard_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let Some(ref wiz) = self.m2.wizard else {
            return div().into_any_element();
        };
        let title = if wiz.targets.len() == 1 {
            format!("卸载与残留清理 · {}", wiz.targets[0].name)
        } else {
            format!("批量卸载与残留清理 · {} 个程序", wiz.targets.len())
        };

        let body: AnyElement = match wiz.step {
            WizardStep::Confirm => div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(div().text_size(px(13.)).text_color(p.body).child(
                    "将依次调用程序自带卸载器，随后自动深度扫描文件与注册表残留并支持清理前备份",
                ))
                .child(
                    Checkbox::new("wiz-quiet")
                        .label(tr(
                            "尽量使用静默卸载参数",
                            "Prefer quiet uninstall when supported",
                        ))
                        .checked(wiz.quiet)
                        .on_change(cx.listener(|this, v, _, cx| {
                            if let Some(ref mut w) = this.m2.wizard {
                                w.quiet = *v;
                            }
                            cx.notify();
                        })),
                )
                .child(
                    Checkbox::new("wiz-advanced-scan")
                        .label(tr(
                            "卸载后执行高级深度残留扫描（匹配关联目录与注册表）",
                            "Run advanced leftover scan after uninstaller completes",
                        ))
                        .checked(wiz.advanced_scan)
                        .on_change(cx.listener(|this, v, _, cx| {
                            if let Some(ref mut w) = this.m2.wizard {
                                w.advanced_scan = *v;
                            }
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .justify_end()
                        .gap(px(8.))
                        .child(action_button(
                            "wiz-cancel",
                            tr("取消", "Cancel"),
                            None,
                            false,
                            Some({
                                let e = cx.entity();
                                move |_w: &mut Window, cx: &mut App| {
                                    e.update(cx, |this, cx| {
                                        this.m2.wizard = None;
                                        cx.notify();
                                    });
                                }
                            }),
                        ))
                        .child(danger_button(
                            "wiz-start",
                            tr("开始卸载并扫描残留", "Start Uninstall & Scan"),
                            Some(Glyph::Uninstall),
                            Some({
                                let e = cx.entity();
                                move |_w: &mut Window, cx: &mut App| {
                                    e.update(cx, |this, cx| {
                                        this.m2_wizard_run_uninstaller(cx);
                                        cx.notify();
                                    });
                                }
                            }),
                        )),
                )
                .into_any_element(),

            WizardStep::RunningUninstaller
            | WizardStep::ScanningLeftovers
            | WizardStep::Cleaning => {
                let msg = match wiz.step {
                    WizardStep::RunningUninstaller => {
                        "正在运行程序卸载器，请在弹出的卸载窗口中完成操作…"
                    }
                    WizardStep::ScanningLeftovers => "正在深度扫描文件与注册表残留项…",
                    _ => "正在备份并清理选中的残留项…",
                };
                div()
                    .w_full()
                    .h(px(220.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(14.))
                    .child(scan_radar(
                        p.accent,
                        p.surface_2,
                        wiz.step == WizardStep::Cleaning,
                    ))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(msg),
                    )
                    .into_any_element()
            }

            WizardStep::ReviewLeftovers => {
                let checked = wiz.leftovers.iter().filter(|i| i.checked).count();
                let mut list = div().w_full().flex().flex_col().gap(px(4.));
                let lo_hover = row_hover_bg(p);
                let lo_press = row_press_bg(p);
                for (i, item) in wiz.leftovers.iter().enumerate() {
                    let is_c = item.checked;
                    list = list.child(
                        inset_card()
                            .id(ElementId::Name(format!("wiz-lo-{i}").into()))
                            .w_full()
                            .px(px(10.))
                            .py(px(6.))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.))
                            .cursor_pointer()
                            .hover(move |s| s.bg(lo_hover))
                            .active(move |s| s.bg(lo_press))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(ref mut w) = this.m2.wizard
                                    && let Some(it) = w.leftovers.get_mut(i)
                                {
                                    it.checked = !it.checked;
                                }
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .w(px(14.))
                                    .h(px(14.))
                                    .rounded(px(4.))
                                    .border_1()
                                    .border_color(if is_c { p.accent } else { p.border })
                                    .bg(if is_c { p.accent } else { p.surface })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(is_c, |el| {
                                        el.child(icon(Glyph::Check, 10.0, p.on_accent))
                                    }),
                            )
                            .child(pill(item.category.clone(), p.muted, p.surface))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(12.))
                                    .text_color(p.body)
                                    .truncate()
                                    .child(item.path.clone()),
                            ),
                    );
                }

                let mut rev = div().w_full().flex().flex_col().gap(px(8.));
                if !wiz.log_lines.is_empty() {
                    let mut log_box = inset_card()
                        .w_full()
                        .p(px(8.))
                        .flex()
                        .flex_col()
                        .gap(px(3.));
                    for line in &wiz.log_lines {
                        let col = if line.starts_with("⚠") {
                            p.warn
                        } else {
                            p.muted
                        };
                        log_box = log_box.child(
                            div()
                                .text_size(px(11.5))
                                .text_color(col)
                                .whitespace_normal()
                                .child(line.clone()),
                        );
                    }
                    rev = rev.child(log_box);
                }
                rev.child(
                    div()
                        .text_size(px(13.))
                        .font_semibold()
                        .text_color(p.fg)
                        .child(format!(
                            "扫描到 {} 项残留 · 已勾选 {checked} 项",
                            wiz.leftovers.len()
                        )),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(230.))
                        .overflow_y_scrollbar()
                        .child(list.pr(px(14.))),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .justify_end()
                        .gap(px(8.))
                        .child(action_button(
                            "wiz-skip",
                            tr("跳过关闭", "Skip & Close"),
                            None,
                            false,
                            Some({
                                let e = cx.entity();
                                move |_w: &mut Window, cx: &mut App| {
                                    e.update(cx, |this, cx| {
                                        this.m2.wizard = None;
                                        this.m2_load_apps(cx);
                                        cx.notify();
                                    });
                                }
                            }),
                        ))
                        .child(danger_button(
                            "wiz-clean-lo",
                            format!("清理选中残留 ({checked})"),
                            Some(Glyph::Uninstall),
                            Some({
                                let e = cx.entity();
                                move |_w: &mut Window, cx: &mut App| {
                                    e.update(cx, |this, cx| {
                                        this.m2_wizard_clean_leftovers(cx);
                                        cx.notify();
                                    });
                                }
                            }),
                        )),
                )
                .into_any_element()
            }

            WizardStep::Done => div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(
                    inset_card()
                        .w_full()
                        .p(px(12.))
                        .text_size(px(13.))
                        .text_color(p.ok)
                        .child(wiz.summary.clone()),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .justify_end()
                        .child(action_button(
                            "wiz-done",
                            tr("完成", "Done"),
                            None,
                            true,
                            Some({
                                let e = cx.entity();
                                move |_w: &mut Window, cx: &mut App| {
                                    e.update(cx, |this, cx| {
                                        this.m2.wizard = None;
                                        cx.notify();
                                    });
                                }
                            }),
                        )),
                )
                .into_any_element(),
        };

        let wgen = self.m2.wizard_gen;
        let dialog = div()
            .id("wiz-dialog")
            .relative()
            .w(px(640.))
            .p(px(20.))
            .rounded(px(18.))
            .bg(floating_surface(p))
            .border_1()
            .border_color(hairline_border(p))
            .shadow(modal_shadows(p))
            .flex()
            .flex_col()
            .gap(px(12.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(title),
                    )
                    .child(small_button(
                        "wiz-x",
                        tr("关闭", "Close"),
                        64.0,
                        Some({
                            let e = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                e.update(cx, |this, cx| {
                                    this.m2.wizard = None;
                                    cx.notify();
                                });
                            }
                        }),
                    )),
            )
            .child(divider())
            .child(body)
            .with_spring(
                ElementId::Name(format!("wiz-dlg-{wgen}").into()),
                SpringAnimation::new(spring_sheet())
                    .to(1.0_f32)
                    .from(0.0_f32)
                    .with_epsilon(0.002),
                |el, v| el.opacity(v.clamp(0.0, 1.0)).top(px((1.0 - v) * 12.0)),
            );

        div()
            .id("wiz-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .bg(modal_scrim(p))
            .flex()
            .items_center()
            .justify_center()
            .child(dialog)
            .into_any_element()
    }
}

//! M2 System Managers tab — all 9 HiBit-parity managers:
//! Store Apps, Components, Startup Manager, System Services, Scheduled Tasks,
//! Context Menu Manager, Windows Updates, Browser Extensions, Cleanup Backups.

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use wa_app::m2::backup::{delete_backup, restore_backup};
use wa_app::m2::data::DataPaths;
use wa_app::m2::managers::{
    delete_context_menu, delete_startup_item, remove_browser_extension, uninstall_windows_update,
};
use wa_app::m2::{
    ServiceStartType, delete_service, delete_task, open_folder, open_regedit_key, remove_store_app,
    reset_store_app, run_task, set_service_start_type, set_task_enabled, start_service,
    stop_service,
};

use crate::WinAtelierApp;
use crate::i18n::tr;
use crate::icons::Glyph;
use crate::m2::SysView;
use crate::theme::{pal, with_alpha};
use crate::widgets::{action_button, card, danger_button, divider, inset_card, pill, small_button};

impl WinAtelierApp {
    fn run_m2_bg_action(
        &mut self,
        busy_msg: &'static str,
        ok_msg: String,
        reload: Option<SysView>,
        work: impl FnOnce() -> Result<(), String> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.set_notice(true, busy_msg);
        cx.spawn(async move |this, cx| {
            let res = cx.background_executor().spawn(async move { work() }).await;
            let _ = this.update(cx, |app, cx| {
                match res {
                    Ok(()) => {
                        app.set_notice(true, ok_msg);
                        if let Some(view) = reload {
                            app.m2_load_sys_view(view, cx);
                        }
                    }
                    Err(err) => app.set_notice(false, err),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn render_m2_managers(&self, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let q = self.m2.sys_query.trim().to_lowercase();

        // Responsive wrapping pill bar so all 9 system managers stay readable at 980px width
        let mut sub_tabs = div()
            .w_full()
            .p(px(4.))
            .rounded(px(10.))
            .bg(p.surface_2)
            .border_1()
            .border_color(p.border)
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(4.));
        for (i, &v) in SysView::ALL.iter().enumerate() {
            let active = v == self.m2.sys_view;
            let bg = if active {
                p.accent
            } else {
                with_alpha(p.surface, 0.0)
            };
            let fg = if active { p.on_accent } else { p.fg };
            let hover_bg = p.surface;
            sub_tabs = sub_tabs.child(
                div()
                    .id(ElementId::Name(format!("m2-sys-tab-{i}").into()))
                    .h(px(28.))
                    .px(px(10.))
                    .rounded(px(7.))
                    .bg(bg)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .text_size(px(12.5))
                    .when(active, |el| el.font_semibold())
                    .text_color(fg)
                    .when(!active, |el| el.hover(move |s| s.bg(hover_bg)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.m2.sys_view = v;
                        if !this.m2.sys_loaded.contains(&v) {
                            this.m2_load_sys_view(v, cx);
                        }
                        cx.notify();
                    }))
                    .child(v.label()),
            );
        }

        let refresh_btn = action_button(
            "m2-sys-refresh",
            if self.m2.sys_loading {
                tr("加载中…", "Loading…")
            } else {
                tr("刷新", "Refresh")
            },
            Some(Glyph::Refresh),
            false,
            (!self.m2.sys_loading).then(|| {
                let e = cx.entity();
                move |_w: &mut Window, cx: &mut App| {
                    e.update(cx, |this, cx| {
                        let v = this.m2.sys_view;
                        this.m2_load_sys_view(v, cx);
                        cx.notify();
                    });
                }
            }),
        );

        let mut list = div().w_full().flex().flex_col().gap(px(6.));
        if self.m2.sys_loading {
            list = list.child(
                div()
                    .p(px(24.))
                    .text_size(px(13.))
                    .text_color(p.muted)
                    .child(tr("正在读取系统数据…", "Loading system items…")),
            );
        } else {
            match self.m2.sys_view {
                SysView::StoreApps => {
                    for (i, app) in self
                        .m2
                        .store_apps
                        .iter()
                        .filter(|a| {
                            q.is_empty()
                                || a.display_name.to_lowercase().contains(&q)
                                || a.package_full_name.to_lowercase().contains(&q)
                        })
                        .take(200)
                        .enumerate()
                    {
                        let pkg1 = app.package_full_name.clone();
                        let pkg2 = app.package_full_name.clone();
                        let loc = app.install_location.clone();
                        list = list.child(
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
                                        .flex_col()
                                        .gap(px(2.))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_semibold()
                                                .text_color(p.fg)
                                                .truncate()
                                                .child(app.display_name.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(p.muted)
                                                .truncate()
                                                .child(format!(
                                                    "{} · {}",
                                                    app.version, app.package_full_name
                                                )),
                                        ),
                                )
                                .when(!loc.is_empty(), |el| {
                                    el.child(small_button(
                                        ElementId::Name(format!("st-loc-{i}").into()),
                                        tr("位置", "Folder"),
                                        56.0,
                                        Some({
                                            let e = cx.entity();
                                            move |_w: &mut Window, cx: &mut App| {
                                                e.update(cx, |this, cx| {
                                                    if let Err(err) = open_folder(&loc) {
                                                        this.set_notice(false, err);
                                                    }
                                                    cx.notify();
                                                });
                                            }
                                        }),
                                    ))
                                })
                                .child(small_button(
                                    ElementId::Name(format!("st-rst-{i}").into()),
                                    tr("重置", "Reset"),
                                    56.0,
                                    Some({
                                        let e = cx.entity();
                                        move |_w: &mut Window, cx: &mut App| {
                                            let pkg = pkg1.clone();
                                            e.update(cx, |this, cx| {
                                                this.run_m2_bg_action(
                                                    tr("正在重置商店应用…", "Resetting Store app…"),
                                                    tr("已重置商店应用", "Store app reset").into(),
                                                    None,
                                                    move || reset_store_app(&pkg),
                                                    cx,
                                                );
                                                cx.notify();
                                            });
                                        }
                                    }),
                                ))
                                .child(danger_button(
                                    ElementId::Name(format!("st-rm-{i}").into()),
                                    tr("卸载", "Remove"),
                                    None,
                                    Some({
                                        let e = cx.entity();
                                        move |_w: &mut Window, cx: &mut App| {
                                            let pkg = pkg2.clone();
                                            e.update(cx, |this, cx| {
                                                this.run_m2_bg_action(
                                                    tr("正在卸载商店应用…", "Removing Store app…"),
                                                    tr("已卸载商店应用", "Store app removed")
                                                        .into(),
                                                    Some(SysView::StoreApps),
                                                    move || remove_store_app(&pkg),
                                                    cx,
                                                );
                                                cx.notify();
                                            });
                                        }
                                    }),
                                )),
                        );
                    }
                }

                SysView::Components => {
                    let comps = wa_app::m2::apps::filter_apps(
                        &self.m2.apps,
                        &self.m2.hidden_keys,
                        wa_app::m2::apps::AppListMode::Components,
                    );
                    for (i, a) in comps
                        .into_iter()
                        .filter(|a| q.is_empty() || a.name.to_lowercase().contains(&q))
                        .take(200)
                        .enumerate()
                    {
                        let rk = a.reg_key.clone();
                        list = list.child(
                            inset_card()
                                .w_full()
                                .px(px(12.))
                                .py(px(8.))
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(10.))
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
                                                .text_color(p.fg)
                                                .truncate()
                                                .child(a.name),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(p.muted)
                                                .truncate()
                                                .child(format!("{} · {}", a.version, a.publisher)),
                                        ),
                                )
                                .child(small_button(
                                    ElementId::Name(format!("cmp-reg-{i}").into()),
                                    tr("注册表", "Regedit"),
                                    68.0,
                                    Some({
                                        let e = cx.entity();
                                        move |_w: &mut Window, cx: &mut App| {
                                            e.update(cx, |this, cx| {
                                                if let Err(err) = open_regedit_key(&rk) {
                                                    this.set_notice(false, err);
                                                }
                                                cx.notify();
                                            });
                                        }
                                    }),
                                )),
                        );
                    }
                }

                SysView::Startup => {
                    for (i, item) in self
                        .m2
                        .startup_items
                        .iter()
                        .filter(|s| {
                            q.is_empty()
                                || s.name.to_lowercase().contains(&q)
                                || s.command.to_lowercase().contains(&q)
                        })
                        .take(200)
                        .enumerate()
                    {
                        let entry = item.clone();
                        list = list.child(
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
                                        .flex_col()
                                        .gap(px(2.))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(px(8.))
                                                .child(
                                                    div()
                                                        .text_size(px(13.))
                                                        .font_semibold()
                                                        .text_color(p.fg)
                                                        .child(item.name.clone()),
                                                )
                                                .child(pill(
                                                    item.location.clone(),
                                                    p.muted,
                                                    p.surface,
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(p.muted)
                                                .truncate()
                                                .child(item.command.clone()),
                                        ),
                                )
                                .child(danger_button(
                                    ElementId::Name(format!("su-del-{i}").into()),
                                    tr("删除", "Delete"),
                                    None,
                                    Some({
                                        let e = cx.entity();
                                        move |_w: &mut Window, cx: &mut App| {
                                            let ent = entry.clone();
                                            e.update(cx, |this, cx| {
                                                this.run_m2_bg_action(
                                                    tr("正在删除启动项…", "Deleting startup item…"),
                                                    tr("已删除开机启动项", "Startup item deleted")
                                                        .into(),
                                                    Some(SysView::Startup),
                                                    move || delete_startup_item(&ent),
                                                    cx,
                                                );
                                                cx.notify();
                                            });
                                        }
                                    }),
                                )),
                        );
                    }
                }

                SysView::Services => {
                    for (i, svc) in self
                        .m2
                        .services
                        .iter()
                        .filter(|s| {
                            q.is_empty()
                                || s.name.to_lowercase().contains(&q)
                                || s.display_name.to_lowercase().contains(&q)
                        })
                        .take(200)
                        .enumerate()
                    {
                        let n1 = svc.name.clone();
                        let n2 = svc.name.clone();
                        let n3 = svc.name.clone();
                        let running = svc.running;
                        let next_start = if svc.start_type == ServiceStartType::Disabled {
                            ServiceStartType::Demand
                        } else {
                            ServiceStartType::Disabled
                        };
                        list = list.child(
                            inset_card()
                                .w_full()
                                .px(px(12.))
                                .py(px(8.))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.))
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
                                                        .text_color(p.fg)
                                                        .truncate()
                                                        .child(svc.display_name.clone()),
                                                )
                                                .child(pill(
                                                    svc.state_label.clone(),
                                                    if running { p.ok } else { p.muted },
                                                    if running {
                                                        with_alpha(p.ok, 0.14)
                                                    } else {
                                                        p.surface
                                                    },
                                                ))
                                                .child(pill(
                                                    svc.start_label.clone(),
                                                    p.muted,
                                                    p.surface,
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(p.muted)
                                                .child(svc.name.clone()),
                                        ),
                                )
                                .child(small_button(
                                    ElementId::Name(format!("svc-run-{i}").into()),
                                    if running {
                                        tr("停止", "Stop")
                                    } else {
                                        tr("启动", "Start")
                                    },
                                    56.0,
                                    Some({
                                        let e = cx.entity();
                                        move |_w: &mut Window, cx: &mut App| {
                                            let svc_name = n1.clone();
                                            e.update(cx, |this, cx| {
                                                this.run_m2_bg_action(
                                                    if running {
                                                        tr("正在停止服务…", "Stopping service…")
                                                    } else {
                                                        tr("正在启动服务…", "Starting service…")
                                                    },
                                                    tr("服务状态已更新", "Service state updated")
                                                        .into(),
                                                    Some(SysView::Services),
                                                    move || {
                                                        if running {
                                                            stop_service(&svc_name)
                                                        } else {
                                                            start_service(&svc_name)
                                                        }
                                                    },
                                                    cx,
                                                );
                                                cx.notify();
                                            });
                                        }
                                    }),
                                ))
                                .child(small_button(
                                    ElementId::Name(format!("svc-dis-{i}").into()),
                                    if svc.start_type == ServiceStartType::Disabled {
                                        tr("设为手动", "Manual")
                                    } else {
                                        tr("禁用", "Disable")
                                    },
                                    72.0,
                                    Some({
                                        let e = cx.entity();
                                        move |_w: &mut Window, cx: &mut App| {
                                            let svc_name = n2.clone();
                                            e.update(cx, |this, cx| {
                                                this.run_m2_bg_action(
                                                    tr(
                                                        "正在修改服务启动类型…",
                                                        "Updating service…",
                                                    ),
                                                    tr("启动类型已更新", "Start type updated")
                                                        .into(),
                                                    Some(SysView::Services),
                                                    move || {
                                                        set_service_start_type(
                                                            &svc_name, next_start,
                                                        )
                                                    },
                                                    cx,
                                                );
                                                cx.notify();
                                            });
                                        }
                                    }),
                                ))
                                .child(danger_button(
                                    ElementId::Name(format!("svc-del-{i}").into()),
                                    tr("删除", "Delete"),
                                    None,
                                    Some({
                                        let e = cx.entity();
                                        move |_w: &mut Window, cx: &mut App| {
                                            let svc_name = n3.clone();
                                            e.update(cx, |this, cx| {
                                                this.run_m2_bg_action(
                                                    tr("正在删除服务…", "Deleting service…"),
                                                    tr("已删除服务", "Service deleted").into(),
                                                    Some(SysView::Services),
                                                    move || delete_service(&svc_name),
                                                    cx,
                                                );
                                                cx.notify();
                                            });
                                        }
                                    }),
                                )),
                        );
                    }
                }

                SysView::Tasks => {
                    for (i, t) in self
                        .m2
                        .tasks
                        .iter()
                        .filter(|t| {
                            q.is_empty()
                                || t.name.to_lowercase().contains(&q)
                                || t.path.to_lowercase().contains(&q)
                        })
                        .take(200)
                        .enumerate()
                    {
                        let p1 = t.path.clone();
                        let p2 = t.path.clone();
                        let p3 = t.path.clone();
                        let en = t.enabled;
                        list = list.child(
                            inset_card()
                                .w_full()
                                .px(px(12.))
                                .py(px(8.))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.))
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
                                                        .text_color(p.fg)
                                                        .truncate()
                                                        .child(t.name.clone()),
                                                )
                                                .child(pill(
                                                    if en { "已启用" } else { "已停用" },
                                                    if en { p.ok } else { p.muted },
                                                    if en {
                                                        with_alpha(p.ok, 0.14)
                                                    } else {
                                                        p.surface
                                                    },
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(p.muted)
                                                .truncate()
                                                .child(format!("{} · {}", t.state, t.path)),
                                        ),
                                )
                                .child(small_button(
                                    ElementId::Name(format!("tsk-en-{i}").into()),
                                    if en {
                                        tr("停用", "Disable")
                                    } else {
                                        tr("启用", "Enable")
                                    },
                                    58.0,
                                    Some({
                                        let e = cx.entity();
                                        move |_w: &mut Window, cx: &mut App| {
                                            let path = p1.clone();
                                            e.update(cx, |this, cx| {
                                                this.run_m2_bg_action(
                                                    tr("正在更新计划任务…", "Updating task…"),
                                                    tr("计划任务状态已更新", "Task updated").into(),
                                                    Some(SysView::Tasks),
                                                    move || set_task_enabled(&path, !en),
                                                    cx,
                                                );
                                                cx.notify();
                                            });
                                        }
                                    }),
                                ))
                                .child(small_button(
                                    ElementId::Name(format!("tsk-run-{i}").into()),
                                    tr("运行", "Run"),
                                    54.0,
                                    Some({
                                        let e = cx.entity();
                                        move |_w: &mut Window, cx: &mut App| {
                                            let path = p2.clone();
                                            e.update(cx, |this, cx| {
                                                this.run_m2_bg_action(
                                                    tr("正在触发计划任务…", "Running task…"),
                                                    tr("已触发运行计划任务", "Task triggered")
                                                        .into(),
                                                    None,
                                                    move || run_task(&path),
                                                    cx,
                                                );
                                                cx.notify();
                                            });
                                        }
                                    }),
                                ))
                                .child(danger_button(
                                    ElementId::Name(format!("tsk-del-{i}").into()),
                                    tr("删除", "Delete"),
                                    None,
                                    Some({
                                        let e = cx.entity();
                                        move |_w: &mut Window, cx: &mut App| {
                                            let path = p3.clone();
                                            e.update(cx, |this, cx| {
                                                this.run_m2_bg_action(
                                                    tr("正在删除计划任务…", "Deleting task…"),
                                                    tr("已删除计划任务", "Task deleted").into(),
                                                    Some(SysView::Tasks),
                                                    move || delete_task(&path),
                                                    cx,
                                                );
                                                cx.notify();
                                            });
                                        }
                                    }),
                                )),
                        );
                    }
                }

                SysView::ContextMenu => {
                    for (i, cm) in self
                        .m2
                        .context_menus
                        .iter()
                        .filter(|c| {
                            q.is_empty()
                                || c.name.to_lowercase().contains(&q)
                                || c.scope.to_lowercase().contains(&q)
                        })
                        .take(200)
                        .enumerate()
                    {
                        let rk1 = cm.reg_key.clone();
                        let rk2 = cm.reg_key.clone();
                        list = list.child(
                            inset_card()
                                .w_full()
                                .px(px(12.))
                                .py(px(8.))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.))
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
                                                        .text_color(p.fg)
                                                        .child(cm.name.clone()),
                                                )
                                                .child(pill(cm.scope.clone(), p.muted, p.surface))
                                                .child(pill(
                                                    cm.kind.clone(),
                                                    p.accent,
                                                    p.accent_tint,
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(p.muted)
                                                .truncate()
                                                .child(cm.reg_key.clone()),
                                        ),
                                )
                                .child(small_button(
                                    ElementId::Name(format!("cm-reg-{i}").into()),
                                    tr("注册表", "Regedit"),
                                    68.0,
                                    Some({
                                        let e = cx.entity();
                                        move |_w: &mut Window, cx: &mut App| {
                                            e.update(cx, |this, cx| {
                                                if let Err(err) = open_regedit_key(&rk1) {
                                                    this.set_notice(false, err);
                                                }
                                                cx.notify();
                                            });
                                        }
                                    }),
                                ))
                                .child(danger_button(
                                    ElementId::Name(format!("cm-del-{i}").into()),
                                    tr("删除", "Delete"),
                                    None,
                                    Some({
                                        let e = cx.entity();
                                        move |_w: &mut Window, cx: &mut App| {
                                            let rk = rk2.clone();
                                            e.update(cx, |this, cx| {
                                                this.run_m2_bg_action(
                                                    tr("正在删除右键菜单项…", "Deleting item…"),
                                                    tr("已删除右键菜单项", "Context menu deleted")
                                                        .into(),
                                                    Some(SysView::ContextMenu),
                                                    move || delete_context_menu(&rk),
                                                    cx,
                                                );
                                                cx.notify();
                                            });
                                        }
                                    }),
                                )),
                        );
                    }
                }

                SysView::Updates => {
                    for (i, u) in self
                        .m2
                        .updates
                        .iter()
                        .filter(|u| {
                            q.is_empty()
                                || u.kb_id.to_lowercase().contains(&q)
                                || u.description.to_lowercase().contains(&q)
                        })
                        .enumerate()
                    {
                        let kb = u.kb_id.clone();
                        list = list.child(
                            inset_card()
                                .w_full()
                                .px(px(12.))
                                .py(px(8.))
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .flex_1()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_semibold()
                                                .text_color(p.fg)
                                                .child(format!("{} · {}", u.kb_id, u.description)),
                                        )
                                        .child(div().text_size(px(12.)).text_color(p.muted).child(
                                            format!(
                                                "安装于 {} ({})",
                                                u.installed_on, u.installed_by
                                            ),
                                        )),
                                )
                                .child(danger_button(
                                    ElementId::Name(format!("kb-uninst-{i}").into()),
                                    tr("卸载更新", "Uninstall"),
                                    None,
                                    Some({
                                        let e = cx.entity();
                                        move |_w: &mut Window, cx: &mut App| {
                                            let kb_id = kb.clone();
                                            let ok_txt = format!("已卸载更新 {kb}");
                                            e.update(cx, |this, cx| {
                                                this.run_m2_bg_action(
                                                    tr(
                                                        "正在调用 wusa 卸载更新…",
                                                        "Uninstalling Windows update…",
                                                    ),
                                                    ok_txt,
                                                    Some(SysView::Updates),
                                                    move || uninstall_windows_update(&kb_id),
                                                    cx,
                                                );
                                                cx.notify();
                                            });
                                        }
                                    }),
                                )),
                        );
                    }
                }

                SysView::BrowserExt => {
                    for (i, ext) in self
                        .m2
                        .browser_exts
                        .iter()
                        .filter(|e| {
                            q.is_empty()
                                || e.name.to_lowercase().contains(&q)
                                || e.browser.to_lowercase().contains(&q)
                        })
                        .enumerate()
                    {
                        let ext_rm = ext.clone();
                        list = list.child(
                            inset_card()
                                .w_full()
                                .px(px(12.))
                                .py(px(8.))
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(10.))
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
                                                .child(pill(
                                                    ext.browser.clone(),
                                                    p.accent,
                                                    p.accent_tint,
                                                ))
                                                .child(
                                                    div()
                                                        .text_size(px(13.))
                                                        .font_semibold()
                                                        .text_color(p.fg)
                                                        .child(format!(
                                                            "{} ({})",
                                                            ext.name, ext.version
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(p.muted)
                                                .truncate()
                                                .child(ext.description.clone()),
                                        ),
                                )
                                .child(danger_button(
                                    ElementId::Name(format!("bext-rm-{i}").into()),
                                    tr("移除扩展", "Remove"),
                                    None,
                                    Some({
                                        let e = cx.entity();
                                        move |_w: &mut Window, cx: &mut App| {
                                            let p_rm = ext_rm.path.clone();
                                            e.update(cx, |this, cx| {
                                                this.run_m2_bg_action(
                                                    tr(
                                                        "正在移除浏览器扩展…",
                                                        "Removing extension…",
                                                    ),
                                                    tr("已移除浏览器扩展", "Extension removed")
                                                        .into(),
                                                    Some(SysView::BrowserExt),
                                                    move || remove_browser_extension(&p_rm),
                                                    cx,
                                                );
                                                cx.notify();
                                            });
                                        }
                                    }),
                                )),
                        );
                    }
                }

                SysView::Backups => {
                    let filtered_bks: Vec<_> = self
                        .m2
                        .backups
                        .iter()
                        .filter(|bk| {
                            q.is_empty()
                                || bk.label.to_lowercase().contains(&q)
                                || bk.id.to_lowercase().contains(&q)
                        })
                        .collect();
                    if filtered_bks.is_empty() {
                        list = list.child(
                            div()
                                .p(px(20.))
                                .text_size(px(13.))
                                .text_color(p.muted)
                                .child(tr("暂无清理备份记录", "No cleanup backups yet")),
                        );
                    } else {
                        for (i, bk) in filtered_bks.into_iter().enumerate() {
                            let id1 = bk.id.clone();
                            let id2 = bk.id.clone();
                            list = list.child(
                                inset_card()
                                    .w_full()
                                    .px(px(12.))
                                    .py(px(8.))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(10.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .child(
                                                div()
                                                    .text_size(px(13.))
                                                    .font_semibold()
                                                    .text_color(p.fg)
                                                    .child(format!("{} · {}", bk.label, bk.id)),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.))
                                                    .text_color(p.muted)
                                                    .child(format!(
                                                        "包含 {} 个文件 + {} 份注册表备份",
                                                        bk.files.len(),
                                                        bk.registry_files.len()
                                                    )),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .gap(px(6.))
                                            .child(action_button(
                                                ElementId::Name(format!("bk-rst-{i}").into()),
                                                tr("一键恢复", "Restore"),
                                                Some(Glyph::Undo),
                                                true,
                                                Some({
                                                    let e = cx.entity();
                                                    move |_w: &mut Window, cx: &mut App| {
                                                        let bk_id = id1.clone();
                                                        e.update(cx, |this, cx| {
                                                            let dir = DataPaths::new(
                                                                this.ctx.data_dir(),
                                                            )
                                                            .backups()
                                                            .join(&bk_id);
                                                            this.set_notice(
                                                                true,
                                                                tr(
                                                                    "正在后台恢复备份…",
                                                                    "Restoring backup…",
                                                                ),
                                                            );
                                                            cx.spawn(async move |this, cx| {
                                                                let res = cx
                                                                    .background_executor()
                                                                    .spawn(async move {
                                                                        restore_backup(&dir)
                                                                    })
                                                                    .await;
                                                                let _ = this.update(cx, |app, cx| {
                                                                    match res {
                                                                        Ok(sum) => app.set_notice(
                                                                            true,
                                                                            format!(
                                                                                "已恢复：{} 个文件、{} 个目录、{} 份注册表",
                                                                                sum.files,
                                                                                sum.dirs,
                                                                                sum.registry_files
                                                                            ),
                                                                        ),
                                                                        Err(err) => app
                                                                            .set_notice(false, err),
                                                                    }
                                                                    cx.notify();
                                                                });
                                                            })
                                                            .detach();
                                                            cx.notify();
                                                        });
                                                    }
                                                }),
                                            ))
                                            .child(small_button(
                                                ElementId::Name(format!("bk-del-{i}").into()),
                                                tr("删除", "Delete"),
                                                60.0,
                                                Some({
                                                    let e = cx.entity();
                                                    move |_w: &mut Window, cx: &mut App| {
                                                        let bk_id = id2.clone();
                                                        e.update(cx, |this, cx| {
                                                            let dir = DataPaths::new(
                                                                this.ctx.data_dir(),
                                                            )
                                                            .backups()
                                                            .join(&bk_id);
                                                            this.run_m2_bg_action(
                                                                tr(
                                                                    "正在删除备份…",
                                                                    "Deleting backup…",
                                                                ),
                                                                tr(
                                                                    "已删除该备份",
                                                                    "Backup deleted",
                                                                )
                                                                .into(),
                                                                Some(SysView::Backups),
                                                                move || delete_backup(&dir),
                                                                cx,
                                                            );
                                                            cx.notify();
                                                        });
                                                    }
                                                }),
                                            )),
                                    ),
                            );
                        }
                    }
                }
            }
        }

        card()
            .size_full()
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(sub_tabs)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_1().child(Input::new(&self.m2_sys_query_input)))
                    .child(refresh_btn),
            )
            .child(divider())
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .overflow_y_scrollbar()
                    .pr(px(16.))
                    .child(list),
            )
    }
}

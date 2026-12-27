//! Standalone "系统管理" (System Manager) page — all 9 HiBit-parity managers:
//! - Real software/app icons (`cached_any_icon` / `cached_app_icon`)
//! - Uniform fixed-position right action cluster:
//!   `[打开文件位置]` `[打开注册表条目]` `[胶囊开关]` `[红色矢量垃圾桶]`
//!   (unavailable slots stay visibly disabled so columns stay perfectly aligned)
//! - Right-click context menu on EVERY row across ALL 9 views (including locating
//!   and uninstalling the owning installed application)
//! - "计划程序任务管理" with clean non-wrapping description (blank if none),
//!   trigger condition badges, and "隐藏 Microsoft 条目" filter across system views.

use std::path::Path;
use std::rc::Rc;

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use wa_app::m2::managers::{
    StartupKind, delete_context_menu, delete_startup_item, remove_browser_extension,
    set_context_menu_enabled, set_startup_enabled, uninstall_windows_update,
};
use wa_app::m2::{
    ServiceStartType, delete_service, delete_task, open_folder, open_regedit_key, remove_store_app,
    run_task, set_service_start_type, set_task_enabled, start_service, stop_service,
};

use crate::i18n::tr;
use crate::icons::{Glyph, icon, sliding_segmented_toned, switch_toggle};
use crate::m2::{M2Tab, SysView, cached_any_icon, cached_app_icon};
use crate::theme::{pal, with_alpha};
use crate::widgets::{
    action_button, card, divider, inset_card, pill, small_button, trash_label_button,
};
use crate::{ContextAction, ContextMenuEntry, ContextMenuState, Page, WinAtelierApp};

/// Consistent fixed button widths across all System Manager tabs so vertical
/// columns never shift or wobble between rows.
const BTN_LOC_W: f32 = 96.0;
const BTN_REG_W: f32 = 108.0;

fn software_icon_tile(
    icon_path: Option<&str>,
    icon_index: i32,
    fallback: Glyph,
    tint: Hsla,
) -> Div {
    let p = pal();
    let img_opt = icon_path.and_then(|path| {
        if icon_index != 0 {
            cached_app_icon(path, icon_index, 32)
        } else {
            cached_any_icon(path, 32)
        }
    });
    let inner: AnyElement = match img_opt {
        Some(ri) => img(ri)
            .w(px(22.))
            .h(px(22.))
            .rounded(px(5.))
            .into_any_element(),
        None => icon(fallback, 16.0, tint),
    };
    div()
        .w(px(30.))
        .h(px(30.))
        .rounded(px(8.))
        .flex_shrink_0()
        .bg(if p.dark {
            with_alpha(tint, 0.14)
        } else {
            with_alpha(tint, 0.09)
        })
        .flex()
        .items_center()
        .justify_center()
        .child(inner)
}

fn dir_from_path(raw: Option<&str>) -> Option<String> {
    let p = Path::new(raw?.trim());
    if p.as_os_str().is_empty() {
        return None;
    }
    if p.is_dir() {
        return Some(p.to_string_lossy().to_string());
    }
    p.parent()
        .filter(|d| !d.as_os_str().is_empty())
        .map(|d| d.to_string_lossy().to_string())
}

fn is_ms_startup(name: &str, cmd: &str) -> bool {
    let ln = name.to_ascii_lowercase();
    let lc = cmd.to_ascii_lowercase();
    ln.contains("microsoft")
        || ln.contains("windows")
        || ln.contains("securityhealth")
        || ln.contains("onedrive")
        || lc.contains(r"\windows\system32\")
        || lc.contains(r"\windows\syswow64\")
        || lc.contains(r"\microsoft\edge\")
}

impl WinAtelierApp {
    fn open_sys_ctx_menu(&mut self, title: String, entries: Vec<ContextMenuEntry>, x: f32, y: f32) {
        self.menu_gen = self.menu_gen.wrapping_add(1);
        self.context_menu = Some(ContextMenuState {
            x,
            y,
            title: Some(title),
            entries,
        });
    }

    /// Locate the installed application owning a startup item / service / task /
    /// context menu entry and jump straight into the Uninstall Wizard (or pre-fill
    /// search on Program Uninstaller if not yet scanned).
    fn uninstall_owner_app(
        &mut self,
        item_name: &str,
        path_hint: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let hint_lower = path_hint.unwrap_or("").to_ascii_lowercase();
        let name_lower = item_name.to_ascii_lowercase();

        let matched = self
            .m2
            .apps
            .iter()
            .find(|a| {
                let inst = a.install_path.trim().to_ascii_lowercase();
                !inst.is_empty() && !hint_lower.is_empty() && hint_lower.starts_with(&inst)
            })
            .or_else(|| {
                self.m2.apps.iter().find(|a| {
                    let an = a.name.to_ascii_lowercase();
                    !name_lower.is_empty() && (an.contains(&name_lower) || name_lower.contains(&an))
                })
            })
            .cloned();

        self.set_page(Page::Uninstaller, cx);
        self.m2.tab = M2Tab::Programs;
        if let Some(app) = matched {
            self.m2.selected_key = Some(app.reg_key.clone());
            self.open_m2_wizard(vec![app], false, cx);
        } else {
            if !self.m2.apps_loaded {
                self.m2_load_apps(cx);
            }
            let kw = item_name.to_string();
            self.m2.query = kw.clone();
            self.m2_query_input
                .update(cx, |s, cx| s.set_value(kw, window, cx));
            self.set_notice(
                true,
                format!("已跳转至程序卸载并搜索「{item_name}」，选中对应软件即可卸载"),
            );
        }
    }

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
        let hide_ms = self.m2.hide_microsoft;
        let row_hover_bg = with_alpha(p.accent, if p.dark { 0.14 } else { 0.08 });
        let row_hover_bd = with_alpha(p.accent, if p.dark { 0.42 } else { 0.28 });
        let row_card = |id: ElementId| {
            inset_card()
                .id(id)
                .w_full()
                .min_w_0()
                .px(px(12.))
                .py(px(8.))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.))
                .hover(move |s| s.bg(row_hover_bg).border_color(row_hover_bd))
        };

        // Reusable uniform "打开文件位置" + "打开注册表条目" buttons (fixed width; disabled when absent)
        let loc_btn = |id: ElementId, dir: Option<String>| {
            small_button(
                id,
                tr("打开文件位置", "Open Folder"),
                BTN_LOC_W,
                dir.map(|d| {
                    let e = cx.entity();
                    move |_w: &mut Window, cx: &mut App| {
                        let target = d.clone();
                        e.update(cx, |this, cx| {
                            if let Err(err) = open_folder(&target) {
                                this.set_notice(false, err);
                            }
                            cx.notify();
                        });
                    }
                }),
            )
        };
        let reg_btn = |id: ElementId, rk: Option<String>| {
            small_button(
                id,
                tr("打开注册表条目", "Open Registry"),
                BTN_REG_W,
                rk.map(|r| {
                    let e = cx.entity();
                    move |_w: &mut Window, cx: &mut App| {
                        let target = r.clone();
                        e.update(cx, |this, cx| {
                            if let Err(err) = open_regedit_key(&target) {
                                this.set_notice(false, err);
                            }
                            cx.notify();
                        });
                    }
                }),
            )
        };

        // Responsive wrapping pill bar for all 9 managers
        let mut sub_tabs = div()
            .w_full()
            .min_w_0()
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

        let supports_hide_ms = matches!(
            self.m2.sys_view,
            SysView::Startup | SysView::StoreApps | SysView::Services | SysView::Tasks
        );

        let hide_ms_btn = div()
            .id("m2-sys-hide-ms")
            .h(px(32.))
            .px(px(12.))
            .rounded(px(9.))
            .flex_shrink_0()
            .bg(if hide_ms { p.accent_tint } else { p.surface })
            .border_1()
            .border_color(if hide_ms { p.accent } else { p.border })
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.))
            .cursor_pointer()
            .text_size(px(12.5))
            .font_semibold()
            .text_color(if hide_ms { p.accent } else { p.fg })
            .on_click(cx.listener(|this, _, _, cx| {
                this.m2.hide_microsoft = !this.m2.hide_microsoft;
                cx.notify();
            }))
            .child(
                div()
                    .w(px(14.))
                    .h(px(14.))
                    .rounded(px(4.))
                    .bg(if hide_ms { p.accent } else { p.surface_2 })
                    .border_1()
                    .border_color(if hide_ms { p.accent } else { p.border })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.))
                    .text_color(p.on_accent)
                    .child(if hide_ms { "✓" } else { "" }),
            )
            .child(tr("隐藏 Microsoft 条目", "Hide Microsoft"));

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

        let mut list = div()
            .w_full()
            .min_w_0()
            .pr(px(16.))
            .flex()
            .flex_col()
            .gap(px(6.));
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
                SysView::Startup => {
                    let base: Vec<_> = self
                        .m2
                        .startup_items
                        .iter()
                        .filter(|s| !hide_ms || !is_ms_startup(&s.name, &s.command))
                        .collect();
                    let total_n = base.len();
                    let enabled_n = base.iter().filter(|s| s.enabled).count();
                    let disabled_n = total_n.saturating_sub(enabled_n);
                    let filt = self.m2.startup_filter;

                    list = list.child(div().w_full().pb(px(4.)).child(sliding_segmented_toned(
                        "su-status-filter",
                        vec![
                            (format!("全部 ({total_n})"), true),
                            (format!("已开启 ({enabled_n})"), true),
                            (format!("未开启 ({disabled_n})"), true),
                        ],
                        Some(filt as usize),
                        None,
                        28.0,
                        cx.listener(|this, idx: &usize, _, cx| {
                            this.m2.startup_filter = (*idx).min(2) as u8;
                            cx.notify();
                        }),
                    )));

                    let filtered: Vec<_> = base
                        .into_iter()
                        .filter(|s| match filt {
                            1 => s.enabled,
                            2 => !s.enabled,
                            _ => true,
                        })
                        .filter(|s| {
                            q.is_empty()
                                || s.name.to_lowercase().contains(&q)
                                || s.command.to_lowercase().contains(&q)
                                || s.location.to_lowercase().contains(&q)
                        })
                        .take(200)
                        .collect();

                    if filtered.is_empty() {
                        list = list.child(
                            div()
                                .p(px(24.))
                                .text_size(px(13.))
                                .text_color(p.muted)
                                .child(tr(
                                    "当前筛选条件下没有检测到启动项",
                                    "No startup items match current filter",
                                )),
                        );
                    }

                    for (i, item) in filtered.into_iter().enumerate() {
                        let ent_toggle = item.clone();
                        let ent_del = item.clone();
                        let ent_ctx = item.clone();
                        let en = item.enabled;
                        let reg_open = item.reg_key.clone();
                        let folder_open =
                            dir_from_path(item.icon_path.as_deref()).or_else(|| match &item.kind {
                                StartupKind::UwpTask { install_dir, .. }
                                    if !install_dir.is_empty() =>
                                {
                                    Some(install_dir.clone())
                                }
                                StartupKind::Folder { file_path, .. } => {
                                    dir_from_path(Some(file_path))
                                }
                                _ => None,
                            });
                        let is_uwp = matches!(item.kind, StartupKind::UwpTask { .. });
                        let e_sw = cx.entity();
                        let folder_ctx = folder_open.clone();
                        let reg_ctx = reg_open.clone();

                        list = list.child(
                            row_card(ElementId::Name(format!("su-row-{i}").into()))
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                        let ent = ent_ctx.clone();
                                        let name = ent.name.clone();
                                        let cmd = ent.command.clone();
                                        let next = !ent.enabled;
                                        let mut entries = vec![ContextMenuEntry::Action {
                                            label: if next {
                                                "开启开机自启".into()
                                            } else {
                                                "关闭开机自启".into()
                                            },
                                            danger: false,
                                            action: ContextAction::Custom(Rc::new(
                                                move |app, _, cx| {
                                                    let e2 = ent.clone();
                                                    app.run_m2_bg_action(
                                                        tr(
                                                            "正在切换启动项状态…",
                                                            "Updating startup item…",
                                                        ),
                                                        format!("已更新启动项：{}", e2.name),
                                                        Some(SysView::Startup),
                                                        move || set_startup_enabled(&e2, next),
                                                        cx,
                                                    );
                                                },
                                            )),
                                        }];
                                        if let Some(dir) = folder_ctx.clone() {
                                            entries.push(ContextMenuEntry::Action {
                                                label: "打开文件位置".into(),
                                                danger: false,
                                                action: ContextAction::Custom(Rc::new(
                                                    move |app, _, _| {
                                                        if let Err(e) = open_folder(&dir) {
                                                            app.set_notice(false, e);
                                                        }
                                                    },
                                                )),
                                            });
                                        }
                                        if let Some(rk) = reg_ctx.clone() {
                                            entries.push(ContextMenuEntry::Action {
                                                label: "打开注册表条目".into(),
                                                danger: false,
                                                action: ContextAction::Custom(Rc::new(
                                                    move |app, _, _| {
                                                        if let Err(e) = open_regedit_key(&rk) {
                                                            app.set_notice(false, e);
                                                        }
                                                    },
                                                )),
                                            });
                                        }
                                        entries.push(ContextMenuEntry::Separator);
                                        let owner_name = name.clone();
                                        let owner_path = ent_ctx.icon_path.clone();
                                        entries.push(ContextMenuEntry::Action {
                                            label: "定位并卸载所属程序".into(),
                                            danger: false,
                                            action: ContextAction::Custom(Rc::new(
                                                move |app, w, cx| {
                                                    app.uninstall_owner_app(
                                                        &owner_name,
                                                        owner_path.as_deref(),
                                                        w,
                                                        cx,
                                                    );
                                                },
                                            )),
                                        });
                                        let cmd_cp = cmd.clone();
                                        entries.push(ContextMenuEntry::Action {
                                            label: "复制启动命令行".into(),
                                            danger: false,
                                            action: ContextAction::Custom(Rc::new(
                                                move |app, _, cx| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(cmd_cp.clone()),
                                                    );
                                                    app.set_notice(true, "已复制启动命令行");
                                                },
                                            )),
                                        });
                                        if !is_uwp {
                                            entries.push(ContextMenuEntry::Separator);
                                            let del_ent = ent_ctx.clone();
                                            entries.push(ContextMenuEntry::Action {
                                                label: "删除此启动项".into(),
                                                danger: true,
                                                action: ContextAction::Custom(Rc::new(
                                                    move |app, _, cx| {
                                                        let e2 = del_ent.clone();
                                                        app.run_m2_bg_action(
                                                            tr(
                                                                "正在删除启动项…",
                                                                "Deleting startup item…",
                                                            ),
                                                            tr(
                                                                "已删除开机启动项",
                                                                "Startup item deleted",
                                                            )
                                                            .into(),
                                                            Some(SysView::Startup),
                                                            move || delete_startup_item(&e2),
                                                            cx,
                                                        );
                                                    },
                                                )),
                                            });
                                        }
                                        this.open_sys_ctx_menu(
                                            name,
                                            entries,
                                            f32::from(ev.position.x),
                                            f32::from(ev.position.y),
                                        );
                                        cx.notify();
                                    }),
                                )
                                .child(software_icon_tile(
                                    item.icon_path.as_deref(),
                                    0,
                                    Glyph::Startup,
                                    if en { p.accent } else { p.muted },
                                ))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.))
                                        .child(
                                            div()
                                                .w_full()
                                                .min_w_0()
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
                                                        .child(item.name.clone()),
                                                )
                                                .child(div().flex_shrink_0().child(pill(
                                                    if en { "已开启" } else { "未开启" },
                                                    if en { p.ok } else { p.muted },
                                                    if en {
                                                        with_alpha(p.ok, 0.14)
                                                    } else {
                                                        p.surface
                                                    },
                                                )))
                                                .child(div().flex_shrink_0().child(pill(
                                                    item.location.clone(),
                                                    p.muted,
                                                    p.surface,
                                                ))),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(p.muted)
                                                .truncate()
                                                .child(item.command.clone()),
                                        ),
                                )
                                .child(loc_btn(
                                    ElementId::Name(format!("su-loc-{i}").into()),
                                    folder_open,
                                ))
                                .child(reg_btn(
                                    ElementId::Name(format!("su-reg-{i}").into()),
                                    reg_open,
                                ))
                                .child(div().flex_shrink_0().child(switch_toggle(
                                    ElementId::Name(format!("su-sw-{i}").into()),
                                    en,
                                    p.accent,
                                    p.surface_2,
                                    Some(move |_w: &mut Window, cx: &mut App| {
                                        let ent = ent_toggle.clone();
                                        let next = !en;
                                        let label = if next {
                                            format!("已开启开机启动：{}", ent.name)
                                        } else {
                                            format!("已关闭开机启动：{}", ent.name)
                                        };
                                        e_sw.update(cx, |this, cx| {
                                            this.run_m2_bg_action(
                                                tr("正在切换启动项状态…", "Updating startup item…"),
                                                label,
                                                Some(SysView::Startup),
                                                move || set_startup_enabled(&ent, next),
                                                cx,
                                            );
                                            cx.notify();
                                        });
                                    }),
                                )))
                                .child(trash_label_button(
                                    ElementId::Name(format!("su-del-{i}").into()),
                                    tr("卸载", "Uninstall"),
                                    "删除启动项",
                                    74.0,
                                    (!is_uwp).then(|| {
                                        let e = cx.entity();
                                        move |_w: &mut Window, cx: &mut App| {
                                            let ent = ent_del.clone();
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

                SysView::StoreApps => {
                    for (i, app) in self
                        .m2
                        .store_apps
                        .iter()
                        .filter(|a| !hide_ms || !a.is_microsoft)
                        .filter(|a| {
                            q.is_empty()
                                || a.display_name.to_lowercase().contains(&q)
                                || a.package_full_name.to_lowercase().contains(&q)
                        })
                        .take(200)
                        .enumerate()
                    {
                        let pkg2 = app.package_full_name.clone();
                        let loc = (!app.install_location.is_empty())
                            .then(|| app.install_location.clone());
                        let rk = (!app.reg_key.is_empty()).then(|| app.reg_key.clone());
                        let app_ctx = app.clone();
                        list = list.child(
                            row_card(ElementId::Name(format!("st-row-{i}").into()))
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                        let a = app_ctx.clone();
                                        let title = a.display_name.clone();
                                        let mut entries = Vec::new();
                                        if !a.install_location.is_empty() {
                                            let d = a.install_location.clone();
                                            entries.push(ContextMenuEntry::Action {
                                                label: "打开文件位置".into(),
                                                danger: false,
                                                action: ContextAction::Custom(Rc::new(
                                                    move |app, _, _| {
                                                        if let Err(e) = open_folder(&d) {
                                                            app.set_notice(false, e);
                                                        }
                                                    },
                                                )),
                                            });
                                        }
                                        if !a.reg_key.is_empty() {
                                            let r = a.reg_key.clone();
                                            entries.push(ContextMenuEntry::Action {
                                                label: "打开注册表条目".into(),
                                                danger: false,
                                                action: ContextAction::Custom(Rc::new(
                                                    move |app, _, _| {
                                                        if let Err(e) = open_regedit_key(&r) {
                                                            app.set_notice(false, e);
                                                        }
                                                    },
                                                )),
                                            });
                                        }
                                        let pkg_cp = a.package_full_name.clone();
                                        entries.push(ContextMenuEntry::Action {
                                            label: "复制包全名".into(),
                                            danger: false,
                                            action: ContextAction::Custom(Rc::new(
                                                move |app, _, cx| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(pkg_cp.clone()),
                                                    );
                                                    app.set_notice(true, "已复制商店应用包全名");
                                                },
                                            )),
                                        });
                                        entries.push(ContextMenuEntry::Separator);
                                        let pkg_rm = a.package_full_name.clone();
                                        entries.push(ContextMenuEntry::Action {
                                            label: "彻底卸载此商店应用".into(),
                                            danger: true,
                                            action: ContextAction::Custom(Rc::new(
                                                move |app, _, cx| {
                                                    let p2 = pkg_rm.clone();
                                                    app.run_m2_bg_action(
                                                        tr(
                                                            "正在彻底卸载商店应用并清理残留…",
                                                            "Removing Store app & leftovers…",
                                                        ),
                                                        tr(
                                                            "已彻底卸载商店应用并清理配置残留",
                                                            "Store app removed cleanly",
                                                        )
                                                        .into(),
                                                        Some(SysView::StoreApps),
                                                        move || remove_store_app(&p2),
                                                        cx,
                                                    );
                                                },
                                            )),
                                        });
                                        this.open_sys_ctx_menu(
                                            title,
                                            entries,
                                            f32::from(ev.position.x),
                                            f32::from(ev.position.y),
                                        );
                                        cx.notify();
                                    }),
                                )
                                .child(software_icon_tile(
                                    app.icon_path.as_deref(),
                                    0,
                                    Glyph::Uninstall,
                                    p.accent,
                                ))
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
                                .child(loc_btn(ElementId::Name(format!("st-loc-{i}").into()), loc))
                                .child(reg_btn(ElementId::Name(format!("st-reg-{i}").into()), rk))
                                .child(trash_label_button(
                                    ElementId::Name(format!("st-rm-{i}").into()),
                                    tr("卸载", "Uninstall"),
                                    "彻底卸载商店应用（含预装包与配置残留）",
                                    74.0,
                                    Some({
                                        let e = cx.entity();
                                        move |_w: &mut Window, cx: &mut App| {
                                            let pkg = pkg2.clone();
                                            e.update(cx, |this, cx| {
                                                this.run_m2_bg_action(
                                                    tr(
                                                        "正在彻底卸载商店应用并清理残留…",
                                                        "Removing Store app & leftovers…",
                                                    ),
                                                    tr(
                                                        "已彻底卸载商店应用并清理配置残留",
                                                        "Store app removed cleanly",
                                                    )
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
                        let loc = dir_from_path(
                            (!a.install_path.is_empty()).then_some(a.install_path.as_str()),
                        );
                        let rk = (!a.reg_key.is_empty()).then(|| a.reg_key.clone());
                        let app_uninst = a.clone();
                        let app_ctx = a.clone();
                        let loc_ctx = loc.clone();
                        let rk_ctx = rk.clone();
                        list = list.child(
                            row_card(ElementId::Name(format!("cmp-row-{i}").into()))
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                        let target = app_ctx.clone();
                                        let mut entries = Vec::new();
                                        if let Some(d) = loc_ctx.clone() {
                                            entries.push(ContextMenuEntry::Action {
                                                label: "打开文件位置".into(),
                                                danger: false,
                                                action: ContextAction::Custom(Rc::new(
                                                    move |app, _, _| {
                                                        if let Err(e) = open_folder(&d) {
                                                            app.set_notice(false, e);
                                                        }
                                                    },
                                                )),
                                            });
                                        }
                                        if let Some(r) = rk_ctx.clone() {
                                            entries.push(ContextMenuEntry::Action {
                                                label: "打开注册表条目".into(),
                                                danger: false,
                                                action: ContextAction::Custom(Rc::new(
                                                    move |app, _, _| {
                                                        if let Err(e) = open_regedit_key(&r) {
                                                            app.set_notice(false, e);
                                                        }
                                                    },
                                                )),
                                            });
                                        }
                                        entries.push(ContextMenuEntry::Separator);
                                        let u = target.clone();
                                        entries.push(ContextMenuEntry::Action {
                                            label: "卸载此程序组件".into(),
                                            danger: true,
                                            action: ContextAction::Custom(Rc::new(
                                                move |app, _, cx| {
                                                    app.set_page(Page::Uninstaller, cx);
                                                    app.m2.tab = M2Tab::Programs;
                                                    app.open_m2_wizard(vec![u.clone()], false, cx);
                                                },
                                            )),
                                        });
                                        this.open_sys_ctx_menu(
                                            target.name,
                                            entries,
                                            f32::from(ev.position.x),
                                            f32::from(ev.position.y),
                                        );
                                        cx.notify();
                                    }),
                                )
                                .child(software_icon_tile(
                                    (!a.icon_path.is_empty()).then_some(a.icon_path.as_str()),
                                    a.icon_index,
                                    Glyph::Uninstall,
                                    p.muted,
                                ))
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
                                .child(loc_btn(ElementId::Name(format!("cmp-loc-{i}").into()), loc))
                                .child(reg_btn(ElementId::Name(format!("cmp-reg-{i}").into()), rk))
                                .child(trash_label_button(
                                    ElementId::Name(format!("cmp-del-{i}").into()),
                                    tr("卸载", "Uninstall"),
                                    "卸载此程序组件",
                                    74.0,
                                    Some({
                                        let e = cx.entity();
                                        move |_w: &mut Window, cx: &mut App| {
                                            let u = app_uninst.clone();
                                            e.update(cx, |this, cx| {
                                                this.set_page(Page::Uninstaller, cx);
                                                this.m2.tab = M2Tab::Programs;
                                                this.open_m2_wizard(vec![u], false, cx);
                                                cx.notify();
                                            });
                                        }
                                    }),
                                )),
                        );
                    }
                }

                SysView::Services => {
                    let base_svcs: Vec<_> = self
                        .m2
                        .services
                        .iter()
                        .filter(|s| !hide_ms || !s.is_microsoft)
                        .collect();
                    let all_cnt = base_svcs.len();
                    let win32_cnt = base_svcs.iter().filter(|s| !s.is_driver).count();
                    let drv_cnt = all_cnt.saturating_sub(win32_cnt);
                    let sf = self.m2.svc_filter;

                    list = list.child(
                        div()
                            .w_full()
                            .pb(px(4.))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(10.))
                            .child(div().w(px(390.)).child(sliding_segmented_toned(
                                "m2-svc-filter",
                                vec![
                                    (format!("全部 ({all_cnt})"), true),
                                    (format!("系统服务 ({win32_cnt})"), true),
                                    (format!("驱动程序 ({drv_cnt})"), true),
                                ],
                                Some(sf as usize),
                                None,
                                26.0,
                                cx.listener(|this, idx: &usize, _, cx| {
                                    this.m2.svc_filter = (*idx).min(2) as u8;
                                    cx.notify();
                                }),
                            )))
                            .child(div().text_size(px(12.)).text_color(p.muted).child(
                                "区分 Win32 系统服务与内核/文件系统驱动程序（右键条目可设自动/手动/禁用）",
                            )),
                    );

                    for (i, svc) in base_svcs
                        .into_iter()
                        .filter(|s| match sf {
                            1 => !s.is_driver,
                            2 => s.is_driver,
                            _ => true,
                        })
                        .filter(|s| {
                            q.is_empty()
                                || s.name.to_lowercase().contains(&q)
                                || s.display_name.to_lowercase().contains(&q)
                                || s.service_type_label.to_lowercase().contains(&q)
                        })
                        .take(200)
                        .enumerate()
                    {
                        let n1 = svc.name.clone();
                        let n2 = svc.name.clone();
                        let n3 = svc.name.clone();
                        let running = svc.running;
                        let svc_enabled = svc.start_type != ServiceStartType::Disabled;
                        let next_start = if svc_enabled {
                            ServiceStartType::Disabled
                        } else {
                            ServiceStartType::Demand
                        };
                        let loc = dir_from_path(svc.icon_path.as_deref());
                        let rk = Some(svc.reg_key.clone());
                        let svc_ctx = svc.clone();
                        let loc_ctx = loc.clone();
                        let e_sw = cx.entity();

                        list = list.child(
                            row_card(ElementId::Name(format!("svc-row-{i}").into()))
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                        let s = svc_ctx.clone();
                                        let mut entries = vec![ContextMenuEntry::Action {
                                            label: if s.running {
                                                "停止服务".into()
                                            } else {
                                                "启动服务".into()
                                            },
                                            danger: false,
                                            action: ContextAction::Custom(Rc::new({
                                                let nm = s.name.clone();
                                                let run = s.running;
                                                move |app, _, cx| {
                                                    let n = nm.clone();
                                                    app.run_m2_bg_action(
                                                        if run {
                                                            tr("正在停止服务…", "Stopping service…")
                                                        } else {
                                                            tr("正在启动服务…", "Starting service…")
                                                        },
                                                        tr(
                                                            "服务状态已更新",
                                                            "Service state updated",
                                                        )
                                                        .into(),
                                                        Some(SysView::Services),
                                                        move || {
                                                            if run {
                                                                stop_service(&n)
                                                            } else {
                                                                start_service(&n)
                                                            }
                                                        },
                                                        cx,
                                                    );
                                                }
                                            })),
                                        }];
                                        for (lbl, st) in [
                                            ("启动类型：自动", ServiceStartType::Auto),
                                            ("启动类型：手动", ServiceStartType::Demand),
                                            ("启动类型：禁用", ServiceStartType::Disabled),
                                        ] {
                                            let nm = s.name.clone();
                                            entries.push(ContextMenuEntry::Action {
                                                label: lbl.into(),
                                                danger: false,
                                                action: ContextAction::Custom(Rc::new(
                                                    move |app, _, cx| {
                                                        let n = nm.clone();
                                                        app.run_m2_bg_action(
                                                            tr(
                                                                "正在修改服务启动类型…",
                                                                "Updating service…",
                                                            ),
                                                            format!("已更新服务启动类型：{n}"),
                                                            Some(SysView::Services),
                                                            move || set_service_start_type(&n, st),
                                                            cx,
                                                        );
                                                    },
                                                )),
                                            });
                                        }
                                        entries.push(ContextMenuEntry::Separator);
                                        if let Some(d) = loc_ctx.clone() {
                                            entries.push(ContextMenuEntry::Action {
                                                label: "打开文件位置".into(),
                                                danger: false,
                                                action: ContextAction::Custom(Rc::new(
                                                    move |app, _, _| {
                                                        if let Err(e) = open_folder(&d) {
                                                            app.set_notice(false, e);
                                                        }
                                                    },
                                                )),
                                            });
                                        }
                                        let r = s.reg_key.clone();
                                        entries.push(ContextMenuEntry::Action {
                                            label: "打开注册表条目".into(),
                                            danger: false,
                                            action: ContextAction::Custom(Rc::new(
                                                move |app, _, _| {
                                                    if let Err(e) = open_regedit_key(&r) {
                                                        app.set_notice(false, e);
                                                    }
                                                },
                                            )),
                                        });
                                        let oname = s.display_name.clone();
                                        let opath = s.icon_path.clone();
                                        entries.push(ContextMenuEntry::Action {
                                            label: "定位并卸载所属程序".into(),
                                            danger: false,
                                            action: ContextAction::Custom(Rc::new(
                                                move |app, w, cx| {
                                                    app.uninstall_owner_app(
                                                        &oname,
                                                        opath.as_deref(),
                                                        w,
                                                        cx,
                                                    );
                                                },
                                            )),
                                        });
                                        let cp = s.image_path.clone();
                                        entries.push(ContextMenuEntry::Action {
                                            label: "复制服务路径".into(),
                                            danger: false,
                                            action: ContextAction::Custom(Rc::new(
                                                move |app, _, cx| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(cp.clone()),
                                                    );
                                                    app.set_notice(true, "已复制服务映像路径");
                                                },
                                            )),
                                        });
                                        entries.push(ContextMenuEntry::Separator);
                                        let del_nm = s.name.clone();
                                        entries.push(ContextMenuEntry::Action {
                                            label: "删除此服务".into(),
                                            danger: true,
                                            action: ContextAction::Custom(Rc::new(
                                                move |app, _, cx| {
                                                    let n = del_nm.clone();
                                                    app.run_m2_bg_action(
                                                        tr("正在删除服务…", "Deleting service…"),
                                                        tr("已删除服务", "Service deleted").into(),
                                                        Some(SysView::Services),
                                                        move || delete_service(&n),
                                                        cx,
                                                    );
                                                },
                                            )),
                                        });
                                        this.open_sys_ctx_menu(
                                            s.display_name,
                                            entries,
                                            f32::from(ev.position.x),
                                            f32::from(ev.position.y),
                                        );
                                        cx.notify();
                                    }),
                                )
                                .child(software_icon_tile(
                                    svc.icon_path.as_deref(),
                                    0,
                                    Glyph::Sliders,
                                    if running { p.ok } else { p.muted },
                                ))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.))
                                        .child(
                                            div()
                                                .w_full()
                                                .min_w_0()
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
                                                .child(div().flex_shrink_0().child(pill(
                                                    svc.service_type_label.clone(),
                                                    if svc.is_driver { p.warn } else { p.muted },
                                                    if svc.is_driver {
                                                        with_alpha(p.warn, 0.14)
                                                    } else {
                                                        p.surface
                                                    },
                                                )))
                                                .child(div().flex_shrink_0().child(pill(
                                                    svc.state_label.clone(),
                                                    if running { p.ok } else { p.muted },
                                                    if running {
                                                        with_alpha(p.ok, 0.14)
                                                    } else {
                                                        p.surface
                                                    },
                                                )))
                                                .child(div().flex_shrink_0().child(pill(
                                                    svc.start_label.clone(),
                                                    if svc_enabled { p.accent } else { p.muted },
                                                    if svc_enabled {
                                                        p.accent_tint
                                                    } else {
                                                        p.surface
                                                    },
                                                ))),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(p.muted)
                                                .truncate()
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
                                    52.0,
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
                                .child(loc_btn(ElementId::Name(format!("svc-loc-{i}").into()), loc))
                                .child(reg_btn(ElementId::Name(format!("svc-reg-{i}").into()), rk))
                                .child(div().flex_shrink_0().child(switch_toggle(
                                    ElementId::Name(format!("svc-sw-{i}").into()),
                                    svc_enabled,
                                    p.accent,
                                    p.surface_2,
                                    Some(move |_w: &mut Window, cx: &mut App| {
                                        let svc_name = n2.clone();
                                        let ok_msg = if next_start == ServiceStartType::Disabled {
                                            format!("已禁用服务：{svc_name}")
                                        } else {
                                            format!("已启用服务（手动）：{svc_name}")
                                        };
                                        e_sw.update(cx, |this, cx| {
                                            this.run_m2_bg_action(
                                                tr("正在修改服务启用状态…", "Updating service…"),
                                                ok_msg,
                                                Some(SysView::Services),
                                                move || {
                                                    set_service_start_type(&svc_name, next_start)
                                                },
                                                cx,
                                            );
                                            cx.notify();
                                        });
                                    }),
                                )))
                                .child(trash_label_button(
                                    ElementId::Name(format!("svc-del-{i}").into()),
                                    tr("卸载", "Uninstall"),
                                    "删除此服务/驱动",
                                    74.0,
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
                    let filtered: Vec<_> = self
                        .m2
                        .tasks
                        .iter()
                        .filter(|t| !hide_ms || !t.is_microsoft)
                        .filter(|t| {
                            q.is_empty()
                                || t.name.to_lowercase().contains(&q)
                                || t.path.to_lowercase().contains(&q)
                                || t.description.to_lowercase().contains(&q)
                                || t.trigger_summary.to_lowercase().contains(&q)
                        })
                        .take(200)
                        .collect();

                    if filtered.is_empty() {
                        list = list.child(
                            div()
                                .p(px(24.))
                                .text_size(px(13.))
                                .text_color(p.muted)
                                .child(if hide_ms {
                                    tr(
                                        "当前没有非 Microsoft 第三方用户计划任务",
                                        "No third-party scheduled tasks found",
                                    )
                                } else {
                                    tr("未找到匹配的计划任务", "No matching scheduled tasks")
                                }),
                        );
                    }

                    for (i, t) in filtered.into_iter().enumerate() {
                        let p1 = t.path.clone();
                        let p3 = t.path.clone();
                        let en = t.enabled;
                        let loc = dir_from_path(t.icon_path.as_deref());
                        let rk = Some(t.reg_key.clone());
                        let t_ctx = t.clone();
                        let loc_ctx = loc.clone();
                        let e_sw = cx.entity();

                        list = list.child(
                            row_card(ElementId::Name(format!("tsk-row-{i}").into()))
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                        let trw = t_ctx.clone();
                                        let next = !trw.enabled;
                                        let mut entries = vec![
                                            ContextMenuEntry::Action {
                                                label: if next {
                                                    "启用计划任务".into()
                                                } else {
                                                    "停用计划任务".into()
                                                },
                                                danger: false,
                                                action: ContextAction::Custom(Rc::new({
                                                    let tp = trw.path.clone();
                                                    move |app, _, cx| {
                                                        let pth = tp.clone();
                                                        app.run_m2_bg_action(
                                                            tr(
                                                                "正在更新计划任务…",
                                                                "Updating task…",
                                                            ),
                                                            tr(
                                                                "计划任务状态已更新",
                                                                "Task updated",
                                                            )
                                                            .into(),
                                                            Some(SysView::Tasks),
                                                            move || set_task_enabled(&pth, next),
                                                            cx,
                                                        );
                                                    }
                                                })),
                                            },
                                            ContextMenuEntry::Action {
                                                label: "立即运行此任务".into(),
                                                danger: false,
                                                action: ContextAction::Custom(Rc::new({
                                                    let tp = trw.path.clone();
                                                    move |app, _, cx| {
                                                        let pth = tp.clone();
                                                        app.run_m2_bg_action(
                                                            tr(
                                                                "正在触发计划任务…",
                                                                "Running task…",
                                                            ),
                                                            tr(
                                                                "已触发运行计划任务",
                                                                "Task triggered",
                                                            )
                                                            .into(),
                                                            None,
                                                            move || run_task(&pth),
                                                            cx,
                                                        );
                                                    }
                                                })),
                                            },
                                            ContextMenuEntry::Separator,
                                        ];
                                        if let Some(d) = loc_ctx.clone() {
                                            entries.push(ContextMenuEntry::Action {
                                                label: "打开文件位置".into(),
                                                danger: false,
                                                action: ContextAction::Custom(Rc::new(
                                                    move |app, _, _| {
                                                        if let Err(e) = open_folder(&d) {
                                                            app.set_notice(false, e);
                                                        }
                                                    },
                                                )),
                                            });
                                        }
                                        let r = trw.reg_key.clone();
                                        entries.push(ContextMenuEntry::Action {
                                            label: "打开注册表条目".into(),
                                            danger: false,
                                            action: ContextAction::Custom(Rc::new(
                                                move |app, _, _| {
                                                    if let Err(e) = open_regedit_key(&r) {
                                                        app.set_notice(false, e);
                                                    }
                                                },
                                            )),
                                        });
                                        let oname = trw.name.clone();
                                        let opath = trw.icon_path.clone();
                                        entries.push(ContextMenuEntry::Action {
                                            label: "定位并卸载所属程序".into(),
                                            danger: false,
                                            action: ContextAction::Custom(Rc::new(
                                                move |app, w, cx| {
                                                    app.uninstall_owner_app(
                                                        &oname,
                                                        opath.as_deref(),
                                                        w,
                                                        cx,
                                                    );
                                                },
                                            )),
                                        });
                                        let cp = if trw.command.is_empty() {
                                            trw.path.clone()
                                        } else {
                                            trw.command.clone()
                                        };
                                        entries.push(ContextMenuEntry::Action {
                                            label: "复制任务命令行".into(),
                                            danger: false,
                                            action: ContextAction::Custom(Rc::new(
                                                move |app, _, cx| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(cp.clone()),
                                                    );
                                                    app.set_notice(true, "已复制任务命令行");
                                                },
                                            )),
                                        });
                                        entries.push(ContextMenuEntry::Separator);
                                        let del_p = trw.path.clone();
                                        entries.push(ContextMenuEntry::Action {
                                            label: "删除此计划任务".into(),
                                            danger: true,
                                            action: ContextAction::Custom(Rc::new(
                                                move |app, _, cx| {
                                                    let pth = del_p.clone();
                                                    app.run_m2_bg_action(
                                                        tr("正在删除计划任务…", "Deleting task…"),
                                                        tr("已删除计划任务", "Task deleted").into(),
                                                        Some(SysView::Tasks),
                                                        move || delete_task(&pth),
                                                        cx,
                                                    );
                                                },
                                            )),
                                        });
                                        this.open_sys_ctx_menu(
                                            trw.name,
                                            entries,
                                            f32::from(ev.position.x),
                                            f32::from(ev.position.y),
                                        );
                                        cx.notify();
                                    }),
                                )
                                .child(software_icon_tile(
                                    t.icon_path.as_deref(),
                                    0,
                                    Glyph::Rules,
                                    if en { p.accent } else { p.muted },
                                ))
                                .child(
                                    // Crisp 2-line non-wrapping layout:
                                    // Line 1: Name + Status pill + Trigger condition pill
                                    // Line 2: Program description (cleanly blank when absent)
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(3.))
                                        .child(
                                            div()
                                                .w_full()
                                                .min_w_0()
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
                                                .child(div().flex_shrink_0().child(pill(
                                                    if en { "已启用" } else { "已停用" },
                                                    if en { p.ok } else { p.muted },
                                                    if en {
                                                        with_alpha(p.ok, 0.14)
                                                    } else {
                                                        p.surface
                                                    },
                                                )))
                                                .when(!t.trigger_summary.is_empty(), |el| {
                                                    el.child(
                                                        div()
                                                            .flex_shrink_0()
                                                            .max_w(px(210.))
                                                            .overflow_hidden()
                                                            .child(pill(
                                                                format!(
                                                                    "触发：{}",
                                                                    t.trigger_summary
                                                                ),
                                                                p.accent,
                                                                p.accent_tint,
                                                            )),
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .w_full()
                                                .h(px(18.))
                                                .min_w_0()
                                                .text_size(px(12.))
                                                .text_color(p.muted)
                                                .truncate()
                                                .child(t.description.clone()),
                                        ),
                                )
                                .child(loc_btn(ElementId::Name(format!("tsk-loc-{i}").into()), loc))
                                .child(reg_btn(ElementId::Name(format!("tsk-reg-{i}").into()), rk))
                                .child(div().flex_shrink_0().child(switch_toggle(
                                    ElementId::Name(format!("tsk-sw-{i}").into()),
                                    en,
                                    p.accent,
                                    p.surface_2,
                                    Some(move |_w: &mut Window, cx: &mut App| {
                                        let path = p1.clone();
                                        let next = !en;
                                        e_sw.update(cx, |this, cx| {
                                            this.run_m2_bg_action(
                                                tr("正在更新计划任务…", "Updating task…"),
                                                tr("计划任务状态已更新", "Task updated").into(),
                                                Some(SysView::Tasks),
                                                move || set_task_enabled(&path, next),
                                                cx,
                                            );
                                            cx.notify();
                                        });
                                    }),
                                )))
                                .child(trash_label_button(
                                    ElementId::Name(format!("tsk-del-{i}").into()),
                                    tr("卸载", "Uninstall"),
                                    "删除计划任务",
                                    74.0,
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
                        let cm_toggle = cm.clone();
                        let cm_ctx = cm.clone();
                        let loc = dir_from_path(cm.icon_path.as_deref());
                        let rk = Some(cm.reg_key.clone());
                        let rk2 = cm.reg_key.clone();
                        let en = cm.enabled;
                        let loc_ctx = loc.clone();
                        let e_sw = cx.entity();
                        list = list.child(
                            row_card(ElementId::Name(format!("cm-row-{i}").into()))
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                        let item = cm_ctx.clone();
                                        let next = !item.enabled;
                                        let mut entries = vec![ContextMenuEntry::Action {
                                            label: if next {
                                                "启用此右键菜单".into()
                                            } else {
                                                "禁用此右键菜单".into()
                                            },
                                            danger: false,
                                            action: ContextAction::Custom(Rc::new({
                                                let it = item.clone();
                                                move |app, _, cx| {
                                                    let i2 = it.clone();
                                                    app.run_m2_bg_action(
                                                        tr(
                                                            "正在切换右键菜单状态…",
                                                            "Updating context menu…",
                                                        ),
                                                        format!("已更新右键菜单：{}", i2.name),
                                                        Some(SysView::ContextMenu),
                                                        move || set_context_menu_enabled(&i2, next),
                                                        cx,
                                                    );
                                                }
                                            })),
                                        }];
                                        if let Some(d) = loc_ctx.clone() {
                                            entries.push(ContextMenuEntry::Action {
                                                label: "打开文件位置".into(),
                                                danger: false,
                                                action: ContextAction::Custom(Rc::new(
                                                    move |app, _, _| {
                                                        if let Err(e) = open_folder(&d) {
                                                            app.set_notice(false, e);
                                                        }
                                                    },
                                                )),
                                            });
                                        }
                                        let r = item.reg_key.clone();
                                        entries.push(ContextMenuEntry::Action {
                                            label: "打开注册表条目".into(),
                                            danger: false,
                                            action: ContextAction::Custom(Rc::new(
                                                move |app, _, _| {
                                                    if let Err(e) = open_regedit_key(&r) {
                                                        app.set_notice(false, e);
                                                    }
                                                },
                                            )),
                                        });
                                        let oname = item.name.clone();
                                        let opath = item.icon_path.clone();
                                        entries.push(ContextMenuEntry::Action {
                                            label: "定位并卸载所属程序".into(),
                                            danger: false,
                                            action: ContextAction::Custom(Rc::new(
                                                move |app, w, cx| {
                                                    app.uninstall_owner_app(
                                                        &oname,
                                                        opath.as_deref(),
                                                        w,
                                                        cx,
                                                    );
                                                },
                                            )),
                                        });
                                        entries.push(ContextMenuEntry::Separator);
                                        let rk_del = item.reg_key.clone();
                                        entries.push(ContextMenuEntry::Action {
                                            label: "删除此右键菜单项".into(),
                                            danger: true,
                                            action: ContextAction::Custom(Rc::new(
                                                move |app, _, cx| {
                                                    let rk3 = rk_del.clone();
                                                    app.run_m2_bg_action(
                                                        tr("正在删除右键菜单项…", "Deleting item…"),
                                                        tr(
                                                            "已删除右键菜单项",
                                                            "Context menu deleted",
                                                        )
                                                        .into(),
                                                        Some(SysView::ContextMenu),
                                                        move || delete_context_menu(&rk3),
                                                        cx,
                                                    );
                                                },
                                            )),
                                        });
                                        this.open_sys_ctx_menu(
                                            item.name,
                                            entries,
                                            f32::from(ev.position.x),
                                            f32::from(ev.position.y),
                                        );
                                        cx.notify();
                                    }),
                                )
                                .child(software_icon_tile(
                                    cm.icon_path.as_deref(),
                                    0,
                                    Glyph::Tweak,
                                    if en { p.accent } else { p.muted },
                                ))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.))
                                        .child(
                                            div()
                                                .w_full()
                                                .min_w_0()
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
                                                        .child(cm.name.clone()),
                                                )
                                                .child(div().flex_shrink_0().child(pill(
                                                    if en { "已启用" } else { "已禁用" },
                                                    if en { p.ok } else { p.muted },
                                                    if en {
                                                        with_alpha(p.ok, 0.14)
                                                    } else {
                                                        p.surface
                                                    },
                                                )))
                                                .child(div().flex_shrink_0().child(pill(
                                                    cm.scope.clone(),
                                                    p.muted,
                                                    p.surface,
                                                )))
                                                .child(div().flex_shrink_0().child(pill(
                                                    cm.kind.clone(),
                                                    p.accent,
                                                    p.accent_tint,
                                                ))),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(p.muted)
                                                .truncate()
                                                .child(cm.reg_key.clone()),
                                        ),
                                )
                                .child(loc_btn(ElementId::Name(format!("cm-loc-{i}").into()), loc))
                                .child(reg_btn(ElementId::Name(format!("cm-reg-{i}").into()), rk))
                                .child(div().flex_shrink_0().child(switch_toggle(
                                    ElementId::Name(format!("cm-sw-{i}").into()),
                                    en,
                                    p.accent,
                                    p.surface_2,
                                    Some(move |_w: &mut Window, cx: &mut App| {
                                        let item = cm_toggle.clone();
                                        let next = !en;
                                        e_sw.update(cx, |this, cx| {
                                            this.run_m2_bg_action(
                                                tr(
                                                    "正在切换右键菜单状态…",
                                                    "Updating context menu…",
                                                ),
                                                if next {
                                                    format!("已启用右键菜单：{}", item.name)
                                                } else {
                                                    format!("已禁用右键菜单：{}", item.name)
                                                },
                                                Some(SysView::ContextMenu),
                                                move || set_context_menu_enabled(&item, next),
                                                cx,
                                            );
                                            cx.notify();
                                        });
                                    }),
                                )))
                                .child(trash_label_button(
                                    ElementId::Name(format!("cm-del-{i}").into()),
                                    tr("卸载", "Uninstall"),
                                    "删除右键菜单项",
                                    74.0,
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
                        let kb_ctx = u.kb_id.clone();
                        list = list.child(
                            row_card(ElementId::Name(format!("kb-row-{i}").into()))
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                        let kb1 = kb_ctx.clone();
                                        let kb2 = kb_ctx.clone();
                                        let entries = vec![
                                            ContextMenuEntry::Action {
                                                label: "复制 KB 编号".into(),
                                                danger: false,
                                                action: ContextAction::Custom(Rc::new(
                                                    move |app, _, cx| {
                                                        cx.write_to_clipboard(
                                                            ClipboardItem::new_string(kb1.clone()),
                                                        );
                                                        app.set_notice(true, "已复制更新编号");
                                                    },
                                                )),
                                            },
                                            ContextMenuEntry::Separator,
                                            ContextMenuEntry::Action {
                                                label: "卸载此系统更新".into(),
                                                danger: true,
                                                action: ContextAction::Custom(Rc::new(
                                                    move |app, _, cx| {
                                                        let id = kb2.clone();
                                                        let ok = format!("已卸载更新 {id}");
                                                        app.run_m2_bg_action(
                                                            tr(
                                                                "正在调用 wusa 卸载更新…",
                                                                "Uninstalling Windows update…",
                                                            ),
                                                            ok,
                                                            Some(SysView::Updates),
                                                            move || uninstall_windows_update(&id),
                                                            cx,
                                                        );
                                                    },
                                                )),
                                            },
                                        ];
                                        this.open_sys_ctx_menu(
                                            kb_ctx.clone(),
                                            entries,
                                            f32::from(ev.position.x),
                                            f32::from(ev.position.y),
                                        );
                                        cx.notify();
                                    }),
                                )
                                .child(software_icon_tile(None, 0, Glyph::Refresh, p.accent))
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
                                                .child(format!("{} · {}", u.kb_id, u.description)),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(p.muted)
                                                .truncate()
                                                .child(format!(
                                                    "安装于 {} ({})",
                                                    u.installed_on, u.installed_by
                                                )),
                                        ),
                                )
                                .child(loc_btn(ElementId::Name(format!("kb-loc-{i}").into()), None))
                                .child(reg_btn(ElementId::Name(format!("kb-reg-{i}").into()), None))
                                .child(trash_label_button(
                                    ElementId::Name(format!("kb-uninst-{i}").into()),
                                    tr("卸载", "Uninstall"),
                                    "卸载系统更新",
                                    74.0,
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
                        let ext_ctx = ext.clone();
                        let loc = Some(ext.path.to_string_lossy().to_string());
                        list = list.child(
                            row_card(ElementId::Name(format!("bext-row-{i}").into()))
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                        let ex = ext_ctx.clone();
                                        let dir = ex.path.to_string_lossy().to_string();
                                        let eid = ex.id.clone();
                                        let prm = ex.path.clone();
                                        let entries = vec![
                                            ContextMenuEntry::Action {
                                                label: "打开文件位置".into(),
                                                danger: false,
                                                action: ContextAction::Custom(Rc::new(
                                                    move |app, _, _| {
                                                        if let Err(e) = open_folder(&dir) {
                                                            app.set_notice(false, e);
                                                        }
                                                    },
                                                )),
                                            },
                                            ContextMenuEntry::Action {
                                                label: "复制扩展 ID".into(),
                                                danger: false,
                                                action: ContextAction::Custom(Rc::new(
                                                    move |app, _, cx| {
                                                        cx.write_to_clipboard(
                                                            ClipboardItem::new_string(eid.clone()),
                                                        );
                                                        app.set_notice(true, "已复制浏览器扩展 ID");
                                                    },
                                                )),
                                            },
                                            ContextMenuEntry::Separator,
                                            ContextMenuEntry::Action {
                                                label: "移除此浏览器扩展".into(),
                                                danger: true,
                                                action: ContextAction::Custom(Rc::new(
                                                    move |app, _, cx| {
                                                        let p2 = prm.clone();
                                                        app.run_m2_bg_action(
                                                            tr(
                                                                "正在移除浏览器扩展…",
                                                                "Removing extension…",
                                                            ),
                                                            tr(
                                                                "已移除浏览器扩展",
                                                                "Extension removed",
                                                            )
                                                            .into(),
                                                            Some(SysView::BrowserExt),
                                                            move || remove_browser_extension(&p2),
                                                            cx,
                                                        );
                                                    },
                                                )),
                                            },
                                        ];
                                        this.open_sys_ctx_menu(
                                            ex.name,
                                            entries,
                                            f32::from(ev.position.x),
                                            f32::from(ev.position.y),
                                        );
                                        cx.notify();
                                    }),
                                )
                                .child(software_icon_tile(
                                    ext.icon_path.as_deref(),
                                    0,
                                    Glyph::Browser,
                                    p.accent,
                                ))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.))
                                        .child(
                                            div()
                                                .w_full()
                                                .min_w_0()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(px(6.))
                                                .child(div().flex_shrink_0().child(pill(
                                                    ext.browser.clone(),
                                                    p.accent,
                                                    p.accent_tint,
                                                )))
                                                .child(
                                                    div()
                                                        .text_size(px(13.))
                                                        .font_semibold()
                                                        .text_color(p.fg)
                                                        .truncate()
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
                                .child(loc_btn(
                                    ElementId::Name(format!("bext-loc-{i}").into()),
                                    loc,
                                ))
                                .child(reg_btn(
                                    ElementId::Name(format!("bext-reg-{i}").into()),
                                    None,
                                ))
                                .child(trash_label_button(
                                    ElementId::Name(format!("bext-rm-{i}").into()),
                                    tr("卸载", "Uninstall"),
                                    "移除浏览器扩展",
                                    74.0,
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
            }
        }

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
            .child(sub_tabs)
            .child(
                div()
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
                            .child(Input::new(&self.m2_sys_query_input)),
                    )
                    .when(supports_hide_ms, |el| el.child(hide_ms_btn))
                    .child(refresh_btn),
            )
            .child(divider())
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .overflow_y_scrollbar()
                    .child(list),
            )
    }
}

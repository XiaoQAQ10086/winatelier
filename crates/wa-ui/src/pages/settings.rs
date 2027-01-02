//! Settings page — General & Appearance + Data & About.

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use wa_app::{LanguageMode, ThemeMode};

use crate::i18n::{self, tr};
use crate::icons::{Glyph, brand_mark, sliding_segmented_toned, switch_toggle};
use crate::theme::{apply_theme, pal, switch_track_off};
use crate::widgets::{
    action_button, danger_button, divider, inset_card, pill, settings_card, settings_row,
};
use crate::{GAP, SettingsTab, WinAtelierApp};

impl WinAtelierApp {
    pub fn render_settings_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let settings = self.ctx.settings();
        let track_off = switch_track_off(p);

        let header = div()
            .flex_1()
            .flex()
            .flex_col()
            .gap(px(3.))
            .child(
                div()
                    .text_size(px(20.))
                    .font_semibold()
                    .text_color(p.fg)
                    .child(tr("设置", "Settings")),
            )
            .child(div().text_size(px(12.5)).text_color(p.muted).child(tr(
                "更改会立即生效，全部配置与数据默认保存在程序同级 data\\ 目录下（不写入 C 盘用户目录与注册表）",
                "Changes apply immediately; all config and data stay in data\\ next to the exe (no AppData or Registry)",
            )));

        let tab_idx = match self.settings_tab {
            SettingsTab::General => 0,
            SettingsTab::Data => 1,
        };
        let tabs = div()
            .w(px(270.))
            .flex_shrink_0()
            .child(sliding_segmented_toned(
                "settings-tabs",
                vec![
                    (tr("常规与外观", "General").into(), true),
                    (tr("数据与关于", "Data & About").into(), true),
                ],
                Some(tab_idx),
                None,
                30.0,
                cx.listener(|this, idx: &usize, _, cx| {
                    this.settings_tab = match *idx {
                        0 => SettingsTab::General,
                        _ => SettingsTab::Data,
                    };
                    this.uninstall_armed = false;
                    cx.notify();
                }),
            ));

        let body: Div = match self.settings_tab {
            SettingsTab::General => {
                let theme_idx = ThemeMode::ALL
                    .iter()
                    .position(|&m| m == settings.theme)
                    .unwrap_or(0);
                let theme_seg = div()
                    .w(px(340.))
                    .flex_shrink_0()
                    .child(sliding_segmented_toned(
                        "set-theme-seg",
                        ThemeMode::ALL
                            .iter()
                            .map(|&m| (i18n::theme_label(m).to_string(), true))
                            .collect(),
                        Some(theme_idx),
                        None,
                        30.0,
                        cx.listener(|this, idx: &usize, window, cx| {
                            if let Some(&mode) = ThemeMode::ALL.get(*idx) {
                                this.theme_mode = mode;
                                this.ctx.settings_mut().theme = mode;
                                let _ = this.ctx.save_settings();
                                let sys_dark = matches!(
                                    window.appearance(),
                                    WindowAppearance::Dark | WindowAppearance::VibrantDark
                                );
                                this.dark = match mode {
                                    ThemeMode::Dark => true,
                                    ThemeMode::Light => false,
                                    ThemeMode::System => sys_dark,
                                };
                                apply_theme(this.dark, Some(window), cx);
                                cx.notify();
                            }
                        }),
                    ));

                let lang_idx = LanguageMode::ALL
                    .iter()
                    .position(|&m| m == self.lang_mode)
                    .unwrap_or(0);
                let lang_seg = div()
                    .w(px(340.))
                    .flex_shrink_0()
                    .child(sliding_segmented_toned(
                        "set-lang-seg",
                        LanguageMode::ALL
                            .iter()
                            .map(|&m| (i18n::lang_label(m).to_string(), true))
                            .collect(),
                        Some(lang_idx),
                        None,
                        30.0,
                        cx.listener(|this, idx: &usize, _, cx| {
                            if let Some(&mode) = LanguageMode::ALL.get(*idx) {
                                this.lang_mode = mode;
                                this.ctx.settings_mut().language = mode;
                                let _ = this.ctx.save_settings();
                                let en =
                                    i18n::resolve_english(mode, wa_app::system_prefers_chinese());
                                i18n::set_english(en);
                                cx.notify();
                            }
                        }),
                    ));

                let appearance = settings_card(
                    tr("外观", "Appearance"),
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .child(settings_row(
                            tr("主题", "Theme"),
                            tr(
                                "「跟随系统」会随 Windows 的浅色 / 深色设置自动切换；也可以手动固定为浅色或深色",
                                "Follow Windows light/dark mode automatically, or lock Light / Dark",
                            ),
                            theme_seg,
                        ))
                        .child(divider())
                        .child(settings_row(
                            tr("界面语言", "Language"),
                            tr(
                                "默认跟随 Windows 系统语言；切换后界面立即生效",
                                "Follows your Windows UI language by default; switches immediately",
                            ),
                            lang_seg,
                        )),
                );

                let close_tray = settings.close_to_tray;
                let sw_tray = switch_toggle(
                    "set-sw-tray",
                    close_tray,
                    p.accent,
                    track_off,
                    Some({
                        let entity = cx.entity();
                        move |_w: &mut Window, cx: &mut App| {
                            entity.update(cx, |this, cx| {
                                let next = !this.ctx.settings().close_to_tray;
                                this.ctx.settings_mut().close_to_tray = next;
                                wa_app::set_close_to_tray(next);
                                let _ = this.ctx.save_settings();
                                cx.notify();
                            });
                        }
                    }),
                );

                let autostart = self.autostart;
                let sw_auto = switch_toggle(
                    "set-sw-autostart",
                    autostart,
                    p.accent,
                    track_off,
                    Some({
                        let entity = cx.entity();
                        move |_w: &mut Window, cx: &mut App| {
                            entity.update(cx, |this, cx| {
                                let next = !this.autostart;
                                match wa_app::set_autostart(next) {
                                    Ok(msg) => {
                                        this.autostart = next;
                                        this.set_notice(true, msg);
                                    }
                                    Err(e) => this.set_notice(false, e),
                                }
                                cx.notify();
                            });
                        }
                    }),
                );

                let general = settings_card(
                    tr("常规", "General"),
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .child(settings_row(
                            tr("关闭窗口时最小化到托盘", "Minimize to tray on close"),
                            tr(
                                "点右上角关闭或按 Alt+F4 时隐藏到托盘继续运行；在托盘右键「退出」或关闭本项才会真正结束进程。进程列表固定每秒自动刷新",
                                "Hide into the system tray instead of exiting when closing the window",
                            ),
                            sw_tray,
                        ))
                        .child(divider())
                        .child(settings_row(
                            tr("开机自动启动", "Launch at startup"),
                            tr(
                                "在当前用户的「启动」文件夹创建 WinAtelier.lnk 快捷方式（自带软件图标，不写注册表、不装服务）；登录后以最小化到托盘方式启动。移动 exe 后请重新开关一次",
                                "Create WinAtelier.lnk in the user Startup folder (with app icon, no registry/service) to start minimized to tray",
                            ),
                            sw_auto,
                        )),
                );

                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .child(appearance)
                    .child(general)
            }

            SettingsTab::Data => {
                let data_dir = self.ctx.data_dir().display().to_string();
                let open_btn = action_button(
                    "set-open-data",
                    tr("打开数据目录", "Open Data Folder"),
                    Some(Glyph::Folder),
                    false,
                    Some({
                        let entity = cx.entity();
                        move |_w: &mut Window, cx: &mut App| {
                            entity.update(cx, |this, cx| {
                                let d = this.ctx.data_dir().to_path_buf();
                                if let Err(e) = wa_app::open_in_explorer(&d) {
                                    this.set_notice(false, e);
                                }
                                cx.notify();
                            });
                        }
                    }),
                );

                let uninstall_cb = {
                    let entity = cx.entity();
                    move |_w: &mut Window, cx: &mut App| {
                        entity.update(cx, |this, cx| {
                            if !this.uninstall_armed {
                                this.uninstall_armed = true;
                                this.set_notice(
                                    false,
                                    tr(
                                        "再次点击「确认卸载」将退出并删除程序目录（含 data 数据）",
                                        "Click again to confirm uninstalling and deleting the portable folder",
                                    ),
                                );
                            } else {
                                match this.ctx.uninstall_prepare() {
                                    Ok(()) => {
                                        wa_app::set_close_to_tray(false);
                                        wa_app::remove_tray_icon();
                                        cx.quit();
                                    }
                                    Err(e) => {
                                        this.uninstall_armed = false;
                                        this.set_notice(false, e);
                                    }
                                }
                            }
                            cx.notify();
                        });
                    }
                };
                let uninstall_btn = if self.uninstall_armed {
                    danger_button(
                        "set-uninstall",
                        tr("确认卸载（不可恢复）", "Confirm Uninstall"),
                        Some(Glyph::Uninstall),
                        Some(uninstall_cb),
                    )
                } else {
                    action_button(
                        "set-uninstall",
                        tr("卸载 WinAtelier…", "Uninstall…"),
                        Some(Glyph::Uninstall),
                        false,
                        Some(uninstall_cb),
                    )
                };

                let data = settings_card(
                    tr("数据", "Data"),
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_semibold()
                                .text_color(p.fg)
                                .child(tr("数据目录", "Data Directory")),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(p.muted)
                                .child(tr(
                                    "默认固定保存在程序所在文件夹的 data\\ 目录内，绝不写入 C 盘用户目录或注册表；整个文件夹拷走即迁移",
                                    "Stored strictly in data\\ inside the WinAtelier folder (never in C:\\Users AppData or the Registry)",
                                )),
                        )
                        .child(
                            inset_card()
                                .w_full()
                                .p(px(10.))
                                .text_size(px(12.5))
                                .text_color(p.body)
                                .child(data_dir),
                        )
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_start()
                                .child(open_btn),
                        )
                        .child(divider())
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .flex_1()
                                        .flex()
                                        .flex_col()
                                        .gap(px(3.))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_semibold()
                                                .text_color(p.fg)
                                                .child(tr("卸载 WinAtelier", "Uninstall WinAtelier")),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.5))
                                                .text_color(p.muted)
                                                .child(tr(
                                                    "彻底清理开机自启、快捷方式与自启注册表残留，退出并删除程序目录与 data 数据",
                                                    "Remove all startup entries & shortcuts, then delete the portable folder and data",
                                                )),
                                        ),
                                )
                                .child(uninstall_btn),
                        ),
                );

                let upd_checking = self.update.checking;
                let upd_has_new = self.update.release.is_some();
                let upd_status = self.update.status_text.clone();
                let check_upd_btn = action_button(
                    "set-check-update",
                    if upd_checking {
                        tr("检查中…", "Checking…")
                    } else if upd_has_new {
                        tr("查看新版本", "View Update")
                    } else {
                        tr("检查更新", "Check for Updates")
                    },
                    Some(Glyph::Refresh),
                    upd_has_new,
                    (!upd_checking).then(|| {
                        let entity = cx.entity();
                        move |_w: &mut Window, cx: &mut App| {
                            entity.update(cx, |this, cx| {
                                if this.update.release.is_some() {
                                    this.update.modal_gen = this.update.modal_gen.wrapping_add(1);
                                    this.update.modal_open = true;
                                    cx.notify();
                                } else {
                                    this.check_updates_async(true, cx);
                                }
                            });
                        }
                    }),
                );

                let open_link_btn = |id: &'static str, label: &'static str, url: &'static str| {
                    action_button(
                        id,
                        label,
                        Some(Glyph::Browser),
                        false,
                        Some({
                            let entity = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                entity.update(cx, |this, cx| {
                                    if let Err(err) = wa_app::open_url(url) {
                                        this.set_notice(false, err);
                                    }
                                    cx.notify();
                                });
                            }
                        }),
                    )
                };
                let quark_btn = open_link_btn(
                    "set-dl-quark",
                    tr("夸克网盘下载", "Quark Drive"),
                    wa_app::QUARK_PAN_URL,
                );
                let baidu_btn = open_link_btn(
                    "set-dl-baidu",
                    tr("百度网盘（提取码 1234）", "Baidu Drive (pwd: 1234)"),
                    wa_app::BAIDU_PAN_URL,
                );
                let github_btn = open_link_btn(
                    "set-dl-github",
                    tr("GitHub 发布页", "GitHub Releases"),
                    wa_app::GITHUB_RELEASES_URL,
                );

                let about = settings_card(
                    tr("关于", "About"),
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(14.))
                                .child(brand_mark(44.0))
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
                                                        .text_size(px(16.))
                                                        .font_semibold()
                                                        .text_color(p.fg)
                                                        .child("WinAtelier"),
                                                )
                                                .child(pill(
                                                    wa_app::APP_VERSION,
                                                    p.accent,
                                                    p.accent_tint,
                                                )),
                                        )
                                        .child(div().text_size(px(12.5)).text_color(p.muted).child(
                                            tr(
                                                "Windows 工坊 · 开源免费 · 绿色便携 · 无遥测",
                                                "Open source · Free · Portable · No telemetry",
                                            ),
                                        ))
                                        .child(
                                            div().text_size(px(12.5)).text_color(p.muted).child(
                                                "MIT OR Apache-2.0 · github.com/XiaoQAQ10086/winatelier",
                                            ),
                                        )
                                        .when_some(upd_status, |el, st| {
                                            el.child(
                                                div()
                                                    .text_size(px(12.))
                                                    .text_color(if upd_has_new {
                                                        p.accent
                                                    } else {
                                                        p.muted
                                                    })
                                                    .child(st),
                                            )
                                        }),
                                )
                                .child(div().flex_shrink_0().child(check_upd_btn)),
                        )
                        .child(divider())
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap(px(10.))
                                .child(div().text_size(px(12.5)).text_color(p.muted).child(tr(
                                    "官方下载与镜像渠道（检查更新采用公开订阅源，无 API 次数限制）",
                                    "Official download mirrors (update check uses public feed, zero API rate limits)",
                                )))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .flex_wrap()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(quark_btn)
                                        .child(baidu_btn)
                                        .child(github_btn),
                                ),
                        ),
                );

                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .child(data)
                    .child(about)
            }
        };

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
                    .max_w(px(980.))
                    .mx_auto()
                    .pr(px(16.))
                    .pb(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(12.))
                            .child(header)
                            .child(tabs),
                    )
                    .child(body),
            )
            .into_any_element()
    }
}

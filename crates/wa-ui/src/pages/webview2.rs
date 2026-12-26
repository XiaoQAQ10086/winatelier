//! Dedicated "WebView2 在线下载与精简" page — Apple macOS inspired layout with
//! real-time local state detection, live-effect hygiene controls, online official
//! Microsoft download + 1:1 28-file whitelist install, and zero-leftover complete
//! uninstallation for both WebView2 and Microsoft Edge.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use wa_app::tweak::webview2_lite::{
    EdgeUpdateLocalState, EdgeUpdatePolicy, OnlineWebView2Info, WebView2ActionReport,
    WebView2LiteOptions, WebView2LiteSnapshot, apply_edge_update_action, clean_crashpad_now,
    delete_edge_core_now, download_and_install_lite, probe_webview2_lite,
    query_latest_online_version, remove_widevine_now, set_block_edge_reinstall_now,
    set_edge_telemetry_disabled_now, trim_installed_in_place, uninstall_edge_completely,
    uninstall_webview2_completely,
};

use crate::i18n::tr;
use crate::icons::{Glyph, icon, meter};
use crate::theme::{pal, with_alpha};
use crate::widgets::{
    action_button, card, danger_button, divider, inset_card, pill, switch_control_with_state,
    tooltip_view,
};
use crate::{GAP, WinAtelierApp};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wv2HeavyTask {
    DownloadAndInstall,
    TrimInPlace,
    UninstallWebView2,
    UninstallEdge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wv2ConfirmTarget {
    UninstallWebView2,
    UninstallEdge,
    RemoveEdgeUpdate,
}

pub struct WebView2UiState {
    pub snap: Option<WebView2LiteSnapshot>,
    pub online: Option<OnlineWebView2Info>,
    pub opts: WebView2LiteOptions,
    pub opts_initialized: bool,
    pub loading: bool,
    pub checking_online: bool,
    pub busy: bool,
    pub quick_busy: bool,
    pub progress_val: f32,
    pub progress_text: String,
    pub last_report: Option<WebView2ActionReport>,
    pub confirm_target: Option<Wv2ConfirmTarget>,
}

impl WebView2UiState {
    pub fn new() -> Self {
        Self {
            snap: None,
            online: None,
            opts: WebView2LiteOptions::default(),
            opts_initialized: false,
            loading: false,
            checking_online: false,
            busy: false,
            quick_busy: false,
            progress_val: 0.0,
            progress_text: String::new(),
            last_report: None,
            confirm_target: None,
        }
    }
}

fn fmt_mb(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else {
        format!("{mb:.1} MB")
    }
}

impl WinAtelierApp {
    pub fn load_webview2_snapshot(&mut self, cx: &mut Context<Self>) {
        if self.wv2.loading {
            return;
        }
        self.wv2.loading = true;
        let keep_wv = self.wv2.opts.keep_widevine;
        cx.spawn(async move |this, cx| {
            let snap = cx
                .background_executor()
                .spawn(async move { probe_webview2_lite(keep_wv) })
                .await;
            let _ = this.update(cx, |app, cx| {
                let has_edge = snap.official_edge_version.is_some();
                if !app.wv2.opts_initialized {
                    app.wv2.opts_initialized = true;
                    app.wv2.opts.edge_update = if has_edge {
                        EdgeUpdatePolicy::DisableOnly
                    } else {
                        EdgeUpdatePolicy::RemoveCompletely
                    };
                    // Always keep Crashpad cleanup ON by default per user preference.
                    app.wv2.opts.clean_crashpad = true;
                    app.wv2.opts.keep_widevine = snap.widevine_exists;
                }
                // Sync real-time system-backed flags directly with actual local state.
                app.wv2.opts.clean_edge_core = !has_edge && snap.edge_core_exists;
                app.wv2.opts.block_edge_reinstall = snap.block_edge_enabled;
                app.wv2.opts.disable_telemetry = snap.edge_telemetry_disabled;
                app.wv2.snap = Some(snap);
                app.wv2.loading = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn check_wv2_online(&mut self, cx: &mut Context<Self>) {
        if self.wv2.checking_online {
            return;
        }
        self.wv2.checking_online = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { query_latest_online_version() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.wv2.checking_online = false;
                match res {
                    Ok(info) => {
                        let msg = format!(
                            "微软官方最新稳定版 WebView2：{} · 安装包约 {}",
                            info.version,
                            fmt_mb(info.size_bytes)
                        );
                        app.wv2.online = Some(info);
                        app.set_notice(true, msg);
                    }
                    Err(e) => app.set_notice(false, e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Execute a real-time hygiene/policy toggle immediately on a background thread
    /// and refresh the live snapshot once finished.
    fn run_wv2_quick_action<F>(&mut self, log_tag: &'static str, work: F, cx: &mut Context<Self>)
    where
        F: FnOnce() -> Result<String, String> + Send + 'static,
    {
        if self.wv2.busy || self.wv2.quick_busy {
            return;
        }
        self.wv2.quick_busy = true;
        self.wv2.confirm_target = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx.background_executor().spawn(async move { work() }).await;
            let _ = this.update(cx, |app, cx| {
                app.wv2.quick_busy = false;
                match res {
                    Ok(msg) => {
                        app.ctx.log_event(log_tag, &msg);
                        app.set_notice(true, msg);
                    }
                    Err(err) => {
                        app.ctx.log_event(log_tag, &format!("失败：{err}"));
                        app.set_notice(false, err);
                    }
                }
                app.load_webview2_snapshot(cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn run_wv2_heavy_task(&mut self, task: Wv2HeavyTask, cx: &mut Context<Self>) {
        if self.wv2.busy || self.wv2.quick_busy {
            return;
        }
        self.wv2.busy = true;
        self.wv2.confirm_target = None;
        self.wv2.progress_val = 0.02;
        self.wv2.progress_text = match task {
            Wv2HeavyTask::DownloadAndInstall => tr(
                "正在准备从微软官方源下载 WebView2…",
                "Preparing official Microsoft download…",
            ),
            Wv2HeavyTask::TrimInPlace => tr(
                "正在原地精简本机已安装的 WebView2…",
                "Trimming local WebView2 in place…",
            ),
            Wv2HeavyTask::UninstallWebView2 => tr(
                "正在彻底卸载 WebView2 及全部残留…",
                "Uninstalling WebView2 completely…",
            ),
            Wv2HeavyTask::UninstallEdge => tr(
                "正在彻底卸载 Microsoft Edge 及全部服务与残留…",
                "Uninstalling Microsoft Edge completely…",
            ),
        }
        .to_string();
        self.wv2.last_report = None;
        let opts = self.wv2.opts.clone();
        let prog_shared = Arc::new(Mutex::new((0.02_f32, self.wv2.progress_text.clone())));
        let prog_worker = prog_shared.clone();
        let prog_poll = prog_shared.clone();
        cx.notify();

        // Short-lived UI progress sync task (auto-exits the instant `busy` turns false).
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(260))
                    .await;
                let keep_going = this
                    .update(cx, |app, cx| {
                        if !app.wv2.busy {
                            return false;
                        }
                        if let Ok(g) = prog_poll.lock() {
                            app.wv2.progress_val = g.0;
                            app.wv2.progress_text = g.1.clone();
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let cb = move |v: f32, text: &str| {
                        if let Ok(mut g) = prog_worker.lock() {
                            g.0 = v.clamp(0.0, 1.0);
                            g.1 = text.to_string();
                        }
                    };
                    match task {
                        Wv2HeavyTask::DownloadAndInstall => download_and_install_lite(&opts, cb),
                        Wv2HeavyTask::TrimInPlace => trim_installed_in_place(&opts, cb),
                        Wv2HeavyTask::UninstallWebView2 => uninstall_webview2_completely(cb),
                        Wv2HeavyTask::UninstallEdge => uninstall_edge_completely(cb),
                    }
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.wv2.busy = false;
                match res {
                    Ok(rep) => {
                        app.wv2.progress_val = 1.0;
                        app.wv2.progress_text = rep.summary.clone();
                        app.ctx.log_event("WebView2", &rep.summary);
                        app.set_notice(true, rep.summary.clone());
                        app.wv2.last_report = Some(rep);
                        app.load_webview2_snapshot(cx);
                    }
                    Err(e) => {
                        app.wv2.progress_text = e.clone();
                        app.ctx.log_event("WebView2", &format!("操作失败：{e}"));
                        app.set_notice(false, e);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn render_webview2_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let st = &self.wv2;
        let locked_busy = st.busy || st.quick_busy;

        let check_btn = action_button(
            "wv2-check-online",
            if st.checking_online {
                tr("检查中…", "Checking…")
            } else {
                tr("检查微软最新版", "Check Latest")
            },
            Some(Glyph::Browser),
            false,
            (!st.checking_online && !locked_busy).then(|| {
                let e = cx.entity();
                move |_w: &mut Window, cx: &mut App| {
                    e.update(cx, |this, cx| {
                        this.check_wv2_online(cx);
                    });
                }
            }),
        );

        let header = div()
            .w_full()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(260.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(tr("WebView2在线下载与精简", "WebView2 Online & Lite")),
                    )
                    .child(div().whitespace_normal().text_size(px(12.5)).text_color(p.muted).child(tr(
                        "从微软官方源下载原版签名安装包并按核心白名单 1:1 精简安装，所有清理策略与本机状态实时同步生效",
                        "Download Microsoft signed WebView2 and deploy clean Lite runtime with live local hygiene controls",
                    ))),
            )
            .child(check_btn);

        // Hero Status Card
        let snap = st.snap.as_ref();
        let ver_text = snap
            .and_then(|s| s.installed_version.clone())
            .unwrap_or_else(|| tr("未检测到系统级 WebView2", "Not Installed").into());
        let has_local = snap.and_then(|s| s.version_dir.as_ref()).is_some();
        let has_wv2_any = has_local || snap.and_then(|s| s.registered_pv.as_ref()).is_some();
        let removable_files = snap.map(|s| s.removable_files).unwrap_or(0);
        let removable_bytes = snap.map(|s| s.removable_bytes).unwrap_or(0);
        let has_edge = snap
            .and_then(|s| s.official_edge_version.as_ref())
            .is_some();

        let status_badge = if let Some(s) = snap {
            if s.version_dir.is_none() {
                pill(
                    tr("未安装", "Not Installed"),
                    p.warn,
                    with_alpha(p.warn, 0.14),
                )
            } else if s.is_already_lite() {
                pill(
                    tr("已处于精简态", "Already Lite"),
                    p.ok,
                    with_alpha(p.ok, 0.14),
                )
            } else {
                pill(
                    format!(
                        "可精简 {} 项 · {}",
                        s.removable_files,
                        fmt_mb(s.removable_bytes)
                    ),
                    p.accent,
                    p.accent_tint,
                )
            }
        } else {
            pill(tr("正在检测", "Scanning"), p.muted, p.surface_2)
        };

        let edge_badge = if let Some(edge_ver) = snap.and_then(|s| s.official_edge_version.as_ref())
        {
            pill(format!("本机已装原版 Edge {edge_ver}"), p.body, p.surface_2)
        } else {
            pill(
                tr("本机无原版 Edge", "No Official Edge"),
                p.muted,
                p.surface_2,
            )
        };

        let online_badge = st.online.as_ref().map(|o| {
            pill(
                format!("微软最新：{}", o.version),
                p.ok,
                with_alpha(p.ok, 0.14),
            )
        });

        let download_btn = action_button(
            "wv2-dl-install",
            if st.busy {
                tr("正在执行…", "Working…")
            } else {
                tr("在线下载微软官方版并精简安装", "Download & Install Lite")
            },
            Some(Glyph::Browser),
            true,
            (!locked_busy).then(|| {
                let e = cx.entity();
                move |_w: &mut Window, cx: &mut App| {
                    e.update(cx, |this, cx| {
                        this.run_wv2_heavy_task(Wv2HeavyTask::DownloadAndInstall, cx);
                    });
                }
            }),
        );

        // Only offer in-place trimming if an untrimmed official WebView2 is genuinely present;
        // never show "Re-verify & Apply Hygiene" since all controls below take effect live.
        let trim_btn = (has_local && removable_files > 0).then(|| {
            action_button(
                "wv2-trim-local",
                format!("原地精简本机官方版 · 释放 {}", fmt_mb(removable_bytes)),
                Some(Glyph::Tweak),
                false,
                (!locked_busy).then(|| {
                    let e = cx.entity();
                    move |_w: &mut Window, cx: &mut App| {
                        e.update(cx, |this, cx| {
                            this.run_wv2_heavy_task(Wv2HeavyTask::TrimInPlace, cx);
                        });
                    }
                }),
            )
        });

        let hero_card = card()
            .w_full()
            .p(px(16.))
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
                    .child(
                        div()
                            .w(px(50.))
                            .h(px(50.))
                            .rounded(px(14.))
                            .bg(with_alpha(p.accent, 0.12))
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .child(icon(Glyph::Browser, 24.0, p.accent)),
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
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_size(px(16.))
                                            .font_semibold()
                                            .text_color(p.fg)
                                            .child(format!("WebView2 {ver_text}")),
                                    )
                                    .child(status_badge)
                                    .child(edge_badge)
                                    .when_some(online_badge, |el, b| el.child(b)),
                            )
                            .child(
                                div()
                                    .whitespace_normal()
                                    .text_size(px(12.5))
                                    .text_color(p.muted)
                                    .child(if let Some(s) = snap {
                                        if s.version_dir.is_some() {
                                            format!(
                                                "当前占用 {} · 共 {} 个文件 · 运行中 WebView2 进程 {} 个",
                                                fmt_mb(s.total_bytes),
                                                s.total_files,
                                                s.running_wv2_procs
                                            )
                                        } else {
                                            "安装位置为系统标准路径 Program Files (x86)\\Microsoft\\EdgeWebView，所有依赖软件自动识别".to_string()
                                        }
                                    } else {
                                        "正在读取本机 WebView2 状态…".to_string()
                                    }),
                            ),
                    ),
            )
            .child(divider())
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(10.))
                    .child(download_btn)
                    .when_some(trim_btn, |el, b| el.child(b)),
            );

        // Progress Card (visible while running or right after completion)
        let progress_card = (st.busy || !st.progress_text.is_empty()).then(|| {
            let mut c = card()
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
                                .flex_1()
                                .whitespace_normal()
                                .text_size(px(13.))
                                .font_semibold()
                                .text_color(p.fg)
                                .child(st.progress_text.clone()),
                        )
                        .child(pill(
                            format!("{:.0}%", st.progress_val * 100.0),
                            p.accent,
                            p.accent_tint,
                        )),
                )
                .child(meter(
                    "wv2-progress-meter",
                    st.progress_val,
                    6.0,
                    p.surface_3,
                    p.accent,
                ));

            if let Some(ref rep) = st.last_report
                && !rep.steps.is_empty()
            {
                let mut logs = div().w_full().flex().flex_col().gap(px(3.)).pt(px(4.));
                for s in &rep.steps {
                    logs = logs.child(
                        div()
                            .whitespace_normal()
                            .text_size(px(12.))
                            .text_color(p.body)
                            .child(format!("· {s}")),
                    );
                }
                c = c.child(divider()).child(logs);
            }
            c
        });

        // Live-state EdgeUpdate Policy Card (strictly 2 options, ZERO parentheses,
        // dynamically reflects NotPresent / Disabled / Active on this machine)
        let eu_state = snap
            .map(|s| s.edge_update_state)
            .unwrap_or(EdgeUpdateLocalState::NotPresent);
        let eu_badge = match eu_state {
            EdgeUpdateLocalState::NotPresent => pill(
                tr("当前状态：无", "Status: None"),
                p.ok,
                with_alpha(p.ok, 0.14),
            ),
            EdgeUpdateLocalState::Disabled => pill(
                tr("当前状态：已停用", "Status: Disabled"),
                p.accent,
                p.accent_tint,
            ),
            EdgeUpdateLocalState::Active => {
                let svcs_n = snap.map(|s| s.edge_update_services_active).unwrap_or(0);
                let tasks_n = snap.map(|s| s.edge_update_tasks_total).unwrap_or(0);
                pill(
                    format!("当前状态：已启用 · {svcs_n} 服务 / {tasks_n} 任务"),
                    p.warn,
                    with_alpha(p.warn, 0.14),
                )
            }
        };
        let eu_hint: SharedString = match eu_state {
            EdgeUpdateLocalState::NotPresent => {
                "本机未检测到 EdgeUpdate 服务、计划任务或更新目录，处于无状态，无需额外处理".into()
            }
            EdgeUpdateLocalState::Disabled => {
                "本机 EdgeUpdate 服务已停用，仍保留服务登记或目录文件；若无需原版 Edge 自动更新可直接彻底删除".into()
            }
            EdgeUpdateLocalState::Active => {
                "检测到本机存在活跃的 EdgeUpdate 服务与计划任务，点击下方操作将实时生效".into()
            }
        };

        let can_disable_eu = !locked_busy && eu_state == EdgeUpdateLocalState::Active;
        let can_remove_eu = !locked_busy && eu_state != EdgeUpdateLocalState::NotPresent;
        let armed_remove_eu = st.confirm_target == Some(Wv2ConfirmTarget::RemoveEdgeUpdate);

        let edge_update_card = card()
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
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(tr("EdgeUpdate 处理策略", "EdgeUpdate Policy")),
                    )
                    .child(eu_badge),
            )
            .child(
                div()
                    .whitespace_normal()
                    .text_size(px(12.5))
                    .text_color(p.muted)
                    .child(eu_hint),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(10.))
                    .child(action_button(
                        "wv2-eu-disable",
                        EdgeUpdatePolicy::DisableOnly.label_zh(),
                        None,
                        false,
                        can_disable_eu.then(|| {
                            let e = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                e.update(cx, |this, cx| {
                                    this.wv2.opts.edge_update = EdgeUpdatePolicy::DisableOnly;
                                    this.run_wv2_quick_action(
                                        "WebView2",
                                        || apply_edge_update_action(EdgeUpdatePolicy::DisableOnly),
                                        cx,
                                    );
                                });
                            }
                        }),
                    ))
                    .child(danger_button(
                        "wv2-eu-remove",
                        if armed_remove_eu {
                            tr("确认彻底删除 EdgeUpdate", "Confirm Remove EdgeUpdate")
                        } else {
                            EdgeUpdatePolicy::RemoveCompletely.label_zh()
                        },
                        None,
                        can_remove_eu.then(|| {
                            let e = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                e.update(cx, |this, cx| {
                                    if this.wv2.confirm_target
                                        == Some(Wv2ConfirmTarget::RemoveEdgeUpdate)
                                    {
                                        this.wv2.opts.edge_update =
                                            EdgeUpdatePolicy::RemoveCompletely;
                                        this.run_wv2_quick_action(
                                            "WebView2",
                                            || {
                                                apply_edge_update_action(
                                                    EdgeUpdatePolicy::RemoveCompletely,
                                                )
                                            },
                                            cx,
                                        );
                                    } else {
                                        this.wv2.confirm_target =
                                            Some(Wv2ConfirmTarget::RemoveEdgeUpdate);
                                        this.set_notice(
                                            false,
                                            "再次点击将实时删除 EdgeUpdate 服务、计划任务与更新目录",
                                        );
                                        cx.notify();
                                    }
                                });
                            }
                        }),
                    )),
            );

        // Live-effect, state-aware Trim & Cleanup Options Card
        let ec_exists = snap.is_some_and(|s| s.edge_core_exists);
        let ec_can_toggle = !locked_busy && !has_edge && ec_exists;
        let ec_desc: SharedString = if has_edge {
            "本机已安装原版 Edge，EdgeCore 为共用核心目录，已自动锁定不可删除".into()
        } else if ec_exists {
            format!(
                "检测到冗余 EdgeCore 目录，当前占用 {}，开启后将实时清理",
                fmt_mb(snap.map(|s| s.edge_core_bytes).unwrap_or(0))
            )
            .into()
        } else {
            "本机当前无 EdgeCore 目录残留，无需清理".into()
        };

        let block_edge = snap.is_some_and(|s| s.block_edge_enabled);
        let telemetry_off = snap.is_some_and(|s| s.edge_telemetry_disabled);
        let cp_exists = snap.is_some_and(|s| s.crashpad_exists);
        let clean_cp = st.opts.clean_crashpad;
        let cp_desc: SharedString = if cp_exists {
            format!(
                "检测到崩溃报告残留 {}，默认开启并在下载精简时自动清理，也可随时点击开关立即清理",
                fmt_mb(snap.map(|s| s.crashpad_bytes).unwrap_or(0))
            )
            .into()
        } else {
            "当前无崩溃报告残留；默认开启，在线下载与精简时自动清理 SystemTemp\\MsEdgeCrashpad"
                .into()
        };

        let wv_exists = snap.is_some_and(|s| s.widevine_exists);
        let keep_wv = if has_local && wv_exists {
            true
        } else {
            st.opts.keep_widevine
        };
        let wv_desc: SharedString = if has_local && wv_exists {
            format!(
                "本机当前包含 WidevineCdm 解码组件（{}），关闭后将实时移除以缩减体积",
                fmt_mb(snap.map(|s| s.widevine_bytes).unwrap_or(0))
            )
            .into()
        } else {
            "本机当前不含 WidevineCdm；保持关闭可缩小体积，开启后将在下次在线下载时保留版权视频解码"
                .into()
        };

        let force_close = st.opts.force_close_hosts;
        let running_n = snap.map(|s| s.running_wv2_procs).unwrap_or(0);
        let kill_desc: SharedString = if running_n > 0 {
            format!(
                "当前有 {running_n} 个 msedgewebview2.exe 运行中，开启后在下载替换前自动结束释放文件锁"
            )
            .into()
        } else {
            "当前无运行中的 WebView2 进程；执行下载或精简时若检测到占用将自动结束释放文件锁".into()
        };

        let opt_row = |title: &'static str,
                       desc: SharedString,
                       ctl: AnyElement,
                       tip: Option<&'static str>| {
            let row = div()
                .w_full()
                .py(px(6.))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(14.))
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
                                .child(title),
                        )
                        .child(
                            div()
                                .whitespace_normal()
                                .text_size(px(12.))
                                .text_color(p.muted)
                                .child(desc),
                        ),
                )
                .child(ctl);
            if let Some(t) = tip {
                row.id(ElementId::Name(format!("wv2-opt-{title}").into()))
                    .tooltip(move |_w, cx| tooltip_view(title, t, cx))
                    .into_any_element()
            } else {
                row.into_any_element()
            }
        };

        let options_card = card()
            .w_full()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .pb(px(4.))
                    .text_size(px(14.))
                    .font_semibold()
                    .text_color(p.fg)
                    .child(tr("精简与清理选项", "Trim & Cleanup Options")),
            )
            .child(opt_row(
                tr("删除 EdgeCore 目录", "Delete EdgeCore Folder"),
                ec_desc,
                switch_control_with_state(
                    "wv2-sw-ec",
                    false,
                    if has_edge {
                        tr("已锁定", "Locked")
                    } else if ec_exists {
                        tr("立即清理", "Clean Now")
                    } else {
                        tr("无残留", "Clean")
                    },
                    false,
                    ec_can_toggle.then(|| {
                        let e = cx.entity();
                        move |_w: &mut Window, cx: &mut App| {
                            e.update(cx, |this, cx| {
                                this.run_wv2_quick_action("WebView2", delete_edge_core_now, cx);
                            });
                        }
                    }),
                ),
                has_edge.then_some("本机存在原版 Edge 时必须保留 EdgeCore，避免破坏浏览器"),
            ))
            .child(divider())
            .child(opt_row(
                tr("阻止系统更新回装 Edge", "Block Edge Reinstall"),
                tr(
                    "实时写入或移除注册表 DoNotUpdateToEdgeWithChromium = 1，防止 Windows 更新重新装回完整版 Edge",
                    "Live toggle DoNotUpdateToEdgeWithChromium = 1 to prevent Windows Update reinstalling Edge",
                )
                .into(),
                switch_control_with_state(
                    "wv2-sw-block",
                    block_edge,
                    if block_edge {
                        tr("已开启", "On")
                    } else {
                        tr("已关闭", "Off")
                    },
                    false,
                    (!locked_busy).then(|| {
                        let e = cx.entity();
                        let next = !block_edge;
                        move |_w: &mut Window, cx: &mut App| {
                            e.update(cx, |this, cx| {
                                this.wv2.opts.block_edge_reinstall = next;
                                this.run_wv2_quick_action(
                                    "WebView2",
                                    move || set_block_edge_reinstall_now(next),
                                    cx,
                                );
                            });
                        }
                    }),
                ),
                None,
            ))
            .child(divider())
            .child(opt_row(
                tr("清理崩溃报告残留", "Clean Crashpad Leftovers"),
                cp_desc,
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.))
                    .when(cp_exists, |el| {
                        el.child(action_button(
                            "wv2-clean-cp-now",
                            tr("立即清理", "Clean Now"),
                            None,
                            false,
                            (!locked_busy).then(|| {
                                let e = cx.entity();
                                move |_w: &mut Window, cx: &mut App| {
                                    e.update(cx, |this, cx| {
                                        this.run_wv2_quick_action(
                                            "WebView2",
                                            clean_crashpad_now,
                                            cx,
                                        );
                                    });
                                }
                            }),
                        ))
                    })
                    .child(switch_control_with_state(
                        "wv2-sw-cp",
                        clean_cp,
                        if clean_cp {
                            tr("已开启", "On")
                        } else {
                            tr("已关闭", "Off")
                        },
                        false,
                        (!locked_busy).then(|| {
                            let e = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                e.update(cx, |this, cx| {
                                    let next = !this.wv2.opts.clean_crashpad;
                                    this.wv2.opts.clean_crashpad = next;
                                    if next && cp_exists {
                                        this.run_wv2_quick_action(
                                            "WebView2",
                                            clean_crashpad_now,
                                            cx,
                                        );
                                    } else {
                                        cx.notify();
                                    }
                                });
                            }
                        }),
                    ))
                    .into_any_element(),
                None,
            ))
            .child(divider())
            .child(opt_row(
                tr(
                    "禁用 Edge 与 WebView2 遥测及崩溃上报",
                    "Disable Edge & WebView2 Telemetry",
                ),
                tr(
                    "实时写入组策略关闭诊断遥测与崩溃数据上报，从源头减少后台 MsEdgeCrashpad 垃圾生成",
                    "Live toggle Group Policy to disable diagnostic telemetry & crash uploads",
                )
                .into(),
                switch_control_with_state(
                    "wv2-sw-telemetry",
                    telemetry_off,
                    if telemetry_off {
                        tr("已禁用", "Disabled")
                    } else {
                        tr("系统默认", "Default")
                    },
                    false,
                    (!locked_busy).then(|| {
                        let e = cx.entity();
                        let next = !telemetry_off;
                        move |_w: &mut Window, cx: &mut App| {
                            e.update(cx, |this, cx| {
                                this.wv2.opts.disable_telemetry = next;
                                this.run_wv2_quick_action(
                                    "WebView2",
                                    move || set_edge_telemetry_disabled_now(next),
                                    cx,
                                );
                            });
                        }
                    }),
                ),
                None,
            ))
            .child(divider())
            .child(opt_row(
                tr("保留 WidevineCdm 版权视频解码", "Keep WidevineCdm DRM"),
                wv_desc,
                switch_control_with_state(
                    "wv2-sw-wv",
                    keep_wv,
                    if keep_wv {
                        tr("保留", "Keep")
                    } else {
                        tr("移除", "Remove")
                    },
                    false,
                    (!locked_busy).then(|| {
                        let e = cx.entity();
                        move |_w: &mut Window, cx: &mut App| {
                            e.update(cx, |this, cx| {
                                if has_local && wv_exists {
                                    this.wv2.opts.keep_widevine = false;
                                    this.run_wv2_quick_action(
                                        "WebView2",
                                        remove_widevine_now,
                                        cx,
                                    );
                                } else {
                                    this.wv2.opts.keep_widevine = !this.wv2.opts.keep_widevine;
                                    this.load_webview2_snapshot(cx);
                                    cx.notify();
                                }
                            });
                        }
                    }),
                ),
                None,
            ))
            .child(divider())
            .child(opt_row(
                tr("操作前自动结束占用进程", "Close WebView2 Processes First"),
                kill_desc,
                switch_control_with_state(
                    "wv2-sw-kill",
                    force_close,
                    if force_close {
                        tr("已开启", "On")
                    } else {
                        tr("已关闭", "Off")
                    },
                    false,
                    (!locked_busy).then(|| {
                        let e = cx.entity();
                        move |_w: &mut Window, cx: &mut App| {
                            e.update(cx, |this, cx| {
                                this.wv2.opts.force_close_hosts =
                                    !this.wv2.opts.force_close_hosts;
                                cx.notify();
                            });
                        }
                    }),
                ),
                None,
            ));

        // Thorough zero-leftover uninstallation card for WebView2 & Edge
        let armed_uninst_wv2 = st.confirm_target == Some(Wv2ConfirmTarget::UninstallWebView2);
        let armed_uninst_edge = st.confirm_target == Some(Wv2ConfirmTarget::UninstallEdge);

        let uninstall_card = card()
            .w_full()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .text_size(px(14.))
                    .font_semibold()
                    .text_color(p.fg)
                    .child(tr("彻底卸载（无残留进程与服务）", "Complete Uninstall")),
            )
            .child(
                inset_card()
                    .w_full()
                    .px(px(12.))
                    .py(px(10.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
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
                                    .child(tr("彻底卸载 WebView2", "Uninstall WebView2 Completely")),
                            )
                            .child(
                                div()
                                    .whitespace_normal()
                                    .text_size(px(12.))
                                    .text_color(p.muted)
                                    .child(if has_wv2_any {
                                        "结束全部宿主进程、清空安装目录与注册表项；若无原版 Edge 将一并移除 EdgeUpdate 服务与 EdgeCore"
                                    } else {
                                        "本机未检测到已安装的 WebView2 运行库"
                                    }),
                            ),
                    )
                    .child(danger_button(
                        "wv2-uninst-wv2",
                        if armed_uninst_wv2 {
                            tr("确认彻底卸载", "Confirm Uninstall")
                        } else if has_wv2_any {
                            tr("彻底卸载 WebView2", "Uninstall WebView2")
                        } else {
                            tr("未安装", "Not Installed")
                        },
                        None,
                        (!locked_busy && has_wv2_any).then(|| {
                            let e = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                e.update(cx, |this, cx| {
                                    if this.wv2.confirm_target
                                        == Some(Wv2ConfirmTarget::UninstallWebView2)
                                    {
                                        this.run_wv2_heavy_task(
                                            Wv2HeavyTask::UninstallWebView2,
                                            cx,
                                        );
                                    } else {
                                        this.wv2.confirm_target =
                                            Some(Wv2ConfirmTarget::UninstallWebView2);
                                        this.set_notice(
                                            false,
                                            "再次点击将彻底卸载 WebView2（依赖 WebView2 的应用将无法加载网页，可随时在此一键重装精简版）",
                                        );
                                        cx.notify();
                                    }
                                });
                            }
                        }),
                    )),
            )
            .child(
                inset_card()
                    .w_full()
                    .px(px(12.))
                    .py(px(10.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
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
                                    .child(tr(
                                        "彻底卸载 Microsoft Edge",
                                        "Uninstall Microsoft Edge Completely",
                                    )),
                            )
                            .child(
                                div()
                                    .whitespace_normal()
                                    .text_size(px(12.))
                                    .text_color(p.muted)
                                    .child(if has_edge {
                                        "结束全部 Edge 与提权进程、强制卸载全通道、清理 Appx 与 EdgeUpdate 服务任务，并自动阻止系统更新回装"
                                    } else {
                                        "本机未检测到已安装的 Microsoft Edge 浏览器"
                                    }),
                            ),
                    )
                    .child(danger_button(
                        "wv2-uninst-edge",
                        if armed_uninst_edge {
                            tr("确认彻底卸载", "Confirm Uninstall")
                        } else if has_edge {
                            tr("彻底卸载 Edge", "Uninstall Edge")
                        } else {
                            tr("未安装", "Not Installed")
                        },
                        None,
                        (!locked_busy && has_edge).then(|| {
                            let e = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                e.update(cx, |this, cx| {
                                    if this.wv2.confirm_target
                                        == Some(Wv2ConfirmTarget::UninstallEdge)
                                    {
                                        this.run_wv2_heavy_task(Wv2HeavyTask::UninstallEdge, cx);
                                    } else {
                                        this.wv2.confirm_target =
                                            Some(Wv2ConfirmTarget::UninstallEdge);
                                        this.set_notice(
                                            false,
                                            "再次点击将彻底卸载 Microsoft Edge 及其全部后台服务、计划任务与快捷方式",
                                        );
                                        cx.notify();
                                    }
                                });
                            }
                        }),
                    )),
            );

        let mut content = div()
            .w_full()
            .min_w_0()
            .max_w(px(1020.))
            .mx_auto()
            .pb(px(12.))
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(header)
            .child(hero_card);

        if let Some(pc) = progress_card {
            content = content.child(pc);
        }

        content = content
            .child(edge_update_card)
            .child(options_card)
            .child(uninstall_card);

        div()
            .size_full()
            .overflow_y_scrollbar()
            .pr(px(16.))
            .child(content)
            .into_any_element()
    }
}

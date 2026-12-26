//! Defender high-risk protection tab inside System Tuning — 100% parity with
//! `crates/wa-ui/src/pages/defender.rs`.

use gpui_kit::component::StyledExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use wa_app::defender::{
    DefenderService, DefenderStatus, PreflightReport, RemovalStage, RemovalSummary, RunState,
};

use crate::WinAtelierApp;
use crate::i18n::{self, tr};
use crate::icons::{Glyph, meter};
use crate::theme::{pal, with_alpha};
use crate::widgets::{action_button, card, danger_button, divider, inset_card, pill};

#[derive(Clone, Debug)]
pub struct DefenderUiState {
    pub status: Option<DefenderStatus>,
    pub removal: Option<RemovalSummary>,
    pub removal_error: Option<String>,
    pub loaded: bool,
    pub busy: bool,
    pub preflight: Option<PreflightReport>,
    pub removal_confirming: bool,
}

impl DefenderUiState {
    pub fn new() -> Self {
        Self {
            status: None,
            removal: None,
            removal_error: None,
            loaded: false,
            busy: false,
            preflight: None,
            removal_confirming: false,
        }
    }
}

fn stage_label(stage: RemovalStage) -> &'static str {
    match stage {
        RemovalStage::Stage1InProgress => tr("阶段 1 未完成（可重试）", "Stage 1 incomplete"),
        RemovalStage::Stage1Blocked => tr("阶段 1 有失败项/待处理", "Stage 1 blocked"),
        RemovalStage::AwaitingReboot => tr("阶段 1 完成 · 待重启后继续", "Stage 1 done · reboot"),
        RemovalStage::Stage1Complete => tr(
            "阶段 1 完成 · 可继续阶段 2",
            "Stage 1 done · ready for stage 2",
        ),
        RemovalStage::Stage2InProgress => tr("阶段 2 中断（可重试）", "Stage 2 interrupted"),
        RemovalStage::Stage2Blocked => tr("阶段 2 有失败项 / 被阻止", "Stage 2 blocked"),
        RemovalStage::Completed => tr("移除已完成（建议重启验证）", "Removal complete"),
        RemovalStage::Restoring => tr("还原中 / 中断（可重试）", "Restore interrupted"),
        RemovalStage::Restored => tr("已还原（回读完成）", "Restored (verified)"),
        RemovalStage::RestoreIncomplete => tr("还原不完整（可重试）", "Restore incomplete"),
    }
}

impl WinAtelierApp {
    pub fn load_defender_overview(&mut self, cx: &mut Context<Self>) {
        if self.defender.busy {
            return;
        }
        self.defender.busy = true;
        let dir = self.ctx.data_dir().to_path_buf();
        cx.spawn(async move |this, cx| {
            let ov = cx
                .background_executor()
                .spawn(async move { DefenderService::new(dir).overview() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.defender.status = ov.status;
                app.defender.removal = ov.removal;
                app.defender.removal_error = ov.removal_error;
                app.defender.loaded = true;
                app.defender.busy = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn run_defender_preflight(&mut self, cx: &mut Context<Self>) {
        if self.defender.busy {
            return;
        }
        self.defender.busy = true;
        let dir = self.ctx.data_dir().to_path_buf();
        cx.spawn(async move |this, cx| {
            let rep = cx
                .background_executor()
                .spawn(async move { DefenderService::new(dir).preflight() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.defender.preflight = Some(rep);
                app.defender.removal_confirming = true;
                app.defender.busy = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn run_defender_removal_stage(&mut self, stage: u8, cx: &mut Context<Self>) {
        if self.defender.busy {
            return;
        }
        self.defender.busy = true;
        self.defender.removal_confirming = false;
        let dir = self.ctx.data_dir().to_path_buf();
        cx.spawn(async move |this, cx| {
            let (res, ov) = cx
                .background_executor()
                .spawn(async move {
                    let svc = DefenderService::new(&dir);
                    let r = match stage {
                        1 => svc.execute_stage1(&|_| {}).map(|m| {
                            let ok = matches!(
                                m.stage,
                                RemovalStage::AwaitingReboot | RemovalStage::Stage1Complete
                            );
                            (ok, format!("阶段 1：{}", stage_label(m.stage)))
                        }),
                        2 => svc.execute_stage2(&|_| {}).map(|m| {
                            let ok = m.stage == RemovalStage::Completed;
                            (ok, format!("阶段 2：{}", stage_label(m.stage)))
                        }),
                        _ => svc.restore_removal(&|_| {}).map(|m| {
                            let ok = m.stage == RemovalStage::Restored;
                            (ok, format!("Defender 还原：{}", stage_label(m.stage)))
                        }),
                    };
                    (r, svc.overview())
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.defender.status = ov.status;
                app.defender.removal = ov.removal;
                app.defender.removal_error = ov.removal_error;
                app.defender.busy = false;
                match res {
                    Ok((ok, m)) => app.set_notice(ok, m),
                    Err(e) => app.set_notice(false, e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn render_defender_section(&self, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let d = &self.defender;

        let refresh_btn = action_button(
            "def-refresh",
            if d.busy {
                tr("检测中…", "Checking…")
            } else {
                tr("刷新状态", "Refresh Status")
            },
            Some(Glyph::Refresh),
            false,
            (!d.busy).then(|| {
                let entity = cx.entity();
                move |_w: &mut Window, cx: &mut App| {
                    entity.update(cx, |this, cx| {
                        this.load_defender_overview(cx);
                        cx.notify();
                    });
                }
            }),
        );

        let open_sec_btn = action_button(
            "def-open-sec",
            tr("打开 Windows 安全中心", "Open Windows Security"),
            None,
            false,
            Some({
                let entity = cx.entity();
                move |_w: &mut Window, cx: &mut App| {
                    entity.update(cx, |this, cx| {
                        let dir = this.ctx.data_dir().to_path_buf();
                        match DefenderService::new(dir).open_official_settings() {
                            Ok(()) => {
                                this.set_notice(true, "已打开 Windows 安全中心");
                            }
                            Err(e) => this.set_notice(false, e),
                        }
                        cx.notify();
                    });
                }
            }),
        );

        // Status tiles
        let tile = |label: &'static str, val: String, col: Hsla| {
            inset_card()
                .flex_1()
                .p(px(10.))
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(div().text_size(px(12.)).text_color(p.muted).child(label))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_semibold()
                        .text_color(col)
                        .child(val),
                )
        };

        let status_row = if let Some(ref st) = d.status {
            let svc_txt = if !st.win_defend_exists {
                tr("服务不存在", "Service missing").to_string()
            } else {
                let state = match st.win_defend_state {
                    Some(RunState::Running) => tr("运行中", "Running"),
                    Some(RunState::Stopped) => tr("已停止", "Stopped"),
                    _ => tr("其他", "Other"),
                };
                state.to_string()
            };
            let svc_col = if st.win_defend_state == Some(RunState::Running) {
                p.ok
            } else {
                p.warn
            };
            let rt_txt = match st.realtime_protection_enabled {
                Some(true) => tr("已开启", "Enabled").to_string(),
                Some(false) => tr("已关闭", "Disabled").to_string(),
                None => tr("无法读取", "Unknown").to_string(),
            };
            let rt_col = match st.realtime_protection_enabled {
                Some(true) => p.ok,
                Some(false) => p.warn,
                None => p.muted,
            };
            let tamper_txt = match st.is_tamper_protected {
                Some(true) => tr("已开启（受保护）", "On (protected)").to_string(),
                Some(false) => tr("已关闭", "Off").to_string(),
                None => tr("无法读取", "Unknown").to_string(),
            };
            let tamper_col = match st.is_tamper_protected {
                Some(true) => p.warn,
                Some(false) => p.ok,
                None => p.muted,
            };
            let eng_txt = if st.engine_running {
                format!(
                    "{} (PID {})",
                    tr("运行中", "Running"),
                    st.engine_pid.unwrap_or(0)
                )
            } else {
                tr("未运行", "Stopped").to_string()
            };
            div()
                .w_full()
                .flex()
                .flex_row()
                .gap(px(8.))
                .child(tile(
                    tr("WinDefend 服务", "WinDefend Service"),
                    svc_txt,
                    svc_col,
                ))
                .child(tile(
                    tr("防护引擎 (MsMpEng)", "Engine (MsMpEng)"),
                    eng_txt,
                    if st.engine_running { p.ok } else { p.muted },
                ))
                .child(tile(tr("实时保护", "Real-Time Protection"), rt_txt, rt_col))
                .child(tile(
                    tr("篡改保护", "Tamper Protection"),
                    tamper_txt,
                    tamper_col,
                ))
        } else {
            div()
                .w_full()
                .p(px(12.))
                .text_size(px(13.))
                .text_color(p.muted)
                .child(if d.busy {
                    tr(
                        "正在探测本机 Windows Defender 状态…",
                        "Probing Windows Defender status…",
                    )
                } else {
                    tr(
                        "点击「刷新状态」读取 Defender 实时状态",
                        "Click Refresh to probe Defender status",
                    )
                })
        };

        let status_card = card()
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
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_semibold()
                                    .text_color(p.fg)
                                    .child(tr("Windows Defender 实时状态", "Windows Defender Live Status")),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(p.muted)
                                    .child(tr(
                                        "通过 SCM 服务管理器与 WMI 实时读取；所有高危操作均有备份与还原清单",
                                        "Read live from SCM and WMI; high-risk steps keep backup manifests",
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(8.))
                            .child(open_sec_btn)
                            .child(refresh_btn),
                    ),
            )
            .child(status_row)
            .when_some(
                d.status.as_ref().and_then(|s| s.wmi_error.clone()),
                |el, err| {
                    el.child(
                        div()
                            .text_size(px(12.))
                            .text_color(p.muted)
                            .child(format!("WMI 诊断：{err}")),
                    )
                },
            );

        // High-Risk Removal & Restore Card
        let mut removal_card = card()
            .w_full()
            .p(px(16.))
            .border_color(with_alpha(p.danger, 0.45))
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
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_semibold()
                                    .text_color(p.danger)
                                    .child(tr("彻底移除 / 还原 Defender（高危）", "Remove / Restore Defender (High Risk)")),
                            )
                            .child(pill(tr("高危", "High Risk"), p.danger, with_alpha(p.danger, 0.14))),
                    ),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(p.body)
                    .child(tr(
                        "仅在确认已关闭「篡改保护」且明确知晓失去系统内置防病毒风险时使用。执行前自动备份注册表与服务状态，支持一键还原",
                        "Requires Tamper Protection OFF. Backs up registry/services before changes and supports one-click restore",
                    )),
            );

        if let Some(ref rem_err) = d.removal_error {
            removal_card = removal_card.child(
                inset_card()
                    .w_full()
                    .p(px(10.))
                    .border_color(with_alpha(p.danger, 0.5))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(p.danger)
                            .whitespace_normal()
                            .child(format!("清单读取异常：{rem_err}")),
                    ),
            );
        }

        if let Some(ref rem) = d.removal {
            let mut rem_box = inset_card()
                .w_full()
                .p(px(12.))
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
                                .text_size(px(13.))
                                .font_semibold()
                                .text_color(p.fg)
                                .child(format!(
                                    "会话 {} · {}",
                                    rem.session,
                                    stage_label(rem.stage)
                                )),
                        )
                        .child(pill(
                            format!(
                                "成功 {} · 跳过 {} · 失败 {}",
                                rem.ok_count, rem.skipped_count, rem.failed_count
                            ),
                            if rem.failed_count > 0 {
                                p.danger
                            } else {
                                p.body
                            },
                            if rem.failed_count > 0 {
                                with_alpha(p.danger, 0.14)
                            } else {
                                p.surface
                            },
                        )),
                )
                .child(meter(
                    "def-rem-prog",
                    rem.progress_ratio(),
                    6.0,
                    p.surface_3,
                    if rem.failed_count > 0 {
                        p.danger
                    } else {
                        p.warn
                    },
                ))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(p.muted)
                        .child(format!("备份目录：{}", rem.backup_dir)),
                );
            let failed_steps: Vec<_> = rem
                .steps
                .iter()
                .filter(|s| s.status == wa_app::defender::StepStatus::Failed)
                .take(8)
                .collect();
            if !failed_steps.is_empty() {
                for st in failed_steps {
                    rem_box = rem_box.child(
                        div()
                            .text_size(px(12.))
                            .text_color(p.danger)
                            .whitespace_normal()
                            .child(format!("• [失败] {}：{}", st.title_zh, st.detail)),
                    );
                }
            }
            if !rem.restore_pending_reboot.is_empty() {
                rem_box = rem_box.child(
                    div()
                        .text_size(px(12.))
                        .text_color(p.warn)
                        .whitespace_normal()
                        .child(format!(
                            "• [待重启验证] {}",
                            rem.restore_pending_reboot.join("、")
                        )),
                );
            }
            removal_card = removal_card.child(rem_box);
        }

        if d.removal_confirming
            && let Some(ref pf) = d.preflight
        {
            let blockers = if i18n::is_english() {
                &pf.blockers_en
            } else {
                &pf.blockers_zh
            };
            let warnings = if i18n::is_english() {
                &pf.warnings_en
            } else {
                &pf.warnings_zh
            };
            let mut pf_box = inset_card()
                .w_full()
                .p(px(12.))
                .border_color(with_alpha(p.danger, 0.5))
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_semibold()
                        .text_color(p.danger)
                        .child(tr(
                            "预检结果与最终确认",
                            "Preflight Check & Final Confirmation",
                        )),
                );
            for b in blockers {
                pf_box = pf_box.child(
                    div()
                        .text_size(px(12.5))
                        .text_color(p.danger)
                        .child(format!("• [阻断] {b}")),
                );
            }
            for w in warnings {
                pf_box = pf_box.child(
                    div()
                        .text_size(px(12.5))
                        .text_color(p.warn)
                        .child(format!("• [警告] {w}")),
                );
            }
            pf_box = pf_box.child(
                div()
                    .pt(px(4.))
                    .flex()
                    .flex_row()
                    .gap(px(8.))
                    .child(danger_button(
                        "def-exec-s1",
                        tr("确认执行阶段 1 移除", "Confirm Stage 1 Removal"),
                        None,
                        (pf.ready_stage1 && !d.busy).then(|| {
                            let entity = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                entity.update(cx, |this, cx| {
                                    this.run_defender_removal_stage(1, cx);
                                    cx.notify();
                                });
                            }
                        }),
                    ))
                    .child(action_button(
                        "def-cancel-rem",
                        tr("取消", "Cancel"),
                        None,
                        false,
                        Some({
                            let entity = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                entity.update(cx, |this, cx| {
                                    this.defender.removal_confirming = false;
                                    cx.notify();
                                });
                            }
                        }),
                    )),
            );
            removal_card = removal_card.child(pf_box);
        }

        let can_s2 = d.removal.as_ref().is_some_and(|r| r.can_run_stage2);
        let can_restore = d.removal.as_ref().is_some_and(|r| r.can_restore);
        removal_card = removal_card.child(divider()).child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.))
                .child(danger_button(
                    "def-arm-rem",
                    tr("运行预检并准备移除…", "Run Preflight & Arm Removal…"),
                    None,
                    (!d.busy).then(|| {
                        let entity = cx.entity();
                        move |_w: &mut Window, cx: &mut App| {
                            entity.update(cx, |this, cx| {
                                this.run_defender_preflight(cx);
                                cx.notify();
                            });
                        }
                    }),
                ))
                .when(can_s2, |el| {
                    el.child(danger_button(
                        "def-exec-s2",
                        tr("继续阶段 2 移除", "Continue Stage 2"),
                        None,
                        (!d.busy).then(|| {
                            let entity = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                entity.update(cx, |this, cx| {
                                    this.run_defender_removal_stage(2, cx);
                                    cx.notify();
                                });
                            }
                        }),
                    ))
                })
                .when(can_restore, |el| {
                    el.child(action_button(
                        "def-restore",
                        tr("一键还原 Defender", "Restore Defender"),
                        Some(Glyph::Undo),
                        true,
                        (!d.busy).then(|| {
                            let entity = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                entity.update(cx, |this, cx| {
                                    this.run_defender_removal_stage(3, cx);
                                    cx.notify();
                                });
                            }
                        }),
                    ))
                }),
        );

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(status_card)
            .child(removal_card)
    }
}

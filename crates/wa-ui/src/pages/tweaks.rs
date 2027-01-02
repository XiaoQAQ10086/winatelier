//! System Tuning page (6 unified scenario tabs) — 100% parity with
//! `crates/wa-ui/src/pages/{tweaks.rs, tweaks_ext.rs, defender.rs}`.
//!
//! All 2-state items use crisp Prism capsule switches (`switch_control_with_state`);
//! 3–4 option rules (e.g. 4-level UAC, 3-level Taskbar combine) use `sliding_segmented_toned`.

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::*;
use wa_app::tweak::ext_rules::{
    ExtCategory, ExtRuleStatus, ExtTweakService, read_extended_statuses,
};
use wa_app::tweak::sys_actions::{
    EdgeAction, EdgeChannel, HardwareOverview, MaintAction, QUICK_TOOLS, SysActionsSnapshot,
    SysSwitchId, apply_sys_switch, launch_quick_tool, read_hardware_overview,
    read_sys_actions_snapshot, run_edge_action, run_maint_action, set_max_prefetch_files,
    set_rdp_port,
};
use wa_app::tweak::{RiskLevel, TweakChoice, TweakId, TweakService, TweakStatus};

use crate::i18n::{self, tr};
use crate::icons::{Glyph, sliding_segmented_toned, sliding_tabs};
use crate::theme::{pal, with_alpha};
use crate::widgets::{
    action_button, card, danger_button, divider, inset_card, pill, small_button,
    switch_control_with_state,
};
use crate::{GAP, WinAtelierApp};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TuneSection {
    SystemSecurity,
    ExplorerTaskbar,
    PrivacyUpdates,
    AppsExperience,
    EdgeTools,
    Defender,
}

impl TuneSection {
    pub const ALL: [Self; 6] = [
        Self::SystemSecurity,
        Self::ExplorerTaskbar,
        Self::PrivacyUpdates,
        Self::AppsExperience,
        Self::EdgeTools,
        Self::Defender,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::SystemSecurity => tr("系统与安全", "System & Security"),
            Self::ExplorerTaskbar => tr("资源管理器与任务栏", "Explorer & Taskbar"),
            Self::PrivacyUpdates => tr("隐私与更新", "Privacy & Updates"),
            Self::AppsExperience => tr("应用与体验", "Apps & Experience"),
            Self::EdgeTools => tr("Edge 与系统工具", "Edge & Tools"),
            Self::Defender => tr("Defender 防护", "Defender"),
        }
    }
}

pub struct TweakUiState {
    pub section: TuneSection,
    pub query: String,
    pub core_statuses: Vec<TweakStatus>,
    pub ext_statuses: Vec<ExtRuleStatus>,
    pub sys_snap: Option<SysActionsSnapshot>,
    pub hw_info: Option<HardwareOverview>,
    pub busy: bool,
    pub hw_loading: bool,
    pub prefetch_text: String,
    pub rdp_port_text: String,
    pub rdp_sync_fw: bool,
    pub sync_inputs_needed: bool,
    pub confirm_clear_logs: bool,
    pub confirm_edge_uninstall: Option<EdgeAction>,
}

impl TweakUiState {
    pub fn new() -> Self {
        Self {
            section: TuneSection::SystemSecurity,
            query: String::new(),
            core_statuses: Vec::new(),
            ext_statuses: Vec::new(),
            sys_snap: None,
            hw_info: None,
            busy: false,
            hw_loading: false,
            prefetch_text: "512".into(),
            rdp_port_text: "3389".into(),
            rdp_sync_fw: true,
            sync_inputs_needed: false,
            confirm_clear_logs: false,
            confirm_edge_uninstall: None,
        }
    }
}

fn core_section(id: TweakId) -> Option<TuneSection> {
    match id {
        // Hidden in favor of Dism++ 4-level UAC (`dism_017_uac_level`)
        TweakId::UacProtection => None,
        TweakId::DisableSystemRestore
        | TweakId::EnableFastStartup
        | TweakId::KeepCpuMitigations
        | TweakId::MemoryIntegrity
        | TweakId::SmartAppControl
        | TweakId::DisableRemoteAssistance
        | TweakId::DenyRdp => Some(TuneSection::SystemSecurity),
        TweakId::ShowFileExtensions
        | TweakId::ShowFullPathTitle
        | TweakId::ShowHiddenFiles
        | TweakId::HideProtectedOsFiles
        | TweakId::AlwaysShowIcons
        | TweakId::ShowEmptyDrives
        | TweakId::ShowRecentFiles
        | TweakId::ShowFrequentFolders
        | TweakId::ShowCloudFiles
        | TweakId::LaunchThisPc
        | TweakId::ShowTaskViewButton
        | TweakId::ShowChatButton
        | TweakId::SecondsInTrayClock
        | TweakId::RemoveShortcutArrow
        | TweakId::RemoveShieldOverlay
        | TweakId::RemoveShortcutSuffix
        | TweakId::ClassicContextMenu
        | TweakId::CenterTaskbarIcons => Some(TuneSection::ExplorerTaskbar),
        TweakId::SearchHighlights
        | TweakId::DriverUpdatesBlock
        | TweakId::CeipOff
        | TweakId::LongUpdatePause
        | TweakId::DisableCloudSearch
        | TweakId::DisableBingSearch
        | TweakId::DisableSearchHistory
        | TweakId::DisableAdvertisingId
        | TweakId::OptOutLanguageList
        | TweakId::DisableAppLaunchTracking
        | TweakId::DisableSettingsSuggestions
        | TweakId::DisableDeliveryOptimization
        | TweakId::BlockFeatureUpdates
        | TweakId::DisableMrt
        | TweakId::DisableInkingDictionary => Some(TuneSection::PrivacyUpdates),
        TweakId::Widgets | TweakId::HideCopilotButton | TweakId::DisableOneDriveSync => {
            Some(TuneSection::AppsExperience)
        }
    }
}

/// Core tweaks that represent an A-vs-B mode/style/alignment choice (render as
/// segmented choice selector instead of a boolean On/Off toggle switch).
fn core_is_choice(id: TweakId) -> bool {
    matches!(
        id,
        TweakId::CenterTaskbarIcons
            | TweakId::LaunchThisPc
            | TweakId::ClassicContextMenu
            | TweakId::AlwaysShowIcons
            | TweakId::ShowFullPathTitle
            | TweakId::SecondsInTrayClock
            | TweakId::LongUpdatePause
            | TweakId::DisableDeliveryOptimization
            | TweakId::BlockFeatureUpdates
            | TweakId::KeepCpuMitigations
            | TweakId::MemoryIntegrity
            | TweakId::SmartAppControl
    )
}

/// Extended 2-option rules that represent an A-vs-B mode/style/direction choice
/// (rendered as a segmented choice selector showing both labels clearly).
fn ext_is_choice(id: &str) -> bool {
    matches!(
        id,
        "dism_005_auto_tray"
            | "dism_008_small_taskbar_icons"
            | "win10_explorer_style"
            | "dism_048_ribbon_minimized"
            | "dism_050_separate_process"
            | "dism_062_classic_volume"
            | "dism_118_pinyin_default_en"
            | "dism_121_bopomofo_mode"
            | "dism_152_vhd_expand"
            | "dism_153_bsod_autoreboot"
            | "dism_163_portable_os"
    )
}

/// For 2-option extended rules rendered as a boolean toggle switch, determine
/// whether option index 0 represents the semantically "ON" state (e.g.
/// Firewall Enabled, Transparency On, SmartScreen On) vs option index 1 (e.g.
/// Auto-hide Taskbar On, NumLock On, Notepad Wrap On).
fn ext_first_is_on(id: &str) -> bool {
    matches!(
        id,
        "dism_004_notification_center"
            | "dism_007_lock_taskbar"
            | "dism_013_transparency"
            | "dism_041_compressed_overlay"
            | "dism_045_thispc_folders"
            | "dism_049_disable_autoplay"
            | "dism_053_video_preview"
            | "dism_054_audio_preview"
            | "dism_057_lang_bar"
            | "dism_058_lang_bar_help"
            | "dism_070_nav_libraries"
            | "dism_071_nav_favorites"
            | "dism_072_nav_homegroup"
            | "dism_073_nav_network"
            | "dism_074_nav_removable"
            | "dism_075_nav_onedrive"
            | "dism_076_nav_quickaccess"
            | "dism_024_start_suggestions"
            | "dism_025_no_store_openwith"
            | "dism_026_preinstalled_apps"
            | "dism_027_lockscreen_spotlight"
            | "dism_028_soft_landing"
            | "dism_029_notify_new_apps"
            | "dism_030_silent_installed_apps"
            | "dism_031_gamedvr"
            | "dism_034_disable_cortana"
            | "dism_035_first_logon_anim"
            | "edge_startup_boost"
            | "dism_119_pinyin_cloud"
            | "dism_148_winrar_hide_email"
            | "dism_146_auto_maintenance"
            | "dism_156_cbs_log"
            | "dism_157_dpx_log"
            | "dism_158_wer_logging"
            | "dism_159_sxs_backups"
            | "dism_161_report_boot_ok"
            | "dism_162_bfe_netevents"
            | "dism_020_smartscreen"
            | "dism_021_open_file_warning"
            | "dism_133_default_shares"
            | "dism_134_firewall"
    )
}

/// System command switches that are A-vs-B strategy choices (not plain On/Off).
fn sys_is_choice(id: SysSwitchId) -> bool {
    matches!(id, SysSwitchId::Bbr2 | SysSwitchId::Vbs | SysSwitchId::Dep)
}

fn core_second_is_on(id: TweakId) -> bool {
    matches!(
        id,
        TweakId::LongUpdatePause
            | TweakId::HideProtectedOsFiles
            | TweakId::DisableOneDriveSync
            | TweakId::RemoveShortcutArrow
            | TweakId::RemoveShieldOverlay
            | TweakId::RemoveShortcutSuffix
            | TweakId::ClassicContextMenu
            | TweakId::BlockFeatureUpdates
            | TweakId::DisableMrt
    )
}

fn ext_section(s: &ExtRuleStatus) -> TuneSection {
    match s.rule.id {
        "dism_152_vhd_expand"
        | "dism_153_bsod_autoreboot"
        | "dism_160_crash_dump"
        | "dism_163_portable_os" => TuneSection::SystemSecurity,
        _ => match s.rule.category {
            ExtCategory::SecurityNetwork => TuneSection::SystemSecurity,
            ExtCategory::TaskbarTheme | ExtCategory::ExplorerDesktop => {
                TuneSection::ExplorerTaskbar
            }
            ExtCategory::SystemUpdate => TuneSection::PrivacyUpdates,
            ExtCategory::StartExperience | ExtCategory::PrivacyIme => TuneSection::AppsExperience,
        },
    }
}

fn risk_pill(risk: RiskLevel) -> Div {
    let p = pal();
    match risk {
        RiskLevel::Safe => pill(tr("安全", "Safe"), p.ok, with_alpha(p.ok, 0.14)),
        RiskLevel::Advanced => pill(tr("进阶", "Advanced"), p.warn, with_alpha(p.warn, 0.14)),
        RiskLevel::High => pill(
            tr("高危", "High Risk"),
            p.danger,
            with_alpha(p.danger, 0.14),
        ),
    }
}

/// Measure exact width needed so every segmented option label renders in full
/// without ellipsis truncation (`sliding_segmented_toned` uses equal-width slots).
fn seg_choice_width(labels: &[&str]) -> f32 {
    let n = labels.len().max(1);
    let font_sz = if n >= 5 { 11.5_f32 } else { 12.5_f32 };
    let max_slot = labels
        .iter()
        .map(|s| {
            let text_w: f32 = s
                .chars()
                .map(|c| {
                    if c.is_ascii() {
                        font_sz * 0.58
                    } else {
                        font_sz * 1.04
                    }
                })
                .sum();
            text_w + 22.0
        })
        .fold(84.0_f32, f32::max);
    (max_slot * n as f32 + 16.0).ceil()
}

/// Build a tweak card that keeps narrow controls inline on the right and
/// cleanly stacks wide multi-choice controls underneath so labels never clip.
fn tweak_row_card(
    title: impl Into<SharedString>,
    risk: RiskLevel,
    status_badge: Option<(String, Hsla, Hsla)>,
    desc: impl Into<SharedString>,
    control: AnyElement,
    stack_vertical: bool,
) -> Div {
    let p = pal();
    let mut title_row = div()
        .w_full()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .text_size(px(13.5))
                .font_semibold()
                .text_color(p.fg)
                .child(title.into()),
        )
        .child(risk_pill(risk));
    if let Some((b_txt, b_fg, b_bg)) = status_badge {
        title_row = title_row.child(pill(b_txt, b_fg, b_bg));
    }
    let header_block = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(3.))
        .child(title_row)
        .child(
            div()
                .w_full()
                .whitespace_normal()
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(p.muted)
                .child(desc.into()),
        );

    if stack_vertical {
        card()
            .w_full()
            .px(px(14.))
            .py(px(12.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(header_block)
            .child(control)
    } else {
        card()
            .w_full()
            .px(px(14.))
            .py(px(12.))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(14.))
            .child(header_block)
            .child(control)
    }
}

impl WinAtelierApp {
    /// Instant (<3 ms) pure-registry reload so opening System Tuning or toggling
    /// any registry tweak renders immediately with zero blank-screen wait.
    pub fn reload_fast_tweaks(&mut self) {
        let dir = self.ctx.data_dir().to_path_buf();
        let svc = TweakService::new(&dir);
        self.tweaks.core_statuses = svc.list_status();
        self.tweaks.ext_statuses = read_extended_statuses();
        let read_errs: Vec<String> = self
            .tweaks
            .core_statuses
            .iter()
            .filter_map(|st| st.error.as_ref().map(|e| format!("{:?}: {e}", st.meta.id)))
            .collect();
        if !read_errs.is_empty() {
            self.ctx.log_event(
                "系统调优",
                &format!(
                    "回读状态发现 {} 项读取错误（{}）：{}",
                    read_errs.len(),
                    wa_app::tweak::current_os_summary(),
                    read_errs.join(" | ")
                ),
            );
        }
    }

    /// Background parallel subprocess probe for command-backed switches (MMAgent / BCD / BBR2).
    pub fn reload_sys_actions_async(&mut self, cx: &mut Context<Self>) {
        if self.tweaks.busy {
            return;
        }
        self.tweaks.busy = true;
        cx.spawn(async move |this, cx| {
            let snap = cx
                .background_executor()
                .spawn(async move { read_sys_actions_snapshot() })
                .await;
            let _ = this.update(cx, |app, cx| {
                if let Some(m) = snap.max_prefetch_files {
                    app.tweaks.prefetch_text = m.to_string();
                }
                app.tweaks.rdp_port_text = snap.rdp_port.to_string();
                app.tweaks.sync_inputs_needed = true;
                app.tweaks.sys_snap = Some(snap);
                app.tweaks.busy = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn reload_tweaks(&mut self, cx: &mut Context<Self>) {
        self.reload_fast_tweaks();
        self.reload_sys_actions_async(cx);
    }

    pub fn load_hardware_overview(&mut self, cx: &mut Context<Self>) {
        if self.tweaks.hw_loading {
            return;
        }
        self.tweaks.hw_loading = true;
        cx.spawn(async move |this, cx| {
            let hw = cx
                .background_executor()
                .spawn(async move { read_hardware_overview() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.tweaks.hw_info = Some(hw);
                app.tweaks.hw_loading = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn apply_core_tweak(&mut self, id: TweakId, choice: TweakChoice, cx: &mut Context<Self>) {
        if self.tweaks.busy {
            return;
        }
        let dir = self.ctx.data_dir().to_path_buf();
        self.tweaks.busy = true;
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { TweakService::new(dir).apply(id, choice) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.tweaks.busy = false;
                match res {
                    Ok(out) => {
                        app.ctx.log_event(
                            "系统调优",
                            &format!("核心调优 {id:?}({choice:?}) 成功：{}", out.message),
                        );
                        app.set_notice(true, out.message);
                    }
                    Err(e) => {
                        app.ctx.log_event(
                            "系统调优",
                            &format!("核心调优 {id:?}({choice:?}) 失败：{e}"),
                        );
                        app.set_notice(false, e);
                    }
                }
                app.reload_fast_tweaks();
                app.load_backup_entries(cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn apply_ext_tweak(&mut self, rule_id: &'static str, opt_idx: usize, cx: &mut Context<Self>) {
        if self.tweaks.busy {
            return;
        }
        let dir = self.ctx.data_dir().to_path_buf();
        self.tweaks.busy = true;
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    ExtTweakService::new(dir).apply_with_scope(rule_id, opt_idx, false)
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.tweaks.busy = false;
                match res {
                    Ok(m) => {
                        app.ctx.log_event(
                            "系统调优",
                            &format!("扩展调优 {rule_id}[{opt_idx}] 成功：{m}"),
                        );
                        app.set_notice(true, m);
                    }
                    Err(e) => {
                        app.ctx.log_event(
                            "系统调优",
                            &format!("扩展调优 {rule_id}[{opt_idx}] 失败：{e}"),
                        );
                        app.set_notice(false, e);
                    }
                }
                app.reload_fast_tweaks();
                app.load_backup_entries(cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn apply_sys_switch_async(
        &mut self,
        id: SysSwitchId,
        choose_first: bool,
        cx: &mut Context<Self>,
    ) {
        if self.tweaks.busy {
            return;
        }
        let prev_first = self
            .tweaks
            .sys_snap
            .as_ref()
            .and_then(|s| s.switches.iter().find(|sw| sw.meta.id == id))
            .and_then(|sw| sw.is_first)
            .unwrap_or(!choose_first);
        let data_dir = self.ctx.data_dir().to_path_buf();
        self.tweaks.busy = true;
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let msg = apply_sys_switch(id, choose_first)?;
                    let _ = wa_app::tweak::backup::record_sys_switch_change(
                        &data_dir,
                        id,
                        choose_first,
                        prev_first,
                    );
                    Ok::<String, String>(msg)
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.tweaks.busy = false;
                match res {
                    Ok(m) => {
                        app.ctx.log_event(
                            "系统调优",
                            &format!("系统开关 {id:?}(first={choose_first}) 成功：{m}"),
                        );
                        app.set_notice(true, m);
                    }
                    Err(e) => {
                        app.ctx.log_event(
                            "系统调优",
                            &format!("系统开关 {id:?}(first={choose_first}) 失败：{e}"),
                        );
                        app.set_notice(false, e);
                    }
                }
                app.reload_tweaks(cx);
                app.load_backup_entries(cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn run_maint_async(&mut self, act: MaintAction, cx: &mut Context<Self>) {
        if self.tweaks.busy {
            return;
        }
        self.tweaks.busy = true;
        self.tweaks.confirm_clear_logs = false;
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { run_maint_action(act) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.tweaks.busy = false;
                match res {
                    Ok(m) => {
                        app.ctx
                            .log_event("系统调优", &format!("维护操作 {act:?} 成功：{m}"));
                        app.set_notice(true, m);
                    }
                    Err(e) => {
                        app.ctx
                            .log_event("系统调优", &format!("维护操作 {act:?} 失败：{e}"));
                        app.set_notice(false, e);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn run_edge_async(&mut self, act: EdgeAction, cx: &mut Context<Self>) {
        if self.tweaks.busy {
            return;
        }
        self.tweaks.busy = true;
        self.tweaks.confirm_edge_uninstall = None;
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { run_edge_action(act) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.tweaks.busy = false;
                match res {
                    Ok(m) => {
                        app.ctx
                            .log_event("系统调优", &format!("Edge 操作 {act:?} 成功：{m}"));
                        app.set_notice(true, m);
                    }
                    Err(e) => {
                        app.ctx
                            .log_event("系统调优", &format!("Edge 操作 {act:?} 失败：{e}"));
                        app.set_notice(false, e);
                    }
                }
                app.reload_tweaks(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn render_tweaks_page(&self, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let tw = &self.tweaks;
        let active_idx = TuneSection::ALL
            .iter()
            .position(|&s| s == tw.section)
            .unwrap_or(0);
        let q = tw.query.trim().to_lowercase();
        let searching = !q.is_empty();

        let refresh_btn = action_button(
            "tw-refresh",
            if tw.busy {
                tr("读取中…", "Loading…")
            } else {
                tr("刷新", "Refresh")
            },
            Some(Glyph::Refresh),
            false,
            (!tw.busy).then(|| {
                let entity = cx.entity();
                move |_w: &mut Window, cx: &mut App| {
                    entity.update(cx, |this, cx| {
                        this.reload_tweaks(cx);
                        cx.notify();
                    });
                }
            }),
        );

        let header = div()
            .w_full()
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
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(20.))
                                    .font_semibold()
                                    .text_color(p.fg)
                                    .child(tr("系统调优", "System Tuning")),
                            )
                            .child(pill(
                                wa_app::tweak::current_os_summary(),
                                p.accent,
                                p.accent_tint,
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(p.muted)
                            .child(tr(
                                "按分类管理 Windows 系统调优项，实时读取真机状态并自动识别系统版本；修改前自动保存原值，可在「备份与还原」页恢复",
                                "Manage Windows tweaks with live host readback & OS-build checks; pre-change snapshots live in Backup & Restore",
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.))
                    .flex_shrink_0()
                    .child(refresh_btn),
            );

        let tabs = sliding_tabs(
            "tw-section-tabs",
            TuneSection::ALL
                .iter()
                .map(|s| s.label().to_string())
                .collect(),
            active_idx,
            32.0,
            cx.listener(|this, idx: &usize, _, cx| {
                if let Some(&sec) = TuneSection::ALL.get(*idx) {
                    this.tweaks.section = sec;
                    if sec == TuneSection::Defender && !this.defender.loaded {
                        this.load_defender_overview(cx);
                    }
                    cx.notify();
                }
            }),
        );

        let controls_row = div()
            .w_full()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(10.))
            .child(tabs);

        let mut list = div().w_full().flex().flex_col().gap(px(8.));

        if tw.section == TuneSection::Defender && !searching {
            list = list.child(self.render_defender_section(cx));
        } else if tw.section == TuneSection::EdgeTools && !searching {
            list = list.child(self.render_edge_and_tools_section(cx));
        } else {
            // Core tweaks -> crisp capsule switch (`switch_control_with_state`)
            for st in &tw.core_statuses {
                let Some(sec) = core_section(st.meta.id) else {
                    continue;
                };
                if !searching && sec != tw.section {
                    continue;
                }
                let m = st.meta;
                let title = if i18n::is_english() {
                    m.title_en
                } else {
                    m.title_zh
                };
                let desc = if i18n::is_english() {
                    m.description_en
                } else {
                    m.description_zh
                };
                if searching
                    && !title.to_lowercase().contains(&q)
                    && !desc.to_lowercase().contains(&q)
                {
                    continue;
                }
                let cur = st.reading.as_ref().and_then(|r| r.choice);
                let second_on = core_second_is_on(m.id);
                let is_on = match cur {
                    Some(TweakChoice::First) => !second_on,
                    Some(TweakChoice::Second) => second_on,
                    None => false,
                };
                let next = if is_on {
                    if second_on {
                        TweakChoice::First
                    } else {
                        TweakChoice::Second
                    }
                } else if second_on {
                    TweakChoice::Second
                } else {
                    TweakChoice::First
                };
                let state_text = match cur {
                    Some(TweakChoice::First) => {
                        if i18n::is_english() {
                            m.option_en[0]
                        } else {
                            m.option_zh[0]
                        }
                    }
                    Some(TweakChoice::Second) => {
                        if i18n::is_english() {
                            m.option_en[1]
                        } else {
                            m.option_zh[1]
                        }
                    }
                    None => tr("自定义/未知", "Custom/Unknown"),
                };
                let tid = m.id;
                let danger_on = m.risk == RiskLevel::High;
                let opt0 = if i18n::is_english() {
                    m.option_en[0]
                } else {
                    m.option_zh[0]
                };
                let opt1 = if i18n::is_english() {
                    m.option_en[1]
                } else {
                    m.option_zh[1]
                };
                let (status_badge, right_ctl, stack_vert): (
                    Option<(String, Hsla, Hsla)>,
                    AnyElement,
                    bool,
                ) = if !st.compat.supported {
                    let reason = if i18n::is_english() {
                        st.compat
                            .reason_en
                            .clone()
                            .unwrap_or_else(|| "Not applicable on this OS".to_string())
                    } else {
                        st.compat
                            .reason_zh
                            .clone()
                            .unwrap_or_else(|| "当前系统版本不适用".to_string())
                    };
                    (
                        Some((reason, p.muted, p.surface_2)),
                        div()
                            .flex_shrink_0()
                            .child(pill(
                                tr("当前系统不适用", "Not Applicable"),
                                p.muted,
                                p.surface_2,
                            ))
                            .into_any_element(),
                        false,
                    )
                } else {
                    let badge = if let Some(ref err) = st.error {
                        Some((format!("读取失败：{err}"), p.warn, with_alpha(p.warn, 0.14)))
                    } else if cur.is_none() {
                        st.reading
                            .as_ref()
                            .map(|r| {
                                if i18n::is_english() {
                                    r.detail_en.as_str()
                                } else {
                                    r.detail_zh.as_str()
                                }
                            })
                            .filter(|d| !d.trim().is_empty())
                            .map(|d| (format!("真机状态：{d}"), p.accent, p.accent_tint))
                    } else {
                        None
                    };
                    let (ctl, stack) = if core_is_choice(tid) {
                        let act = match cur {
                            Some(TweakChoice::First) => Some(0),
                            Some(TweakChoice::Second) => Some(1),
                            None => None,
                        };
                        let needed_w = seg_choice_width(&[opt0, opt1]);
                        let stack = needed_w > 340.0;
                        let seg = sliding_segmented_toned(
                            ElementId::Name(format!("seg-core-{tid:?}").into()),
                            vec![(opt0.to_string(), !tw.busy), (opt1.to_string(), !tw.busy)],
                            act,
                            danger_on.then_some(1),
                            28.0,
                            cx.listener(move |this, idx: &usize, _, cx| {
                                let ch = if *idx == 0 {
                                    TweakChoice::First
                                } else {
                                    TweakChoice::Second
                                };
                                this.apply_core_tweak(tid, ch, cx);
                                cx.notify();
                            }),
                        );
                        let wrapped = if stack {
                            div()
                                .w_full()
                                .max_w(px(needed_w.min(640.0)))
                                .child(seg)
                                .into_any_element()
                        } else {
                            div()
                                .w(px(needed_w.max(220.0)))
                                .flex_shrink_0()
                                .child(seg)
                                .into_any_element()
                        };
                        (wrapped, stack)
                    } else {
                        (
                            switch_control_with_state(
                                ElementId::Name(format!("sw-core-{tid:?}").into()),
                                is_on,
                                state_text,
                                danger_on,
                                (!tw.busy).then(|| {
                                    let entity = cx.entity();
                                    move |_w: &mut Window, cx: &mut App| {
                                        entity.update(cx, |this, cx| {
                                            this.apply_core_tweak(tid, next, cx);
                                            cx.notify();
                                        });
                                    }
                                }),
                            ),
                            false,
                        )
                    };
                    (badge, ctl, stack)
                };
                list = list.child(tweak_row_card(
                    title,
                    m.risk,
                    status_badge,
                    desc,
                    right_ctl,
                    stack_vert,
                ));
            }

            // Extended registry rules: 2-option => capsule switch, 3..4 => segmented
            for s in &tw.ext_statuses {
                let sec = ext_section(s);
                if !searching && sec != tw.section {
                    continue;
                }
                let r = &s.rule;
                if searching
                    && !r.title_zh.to_lowercase().contains(&q)
                    && !r.summary_zh.to_lowercase().contains(&q)
                {
                    continue;
                }
                let rid = r.id;
                let (ext_badge, right, stack_vert): (
                    Option<(String, Hsla, Hsla)>,
                    AnyElement,
                    bool,
                ) = if !s.compat.supported {
                    let reason = if i18n::is_english() {
                        s.detail_en.clone()
                    } else {
                        s.detail_zh.clone()
                    };
                    (
                        Some((reason, p.muted, p.surface_2)),
                        div()
                            .flex_shrink_0()
                            .child(pill(
                                tr("当前系统不适用", "Not Applicable"),
                                p.muted,
                                p.surface_2,
                            ))
                            .into_any_element(),
                        false,
                    )
                } else {
                    let badge = s.active_option.is_none().then(|| {
                        (
                            if i18n::is_english() {
                                s.detail_en.clone()
                            } else {
                                s.detail_zh.clone()
                            },
                            p.warn,
                            with_alpha(p.warn, 0.14),
                        )
                    });
                    let (ctl, stack) = if r.options.len() == 2 && !ext_is_choice(rid) {
                        let first_on = ext_first_is_on(rid);
                        let on_idx = if first_on { 0 } else { 1 };
                        let off_idx = 1 - on_idx;
                        let is_on = s.active_option == Some(on_idx);
                        let next_idx = if is_on { off_idx } else { on_idx };
                        let state_text = s
                            .active_option
                            .and_then(|i| r.options.get(i))
                            .map(|o| o.label_zh)
                            .unwrap_or_else(|| tr("自定义状态", "Custom"));
                        (
                            switch_control_with_state(
                                ElementId::Name(format!("sw-ext-{rid}").into()),
                                is_on,
                                state_text,
                                r.risk == RiskLevel::High && !first_on,
                                (!tw.busy).then(|| {
                                    let entity = cx.entity();
                                    move |_w: &mut Window, cx: &mut App| {
                                        entity.update(cx, |this, cx| {
                                            this.apply_ext_tweak(rid, next_idx, cx);
                                            cx.notify();
                                        });
                                    }
                                }),
                            ),
                            false,
                        )
                    } else {
                        let labels: Vec<&str> = r.options.iter().map(|o| o.label_zh).collect();
                        let needed_w = seg_choice_width(&labels);
                        let stack = needed_w > 340.0 || r.options.len() >= 3;
                        let items: Vec<(String, bool)> = r
                            .options
                            .iter()
                            .map(|o| (o.label_zh.to_string(), !tw.busy))
                            .collect();
                        let danger_opt = if r.risk == RiskLevel::High {
                            if r.id == "dism_127_wu_au_policy" {
                                Some(0)
                            } else {
                                Some(r.options.len() - 1)
                            }
                        } else {
                            None
                        };
                        let seg = sliding_segmented_toned(
                            ElementId::Name(format!("seg-ext-{rid}").into()),
                            items,
                            s.active_option,
                            danger_opt,
                            28.0,
                            cx.listener(move |this, idx: &usize, _, cx| {
                                this.apply_ext_tweak(rid, *idx, cx);
                                cx.notify();
                            }),
                        );
                        let wrapped = if stack {
                            div()
                                .w_full()
                                .max_w(px(needed_w.min(680.0)))
                                .child(seg)
                                .into_any_element()
                        } else {
                            div()
                                .w(px(needed_w.max(220.0)))
                                .flex_shrink_0()
                                .child(seg)
                                .into_any_element()
                        };
                        (wrapped, stack)
                    };
                    (badge, ctl, stack)
                };

                list = list.child(tweak_row_card(
                    r.title_zh,
                    r.risk,
                    ext_badge,
                    r.summary_zh,
                    right,
                    stack_vert,
                ));
            }

            // 14 System & Service switches + MMAgent / RDP port (in SystemSecurity or PrivacyUpdates)
            if let Some(ref snap) = tw.sys_snap {
                for sw in &snap.switches {
                    let target_sec = match sw.meta.id {
                        SysSwitchId::WSearchSvc | SysSwitchId::BlockSearchFirewall => {
                            TuneSection::PrivacyUpdates
                        }
                        _ => TuneSection::SystemSecurity,
                    };
                    if !searching && target_sec != tw.section {
                        continue;
                    }
                    if searching
                        && !sw.meta.title_zh.to_lowercase().contains(&q)
                        && !sw.meta.summary_zh.to_lowercase().contains(&q)
                    {
                        continue;
                    }
                    let id = sw.meta.id;
                    let is_mm = matches!(
                        id,
                        SysSwitchId::MemoryCompression
                            | SysSwitchId::AppPreLaunch
                            | SysSwitchId::PageCombining
                    );
                    let disabled = tw.busy
                        || !sw.compat.supported
                        || sw.is_first.is_none()
                        || (is_mm && !snap.sysmain_running);
                    let second_is_on = matches!(id, SysSwitchId::BlockSearchFirewall);
                    let is_on = if second_is_on {
                        sw.is_first == Some(false)
                    } else {
                        sw.is_first == Some(true)
                    };
                    let state_lbl = match sw.is_first {
                        Some(true) => sw.meta.first_zh,
                        Some(false) => sw.meta.second_zh,
                        None => tr("不支持/未安装", "Unavailable"),
                    };
                    let next_first = if second_is_on { is_on } else { !is_on };
                    let (sys_badge, right_sys, stack_vert): (
                        Option<(String, Hsla, Hsla)>,
                        AnyElement,
                        bool,
                    ) = if !sw.compat.supported {
                        (
                            Some((sw.detail_zh.clone(), p.muted, p.surface_2)),
                            div()
                                .flex_shrink_0()
                                .child(pill(
                                    tr("当前系统不适用", "Not Applicable"),
                                    p.muted,
                                    p.surface_2,
                                ))
                                .into_any_element(),
                            false,
                        )
                    } else if sw.is_first.is_none() {
                        (
                            Some((sw.detail_zh.clone(), p.muted, p.surface_2)),
                            div()
                                .flex_shrink_0()
                                .child(pill(
                                    tr("未检测到组件", "Unavailable"),
                                    p.muted,
                                    p.surface_2,
                                ))
                                .into_any_element(),
                            false,
                        )
                    } else if sys_is_choice(id) {
                        let act = match sw.is_first {
                            Some(true) => Some(0),
                            Some(false) => Some(1),
                            None => None,
                        };
                        let needed_w = seg_choice_width(&[sw.meta.first_zh, sw.meta.second_zh]);
                        let stack = needed_w > 340.0;
                        let seg = sliding_segmented_toned(
                            ElementId::Name(format!("seg-sys-{id:?}").into()),
                            vec![
                                (sw.meta.first_zh.to_string(), !disabled),
                                (sw.meta.second_zh.to_string(), !disabled),
                            ],
                            act,
                            (sw.meta.risk == RiskLevel::High).then_some(1),
                            28.0,
                            cx.listener(move |this, idx: &usize, _, cx| {
                                this.apply_sys_switch_async(id, *idx == 0, cx);
                                cx.notify();
                            }),
                        );
                        let wrapped = if stack {
                            div()
                                .w_full()
                                .max_w(px(needed_w.min(640.0)))
                                .child(seg)
                                .into_any_element()
                        } else {
                            div()
                                .w(px(needed_w.max(220.0)))
                                .flex_shrink_0()
                                .child(seg)
                                .into_any_element()
                        };
                        (None, wrapped, stack)
                    } else {
                        (
                            None,
                            switch_control_with_state(
                                ElementId::Name(format!("sw-sys-{id:?}").into()),
                                is_on,
                                state_lbl,
                                sw.meta.risk == RiskLevel::High && second_is_on,
                                (!disabled).then(|| {
                                    let entity = cx.entity();
                                    move |_w: &mut Window, cx: &mut App| {
                                        entity.update(cx, |this, cx| {
                                            this.apply_sys_switch_async(id, next_first, cx);
                                            cx.notify();
                                        });
                                    }
                                }),
                            ),
                            false,
                        )
                    };
                    list = list.child(tweak_row_card(
                        sw.meta.title_zh,
                        sw.meta.risk,
                        sys_badge,
                        sw.meta.summary_zh,
                        right_sys,
                        stack_vert,
                    ));
                }

                // MMAgent read-only AppLaunchPrefetching + MaxOperationAPIFiles + RDP Port
                if !searching && tw.section == TuneSection::SystemSecurity {
                    let alp_str = match snap.app_launch_prefetching {
                        Some(true) => tr("已开启", "Enabled"),
                        Some(false) => tr("已关闭", "Disabled"),
                        None => tr("不可读（需 SysMain 运行）", "Unavailable"),
                    };
                    list = list.child(
                        card()
                            .w_full()
                            .p(px(14.))
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_semibold()
                                    .text_color(p.fg)
                                    .child(tr(
                                        "高级数值设置（MMAgent 与远程桌面端口）",
                                        "Advanced Numeric Settings",
                                    )),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(px(13.)).text_color(p.body).child(tr(
                                        "应用启动预取（MMAgent 只读状态）",
                                        "ApplicationLaunchPrefetching (read-only)",
                                    )))
                                    .child(pill(alp_str, p.accent, p.accent_tint)),
                            )
                            .child(divider())
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(
                                        div().flex_1().text_size(px(13.)).text_color(p.body).child(
                                            tr(
                                                "最大预取文件数（1–8192，默认 512）",
                                                "MaxOperationAPIFiles (1-8192)",
                                            ),
                                        ),
                                    )
                                    .child(
                                        div()
                                            .w(px(110.))
                                            .child(Input::new(&self.tw_prefetch_input)),
                                    )
                                    .child(small_button(
                                        "tw-apply-prefetch",
                                        tr("应用", "Apply"),
                                        72.0,
                                        (snap.sysmain_running && !tw.busy).then(|| {
                                            let entity = cx.entity();
                                            move |_w: &mut Window, cx: &mut App| {
                                                entity.update(cx, |this, cx| {
                                                    match this
                                                        .tweaks
                                                        .prefetch_text
                                                        .trim()
                                                        .parse::<u32>()
                                                    {
                                                        Ok(v) => {
                                                            this.tweaks.busy = true;
                                                            this.set_notice(true, "正在应用预取上限…");
                                                            cx.spawn(async move |this, cx| {
                                                                    let res = cx
                                                                        .background_executor()
                                                                        .spawn(async move {
                                                                            set_max_prefetch_files(v)
                                                                        })
                                                                        .await;
                                                                    let _ = this.update(cx, |app, cx| {
                                                                        app.tweaks.busy = false;
                                                                        match res {
                                                                            Ok(m) => {
                                                                                app.ctx.log_event(
                                                                                    "系统调优",
                                                                                    &format!("预取上限={v} 成功：{m}"),
                                                                                );
                                                                                app.set_notice(true, m);
                                                                            }
                                                                            Err(e) => {
                                                                                app.ctx.log_event(
                                                                                    "系统调优",
                                                                                    &format!("预取上限={v} 失败：{e}"),
                                                                                );
                                                                                app.set_notice(false, e);
                                                                            }
                                                                        }
                                                                        app.reload_sys_actions_async(cx);
                                                                        cx.notify();
                                                                    });
                                                            })
                                                            .detach();
                                                        }
                                                        Err(_) => this.set_notice(
                                                            false,
                                                            "请输入 1–8192 的整数",
                                                        ),
                                                    }
                                                    cx.notify();
                                                });
                                            }
                                        }),
                                    )),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(
                                        div().flex_1().text_size(px(13.)).text_color(p.body).child(
                                            tr(
                                                "远程桌面 (RDP) 端口（1000–65535，默认 3389）",
                                                "RDP Port (1000-65535)",
                                            ),
                                        ),
                                    )
                                    .child(
                                        Checkbox::new("tw-rdp-fw")
                                            .label(tr("同步防火墙规则", "Sync firewall"))
                                            .checked(tw.rdp_sync_fw)
                                            .on_change(cx.listener(|this, v, _, cx| {
                                                this.tweaks.rdp_sync_fw = *v;
                                                cx.notify();
                                            })),
                                    )
                                    .child(div().w(px(110.)).child(Input::new(&self.tw_rdp_input)))
                                    .child(small_button(
                                        "tw-apply-rdp",
                                        tr("应用", "Apply"),
                                        72.0,
                                        (!tw.busy).then(|| {
                                            let entity = cx.entity();
                                            move |_w: &mut Window, cx: &mut App| {
                                                entity.update(cx, |this, cx| {
                                                    let sync_fw = this.tweaks.rdp_sync_fw;
                                                    match this
                                                        .tweaks
                                                        .rdp_port_text
                                                        .trim()
                                                        .parse::<u32>()
                                                    {
                                                        Ok(port) => {
                                                            this.tweaks.busy = true;
                                                            this.set_notice(true, "正在更新 RDP 端口…");
                                                            cx.spawn(async move |this, cx| {
                                                                let res = cx
                                                                    .background_executor()
                                                                    .spawn(async move {
                                                                        set_rdp_port(port, sync_fw)
                                                                    })
                                                                    .await;
                                                                let _ = this.update(cx, |app, cx| {
                                                                    app.tweaks.busy = false;
                                                                    match res {
                                                                        Ok(m) => {
                                                                            app.ctx.log_event(
                                                                                "系统调优",
                                                                                &format!("RDP 端口={port}(fw={sync_fw}) 成功：{m}"),
                                                                            );
                                                                            app.set_notice(true, m);
                                                                        }
                                                                        Err(e) => {
                                                                            app.ctx.log_event(
                                                                                "系统调优",
                                                                                &format!("RDP 端口={port}(fw={sync_fw}) 失败：{e}"),
                                                                            );
                                                                            app.set_notice(false, e);
                                                                        }
                                                                    }
                                                                    app.reload_sys_actions_async(cx);
                                                                    cx.notify();
                                                                });
                                                            })
                                                            .detach();
                                                        }
                                                        Err(_) => this.set_notice(
                                                            false,
                                                            "请输入 1000–65535 的端口号",
                                                        ),
                                                    }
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

        div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(header)
            .child(controls_row)
            .child(Input::new(&self.tw_query_input))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .overflow_y_scrollbar()
                    .child(list.pr(px(16.))),
            )
    }

    fn render_edge_and_tools_section(&self, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let tw = &self.tweaks;

        // 1. Edge & WebView2 Startup, Services & Installed Channels Management
        let edge_body = if let Some(ref snap) = tw.sys_snap {
            let e = &snap.edge;
            let startup_off = e.startup_disabled;
            let svcs_off = e.services_disabled;

            let startup_row = inset_card()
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
                                    "禁用 Edge 开机自启与后台预加载",
                                    "Disable Edge Startup & Prelaunch",
                                )),
                        )
                        .child(
                            div()
                                .whitespace_normal()
                                .text_size(px(12.))
                                .text_color(p.muted)
                                .child(tr(
                                    "关闭 StartupBoost、后台常驻、标签页预加载，并清理当前用户自启项",
                                    "Disable StartupBoost, background mode, prelaunch, and Run entries",
                                )),
                        ),
                )
                .child(switch_control_with_state(
                    "edge-sw-startup",
                    startup_off,
                    if startup_off {
                        tr("已禁用自启", "Disabled")
                    } else {
                        tr("系统默认", "Default")
                    },
                    false,
                    (!tw.busy).then(|| {
                        let entity = cx.entity();
                        move |_w: &mut Window, cx: &mut App| {
                            entity.update(cx, |this, cx| {
                                this.run_edge_async(EdgeAction::SetStartupDisabled(!startup_off), cx);
                                cx.notify();
                            });
                        }
                    }),
                ));

            let svc_row = inset_card()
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
                                    "停用 Edge 更新与后台提权服务",
                                    "Disable Edge Update & Elevation Services",
                                )),
                        )
                        .child(
                            div()
                                .whitespace_normal()
                                .text_size(px(12.))
                                .text_color(p.muted)
                                .child(format!(
                                    "控制 edgeupdate / edgeupdatem / MicrosoftEdgeElevationService 及计划任务（{}）",
                                    e.services_summary
                                )),
                        ),
                )
                .child(switch_control_with_state(
                    "edge-sw-svcs",
                    svcs_off,
                    if svcs_off {
                        tr("已停用服务", "Disabled")
                    } else {
                        tr("运行/可启动", "Active")
                    },
                    false,
                    (!tw.busy).then(|| {
                        let entity = cx.entity();
                        move |_w: &mut Window, cx: &mut App| {
                            entity.update(cx, |this, cx| {
                                this.run_edge_async(EdgeAction::SetServicesDisabled(!svcs_off), cx);
                                cx.notify();
                            });
                        }
                    }),
                ));

            let entries: Vec<(&'static str, Option<String>, EdgeAction)> = vec![
                (
                    "Edge 正式版 (Stable)",
                    e.stable.clone(),
                    EdgeAction::UninstallEdge(EdgeChannel::Stable),
                ),
                (
                    "Edge 测试版 (Beta)",
                    e.beta.clone(),
                    EdgeAction::UninstallEdge(EdgeChannel::Beta),
                ),
                (
                    "Edge 开发版 (Dev)",
                    e.dev.clone(),
                    EdgeAction::UninstallEdge(EdgeChannel::Dev),
                ),
                (
                    "Edge 金丝雀版 (Canary)",
                    e.canary.clone(),
                    EdgeAction::UninstallEdge(EdgeChannel::Canary),
                ),
                (
                    "WebView2 (系统级)",
                    e.webview2_machine.clone(),
                    EdgeAction::UninstallWebView2 { machine: true },
                ),
                (
                    "WebView2 (用户级)",
                    e.webview2_user.clone(),
                    EdgeAction::UninstallWebView2 { machine: false },
                ),
            ];
            let installed_entries: Vec<_> = entries
                .into_iter()
                .filter(|(_, v, _)| v.is_some())
                .collect();

            let mut col = div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(startup_row)
                .child(svc_row);

            if !installed_entries.is_empty() {
                col = col.child(divider()).child(
                    div()
                        .text_size(px(12.))
                        .font_semibold()
                        .text_color(p.muted)
                        .child(tr("本机已安装的组件", "Installed Components")),
                );
                for (idx, (lbl, ver, uninst_act)) in installed_entries.into_iter().enumerate() {
                    let armed = tw.confirm_edge_uninstall == Some(uninst_act);
                    col = col.child(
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
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_semibold()
                                            .text_color(p.fg)
                                            .child(lbl),
                                    )
                                    .child(pill(
                                        ver.unwrap_or_default(),
                                        p.ok,
                                        with_alpha(p.ok, 0.14),
                                    )),
                            )
                            .child(danger_button(
                                ElementId::Name(format!("edge-uninst-{idx}").into()),
                                if armed {
                                    tr("确认卸载", "Confirm Uninstall")
                                } else {
                                    tr("卸载", "Uninstall")
                                },
                                None,
                                (!tw.busy).then(|| {
                                    let entity = cx.entity();
                                    move |_w: &mut Window, cx: &mut App| {
                                        entity.update(cx, |this, cx| {
                                            if this.tweaks.confirm_edge_uninstall
                                                == Some(uninst_act)
                                            {
                                                this.run_edge_async(uninst_act, cx);
                                            } else {
                                                this.tweaks.confirm_edge_uninstall =
                                                    Some(uninst_act);
                                                this.set_notice(
                                                    false,
                                                    "再次点击「确认卸载」执行卸载（卸载 WebView2 可能导致依赖它的应用无法启动）",
                                                );
                                            }
                                            cx.notify();
                                        });
                                    }
                                }),
                            )),
                    );
                }
            }
            col
        } else {
            div()
                .text_size(px(13.))
                .text_color(p.muted)
                .child("正在检测 Edge 与 WebView2 状态…")
        };

        let edge_card = card()
            .w_full()
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .text_size(px(14.5))
                    .font_semibold()
                    .text_color(p.fg)
                    .child(tr("Edge 与 WebView2 管理", "Edge & WebView2 Management")),
            )
            .child(edge_body);

        // 2. Maintenance Actions
        let maint_card = card()
            .w_full()
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .text_size(px(14.5))
                    .font_semibold()
                    .text_color(p.fg)
                    .child(tr("一键维护操作", "System Maintenance Actions")),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(action_button(
                        "maint-bin",
                        tr("清空回收站", "Empty Recycle Bin"),
                        None,
                        false,
                        (!tw.busy).then(|| {
                            let e = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                e.update(cx, |this, cx| {
                                    this.run_maint_async(MaintAction::EmptyRecycleBin, cx);
                                    cx.notify();
                                });
                            }
                        }),
                    ))
                    .child(action_button(
                        "maint-exp",
                        tr("重启资源管理器", "Restart Explorer"),
                        None,
                        false,
                        (!tw.busy).then(|| {
                            let e = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                e.update(cx, |this, cx| {
                                    this.run_maint_async(MaintAction::RestartExplorer, cx);
                                    cx.notify();
                                });
                            }
                        }),
                    ))
                    .child(action_button(
                        "maint-ico",
                        tr("刷新图标缓存", "Refresh Icon Cache"),
                        None,
                        false,
                        (!tw.busy).then(|| {
                            let e = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                e.update(cx, |this, cx| {
                                    this.run_maint_async(MaintAction::RefreshIconCache, cx);
                                    cx.notify();
                                });
                            }
                        }),
                    ))
                    .child(action_button(
                        "maint-dns",
                        tr("刷新 DNS 缓存", "Flush DNS Cache"),
                        None,
                        false,
                        (!tw.busy).then(|| {
                            let e = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                e.update(cx, |this, cx| {
                                    this.run_maint_async(MaintAction::FlushDns, cx);
                                    cx.notify();
                                });
                            }
                        }),
                    ))
                    .child(danger_button(
                        "maint-evlog",
                        if tw.confirm_clear_logs {
                            tr("确认清除全部事件日志", "Confirm Clear All Event Logs")
                        } else {
                            tr("清除系统事件日志", "Clear Event Logs")
                        },
                        None,
                        (!tw.busy).then(|| {
                            let e = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                e.update(cx, |this, cx| {
                                    if this.tweaks.confirm_clear_logs {
                                        this.run_maint_async(MaintAction::ClearEventLogs, cx);
                                    } else {
                                        this.tweaks.confirm_clear_logs = true;
                                        this.set_notice(
                                            false,
                                            "再次点击「确认清除全部事件日志」将清空全部 Windows 事件查看器日志",
                                        );
                                    }
                                    cx.notify();
                                });
                            }
                        }),
                    )),
            );

        // 3. 16 Quick System Tools
        let mut grid = div().w_full().flex().flex_col().gap(px(8.));
        for chunk in QUICK_TOOLS.chunks(4) {
            let mut r = div().w_full().flex().flex_row().gap(px(8.));
            for tool in chunk {
                let tid = tool.id;
                let lbl = tool.label_zh;
                r = r.child(div().flex_1().child(action_button(
                    ElementId::Name(format!("qtool-{tid}").into()),
                    lbl,
                    None,
                    false,
                    Some({
                        let e = cx.entity();
                        move |_w: &mut Window, cx: &mut App| {
                            e.update(cx, |this, cx| {
                                match launch_quick_tool(tid) {
                                    Ok(m) => {
                                        this.ctx.log_event(
                                            "系统调优",
                                            &format!("快捷工具 {tid} 成功：{m}"),
                                        );
                                        this.set_notice(true, m);
                                    }
                                    Err(err) => {
                                        this.ctx.log_event(
                                            "系统调优",
                                            &format!("快捷工具 {tid} 失败：{err}"),
                                        );
                                        this.set_notice(false, err);
                                    }
                                }
                                cx.notify();
                            });
                        }
                    }),
                )));
            }
            grid = grid.child(r);
        }

        let tools_card = card()
            .w_full()
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .text_size(px(14.5))
                    .font_semibold()
                    .text_color(p.fg)
                    .child(tr(
                        "Windows 系统快捷入口（16 项）",
                        "Windows Quick Tools (16)",
                    )),
            )
            .child(grid);

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(edge_card)
            .child(maint_card)
            .child(tools_card)
    }
}

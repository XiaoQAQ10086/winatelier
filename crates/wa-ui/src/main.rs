//! WinAtelier — Prism UI powered by GPUI (`gpui-kit` + DirectWrite + D3D11).
//!
//! Strictly mirrors the established Prism visual language, layout geometry,
//! animations, tray integration, and complete feature set while rendering all
//! text through Windows native DirectWrite and GPU-accelerated 120Hz layout.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

extern crate gpui_kit as gpui;

mod i18n;
mod icons;
mod m2;
mod pages;
mod process_model;
mod theme;
mod widgets;

use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use wa_app::{AppCtx, LanguageMode, ThemeMode};
use wa_core::{
    ChangeRecord, DefaultRule, GpuPriority, IoPriority, Matcher, MemoryPriority, PriorityClass,
    ProcessKey, ProcessRow, RuleValue,
};

use crate::i18n::tr;
use crate::icons::{Glyph, brand_mark, icon, nav_rail};
use crate::m2::{M2State, M2Tab, SysView};
use crate::pages::backup::BackupUiState;
use crate::pages::defender::DefenderUiState;
use crate::pages::memory::MemoryCleanerUiState;
use crate::pages::power::PowerUiState;
use crate::pages::rules::AdvRuleCat;
use crate::pages::tweaks::TweakUiState;
use crate::pages::webview2::WebView2UiState;
use crate::process_model::SortCol;
use crate::theme::{apply_theme, hex, pal, with_alpha};
use crate::widgets::{card, divider, inset_card, pill, small_button};

pub const GAP: f32 = 12.0;
pub const SIDEBAR_W: f32 = 236.0;
pub const DETAIL_W: f32 = 408.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Data,
}

actions!(winatelier, [OpenCommandPalette, DismissOverlays]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Processes,
    Memory,
    Uninstaller,
    SysManager,
    WebView2,
    Tweaks,
    Power,
    BackupRestore,
    Rules,
    Hardware,
    Logs,
    Settings,
}

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Page::Processes => tr("进程管理", "Processes"),
            Page::Memory => tr("内存整理", "Memory Cleaner"),
            Page::Uninstaller => tr("卸载器", "Uninstaller"),
            Page::SysManager => tr("系统管理", "System Manager"),
            Page::WebView2 => tr("WebView2在线下载与精简", "WebView2 Online & Lite"),
            Page::Tweaks => tr("系统调优", "System Tuning"),
            Page::Power => tr("电源计划", "Power Plans"),
            Page::BackupRestore => tr("备份与还原", "Backup & Restore"),
            Page::Rules => tr("规则中心", "Rules"),
            Page::Hardware => tr("硬件概览", "Hardware"),
            Page::Logs => tr("日志", "Logs"),
            Page::Settings => tr("设置", "Settings"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Notice {
    pub ok: bool,
    pub text: String,
}

pub type AppCallback = Rc<dyn Fn(&mut WinAtelierApp, &mut Window, &mut Context<WinAtelierApp>)>;

#[derive(Clone)]
pub enum ContextAction {
    SetPriority(ProcessKey, PriorityClass),
    SetEfficiency(ProcessKey, bool),
    SetAffinityPreset(ProcessKey, u64),
    ActionTrim(ProcessKey),
    SaveProcessAsRules(ProcessKey),
    RevealFile(String),
    ActionTerminate(ProcessKey),
    Custom(AppCallback),
}

#[derive(Clone)]
pub enum ContextMenuEntry {
    Action {
        label: String,
        danger: bool,
        action: ContextAction,
    },
    Separator,
}

#[derive(Clone)]
pub struct ContextMenuState {
    pub x: f32,
    pub y: f32,
    pub title: Option<String>,
    pub entries: Vec<ContextMenuEntry>,
}

#[derive(Clone)]
pub struct CommandItem {
    pub category: &'static str,
    pub title: String,
    pub subtitle: String,
    pub run: AppCallback,
}

pub struct WinAtelierApp {
    pub ctx: AppCtx,
    pub page: Page,
    pub page_transition_gen: u64,
    pub nav_collapsed: [bool; 4],
    pub dark: bool,
    pub theme_mode: ThemeMode,
    pub lang_mode: LanguageMode,
    pub win_w: f32,
    pub win_h: f32,
    pub last_saved_size: (u32, u32),
    pub pending_save_size: Option<((u32, u32), Instant)>,
    pub notice: Option<Notice>,
    pub notice_gen: u64,
    pub menu_gen: u64,
    pub hidden: bool,
    pub occluded_since: Option<Instant>,
    pub proc_refreshing: bool,
    pub hw_live_refreshing: bool,
    pub focus_handle: FocusHandle,

    // Processes state
    pub proc_query_input: Entity<InputState>,
    pub query: String,
    pub selected: Option<ProcessKey>,
    pub pending_mask: u64,
    pub hybrid_cpu: (u64, u64, bool),
    pub smt_mask: u64,
    pub mem_stats: (u32, u64, u64),
    pub disk_stats: (u32, u64, u64),
    pub window_pids: HashSet<u32>,
    pub grouped_view: bool,
    pub expanded_groups: HashSet<String>,
    pub sort_col: SortCol,
    pub sort_asc: bool,
    pub multi_mode: bool,
    pub multi_selected: HashSet<ProcessKey>,
    pub proc_scroll: UniformListScrollHandle,

    // Overlays & modals
    pub undo_modal_open: bool,
    pub palette_open: bool,
    pub palette_opening: bool,
    pub palette_gen: u64,
    pub palette_blur_bg: Option<Arc<RenderImage>>,
    pub palette_input: Entity<InputState>,
    pub palette_query: String,
    pub context_menu: Option<ContextMenuState>,

    // Logs state
    pub log_lines: Arc<Vec<String>>,
    pub previous_log_lines: Arc<Vec<String>>,
    pub last_log_sizes: (u64, u64),
    pub log_show_previous: bool,
    pub log_exporting: bool,

    // Settings state
    pub settings_tab: SettingsTab,
    pub autostart: bool,
    pub uninstall_armed: bool,

    // Rules Center state
    pub proc_rule_filter_input: Entity<InputState>,
    pub proc_rule_filter: String,
    pub proc_rule_pat_input: Entity<InputState>,
    pub proc_rule_pattern: String,
    pub proc_rule_priority: Option<PriorityClass>,
    pub proc_rule_aff_idx: usize,
    pub proc_rule_io: Option<IoPriority>,
    pub proc_rule_mem: Option<MemoryPriority>,
    pub proc_rule_gpu: Option<GpuPriority>,
    pub proc_rule_eco: Option<bool>,
    pub proc_rule_boost: Option<bool>,
    pub proc_rule_always: bool,
    pub adv_cat: AdvRuleCat,
    pub adv_pattern_input: Entity<InputState>,
    pub adv_pattern: String,
    pub adv_aux_input: Entity<InputState>,
    pub adv_aux: String,
    pub adv_num_input: Entity<InputState>,
    pub adv_num: String,
    pub adv_num2_input: Entity<InputState>,
    pub adv_num2: String,
    pub adv_num3_input: Entity<InputState>,
    pub adv_num3: String,
    pub adv_num4_input: Entity<InputState>,
    pub adv_num4: String,
    pub adv_option: usize,
    pub adv_metric_idx: usize,
    pub adv_action_idx: usize,
    pub adv_disable_eco: bool,
    pub adv_keep_display: bool,
    pub adv_overview_only_selected: bool,

    // System Tuning & Defender state
    pub mem_ui: MemoryCleanerUiState,
    pub tweaks: TweakUiState,
    pub defender: DefenderUiState,
    pub backup: BackupUiState,
    pub backup_query_input: Entity<InputState>,
    pub wv2: WebView2UiState,
    pub hw_tab: pages::hardware::HardwareTab,
    pub tw_query_input: Entity<InputState>,
    pub tw_prefetch_input: Entity<InputState>,
    pub tw_rdp_input: Entity<InputState>,

    // Power Plans state
    pub power: PowerUiState,
    pub pwr_query_input: Entity<InputState>,
    pub pwr_create_name_input: Entity<InputState>,
    pub pwr_export_name_input: Entity<InputState>,

    // Uninstaller & Cleaner (M2) state
    pub m2: M2State,
    pub m2_query_input: Entity<InputState>,
    pub m2_sys_query_input: Entity<InputState>,
    pub m2_inspect_input: Entity<InputState>,
    pub m2_shred_input: Entity<InputState>,

    _subscriptions: Vec<Subscription>,
}

impl WinAtelierApp {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let data_dir = AppCtx::default_data_dir();
        let mut ctx = AppCtx::new(data_dir);
        let settings = ctx.settings().clone();
        let sys_dark = matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let dark = match settings.theme {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => sys_dark,
        };
        let english = i18n::resolve_english(settings.language, wa_app::system_prefers_chinese());
        i18n::set_english(english);
        apply_theme(dark, Some(window), cx);

        wa_app::set_close_to_tray(settings.close_to_tray);
        wa_app::start_tray();
        wa_app::spawn_show_listener();
        wa_app::install_close_guard_when_ready();

        ctx.processes_mut().refresh();
        let hybrid_cpu = ctx.processes().hybrid_cpu_masks();
        let smt_mask = ctx.processes().smt_keep_mask();
        let mem_stats = wa_app::system_memory_stats();
        let disk_stats = wa_app::system_disk_stats();
        let window_pids = wa_app::visible_window_pids();

        let proc_query_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr(
                "搜索进程名 / PID / 路径 …",
                "Search name / PID / path …",
            ))
        });
        let palette_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr(
                "搜索任意调优选项、电源设置、系统工具、程序或进程… (Esc 关闭)",
                "Search any tweak, power setting, quick tool, app, or process… (Esc)",
            ))
        });
        let proc_rule_filter_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr("筛选进程名 …", "Filter process …"))
        });
        let proc_rule_pat_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr(
                "进程名或通配符，例如 game.exe / *chrome*",
                "Process name or wildcard, e.g. game.exe",
            ))
        });
        let adv_pattern_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr(
                "进程匹配模式，如 notepad.exe / *\\tools\\*.exe",
                "Process pattern, e.g. notepad.exe",
            ))
        });
        let adv_aux_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr(
                "启动命令行 / 电源计划（high / balanced / saver 或 GUID）",
                "Command line / power plan (high / balanced / saver or GUID)",
            ))
        });
        let adv_num_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("50");
            s.set_value("50", window, cx);
            s
        });
        let adv_num2_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("2");
            s.set_value("2", window, cx);
            s
        });
        let adv_num3_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("25");
            s.set_value("25", window, cx);
            s
        });
        let adv_num4_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("10");
            s.set_value("10", window, cx);
            s
        });
        let tw_query_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr(
                "搜索全部调优项、系统开关或说明，例如：小箭头、右键菜单、UAC、BBR…",
                "Search all tweaks, system switches, or descriptions…",
            ))
        });
        let tw_prefetch_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("512");
            s.set_value("512", window, cx);
            s
        });
        let tw_rdp_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("3389");
            s.set_value("3389", window, cx);
            s
        });
        let pwr_query_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr(
                "搜索电源设置名、子组或 GUID…",
                "Search power setting, subgroup, or GUID…",
            ))
        });
        let pwr_create_name_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr(
                "输入新电源计划名称，例如：极致游戏",
                "New power plan name, e.g. Gaming Max",
            ))
        });
        let pwr_export_name_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr(
                "输入要导出的电源配置名称，例如：低延迟游戏方案",
                "Power profile name, e.g. Low Latency Gaming",
            ))
        });
        let m2_query_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr(
                "搜索已安装程序、发布者或路径…",
                "Search installed programs, publisher, path…",
            ))
        });
        let m2_sys_query_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(tr("搜索当前系统管理列表…", "Filter current manager list…"))
        });
        let default_inspect =
            std::env::var("COMSPEC").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into());
        let m2_inspect_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder(tr(
                "输入或选择文件路径，例如 C:\\Windows\\System32\\cmd.exe",
                "Enter or browse file path…",
            ));
            s.set_value(default_inspect, window, cx);
            s
        });
        let m2_shred_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr(
                "输入或选择要安全粉碎的文件路径…",
                "Enter or browse file to shred…",
            ))
        });
        let backup_query_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr(
                "搜索历史操作时间、名称或注册表路径…",
                "Search backup timestamp, item, or key…",
            ))
        });

        let sub_q = cx.subscribe_in(&proc_query_input, window, |this, state, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.query = state.read(cx).value().to_string();
                cx.notify();
            }
        });
        let sub_p = cx.subscribe_in(
            &palette_input,
            window,
            |this, state, ev, window, cx| match ev {
                InputEvent::Change => {
                    this.palette_query = state.read(cx).value().to_string();
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    if let Some(first) = this.palette_items().into_iter().next() {
                        this.close_palette();
                        (first.run)(this, window, cx);
                        cx.notify();
                    }
                }
                _ => {}
            },
        );
        let sub_rf = cx.subscribe_in(&proc_rule_filter_input, window, |this, st, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.proc_rule_filter = st.read(cx).value().to_string();
                cx.notify();
            }
        });
        let sub_rp = cx.subscribe_in(&proc_rule_pat_input, window, |this, st, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.proc_rule_pattern = st.read(cx).value().to_string();
                cx.notify();
            }
        });
        let sub_ap = cx.subscribe_in(&adv_pattern_input, window, |this, st, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.adv_pattern = st.read(cx).value().to_string();
                cx.notify();
            }
        });
        let sub_aa = cx.subscribe_in(&adv_aux_input, window, |this, st, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.adv_aux = st.read(cx).value().to_string();
                cx.notify();
            }
        });
        let sub_an = cx.subscribe_in(&adv_num_input, window, |this, st, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.adv_num = st.read(cx).value().to_string();
                cx.notify();
            }
        });
        let sub_an2 = cx.subscribe_in(&adv_num2_input, window, |this, st, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.adv_num2 = st.read(cx).value().to_string();
                cx.notify();
            }
        });
        let sub_an3 = cx.subscribe_in(&adv_num3_input, window, |this, st, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.adv_num3 = st.read(cx).value().to_string();
                cx.notify();
            }
        });
        let sub_an4 = cx.subscribe_in(&adv_num4_input, window, |this, st, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.adv_num4 = st.read(cx).value().to_string();
                cx.notify();
            }
        });
        let sub_twq = cx.subscribe_in(&tw_query_input, window, |this, st, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.tweaks.query = st.read(cx).value().to_string();
                cx.notify();
            }
        });
        let sub_twp = cx.subscribe_in(&tw_prefetch_input, window, |this, st, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.tweaks.prefetch_text = st.read(cx).value().to_string();
                cx.notify();
            }
        });
        let sub_twr = cx.subscribe_in(&tw_rdp_input, window, |this, st, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.tweaks.rdp_port_text = st.read(cx).value().to_string();
                cx.notify();
            }
        });
        let sub_pwq = cx.subscribe_in(&pwr_query_input, window, |this, st, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.power.query = st.read(cx).value().to_string();
                cx.notify();
            }
        });
        let sub_pwc = cx.subscribe_in(&pwr_create_name_input, window, |this, st, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.power.create_name = st.read(cx).value().to_string();
                cx.notify();
            }
        });
        let sub_pwe = cx.subscribe_in(&pwr_export_name_input, window, |this, st, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.power.export_name = st.read(cx).value().to_string();
                cx.notify();
            }
        });
        let sub_m2q = cx.subscribe_in(&m2_query_input, window, |this, st, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.m2.query = st.read(cx).value().to_string();
                cx.notify();
            }
        });
        let sub_m2sq = cx.subscribe_in(&m2_sys_query_input, window, |this, st, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.m2.sys_query = st.read(cx).value().to_string();
                cx.notify();
            }
        });
        let sub_m2i = cx.subscribe_in(&m2_inspect_input, window, |this, st, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.m2.inspect_path = st.read(cx).value().to_string();
                cx.notify();
            }
        });
        let sub_m2s = cx.subscribe_in(&m2_shred_input, window, |this, st, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.m2.shred_path = st.read(cx).value().to_string();
                this.m2.shred_confirm = false;
                cx.notify();
            }
        });
        let sub_bkq = cx.subscribe_in(&backup_query_input, window, |this, st, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.backup.query = st.read(cx).value().to_string();
                cx.notify();
            }
        });

        // 1.2s periodic refresh:
        // - Pauses automatically when minimized, hidden in tray, OR completely
        //   covered by another window / on an inactive Virtual Desktop (0% UI CPU/GPU)
        // - Collects process snapshots & live hardware sensors on `background_executor`
        //   so the GPUI UI thread never stalls on Win32 enumeration.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(1200))
                    .await;
                let alive = this.update(cx, |app, cx| {
                    // Auto-clean memory guard runs even when minimized to tray
                    // (60s anti-thrash cooldown inside `maybe_run_auto_memory_clean`).
                    app.maybe_run_auto_memory_clean(cx);

                    let visible = wa_app::main_window_visible() && !wa_app::main_window_minimized();
                    if !visible {
                        app.occluded_since = None;
                        if !app.hidden {
                            app.hidden = true;
                            crate::process_model::clear_exe_icon_cache();
                            crate::m2::clear_m2_icon_caches();
                            wa_app::trim_self_working_set();
                        }
                        return;
                    }
                    app.hidden = false;

                    // Occluded behind a full-screen game / maximized app or inactive virtual desktop:
                    // pause all UI polling & GPU repaints immediately; trim RAM after 15s continuous occlusion.
                    if wa_app::main_window_occluded() {
                        match app.occluded_since {
                            None => {
                                app.occluded_since = Some(Instant::now());
                            }
                            Some(t) if t.elapsed() >= Duration::from_secs(15) => {
                                // Trim once per occlusion episode by advancing marker far into the future.
                                if t.elapsed() < Duration::from_secs(18) {
                                    wa_app::trim_self_working_set();
                                }
                            }
                            _ => {}
                        }
                        return;
                    }
                    app.occluded_since = None;

                    // Flush debounced window resize persistence once drag settles (>=400ms)
                    if let Some((sz, at)) = app.pending_save_size
                        && at.elapsed() >= Duration::from_millis(400)
                    {
                        app.pending_save_size = None;
                        if sz != app.last_saved_size {
                            app.last_saved_size = sz;
                            app.ctx.settings_mut().window_width = Some(sz.0);
                            app.ctx.settings_mut().window_height = Some(sz.1);
                            let _ = app.ctx.save_settings();
                        }
                    }

                    if app.page == Page::Processes {
                        if !app.proc_refreshing {
                            app.proc_refreshing = true;
                            cx.spawn(async move |this, cx| {
                                let (snap, mem, disk, wpids) = cx
                                    .background_executor()
                                    .spawn(async move {
                                        let snap = wa_app::snapshot_processes_raw();
                                        let mem = wa_app::system_memory_stats();
                                        let disk = wa_app::system_disk_stats();
                                        let wpids = wa_app::visible_window_pids();
                                        (snap, mem, disk, wpids)
                                    })
                                    .await;
                                let _ = this.update(cx, |app, cx| {
                                    app.proc_refreshing = false;
                                    app.ctx.processes_mut().apply_snapshot(snap);
                                    app.mem_stats = mem;
                                    app.disk_stats = disk;
                                    app.window_pids = wpids;
                                    cx.notify();
                                });
                            })
                            .detach();
                        }
                    } else if app.page == Page::Memory {
                        app.mem_ui.snap = wa_app::query_memory_snapshot();
                        cx.notify();
                    } else if app.page == Page::Hardware
                        && matches!(
                            app.hw_tab,
                            crate::pages::hardware::HardwareTab::Cpu
                                | crate::pages::hardware::HardwareTab::Gpu
                        )
                        && app.tweaks.hw_info.is_some()
                        && !app.hw_live_refreshing
                    {
                        app.hw_live_refreshing = true;
                        let need_gpu = app.hw_tab == crate::pages::hardware::HardwareTab::Gpu;
                        cx.spawn(async move |this, cx| {
                            let (cpu_cur, cpu_freqs, nv_live) = cx
                                .background_executor()
                                .spawn(async move {
                                    let (cur, _max, freqs) = wa_app::query_cpu_live_freqs();
                                    let nv = if need_gpu {
                                        wa_app::probe_nvidia_live()
                                    } else {
                                        Vec::new()
                                    };
                                    (cur, freqs, nv)
                                })
                                .await;
                            let _ = this.update(cx, |app, cx| {
                                app.hw_live_refreshing = false;
                                if let Some(ref mut hw) = app.tweaks.hw_info {
                                    wa_app::tweak::hardware::apply_live_hw_sensors(
                                        hw, cpu_cur, cpu_freqs, &nv_live,
                                    );
                                    cx.notify();
                                }
                            });
                        })
                        .detach();
                    } else if app.page == Page::Logs {
                        let sizes = app.ctx.log_sizes();
                        if sizes != app.last_log_sizes {
                            app.refresh_logs();
                            cx.notify();
                        }
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();

        // Tray event bridge (blocking recv on GPUI background pool -> zero idle CPU)
        if let Some(rx) = wa_app::take_tray_receiver() {
            let rx = std::sync::Arc::new(std::sync::Mutex::new(rx));
            cx.spawn(async move |this, cx| {
                loop {
                    let rx_bg = rx.clone();
                    let ev = cx
                        .background_executor()
                        .spawn(async move { rx_bg.lock().ok().and_then(|g| g.recv().ok()) })
                        .await;
                    let Some(ev) = ev else {
                        break;
                    };
                    let res = this.update(cx, |app, cx| match ev {
                        wa_app::TrayEvent::Show => {
                            app.hidden = false;
                            wa_app::show_main_window();
                            cx.notify();
                        }
                        wa_app::TrayEvent::TrimMemoryNow => {
                            app.trigger_memory_clean(None, "托盘", cx);
                        }
                        wa_app::TrayEvent::PowerPlanSwitched => {
                            app.set_notice(
                                true,
                                tr("已从托盘切换电源计划", "Power plan switched from tray"),
                            );
                            if app.page == Page::Power {
                                app.load_power_snapshot(cx);
                            }
                            cx.notify();
                        }
                        wa_app::TrayEvent::Quit => {
                            wa_app::remove_tray_icon();
                            cx.quit();
                        }
                    });
                    if res.is_err() {
                        break;
                    }
                }
            })
            .detach();
        }

        let bounds = window.bounds();
        let win_w = f32::from(bounds.size.width).max(980.0);
        let win_h = f32::from(bounds.size.height).max(640.0);

        let log_lines = Arc::new(ctx.recent_log(1500));
        let previous_log_lines = Arc::new(ctx.previous_log(1500));
        let last_log_sizes = ctx.log_sizes();
        let autostart = wa_app::autostart_enabled();
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);

        Self {
            ctx,
            page: Page::Processes,
            page_transition_gen: 0,
            nav_collapsed: [false; 4],
            dark,
            theme_mode: settings.theme,
            lang_mode: settings.language,
            win_w,
            win_h,
            last_saved_size: (win_w.round() as u32, win_h.round() as u32),
            pending_save_size: None,
            notice: None,
            notice_gen: 0,
            menu_gen: 0,
            hidden: false,
            occluded_since: None,
            proc_refreshing: false,
            hw_live_refreshing: false,
            focus_handle,
            proc_query_input,
            query: String::new(),
            selected: None,
            pending_mask: 0,
            hybrid_cpu,
            smt_mask,
            mem_stats,
            disk_stats,
            window_pids,
            grouped_view: true,
            expanded_groups: HashSet::new(),
            sort_col: SortCol::Memory,
            sort_asc: false,
            multi_mode: false,
            multi_selected: HashSet::new(),
            proc_scroll: UniformListScrollHandle::new(),
            undo_modal_open: false,
            palette_open: false,
            palette_opening: false,
            palette_gen: 0,
            palette_blur_bg: None,
            palette_input,
            palette_query: String::new(),
            context_menu: None,
            log_lines,
            previous_log_lines,
            last_log_sizes,
            log_show_previous: false,
            log_exporting: false,
            settings_tab: SettingsTab::General,
            autostart,
            uninstall_armed: false,
            proc_rule_filter_input,
            proc_rule_filter: String::new(),
            proc_rule_pat_input,
            proc_rule_pattern: String::new(),
            proc_rule_priority: None,
            proc_rule_aff_idx: 0,
            proc_rule_io: None,
            proc_rule_mem: None,
            proc_rule_gpu: None,
            proc_rule_eco: None,
            proc_rule_boost: None,
            proc_rule_always: true,
            adv_cat: AdvRuleCat::CpuLimiter,
            adv_pattern_input,
            adv_pattern: String::new(),
            adv_aux_input,
            adv_aux: String::new(),
            adv_num_input,
            adv_num: "50".to_string(),
            adv_num2_input,
            adv_num2: "2".to_string(),
            adv_num3_input,
            adv_num3: "25".to_string(),
            adv_num4_input,
            adv_num4: "10".to_string(),
            adv_option: 0,
            adv_metric_idx: 0,
            adv_action_idx: 0,
            adv_disable_eco: true,
            adv_keep_display: false,
            adv_overview_only_selected: false,
            mem_ui: MemoryCleanerUiState::new(),
            tweaks: TweakUiState::new(),
            defender: DefenderUiState::new(),
            backup: BackupUiState::new(),
            backup_query_input,
            wv2: WebView2UiState::new(),
            hw_tab: pages::hardware::HardwareTab::Overview,
            tw_query_input,
            tw_prefetch_input,
            tw_rdp_input,
            power: PowerUiState::new(),
            pwr_query_input,
            pwr_create_name_input,
            pwr_export_name_input,
            m2: M2State::new(),
            m2_query_input,
            m2_sys_query_input,
            m2_inspect_input,
            m2_shred_input,
            _subscriptions: vec![
                sub_q, sub_p, sub_rf, sub_rp, sub_ap, sub_aa, sub_an, sub_an2, sub_an3, sub_an4,
                sub_twq, sub_twp, sub_twr, sub_pwq, sub_pwc, sub_pwe, sub_m2q, sub_m2sq, sub_m2i,
                sub_m2s, sub_bkq,
            ],
        }
    }

    pub fn set_notice(&mut self, ok: bool, text: impl Into<String>) {
        let msg = text.into();
        self.ctx.log_event(if ok { "操作" } else { "警告" }, &msg);
        self.notice_gen = self.notice_gen.wrapping_add(1);
        self.notice = Some(Notice { ok, text: msg });
    }

    pub fn set_page(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page != page {
            let from = self.page.title();
            self.page = page;
            self.page_transition_gen = self.page_transition_gen.wrapping_add(1);
            self.context_menu = None;
            self.ctx
                .log_event("导航", &format!("切换页面：{from} → {}", page.title()));
            if page == Page::Logs {
                self.refresh_logs();
            } else if page == Page::Memory {
                self.mem_ui.snap = wa_app::query_memory_snapshot();
            } else if page == Page::SysManager {
                let v = self.m2.sys_view;
                if !self.m2.sys_loaded.contains(&v) {
                    self.m2_load_sys_view(v, cx);
                }
            } else if page == Page::Hardware {
                if self.tweaks.hw_info.is_none() && !self.tweaks.hw_loading {
                    self.load_hardware_overview(cx);
                }
            } else if page == Page::WebView2 {
                if self.wv2.snap.is_none() && !self.wv2.loading {
                    self.load_webview2_snapshot(cx);
                }
            } else if page == Page::Tweaks && self.tweaks.core_statuses.is_empty() {
                self.reload_tweaks(cx);
            } else if page == Page::Power && self.power.snap.is_none() {
                self.load_power_snapshot(cx);
            } else if page == Page::BackupRestore {
                self.load_backup_entries(cx);
            } else if page == Page::Uninstaller && !self.m2.apps_loaded {
                self.m2_load_apps(cx);
            }
        }
    }

    pub fn visible_rows(&self) -> Vec<&ProcessRow> {
        let q = self.query.trim().to_lowercase();
        self.ctx
            .processes()
            .rows()
            .iter()
            .filter(|r| {
                q.is_empty()
                    || r.name.to_lowercase().contains(&q)
                    || r.key.pid.to_string().contains(&q)
                    || r.path
                        .as_deref()
                        .is_some_and(|p| p.to_lowercase().contains(&q))
            })
            .collect()
    }

    pub fn selected_row(&self) -> Option<&ProcessRow> {
        let k = self.selected?;
        self.ctx.processes().rows().iter().find(|r| r.key == k)
    }

    pub fn select_process(&mut self, key: ProcessKey) {
        self.selected = Some(key);
        self.pending_mask = self
            .ctx
            .processes()
            .rows()
            .iter()
            .find(|r| r.key == key)
            .and_then(|r| r.affinity_mask)
            .unwrap_or(0);
        self.ctx.processes_mut().set_detail_target(Some(key));
    }

    pub fn apply_priority(&mut self, key: ProcessKey, cls: PriorityClass) {
        match self.ctx.processes_mut().apply_priority(&key, cls) {
            Ok(msg) => self.set_notice(true, msg),
            Err(e) => self.set_notice(false, e),
        }
        self.ctx.processes_mut().refresh();
    }

    pub fn toggle_cpu_bit(&mut self, key: ProcessKey, idx: usize) {
        let cur = self
            .ctx
            .processes()
            .row(&key)
            .and_then(|r| r.affinity_mask)
            .unwrap_or(self.pending_mask);
        let next = cur ^ (1u64 << idx);
        if next == 0 {
            self.set_notice(
                false,
                tr("至少需要保留 1 个逻辑核心", "At least 1 CPU core required"),
            );
            return;
        }
        self.apply_affinity_mask(key, next);
    }

    pub fn apply_affinity_mask(&mut self, key: ProcessKey, mask: u64) {
        if mask == 0 {
            return;
        }
        self.pending_mask = mask;
        match self.ctx.processes_mut().apply_affinity(&key, mask) {
            Ok(msg) => self.set_notice(true, msg),
            Err(e) => self.set_notice(false, e),
        }
        self.ctx.processes_mut().refresh();
    }

    pub fn apply_cpu_sets(&mut self, key: ProcessKey) {
        let mask = self
            .ctx
            .processes()
            .row(&key)
            .and_then(|r| r.affinity_mask)
            .unwrap_or(self.pending_mask);
        if mask == 0 {
            return;
        }
        match self.ctx.processes_mut().apply_cpu_sets(&key, mask) {
            Ok(msg) => self.set_notice(true, msg),
            Err(e) => self.set_notice(false, e),
        }
        self.ctx.processes_mut().refresh();
    }

    pub fn apply_io_priority(&mut self, key: ProcessKey, v: IoPriority) {
        match self.ctx.processes_mut().apply_io_priority(&key, v) {
            Ok(msg) => self.set_notice(true, msg),
            Err(e) => self.set_notice(false, e),
        }
        self.ctx.processes_mut().refresh();
    }

    pub fn apply_memory_priority(&mut self, key: ProcessKey, v: MemoryPriority) {
        match self.ctx.processes_mut().apply_memory_priority(&key, v) {
            Ok(msg) => self.set_notice(true, msg),
            Err(e) => self.set_notice(false, e),
        }
        self.ctx.processes_mut().refresh();
    }

    pub fn apply_gpu_priority(&mut self, key: ProcessKey, v: GpuPriority) {
        match self.ctx.processes_mut().apply_gpu_priority(&key, v) {
            Ok(msg) => self.set_notice(true, msg),
            Err(e) => self.set_notice(false, e),
        }
        self.ctx.processes_mut().refresh();
    }

    pub fn apply_efficiency(&mut self, key: ProcessKey, on: bool) {
        match self.ctx.processes_mut().apply_efficiency_mode(&key, on) {
            Ok(msg) => self.set_notice(true, msg),
            Err(e) => self.set_notice(false, e),
        }
        self.ctx.processes_mut().refresh();
    }

    pub fn apply_thread_boost(&mut self, key: ProcessKey, disabled: bool) {
        match self
            .ctx
            .processes_mut()
            .apply_thread_boost_disabled(&key, disabled)
        {
            Ok(msg) => self.set_notice(true, msg),
            Err(e) => self.set_notice(false, e),
        }
        self.ctx.processes_mut().refresh();
    }

    pub fn action_trim(&mut self, key: ProcessKey) {
        match self.ctx.processes_mut().trim(&key) {
            Ok(m) => self.set_notice(true, m),
            Err(e) => self.set_notice(false, e),
        }
    }

    pub fn action_close(&mut self, key: ProcessKey, cx: &mut Context<Self>) {
        let name = self
            .ctx
            .processes()
            .row(&key)
            .map(|r| r.name.clone())
            .unwrap_or_else(|| format!("PID {}", key.pid));
        self.set_notice(true, format!("正在关闭窗口：{name}…"));
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { wa_app::close_process_gracefully(key.pid, 5000) })
                .await;
            let _ = this.update(cx, |app, cx| {
                match res {
                    Ok(()) => app.set_notice(true, format!("已关闭进程 {name} (PID {})", key.pid)),
                    Err(e) => app.set_notice(false, format!("关闭 {name} 失败：{e}")),
                }
                app.ctx.processes_mut().refresh();
                cx.notify();
            });
        })
        .detach();
    }

    pub fn action_terminate(&mut self, key: ProcessKey) {
        match self.ctx.processes_mut().terminate(&key) {
            Ok(m) => self.set_notice(true, m),
            Err(e) => self.set_notice(false, e),
        }
        self.ctx.processes_mut().refresh();
    }

    pub fn save_process_as_rules(&mut self, key: ProcessKey) {
        let Some(row) = self.ctx.processes().row(&key).cloned() else {
            return;
        };
        let pat = row.name.clone();
        let mut values: Vec<RuleValue> = Vec::new();
        if let Some(pri) = row.priority {
            values.push(RuleValue::Priority(pri));
        }
        if let Some(mask) = row.affinity_mask {
            values.push(RuleValue::Affinity(mask));
        }
        if let Some(io) = row.io_priority {
            values.push(RuleValue::Io(io));
        }
        if let Some(mem) = row.memory_priority {
            values.push(RuleValue::Memory(mem));
        }
        if let Some(gpu) = row.gpu_priority {
            values.push(RuleValue::Gpu(gpu));
        }
        if let Some(eco) = row.efficiency_mode {
            values.push(RuleValue::Efficiency(eco));
        }
        if let Some(boost) = row.thread_boost_disabled {
            values.push(RuleValue::ThreadBoost(boost));
        }
        if values.is_empty() {
            self.set_notice(
                false,
                tr("未读取到可保存的属性", "No savable properties read"),
            );
            return;
        }
        let added = values.len();
        for val in values {
            let fam = val.family();
            self.ctx.rules_mut().default_rules.retain(|r| {
                !(r.matcher.pattern.eq_ignore_ascii_case(&pat) && r.value.family() == fam)
            });
            let id = self.ctx.rules().alloc_id();
            self.ctx.rules_mut().default_rules.push(DefaultRule {
                id,
                matcher: Matcher::new(pat.clone()),
                value: val,
                ..Default::default()
            });
        }
        match self.ctx.save_rules() {
            Ok(()) => self.set_notice(true, format!("已为 {pat} 保存 {added} 条常驻规则")),
            Err(e) => self.set_notice(false, e),
        }
    }

    pub fn batch_priority(&mut self, cls: PriorityClass) {
        let keys: Vec<ProcessKey> = self.multi_selected.iter().copied().collect();
        let total = keys.len();
        let mut ok = 0usize;
        for k in keys {
            if self.ctx.processes_mut().apply_priority(&k, cls).is_ok() {
                ok += 1;
            }
        }
        self.ctx.processes_mut().refresh();
        self.set_notice(ok > 0, format!("已批量设置 {ok}/{total} 个进程优先级"));
    }

    pub fn batch_efficiency(&mut self, on: bool) {
        let keys: Vec<ProcessKey> = self.multi_selected.iter().copied().collect();
        let total = keys.len();
        let mut ok = 0usize;
        for k in keys {
            if self
                .ctx
                .processes_mut()
                .apply_efficiency_mode(&k, on)
                .is_ok()
            {
                ok += 1;
            }
        }
        self.ctx.processes_mut().refresh();
        self.set_notice(ok > 0, format!("已批量调整 {ok}/{total} 个进程效能模式"));
    }

    pub fn batch_trim(&mut self) {
        let keys: Vec<ProcessKey> = self.multi_selected.iter().copied().collect();
        let total = keys.len();
        let mut ok = 0usize;
        for k in keys {
            if self.ctx.processes_mut().trim(&k).is_ok() {
                ok += 1;
            }
        }
        self.set_notice(ok > 0, format!("已整理 {ok}/{total} 个进程的工作集内存"));
    }

    pub fn batch_terminate(&mut self) {
        let keys: Vec<ProcessKey> = self.multi_selected.iter().copied().collect();
        let total = keys.len();
        let mut ok = 0usize;
        for k in keys {
            if self.ctx.processes_mut().terminate(&k).is_ok() {
                ok += 1;
            }
        }
        self.multi_selected.clear();
        self.ctx.processes_mut().refresh();
        self.set_notice(ok > 0, format!("已结束 {ok}/{total} 个进程"));
    }

    pub fn open_process_context_menu(&mut self, key: ProcessKey, x: f32, y: f32) {
        self.select_process(key);
        let row_opt = self.ctx.processes().row(&key).cloned();
        let title = row_opt
            .as_ref()
            .map(|r| format!("{} (PID {})", r.name, key.pid))
            .unwrap_or_else(|| format!("PID {}", key.pid));
        let eco_on = row_opt
            .as_ref()
            .is_some_and(|r| r.efficiency_mode == Some(true));
        let mut entries = vec![
            ContextMenuEntry::Action {
                label: tr("优先级：高", "Priority: High").into(),
                danger: false,
                action: ContextAction::SetPriority(key, PriorityClass::High),
            },
            ContextMenuEntry::Action {
                label: tr("优先级：正常", "Priority: Normal").into(),
                danger: false,
                action: ContextAction::SetPriority(key, PriorityClass::Normal),
            },
            ContextMenuEntry::Action {
                label: tr("优先级：低于正常", "Priority: Below Normal").into(),
                danger: false,
                action: ContextAction::SetPriority(key, PriorityClass::BelowNormal),
            },
            ContextMenuEntry::Separator,
            ContextMenuEntry::Action {
                label: if eco_on {
                    tr("关闭效能模式（Win11）", "Disable Efficiency Mode")
                } else {
                    tr("开启效能模式（Win11）", "Enable Efficiency Mode")
                }
                .into(),
                danger: false,
                action: ContextAction::SetEfficiency(key, !eco_on),
            },
        ];
        if self.smt_mask != 0 {
            entries.push(ContextMenuEntry::Action {
                label: tr("禁用超线程（仅物理核心）", "Disable SMT (Physical Cores)").into(),
                danger: false,
                action: ContextAction::SetAffinityPreset(key, self.smt_mask),
            });
        }
        entries.push(ContextMenuEntry::Action {
            label: tr("整理工作集内存", "Trim Working Set").into(),
            danger: false,
            action: ContextAction::ActionTrim(key),
        });
        entries.push(ContextMenuEntry::Action {
            label: tr("存为常驻规则", "Save as Persistent Rule").into(),
            danger: false,
            action: ContextAction::SaveProcessAsRules(key),
        });
        if let Some(path) = row_opt.as_ref().and_then(|r| r.path.clone()) {
            entries.push(ContextMenuEntry::Action {
                label: tr("打开文件所在位置", "Open File Location").into(),
                danger: false,
                action: ContextAction::RevealFile(path),
            });
        }
        entries.push(ContextMenuEntry::Separator);
        entries.push(ContextMenuEntry::Action {
            label: tr("结束进程", "Terminate Process").into(),
            danger: true,
            action: ContextAction::ActionTerminate(key),
        });
        self.menu_gen = self.menu_gen.wrapping_add(1);
        self.context_menu = Some(ContextMenuState {
            x,
            y,
            title: Some(title),
            entries,
        });
    }

    pub fn open_group_context_menu(
        &mut self,
        group_name: String,
        keys: Vec<ProcessKey>,
        x: f32,
        y: f32,
    ) {
        if keys.is_empty() {
            return;
        }
        let count = keys.len();
        let title = if i18n::is_english() {
            format!("{group_name} ({count} instances)")
        } else {
            format!("{group_name}（共 {count} 个实例）")
        };

        let mk_pri = |class: PriorityClass, label_zh: &'static str, label_en: &'static str| {
            let ks = keys.clone();
            let gname = group_name.clone();
            ContextMenuEntry::Action {
                label: tr(label_zh, label_en).into(),
                danger: false,
                action: ContextAction::Custom(Rc::new(move |app, _, _| {
                    let mut ok = 0usize;
                    for k in &ks {
                        if app.ctx.processes_mut().apply_priority(k, class).is_ok() {
                            ok += 1;
                        }
                    }
                    app.ctx.processes_mut().refresh();
                    app.set_notice(
                        ok > 0,
                        if i18n::is_english() {
                            format!(
                                "Set priority to {} for {ok}/{} instances of {gname}",
                                i18n::priority_label(class),
                                ks.len()
                            )
                        } else {
                            format!(
                                "已将 {gname} 中 {ok}/{} 个实例设为「{}」优先级",
                                ks.len(),
                                i18n::priority_label(class)
                            )
                        },
                    );
                })),
            }
        };

        let mk_eco = |on: bool, label_zh: &'static str, label_en: &'static str| {
            let ks = keys.clone();
            let gname = group_name.clone();
            ContextMenuEntry::Action {
                label: tr(label_zh, label_en).into(),
                danger: false,
                action: ContextAction::Custom(Rc::new(move |app, _, _| {
                    let mut ok = 0usize;
                    for k in &ks {
                        if app.ctx.processes_mut().apply_efficiency_mode(k, on).is_ok() {
                            ok += 1;
                        }
                    }
                    app.ctx.processes_mut().refresh();
                    app.set_notice(
                        ok > 0,
                        if i18n::is_english() {
                            format!(
                                "{} Efficiency Mode for {ok}/{} instances of {gname}",
                                if on { "Enabled" } else { "Disabled" },
                                ks.len()
                            )
                        } else {
                            format!(
                                "已为 {gname} 中 {ok}/{} 个实例{}效能模式",
                                ks.len(),
                                if on { "开启" } else { "关闭" }
                            )
                        },
                    );
                })),
            }
        };

        let mut entries = vec![
            mk_pri(
                PriorityClass::AboveNormal,
                "整组优先级：高于正常",
                "Group Priority: Above Normal",
            ),
            mk_pri(
                PriorityClass::Normal,
                "整组优先级：正常",
                "Group Priority: Normal",
            ),
            mk_pri(
                PriorityClass::BelowNormal,
                "整组优先级：低于正常",
                "Group Priority: Below Normal",
            ),
            mk_pri(
                PriorityClass::Idle,
                "整组优先级：空闲",
                "Group Priority: Idle",
            ),
            ContextMenuEntry::Separator,
            mk_eco(true, "整组开启效能模式", "Enable Efficiency Mode (Group)"),
            mk_eco(false, "整组关闭效能模式", "Disable Efficiency Mode (Group)"),
        ];

        if self.smt_mask != 0 {
            let ks = keys.clone();
            let gname = group_name.clone();
            let smt = self.smt_mask;
            entries.push(ContextMenuEntry::Action {
                label: tr("整组禁用超线程（仅物理核心）", "Disable SMT for Group").into(),
                danger: false,
                action: ContextAction::Custom(Rc::new(move |app, _, _| {
                    let mut ok = 0usize;
                    for k in &ks {
                        if app.ctx.processes_mut().apply_affinity(k, smt).is_ok() {
                            ok += 1;
                        }
                    }
                    app.ctx.processes_mut().refresh();
                    app.set_notice(
                        ok > 0,
                        if i18n::is_english() {
                            format!("Disabled SMT for {ok}/{} instances of {gname}", ks.len())
                        } else {
                            format!("已为 {gname} 中 {ok}/{} 个实例禁用超线程", ks.len())
                        },
                    );
                })),
            });
        }

        {
            let ks = keys.clone();
            let gname = group_name.clone();
            entries.push(ContextMenuEntry::Action {
                label: tr("整理整组工作集内存", "Trim Group Working Set").into(),
                danger: false,
                action: ContextAction::Custom(Rc::new(move |app, _, _| {
                    let mut ok = 0usize;
                    for k in &ks {
                        if app.ctx.processes_mut().trim(k).is_ok() {
                            ok += 1;
                        }
                    }
                    app.ctx.processes_mut().refresh();
                    app.set_notice(
                        ok > 0,
                        if i18n::is_english() {
                            format!("Trimmed memory for {ok}/{} instances of {gname}", ks.len())
                        } else {
                            format!("已整理 {gname} 中 {ok}/{} 个实例的工作集内存", ks.len())
                        },
                    );
                })),
            });
        }

        entries.push(ContextMenuEntry::Separator);
        {
            let ks = keys;
            let gname = group_name;
            entries.push(ContextMenuEntry::Action {
                label: tr("结束整组进程", "Terminate Entire Group").into(),
                danger: true,
                action: ContextAction::Custom(Rc::new(move |app, _, _| {
                    let mut ok = 0usize;
                    for k in &ks {
                        if app.ctx.processes_mut().terminate(k).is_ok() {
                            ok += 1;
                        }
                    }
                    app.ctx.processes_mut().refresh();
                    app.set_notice(
                        ok > 0,
                        if i18n::is_english() {
                            format!("Terminated {ok}/{} instances of {gname}", ks.len())
                        } else {
                            format!("已结束 {gname} 中 {ok}/{} 个实例", ks.len())
                        },
                    );
                })),
            });
        }

        self.menu_gen = self.menu_gen.wrapping_add(1);
        self.context_menu = Some(ContextMenuState {
            x,
            y,
            title: Some(title),
            entries,
        });
    }

    fn run_context_action(
        &mut self,
        act: ContextAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = None;
        match act {
            ContextAction::SetPriority(k, c) => self.apply_priority(k, c),
            ContextAction::SetEfficiency(k, on) => self.apply_efficiency(k, on),
            ContextAction::SetAffinityPreset(k, m) => self.apply_affinity_mask(k, m),
            ContextAction::ActionTrim(k) => self.action_trim(k),
            ContextAction::SaveProcessAsRules(k) => self.save_process_as_rules(k),
            ContextAction::RevealFile(path) => {
                if let Some(parent) = std::path::Path::new(&path).parent()
                    && let Err(e) = wa_app::open_in_explorer(parent)
                {
                    self.set_notice(false, e);
                }
            }
            ContextAction::ActionTerminate(k) => self.action_terminate(k),
            ContextAction::Custom(f) => f(self, window, cx),
        }
    }

    fn palette_items(&self) -> Vec<CommandItem> {
        let q = self.palette_query.trim().to_lowercase();
        let nav_cmd =
            |cat: &'static str, title: &'static str, sub: &'static str, p: Page| CommandItem {
                category: cat,
                title: title.into(),
                subtitle: sub.into(),
                run: Rc::new(move |app, _, cx| app.set_page(p, cx)),
            };
        let m2_cmd =
            |cat: &'static str, title: &'static str, sub: &'static str, tab: M2Tab| CommandItem {
                category: cat,
                title: title.into(),
                subtitle: sub.into(),
                run: Rc::new(move |app, _, cx| {
                    app.set_page(Page::Uninstaller, cx);
                    app.m2.tab = tab;
                    if tab == M2Tab::Cleaners {
                        m2::warm_browser_icons_async(cx);
                    }
                }),
            };
        let sys_cmd =
            |cat: &'static str, title: &'static str, sub: &'static str, sv: SysView| CommandItem {
                category: cat,
                title: title.into(),
                subtitle: sub.into(),
                run: Rc::new(move |app, _, cx| {
                    app.m2.sys_view = sv;
                    app.set_page(Page::SysManager, cx);
                    if !app.m2.sys_loaded.contains(&sv) {
                        app.m2_load_sys_view(sv, cx);
                    }
                }),
            };
        let mut all = vec![
            nav_cmd(
                "页面",
                tr("进程管理", "Processes"),
                "实时 CPU / 磁盘 / 内存监控与优先级/亲和性/效能模式调优",
                Page::Processes,
            ),
            nav_cmd(
                "页面",
                tr("内存整理", "Memory Cleaner"),
                "系统内存释放（工作集 / 备用列表 / 系统文件缓存 / 物理页合并 / 自动清理）",
                Page::Memory,
            ),
            nav_cmd(
                "页面",
                tr("规则中心", "Rules"),
                "按进程配置常驻优先级、亲和性、限制器、电源联动与防睡眠",
                Page::Rules,
            ),
            nav_cmd(
                "页面",
                tr("WebView2在线下载与精简", "WebView2 Online & Lite"),
                "在线下载微软官方 WebView2 并精简部署，含残留清理与彻底卸载 Edge / WebView2",
                Page::WebView2,
            ),
            nav_cmd(
                "页面",
                tr("系统调优", "System Tuning"),
                "6 大场景可回滚注册表调优、系统服务开关、Edge 与 Defender",
                Page::Tweaks,
            ),
            nav_cmd(
                "页面",
                tr("电源计划", "Power Plans"),
                "查看与修改全部电源设置（默认开启 AC/DC 列），支持导入导出共享配置与锁定当前计划",
                Page::Power,
            ),
            nav_cmd(
                "页面",
                tr("备份与还原", "Backup & Restore"),
                "按时间倒序查看系统调优历史操作记录，自由指定精准还原任意一项修改",
                Page::BackupRestore,
            ),
            nav_cmd(
                "页面",
                tr("硬件与系统概览", "Hardware & System"),
                "查看本机操作系统、处理器、主板、内存条、显卡、磁盘与网络适配器",
                Page::Hardware,
            ),
            nav_cmd(
                "页面",
                tr("系统管理", "System Manager"),
                "启动项（含已开启/未开启、UWP 与开机任务）、系统服务、计划任务、右键菜单、商店应用、系统更新与浏览器扩展",
                Page::SysManager,
            ),
            m2_cmd(
                "清理",
                tr("程序卸载器", "Program Uninstaller"),
                "卸载程序并深度扫描清理文件与注册表残留",
                M2Tab::Programs,
            ),
            m2_cmd(
                "清理",
                tr("垃圾与注册表清理", "Junk & Registry Cleaners"),
                "Windows 清理、Web 浏览器缓存、16 大注册表失效项扫描",
                M2Tab::Cleaners,
            ),
            sys_cmd(
                "管理",
                tr("启动管理器", "Startup Manager"),
                "统一开关管理注册表、启动文件夹、UWP 商店应用与登录计划任务（含已开启/未开启）",
                SysView::Startup,
            ),
            sys_cmd(
                "管理",
                tr("Windows 商店应用管理", "Store Apps Manager"),
                "卸载、重置或定位 UWP / Store 应用",
                SysView::StoreApps,
            ),
            sys_cmd(
                "管理",
                tr("程序组件管理", "Program Components"),
                "查看系统运行库、组件与注册表定位",
                SysView::Components,
            ),
            sys_cmd(
                "管理",
                tr("系统服务管理", "Services Manager"),
                "开关启用/禁用、启停或删除 Windows 系统服务",
                SysView::Services,
            ),
            sys_cmd(
                "管理",
                tr("计划程序任务管理", "Scheduled Tasks"),
                "开关启用/停用、查看说明与触发条件、隐藏 Microsoft 条目、运行或删除 Windows 计划任务",
                SysView::Tasks,
            ),
            sys_cmd(
                "管理",
                tr("上下文菜单管理器", "Context Menu Manager"),
                "开关启用/禁用或删除资源管理器 Shell / ShellEx 右键菜单项",
                SysView::ContextMenu,
            ),
            sys_cmd(
                "管理",
                tr("Windows 更新管理器", "Windows Updates Manager"),
                "查看或卸载已安装的 KB 系统更新",
                SysView::Updates,
            ),
            sys_cmd(
                "管理",
                tr("浏览器扩展管理器", "Browser Extensions Manager"),
                "查看或移除 Edge / Chrome / Firefox 等浏览器扩展",
                SysView::BrowserExt,
            ),
            CommandItem {
                category: "备份",
                title: tr("清理备份恢复", "Cleanup Backups").into(),
                subtitle: "一键恢复清理前自动备份的文件与注册表".into(),
                run: Rc::new(|app, _w, cx| {
                    app.backup.section = pages::backup::BackupSection::Cleanup;
                    app.set_page(Page::BackupRestore, cx);
                }),
            },
            m2_cmd(
                "工具",
                tr("哈希与签名 / 安全粉碎", "Hash & Shredder"),
                "校验文件 SHA-256 / 数字签名，或多轮安全粉碎文件",
                M2Tab::Tools,
            ),
            nav_cmd(
                "页面",
                tr("日志", "Logs"),
                "查看本次与上次会话操作记录并导出日志",
                Page::Logs,
            ),
            nav_cmd(
                "页面",
                tr("设置", "Settings"),
                "主题、语言、托盘行为、开机自启与数据目录",
                Page::Settings,
            ),
            CommandItem {
                category: "动作",
                title: tr("清理内存（按当前勾选区域）", "Clean Memory Now").into(),
                subtitle: "按「内存整理」页面勾选的清理区域立即释放内存".into(),
                run: Rc::new(|app, _, cx| {
                    app.trigger_memory_clean(None, "快捷搜索", cx);
                }),
            },
        ];
        // Index all 8 Mem Reduct kernel memory regions for Spotlight search
        for region in wa_app::MemoryRegion::ALL {
            all.push(CommandItem {
                category: "内存",
                title: format!("{}（{}）", region.title_zh(), region.title_en()),
                subtitle: format!("{} · {}", region.risk().label_zh(), region.summary_zh()),
                run: Rc::new(|app, _, cx| {
                    app.set_page(Page::Memory, cx);
                }),
            });
        }
        if !q.is_empty() {
            // 1. All core system tweaks (excluding hidden UacProtection replaced by 4-level UAC)
            for tid in wa_app::tweak::TweakId::ALL {
                if tid == wa_app::tweak::TweakId::UacProtection {
                    continue;
                }
                let meta = tid.meta();
                let hay = format!(
                    "{} {} {} {} {} {}",
                    meta.title_zh,
                    meta.title_en,
                    meta.description_zh,
                    meta.description_en,
                    meta.option_zh[0],
                    meta.option_zh[1]
                )
                .to_lowercase();
                if hay.contains(&q) {
                    let kw = meta.title_zh.to_string();
                    all.push(CommandItem {
                        category: "调优",
                        title: meta.title_zh.into(),
                        subtitle: meta.description_zh.into(),
                        run: Rc::new(move |app, window, cx| {
                            app.set_page(Page::Tweaks, cx);
                            app.tweaks.query = kw.clone();
                            app.tw_query_input
                                .update(cx, |s, cx| s.set_value(kw.clone(), window, cx));
                        }),
                    });
                }
            }

            // 2. All extended registry tweaks
            for rule in wa_app::tweak::ext_rules::extended_catalog() {
                let mut hay = format!("{} {}", rule.title_zh, rule.summary_zh);
                for opt in &rule.options {
                    hay.push(' ');
                    hay.push_str(opt.label_zh);
                }
                if hay.to_lowercase().contains(&q) {
                    let kw = rule.title_zh.to_string();
                    all.push(CommandItem {
                        category: "调优",
                        title: rule.title_zh.into(),
                        subtitle: rule.summary_zh.into(),
                        run: Rc::new(move |app, window, cx| {
                            app.set_page(Page::Tweaks, cx);
                            app.tweaks.query = kw.clone();
                            app.tw_query_input
                                .update(cx, |s, cx| s.set_value(kw.clone(), window, cx));
                        }),
                    });
                }
            }

            // 3. All 14 system service & kernel switches
            for sw_id in wa_app::tweak::sys_actions::SysSwitchId::ALL {
                let m = sw_id.meta();
                let hay = format!(
                    "{} {} {} {} {} {}",
                    m.title_zh, m.title_en, m.summary_zh, m.summary_en, m.first_zh, m.second_zh
                )
                .to_lowercase();
                if hay.contains(&q) {
                    let kw = m.title_zh.to_string();
                    all.push(CommandItem {
                        category: "系统开关",
                        title: m.title_zh.into(),
                        subtitle: m.summary_zh.into(),
                        run: Rc::new(move |app, window, cx| {
                            app.set_page(Page::Tweaks, cx);
                            app.tweaks.query = kw.clone();
                            app.tw_query_input
                                .update(cx, |s, cx| s.set_value(kw.clone(), window, cx));
                        }),
                    });
                }
            }

            // 4. All 16 Windows Quick Tools (launch directly on click)
            for tool in wa_app::tweak::sys_actions::QUICK_TOOLS {
                let hay = format!(
                    "{} {} {} {}",
                    tool.label_zh, tool.label_en, tool.target, tool.args
                )
                .to_lowercase();
                if hay.contains(&q) {
                    let tid = tool.id;
                    all.push(CommandItem {
                        category: "快捷入口",
                        title: format!("{} ({})", tool.label_zh, tool.label_en),
                        subtitle: format!("{} {}", tool.target, tool.args).trim().to_string(),
                        run: Rc::new(move |app, _, _| {
                            match wa_app::tweak::sys_actions::launch_quick_tool(tid) {
                                Ok(m) => app.set_notice(true, m),
                                Err(e) => app.set_notice(false, e),
                            }
                        }),
                    });
                }
            }

            // 5. Edge & WebView2 management + WebView2 Online & Lite options + Maintenance actions
            for (cat, title, sub, target_page) in [
                (
                    "WebView2",
                    "在线下载微软官方版并精简安装",
                    "从微软官方源下载安装包并精简部署 WebView2",
                    Page::WebView2,
                ),
                (
                    "WebView2",
                    "检查微软最新版 WebView2",
                    "实时查询微软官方 Stable 通道最新版本号与安装包大小",
                    Page::WebView2,
                ),
                (
                    "WebView2",
                    "EdgeUpdate 处理策略",
                    "按本机状态实时停用 EdgeUpdate 服务与计划任务，或彻底删除 EdgeUpdate",
                    Page::WebView2,
                ),
                (
                    "WebView2",
                    "删除 EdgeCore 目录",
                    "本机无原版 Edge 时实时清理冗余 EdgeCore 共享目录",
                    Page::WebView2,
                ),
                (
                    "WebView2",
                    "阻止系统更新回装 Edge",
                    "实时写入 DoNotUpdateToEdgeWithChromium = 1 防止 Windows 更新重装 Edge",
                    Page::WebView2,
                ),
                (
                    "WebView2",
                    "清理崩溃报告残留 (Crashpad)",
                    "默认开启并支持一键实时清理 SystemTemp\\MsEdgeCrashpad 崩溃转储目录",
                    Page::WebView2,
                ),
                (
                    "WebView2",
                    "禁用 Edge 与 WebView2 遥测及崩溃上报",
                    "实时写入组策略关闭 MetricsReportingEnabled 与 DiagnosticData",
                    Page::WebView2,
                ),
                (
                    "WebView2",
                    "保留 WidevineCdm 版权视频解码",
                    "实时移除或在下一次在线下载时保留 DRM 加密流媒体解码组件",
                    Page::WebView2,
                ),
                (
                    "WebView2",
                    "操作前自动结束 WebView2 占用进程",
                    "下载替换前自动结束 msedgewebview2.exe 释放文件锁",
                    Page::WebView2,
                ),
                (
                    "WebView2",
                    "彻底卸载 WebView2（无残留进程与服务）",
                    "强制结束宿主进程并清除 WebView2 目录、注册表登记及无主更新服务",
                    Page::WebView2,
                ),
                (
                    "WebView2",
                    "彻底卸载 Microsoft Edge（无残留进程与服务）",
                    "卸载全通道 Edge、清理 Appx 与 EdgeUpdate 服务任务，并锁定阻止系统回装",
                    Page::WebView2,
                ),
                (
                    "电源",
                    "新建自定义电源计划",
                    "基于当前方案复制创建自定义电源计划并立即启用",
                    Page::Power,
                ),
                (
                    "电源",
                    "取消隐藏全部电源设置 / 撤销上次电源更改",
                    "在电源计划页一键展开全部隐藏项或回滚最近一次电源修改",
                    Page::Power,
                ),
                (
                    "电源",
                    "导出电源配置 / 导入电源配置",
                    "导出跨设备共享电源配置文件发送给他人，或导入他人配置并自动加载启用",
                    Page::Power,
                ),
                (
                    "备份还原",
                    "系统调优历史备份与指定项精准还原",
                    "按时间排序浏览全部系统调优与系统开关修改记录，单独还原任意一条",
                    Page::BackupRestore,
                ),
                (
                    "设置",
                    "外观主题 / 托盘与开机自启设置",
                    "切换浅色/深色主题、界面语言、关闭最小化到托盘与开机自启",
                    Page::Settings,
                ),
            ] {
                if title.to_lowercase().contains(&q) || sub.to_lowercase().contains(&q) {
                    all.push(CommandItem {
                        category: cat,
                        title: title.into(),
                        subtitle: sub.into(),
                        run: Rc::new(move |app, _, cx| {
                            app.set_page(target_page, cx);
                        }),
                    });
                }
            }

            // Hardware detail sub-tabs (9 individual per-hardware tabs searchable by any keyword)
            for (title, sub, hw_tab) in [
                (
                    "硬件概览（单框全硬件配置单）",
                    "一眼看清本机全部硬件的真实品牌、型号和参数，支持一键复制配置单",
                    pages::hardware::HardwareTab::Overview,
                ),
                (
                    "处理器详情 (CPU)",
                    "查看 CPU 核心线程、插槽、主频、外频、电压、L1/L2/L3 缓存与虚拟化支持",
                    pages::hardware::HardwareTab::Cpu,
                ),
                (
                    "主板与 BIOS 详情",
                    "查看主板品牌型号、芯片组、引导模式 UEFI、安全启动、TPM 与 BIOS 版本日期",
                    pages::hardware::HardwareTab::Board,
                ),
                (
                    "显卡详情 (GPU / 显存 / 驱动)",
                    "查看 AIB 板卡品牌、真实 64 位显存、驱动版本、VBIOS 与 PCI 硬件识别码",
                    pages::hardware::HardwareTab::Gpu,
                ),
                (
                    "显示器详情 (EDID / 尺寸 / 接口)",
                    "查看显示器品牌、面板型号、物理英寸尺寸、屏幕比例、接口类型与出厂周期",
                    pages::hardware::HardwareTab::Monitor,
                ),
                (
                    "物理内存条详情 (DDR4 / DDR5 / XMP)",
                    "查看插槽占用、内存品牌、具体料号、XMP/EXPO 运行频率、基准频率、电压与 ECC",
                    pages::hardware::HardwareTab::Memory,
                ),
                (
                    "硬盘与固态详情 (NVMe / SATA / SMART)",
                    "查看每块 SSD / HDD 品牌、型号、容量、分区表、盘符、固件版本与健康状态",
                    pages::hardware::HardwareTab::Storage,
                ),
                (
                    "网卡详情 (Wi-Fi / 以太网 / IP / MAC)",
                    "查看物理与虚拟网卡型号、速率、IPv4/IPv6、子网掩码、网关、DNS 与 MAC 地址",
                    pages::hardware::HardwareTab::Network,
                ),
                (
                    "声卡与音频设备详情",
                    "查看本机音频控制器、USB 声卡、厂商、驱动版本与硬件设备 ID",
                    pages::hardware::HardwareTab::Audio,
                ),
            ] {
                if title.to_lowercase().contains(&q) || sub.to_lowercase().contains(&q) {
                    all.push(CommandItem {
                        category: "硬件",
                        title: title.into(),
                        subtitle: sub.into(),
                        run: Rc::new(move |app, _, cx| {
                            app.set_page(Page::Hardware, cx);
                            app.hw_tab = hw_tab;
                        }),
                    });
                }
            }

            for (title, sub, sec) in [
                (
                    "Edge 自启与后台服务管理",
                    "禁用 Edge 开机自启、预加载、更新与提权服务，或卸载 Edge / WebView2",
                    pages::tweaks::TuneSection::EdgeTools,
                ),
                (
                    "Windows Defender 防护与卸载",
                    "查看 Defender 实时状态，或执行彻底卸载（不提供还原）",
                    pages::tweaks::TuneSection::Defender,
                ),
            ] {
                if title.to_lowercase().contains(&q) || sub.to_lowercase().contains(&q) {
                    all.push(CommandItem {
                        category: "调优",
                        title: title.into(),
                        subtitle: sub.into(),
                        run: Rc::new(move |app, window, cx| {
                            app.set_page(Page::Tweaks, cx);
                            app.tweaks.section = sec;
                            app.tweaks.query.clear();
                            app.tw_query_input
                                .update(cx, |s, cx| s.set_value("", window, cx));
                        }),
                    });
                }
            }

            // 6. Loaded Power Plan settings
            if let Some(ref snap) = self.power.snap {
                let mut pwr_hits = 0usize;
                for (flat_idx, st) in snap.flat_settings().into_iter().enumerate() {
                    let hay = format!("{} {} {}", st.name, st.subgroup_name, st.description)
                        .to_lowercase();
                    if hay.contains(&q) {
                        let kw = st.name.clone();
                        all.push(CommandItem {
                            category: "电源",
                            title: st.name.clone(),
                            subtitle: format!("{} · {}", st.subgroup_name, st.description),
                            run: Rc::new(move |app, window, cx| {
                                app.set_page(Page::Power, cx);
                                app.power.query = kw.clone();
                                app.pwr_query_input
                                    .update(cx, |s, cx| s.set_value(kw.clone(), window, cx));
                                app.power.selected = Some(flat_idx);
                                app.power.range_inputs_dirty = true;
                            }),
                        });
                        pwr_hits += 1;
                        if pwr_hits >= 20 {
                            break;
                        }
                    }
                }
            }

            // 7. Loaded installed programs
            if !self.m2.apps.is_empty() {
                let mut app_hits = 0usize;
                for item in &self.m2.apps {
                    let hay = format!("{} {}", item.name, item.publisher).to_lowercase();
                    if hay.contains(&q) {
                        let kw = item.name.clone();
                        all.push(CommandItem {
                            category: "程序",
                            title: item.name.clone(),
                            subtitle: item.publisher.clone(),
                            run: Rc::new(move |app, window, cx| {
                                app.set_page(Page::Uninstaller, cx);
                                app.m2.tab = M2Tab::Programs;
                                app.m2.query = kw.clone();
                                app.m2_query_input
                                    .update(cx, |s, cx| s.set_value(kw.clone(), window, cx));
                            }),
                        });
                        app_hits += 1;
                        if app_hits >= 15 {
                            break;
                        }
                    }
                }
            }

            // 8. Running processes
            let mut proc_hits = 0usize;
            for r in self.ctx.processes().rows() {
                if r.name.to_lowercase().contains(&q) || r.key.pid.to_string().contains(&q) {
                    let k = r.key;
                    all.push(CommandItem {
                        category: "进程",
                        title: format!("{} (PID {})", r.name, k.pid),
                        subtitle: r.path.clone().unwrap_or_default(),
                        run: Rc::new(move |app, _, cx| {
                            app.set_page(Page::Processes, cx);
                            app.select_process(k);
                        }),
                    });
                    proc_hits += 1;
                    if proc_hits >= 25 {
                        break;
                    }
                }
            }
            all.retain(|item| {
                item.title.to_lowercase().contains(&q)
                    || item.subtitle.to_lowercase().contains(&q)
                    || item.category.to_lowercase().contains(&q)
            });
        }
        all
    }

    fn nav_indicator_y(&self) -> f32 {
        // Compute exact vertical y of active nav item inside sidebar scrollable column
        // Quick Jump (30) + gap(3) + spacer(4) + gap(3) = 40
        let mut y = 40.0_f32;
        let groups: [(usize, &[Page]); 4] = [
            (0, &[Page::Processes, Page::Memory, Page::Rules]),
            (1, &[Page::Uninstaller, Page::SysManager, Page::WebView2]),
            (2, &[Page::Tweaks, Page::Power, Page::BackupRestore]),
            (3, &[Page::Hardware, Page::Logs, Page::Settings]),
        ];
        for (gi, pages) in groups {
            if gi > 0 {
                y += 4.0 + 3.0;
            }
            // Group header (22) + gap(3)
            y += 22.0 + 3.0;
            if !self.nav_collapsed[gi] {
                for &p in pages {
                    if p == self.page {
                        return y;
                    }
                    y += 36.0 + 3.0;
                }
            }
        }
        -1.0
    }

    fn render_titlebar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let maximized = window.is_maximized();
        let hover_bg = if p.dark {
            with_alpha(hex(0xffffff), 0.08)
        } else {
            with_alpha(hex(0x000000), 0.06)
        };
        let press_bg = if p.dark {
            with_alpha(hex(0xffffff), 0.14)
        } else {
            with_alpha(hex(0x000000), 0.11)
        };

        type CapClick = Box<dyn Fn(&mut WinAtelierApp, &mut Window, &mut Context<WinAtelierApp>)>;
        let cap_btn = |id: &'static str, glyph: Glyph, close: bool, on_click: CapClick| {
            let close_press = crate::theme::mix(p.danger, hex(0x000000), 0.16);
            div()
                .id(id)
                .w(px(36.))
                .h(px(28.))
                .rounded(px(8.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_color(p.muted)
                .hover(move |s| {
                    if close {
                        s.bg(p.danger).text_color(p.on_danger)
                    } else {
                        s.bg(hover_bg).text_color(p.fg)
                    }
                })
                .active(move |s| {
                    if close {
                        s.bg(close_press).text_color(p.on_danger)
                    } else {
                        s.bg(press_bg).text_color(p.fg)
                    }
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_click(this, window, cx);
                    cx.notify();
                }))
                .child(
                    div()
                        .font_family(icons::icon_family())
                        .text_size(px(12.5))
                        .child(glyph.code()),
                )
        };

        div()
            .w_full()
            .h(px(46.))
            .pl(px(14.))
            .pr(px(22.))
            .pt(px(2.))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div()
                    .id("wa-titlebar-drag")
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.))
                    .child(brand_mark(22.0))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_semibold()
                            .text_color(p.fg)
                            .child("WinAtelier"),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(with_alpha(p.muted, 0.6))
                            .child("/"),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(p.muted)
                            .child(self.page.title()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.))
                    .child(cap_btn(
                        "cap-min",
                        Glyph::Minimize,
                        false,
                        Box::new(|_, w, _| w.minimize_window()),
                    ))
                    .child(cap_btn(
                        "cap-max",
                        if maximized {
                            Glyph::Restore
                        } else {
                            Glyph::Maximize
                        },
                        false,
                        Box::new(|_, w, _| w.zoom_window()),
                    ))
                    .child(cap_btn(
                        "cap-close",
                        Glyph::Close,
                        true,
                        Box::new(|this, _, cx| {
                            if this.ctx.settings().close_to_tray && wa_app::tray_available() {
                                this.hidden = true;
                                wa_app::hide_main_window();
                                wa_app::trim_self_working_set();
                            } else {
                                wa_app::remove_tray_icon();
                                cx.quit();
                            }
                        }),
                    )),
            )
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let hover_bg = if p.dark {
            with_alpha(hex(0xffffff), 0.06)
        } else {
            with_alpha(hex(0x000000), 0.045)
        };
        let press_bg = if p.dark {
            with_alpha(hex(0xffffff), 0.11)
        } else {
            with_alpha(hex(0x000000), 0.085)
        };

        let cmd_btn = div()
            .id("side-quick-jump")
            .w_full()
            .h(px(30.))
            .px(px(9.))
            .rounded(px(8.))
            .bg(if p.dark {
                p.surface_2
            } else {
                with_alpha(p.fg, 0.055)
            })
            .border_1()
            .border_color(crate::theme::hairline_border(p))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.))
            .cursor_pointer()
            .hover(move |s| {
                s.bg(if p.dark {
                    p.surface_3
                } else {
                    with_alpha(p.fg, 0.09)
                })
            })
            .active(move |s| s.bg(press_bg))
            .on_click(cx.listener(|this, _, window, cx| {
                this.open_palette(window, cx);
                cx.notify();
            }))
            .child(icon(Glyph::Search, 12.5, p.muted))
            .child(
                div()
                    .flex_1()
                    .text_size(px(12.))
                    .text_color(p.muted)
                    .child(tr("快捷搜索", "Quick Jump")),
            )
            .child(
                div()
                    .px(px(5.))
                    .py(px(1.))
                    .rounded(px(4.))
                    .bg(p.surface)
                    .border_1()
                    .border_color(crate::theme::hairline_border(p))
                    .text_size(px(10.5))
                    .font_semibold()
                    .text_color(p.muted)
                    .child("Ctrl+K"),
            );

        let group_hdr = |title: &'static str, idx: usize, collapsed: bool| {
            let arrow = if collapsed { "▸" } else { "▾" };
            div()
                .id(ElementId::Name(format!("nav-grp-{idx}").into()))
                .w_full()
                .h(px(22.))
                .px(px(6.))
                .rounded(px(6.))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(5.))
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.nav_collapsed[idx] = !this.nav_collapsed[idx];
                    cx.notify();
                }))
                .child(div().text_size(px(11.)).text_color(p.muted).child(arrow))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_semibold()
                        .text_color(p.muted)
                        .child(title),
                )
        };

        let nav_item = |id: &'static str, glyph: Glyph, label: &'static str, target: Page| {
            let active = self.page == target;
            let icon_c = if active { p.accent } else { p.muted };
            let text_c = if active { p.fg } else { p.body };
            let bg = if active {
                p.accent_tint
            } else {
                with_alpha(p.surface, 0.0)
            };
            div()
                .id(id)
                .w_full()
                .h(px(36.))
                .pl(px(11.))
                .pr(px(12.))
                .rounded(px(9.))
                .bg(bg)
                .flex()
                .flex_row()
                .items_center()
                .gap(px(9.))
                .cursor_pointer()
                .when(!active, |el| {
                    el.hover(move |s| s.bg(hover_bg))
                        .active(move |s| s.bg(press_bg))
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_page(target, cx);
                    cx.notify();
                }))
                .child(div().flex_shrink_0().child(icon(glyph, 15.5, icon_c)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(13.))
                        .when(active, |el| el.font_semibold())
                        .text_color(text_c)
                        .child(label),
                )
        };

        let mut items = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(3.))
            .child(cmd_btn)
            .child(div().h(px(4.)))
            .child(group_hdr(
                tr("性能调度", "PERFORMANCE"),
                0,
                self.nav_collapsed[0],
            ));
        if !self.nav_collapsed[0] {
            items = items
                .child(nav_item(
                    "nav-proc",
                    Glyph::Process,
                    tr("进程管理", "Processes"),
                    Page::Processes,
                ))
                .child(nav_item(
                    "nav-mem",
                    Glyph::Memory,
                    tr("内存整理", "Memory Cleaner"),
                    Page::Memory,
                ))
                .child(nav_item(
                    "nav-rules",
                    Glyph::Rules,
                    tr("规则中心", "Rules"),
                    Page::Rules,
                ));
        }

        items = items.child(div().h(px(4.))).child(group_hdr(
            tr("清理与管理", "MAINTENANCE"),
            1,
            self.nav_collapsed[1],
        ));
        if !self.nav_collapsed[1] {
            items = items
                .child(nav_item(
                    "nav-m2",
                    Glyph::Uninstall,
                    tr("卸载与清理", "Uninstaller"),
                    Page::Uninstaller,
                ))
                .child(nav_item(
                    "nav-sysmgr",
                    Glyph::Startup,
                    tr("系统管理", "System Manager"),
                    Page::SysManager,
                ))
                .child(nav_item(
                    "nav-wv2",
                    Glyph::Browser,
                    tr("WebView2在线下载与精简", "WebView2 Online & Lite"),
                    Page::WebView2,
                ));
        }

        items = items.child(div().h(px(4.))).child(group_hdr(
            tr("系统调优", "TUNING"),
            2,
            self.nav_collapsed[2],
        ));
        if !self.nav_collapsed[2] {
            items = items
                .child(nav_item(
                    "nav-tweaks",
                    Glyph::Tweak,
                    tr("系统调优", "System Tuning"),
                    Page::Tweaks,
                ))
                .child(nav_item(
                    "nav-power",
                    Glyph::Power,
                    tr("电源计划", "Power Plans"),
                    Page::Power,
                ))
                .child(nav_item(
                    "nav-backup",
                    Glyph::Undo,
                    tr("备份与还原", "Backup & Restore"),
                    Page::BackupRestore,
                ));
        }

        items = items.child(div().h(px(4.))).child(group_hdr(
            tr("系统与设置", "SYSTEM"),
            3,
            self.nav_collapsed[3],
        ));
        if !self.nav_collapsed[3] {
            items = items
                .child(nav_item(
                    "nav-hw",
                    Glyph::Hardware,
                    tr("硬件概览", "Hardware"),
                    Page::Hardware,
                ))
                .child(nav_item(
                    "nav-logs",
                    Glyph::Log,
                    tr("日志", "Logs"),
                    Page::Logs,
                ))
                .child(nav_item(
                    "nav-settings",
                    Glyph::Sliders,
                    tr("设置", "Settings"),
                    Page::Settings,
                ));
        }

        card()
            .w(px(SIDEBAR_W))
            .h_full()
            .p(px(10.))
            .flex_shrink_0()
            .child(
                div()
                    .relative()
                    .size_full()
                    .overflow_y_scrollbar()
                    .child(items)
                    .child(nav_rail(self.nav_indicator_y(), p.accent)),
            )
    }

    fn render_status_bar(&self, cx: &mut Context<Self>) -> Div {
        let p = pal();
        if let Some(ref n) = self.notice {
            let tone = if n.ok { p.ok } else { p.danger };
            let bg = with_alpha(tone, if p.dark { 0.16 } else { 0.10 });
            let border = with_alpha(tone, if p.dark { 0.34 } else { 0.24 });
            let ngen = self.notice_gen;
            return div().w_full().h(px(28.)).flex().items_center().child(
                div()
                    .w_full()
                    .h(px(26.))
                    .px(px(10.))
                    .rounded_full()
                    .bg(bg)
                    .border_1()
                    .border_color(border)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(7.))
                    .child(div().w(px(6.)).h(px(6.)).rounded_full().bg(tone))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.))
                            .font_semibold()
                            .text_color(tone)
                            .truncate()
                            .child(n.text.clone()),
                    )
                    .child(
                        div()
                            .id("dismiss-notice")
                            .w(px(20.))
                            .h(px(20.))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(with_alpha(tone, 0.16)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.notice = None;
                                cx.notify();
                            }))
                            .child(icon(Glyph::Close, 9.5, tone)),
                    )
                    .with_animation(
                        ElementId::Name(format!("notice-enter-{ngen}").into()),
                        Animation::new(Duration::from_millis(160)),
                        |el, u| {
                            let e = icons::apple_ease_out(u);
                            el.opacity(0.3 + 0.7 * e).mt(px((1.0 - e) * 3.0))
                        },
                    ),
            );
        }

        let line = if i18n::is_english() {
            format!(
                "Ready · Changes record original values and verify read-back · Rollback: {} undoable",
                self.ctx.processes().active_undo_count()
            )
        } else {
            format!(
                "就绪 · 所有改动先记原值再改并读回确认 · 回滚日志：{} 条可撤销",
                self.ctx.processes().active_undo_count()
            )
        };
        div()
            .w_full()
            .h(px(26.))
            .px(px(4.))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(7.))
            .child(div().w(px(6.)).h(px(6.)).rounded_full().bg(p.ok))
            .child(
                div()
                    .flex_1()
                    .text_size(px(12.))
                    .text_color(p.muted)
                    .truncate()
                    .child(line),
            )
    }

    fn format_undo_core_mask(&self, field: wa_core::ChangeField, mask: u64) -> String {
        if mask == 0 {
            return if field == wa_core::ChangeField::CpuSets {
                tr("系统默认（不限制核心）", "System default (unrestricted)").to_string()
            } else {
                tr("无核心", "None").to_string()
            };
        }
        let cpu_count = (self.ctx.processes().cpu_count() as usize).min(64);
        let full = if cpu_count == 0 || cpu_count >= 64 {
            u64::MAX
        } else {
            (1u64 << cpu_count) - 1
        };
        let (p_mask, e_mask, is_hybrid) = self.hybrid_cpu;
        let has_smt = self.smt_mask != 0 && (self.smt_mask & full) != full;
        let cnt = mask.count_ones();

        if mask == full {
            return if i18n::is_english() {
                format!("All cores ({cnt})")
            } else {
                format!("全部核心（共 {cnt} 核）")
            };
        }
        if has_smt && mask == self.smt_mask {
            return if i18n::is_english() {
                format!("Physical cores only / No HT ({cnt})")
            } else {
                format!("仅物理核心 / 已关超线程（{cnt} 核）")
            };
        }
        if is_hybrid && p_mask != 0 && mask == p_mask {
            return if i18n::is_english() {
                format!("P-Cores only ({cnt})")
            } else {
                format!("仅大核心（{cnt} 核）")
            };
        }
        if is_hybrid && e_mask != 0 && mask == e_mask {
            return if i18n::is_english() {
                format!("E-Cores only ({cnt})")
            } else {
                format!("仅小核心（{cnt} 核）")
            };
        }

        // Format compact core ranges (e.g. "0-3, 8, 10")
        let mut ranges = Vec::new();
        let mut i = 0usize;
        while i < cpu_count {
            if (mask & (1u64 << i)) != 0 {
                let start = i;
                while i + 1 < cpu_count && (mask & (1u64 << (i + 1))) != 0 {
                    i += 1;
                }
                if i == start {
                    ranges.push(format!("{start}"));
                } else {
                    ranges.push(format!("{start}-{i}"));
                }
            }
            i += 1;
        }
        let list_str = ranges.join(", ");
        if i18n::is_english() {
            format!("Custom {cnt} cores ({list_str})")
        } else {
            format!("指定 {cnt} 核（核心 {list_str}）")
        }
    }

    fn describe_undo_value(&self, field: wa_core::ChangeField, value: u64) -> String {
        match field {
            wa_core::ChangeField::AffinityMask | wa_core::ChangeField::CpuSets => {
                self.format_undo_core_mask(field, value)
            }
            wa_core::ChangeField::EfficiencyMode => {
                if value != 0 {
                    tr("开启（省电效能模式）", "On (Efficiency Mode)").into()
                } else {
                    tr("关闭（正常模式）", "Off (Normal Mode)").into()
                }
            }
            wa_core::ChangeField::ThreadBoost => {
                if value != 0 {
                    tr("禁用临时加速", "Boost Disabled").into()
                } else {
                    tr("允许临时加速（默认）", "Boost Allowed (Default)").into()
                }
            }
            _ => ChangeRecord::describe_value(field, value),
        }
    }

    fn undo_step_action_label(field: wa_core::ChangeField) -> &'static str {
        match field {
            wa_core::ChangeField::PriorityClass => tr("修改了 CPU 优先级", "Changed CPU Priority"),
            wa_core::ChangeField::AffinityMask => {
                tr("修改了 CPU 可用核心", "Changed CPU Core Affinity")
            }
            wa_core::ChangeField::IoPriority => {
                tr("修改了磁盘读写（I/O）优先级", "Changed Disk I/O Priority")
            }
            wa_core::ChangeField::MemoryPriority => {
                tr("修改了内存保留优先级", "Changed Memory Priority")
            }
            wa_core::ChangeField::GpuPriority => {
                tr("修改了显卡（GPU）优先级", "Changed GPU Priority")
            }
            wa_core::ChangeField::EfficiencyMode => tr("切换了效能模式", "Toggled Efficiency Mode"),
            wa_core::ChangeField::ThreadBoost => tr("切换了线程临时加速", "Toggled Thread Boost"),
            wa_core::ChangeField::CpuSets => {
                tr("同步了软核心分配（CPU 核心集）", "Synced Soft CPU Sets")
            }
        }
    }

    fn render_undo_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let records = self.ctx.processes().undo_records();
        let active_count = records.iter().filter(|r| !r.undone).count();
        let undone_count = records.len().saturating_sub(active_count);

        let clear_btn = small_button(
            "undo-clear",
            tr("清理已撤销", "Clear Undone"),
            96.0,
            (undone_count > 0).then(|| {
                let entity = cx.entity();
                move |_w: &mut Window, cx: &mut App| {
                    entity.update(cx, |this, cx| {
                        match this.ctx.processes_mut().clear_undone_records() {
                            Ok(m) => this.set_notice(true, m),
                            Err(e) => this.set_notice(false, e),
                        }
                        cx.notify();
                    });
                }
            }),
        );
        let close_btn = small_button(
            "undo-close",
            tr("关闭", "Close"),
            68.0,
            Some({
                let entity = cx.entity();
                move |_w: &mut Window, cx: &mut App| {
                    entity.update(cx, |this, cx| {
                        this.undo_modal_open = false;
                        cx.notify();
                    });
                }
            }),
        );

        let body: AnyElement = if records.is_empty() {
            div()
                .w_full()
                .h(px(180.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .child(icon(Glyph::Undo, 24.0, p.muted))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .child(tr("暂无改动记录", "No change history yet")),
                )
                .into_any_element()
        } else {
            let mut list = div().w_full().flex().flex_col().gap(px(6.));
            for rec in records {
                let old_s = self.describe_undo_value(rec.field, rec.old_value);
                let new_s = self.describe_undo_value(rec.field, rec.new_value);
                let action_lbl = Self::undo_step_action_label(rec.field);
                let rid = rec.id;
                let step_badge = if i18n::is_english() {
                    format!("Step {rid}")
                } else {
                    format!("第 {rid} 步")
                };
                let summary_line = if i18n::is_english() {
                    format!("From \"{old_s}\"  →  \"{new_s}\"")
                } else {
                    format!("由「{old_s}」改为「{new_s}」")
                };
                let right: AnyElement = if rec.undone {
                    pill(tr("已撤销", "Undone"), p.muted, p.surface_2).into_any_element()
                } else {
                    small_button(
                        ElementId::Name(format!("undo-rec-{rid}").into()),
                        tr("撤销", "Undo"),
                        68.0,
                        Some({
                            let entity = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                entity.update(cx, |this, cx| {
                                    match this.ctx.processes_mut().undo_record(rid) {
                                        Ok(m) => this.set_notice(true, m),
                                        Err(e) => this.set_notice(false, e),
                                    }
                                    this.ctx.processes_mut().refresh();
                                    cx.notify();
                                });
                            }
                        }),
                    )
                };
                list = list.child(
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
                                .gap(px(5.))
                                .child(
                                    div()
                                        .w_full()
                                        .flex()
                                        .flex_row()
                                        .flex_wrap()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(pill(
                                            step_badge,
                                            if rec.undone { p.muted } else { p.accent },
                                            if rec.undone {
                                                p.surface_2
                                            } else {
                                                p.accent_tint
                                            },
                                        ))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_semibold()
                                                .text_color(if rec.undone { p.muted } else { p.fg })
                                                .child(action_lbl),
                                        )
                                        .child(div().text_size(px(12.)).text_color(p.muted).child(
                                            format!("· {} (PID {})", rec.name, rec.key.pid),
                                        )),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .whitespace_normal()
                                        .text_size(px(12.5))
                                        .text_color(if rec.undone { p.muted } else { p.body })
                                        .child(summary_line),
                                ),
                        )
                        .child(right),
                );
            }
            div()
                .w_full()
                .h(px(340.))
                .overflow_y_scrollbar()
                .pr(px(6.))
                .child(list)
                .into_any_element()
        };

        let dialog = div()
            .id("undo-modal-dialog")
            .w(px(680.))
            .max_h(px(520.))
            .p(px(20.))
            .rounded(px(16.))
            .bg(crate::theme::floating_surface(p))
            .border_1()
            .border_color(crate::theme::hairline_border(p))
            .shadow_lg()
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
                    .gap(px(8.))
                    .child(icon(Glyph::Undo, 16.0, p.accent))
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(tr("撤销历史", "Undo History")),
                    )
                    .child(pill(
                        if i18n::is_english() {
                            format!("{active_count} active")
                        } else {
                            format!("{active_count} 条可撤销")
                        },
                        p.accent,
                        p.accent_tint,
                    ))
                    .child(div().flex_1())
                    .child(clear_btn)
                    .child(close_btn),
            )
            .child(div().text_size(px(12.5)).text_color(p.muted).child(tr(
                "记录了每次改动的前后值，点击对应记录右侧的「撤销」即可单独恢复该步改动",
                "Shows every recorded change. Click Undo on any entry to revert that step alone",
            )))
            .child(body)
            .with_animation(
                "undo-sheet-enter",
                Animation::new(Duration::from_millis(180)),
                |el, u| {
                    let e = icons::apple_ease_out(u);
                    el.opacity(0.2 + 0.8 * e).mt(px((1.0 - e) * 10.0))
                },
            );

        div()
            .id("undo-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .bg(with_alpha(hex(0x000000), if p.dark { 0.48 } else { 0.26 }))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.undo_modal_open = false;
                    cx.notify();
                }),
            )
            .child(dialog)
            .into_any_element()
    }

    pub fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette_open || self.palette_opening {
            return;
        }
        // Capture blurred client-area snapshot on the background pool (~2 ms) so
        // `PrintWindow` never runs inside an active mutable GPUI `App` borrow.
        self.palette_opening = true;
        let dark = self.dark;
        let win_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let captured = cx
                .background_executor()
                .spawn(async move { wa_app::capture_blurred_backdrop(dark) })
                .await;
            let _ = cx.update_window(win_handle, |_, window, cx| {
                let _ = this.update(cx, |app, cx| {
                    app.palette_opening = false;
                    app.palette_blur_bg =
                        captured.and_then(|(w, h, rgba)| icons::rgba_to_render_image(w, h, rgba));
                    app.palette_open = true;
                    app.palette_gen = app.palette_gen.wrapping_add(1);
                    app.palette_query.clear();
                    app.palette_input.update(cx, |s, cx| {
                        s.set_value("", window, cx);
                        s.focus(window, cx);
                    });
                    cx.notify();
                });
            });
        })
        .detach();
    }

    pub fn close_palette(&mut self) {
        self.palette_open = false;
        self.palette_opening = false;
        self.palette_blur_bg = None;
    }

    fn render_command_palette(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let pgen = self.palette_gen;
        let items = self.palette_items();
        let total_hits = items.len();
        let mut list = div().w_full().flex().flex_col().gap(px(3.));
        if total_hits == 0 {
            list = list.child(
                div()
                    .w_full()
                    .py(px(28.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.))
                    .text_color(p.muted)
                    .child(tr(
                        "未找到匹配的选项、工具或进程",
                        "No matching option, tool, or process",
                    )),
            );
        } else {
            for (idx, item) in items.into_iter().take(48).enumerate() {
                let is_first = idx == 0;
                let run = item.run.clone();
                let hover_bg = if p.dark { p.surface_2 } else { hex(0xf4f4f8) };
                let title_log = item.title.clone();
                list = list.child(
                    div()
                        .id(ElementId::Name(format!("pal-item-{idx}").into()))
                        .w_full()
                        .px(px(10.))
                        .py(px(7.))
                        .rounded(px(8.))
                        .bg(if is_first {
                            with_alpha(p.accent, 0.10)
                        } else {
                            with_alpha(p.surface, 0.0)
                        })
                        .hover(move |s| s.bg(hover_bg))
                        .cursor_pointer()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(10.))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.close_palette();
                            this.ctx
                                .log_event("搜索", &format!("快捷搜索直达：{title_log}"));
                            (run)(this, window, cx);
                            cx.notify();
                        }))
                        .child(pill(item.category, p.accent, p.accent_tint))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(1.))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_semibold()
                                        .text_color(p.fg)
                                        .truncate()
                                        .child(item.title),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(p.muted)
                                        .truncate()
                                        .child(item.subtitle),
                                ),
                        ),
                );
            }
        }

        // Apple macOS Liquid Glass Spotlight dialog: dead-center modal with translucent
        // pearlescent glass gradient, specular inner rim highlight, soft elevation depth,
        // and smooth 200ms quartic ease-out arrival transition.
        let glass_bg = if p.dark {
            linear_gradient(
                162.0,
                linear_color_stop(with_alpha(hex(0x2e3038), 0.90), 0.0),
                linear_color_stop(with_alpha(hex(0x1b1c22), 0.86), 1.0),
            )
        } else {
            linear_gradient(
                162.0,
                linear_color_stop(with_alpha(hex(0xffffff), 0.92), 0.0),
                linear_color_stop(with_alpha(hex(0xf0f4fb), 0.86), 1.0),
            )
        };
        let glass_rim = if p.dark {
            with_alpha(hex(0xffffff), 0.22)
        } else {
            with_alpha(hex(0xffffff), 0.88)
        };
        let glass_shadows = vec![
            BoxShadow {
                color: with_alpha(hex(0x000000), if p.dark { 0.54 } else { 0.22 }),
                offset: point(px(0.), px(24.)),
                blur_radius: px(60.),
                spread_radius: px(-6.),
                inset: false,
            },
            BoxShadow {
                color: with_alpha(hex(0x000000), if p.dark { 0.34 } else { 0.11 }),
                offset: point(px(0.), px(6.)),
                blur_radius: px(18.),
                spread_radius: px(0.),
                inset: false,
            },
        ];

        let dialog = div()
            .id("palette-dialog")
            .w(px(640.))
            .rounded(px(20.))
            .bg(glass_bg)
            .border_1()
            .border_color(glass_rim)
            .shadow(glass_shadows)
            .overflow_hidden()
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                // Keep header background transparent over `glass_bg` (GPUI scissor clips
                // rectangularly, so an inner rectangular bg would poke past the 20px top corners).
                div()
                    .w_full()
                    .px(px(18.))
                    .py(px(14.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.))
                    .child(icon(Glyph::Search, 18.0, p.accent))
                    .child(
                        div()
                            .flex_1()
                            .child(Input::new(&self.palette_input).appearance(false)),
                    )
                    .child(pill(
                        format!("{total_hits} {}", tr("项", "hits")),
                        p.accent,
                        p.accent_tint,
                    ))
                    .child(pill("Esc", p.muted, with_alpha(p.surface_2, 0.85))),
            )
            .child(divider())
            .child(
                div()
                    .w_full()
                    .max_h(px(430.))
                    .p(px(10.))
                    .overflow_y_scrollbar()
                    .pr(px(14.))
                    .child(list),
            )
            .with_animation(
                ElementId::Name(format!("palette-dlg-{pgen}").into()),
                Animation::new(Duration::from_millis(200)),
                |el, u| {
                    let e = icons::apple_ease_out(u);
                    el.opacity(0.05 + 0.95 * e)
                        .mt(px(((1.0 - e) * 16.0).round()))
                },
            );

        let frosted_veil = if self.palette_blur_bg.is_some() {
            if p.dark {
                with_alpha(hex(0x06080e), 0.18)
            } else {
                with_alpha(hex(0x141b28), 0.08)
            }
        } else if p.dark {
            with_alpha(hex(0x080a10), 0.68)
        } else {
            with_alpha(hex(0x161f2e), 0.36)
        };

        let mut backdrop = div()
            .id("palette-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.close_palette();
                    cx.notify();
                }),
            );

        if let Some(ref blur_img) = self.palette_blur_bg {
            backdrop = backdrop.child(
                div()
                    .absolute()
                    .inset_0()
                    .child(
                        img(blur_img.clone())
                            .size_full()
                            .object_fit(ObjectFit::Fill),
                    )
                    .with_animation(
                        ElementId::Name(format!("palette-blur-{pgen}").into()),
                        Animation::new(Duration::from_millis(180)),
                        |el, u| el.opacity(icons::apple_ease_out(u)),
                    ),
            );
        }

        backdrop
            .child(div().absolute().inset_0().bg(frosted_veil).with_animation(
                ElementId::Name(format!("palette-veil-{pgen}").into()),
                Animation::new(Duration::from_millis(180)),
                |el, u| el.opacity(icons::apple_ease_out(u)),
            ))
            .child(dialog)
            .into_any_element()
    }

    fn render_context_menu(&self, menu: &ContextMenuState, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let menu_w = 238.0_f32;
        let mut est_h = 12.0_f32;
        if menu.title.is_some() {
            est_h += 28.0;
        }
        for e in &menu.entries {
            est_h += match e {
                ContextMenuEntry::Action { .. } => 30.0,
                ContextMenuEntry::Separator => 9.0,
            };
        }
        let left = menu.x.clamp(8.0, (self.win_w - menu_w - 8.0).max(8.0));
        let top = menu.y.clamp(8.0, (self.win_h - est_h - 8.0).max(8.0));

        let mut col = div().w_full().flex().flex_col().gap(px(1.));
        if let Some(ref title) = menu.title {
            col = col
                .child(
                    div()
                        .px(px(10.))
                        .py(px(5.))
                        .text_size(px(11.5))
                        .font_semibold()
                        .text_color(p.muted)
                        .truncate()
                        .child(title.clone()),
                )
                .child(divider());
        }
        for (idx, entry) in menu.entries.iter().enumerate() {
            match entry {
                ContextMenuEntry::Separator => {
                    col = col.child(div().px(px(6.)).py(px(3.)).child(divider()));
                }
                ContextMenuEntry::Action {
                    label,
                    danger,
                    action,
                } => {
                    let is_danger = *danger;
                    let fg = if is_danger { p.danger } else { p.fg };
                    let (hover_bg, hover_fg) = if is_danger {
                        (p.danger, p.on_danger)
                    } else {
                        (p.accent, p.on_accent)
                    };
                    let act = action.clone();
                    col = col.child(
                        div()
                            .id(ElementId::Name(format!("ctx-act-{idx}").into()))
                            .w_full()
                            .h(px(28.))
                            .px(px(10.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .text_size(px(12.5))
                            .font_semibold()
                            .text_color(fg)
                            .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
                            .active(move |s| s.bg(hover_bg).text_color(hover_fg).opacity(0.88))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.run_context_action(act.clone(), window, cx);
                                cx.notify();
                            }))
                            .child(label.clone()),
                    );
                }
            }
        }

        let mgen = self.menu_gen;
        let popup = div()
            .id("ctx-popup")
            .absolute()
            .left(px(left))
            .w(px(menu_w))
            .p(px(5.))
            .rounded(px(11.))
            .bg(crate::theme::floating_surface(p))
            .border_1()
            .border_color(crate::theme::hairline_border(p))
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(col)
            .with_animation(
                ElementId::Name(format!("ctx-enter-{mgen}").into()),
                Animation::new(Duration::from_millis(130)),
                move |el, u| {
                    let e = icons::apple_ease_out(u);
                    el.top(px(top - (1.0 - e) * 4.0)).opacity(0.25 + 0.75 * e)
                },
            );

        div()
            .id("ctx-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.context_menu = None;
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| {
                    this.context_menu = None;
                    cx.notify();
                }),
            )
            .child(popup)
            .into_any_element()
    }
}

impl Render for WinAtelierApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Track live client viewport size (exact drawable area, excluding OS resize borders)
        let vp = window.viewport_size();
        let bw = f32::from(vp.width).max(980.0);
        let bh = f32::from(vp.height).max(640.0);
        self.win_w = bw;
        self.win_h = bh;
        let sz = (bw.round() as u32, bh.round() as u32);
        if !window.is_maximized()
            && !wa_app::main_window_minimized()
            && sz != self.last_saved_size
            && self.pending_save_size.map(|(s, _)| s) != Some(sz)
        {
            self.pending_save_size = Some((sz, Instant::now()));
        }

        // Live follow-system OS theme synchronization
        if self.theme_mode == ThemeMode::System {
            let sys_dark = matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            );
            if sys_dark != self.dark {
                self.dark = sys_dark;
                apply_theme(sys_dark, Some(window), cx);
            }
        }

        // Synchronize live GPUI InputState buffers when background loaders populate values
        if self.page == Page::Power {
            self.sync_power_range_inputs(window, cx);
        }
        if self.tweaks.sync_inputs_needed {
            self.tweaks.sync_inputs_needed = false;
            let pref = self.tweaks.prefetch_text.clone();
            let rdp = self.tweaks.rdp_port_text.clone();
            self.tw_prefetch_input
                .update(cx, |s, cx| s.set_value(pref, window, cx));
            self.tw_rdp_input
                .update(cx, |s, cx| s.set_value(rdp, window, cx));
        }

        let p = pal();
        let titlebar = self.render_titlebar(window, cx);
        let sidebar = self.render_sidebar(cx);
        let status = self.render_status_bar(cx);

        let page_content: AnyElement = match self.page {
            Page::Processes => self.render_processes_page(window, cx).into_any_element(),
            Page::Memory => self.render_memory_page(cx),
            Page::Uninstaller => self.render_m2_page(cx).into_any_element(),
            Page::SysManager => self.render_sys_manager_page(cx).into_any_element(),
            Page::WebView2 => self.render_webview2_page(cx),
            Page::Tweaks => self.render_tweaks_page(cx).into_any_element(),
            Page::Power => self.render_power_page(cx).into_any_element(),
            Page::BackupRestore => self.render_backup_page(cx),
            Page::Rules => self.render_rules_page(cx).into_any_element(),
            Page::Hardware => self.render_hardware_page(cx).into_any_element(),
            Page::Logs => self.render_logs_page(cx).into_any_element(),
            Page::Settings => self.render_settings_page(cx).into_any_element(),
        };

        // Calm Apple fluid page settle: 180ms quartic ease-out fade + 6px vertical glide.
        // Wrap `with_animation(...)` inside a non-animated `min_w_0().overflow_hidden()` shell
        // so `AnimationElement` can never defeat Taffy flexbox width constraints on any page.
        let tgen = self.page_transition_gen;
        let anim_content = div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .w_full()
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .child(page_content)
                            .with_animation(
                                ElementId::Name(format!("page-slide-{tgen}").into()),
                                Animation::new(Duration::from_millis(180)),
                                |el, u| {
                                    let e = icons::apple_ease_out(u);
                                    el.opacity(0.35 + 0.65 * e)
                                        .pt(px(((1.0 - e) * 6.0).round()))
                                },
                            ),
                    ),
            )
            .child(status);

        let mut root = div()
            .id("wa-root")
            .track_focus(&self.focus_handle)
            .key_context("WinAtelier")
            .on_action(cx.listener(|this, _: &OpenCommandPalette, window, cx| {
                if this.palette_open {
                    this.close_palette();
                } else {
                    this.open_palette(window, cx);
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &DismissOverlays, _, cx| {
                this.close_palette();
                this.undo_modal_open = false;
                this.context_menu = None;
                this.power.open_picker = None;
                this.power.show_export_modal = false;
                this.power.pending_import = None;
                cx.notify();
            }))
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(p.bg)
            .text_color(p.fg)
            .flex()
            .flex_col()
            .child(titlebar)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .pl(px(14.))
                    .pr(px(22.))
                    .pb(px(12.))
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .gap(px(GAP))
                    .child(sidebar)
                    .child(anim_content),
            );

        if self.power.show_export_modal {
            root = root.child(self.render_power_export_modal(cx));
        }
        if self.power.pending_import.is_some() {
            root = root.child(self.render_power_import_modal(cx));
        }
        if self.undo_modal_open {
            root = root.child(self.render_undo_modal(cx));
        }
        if self.palette_open {
            root = root.child(self.render_command_palette(cx));
        }
        if let Some(ref menu) = self.context_menu {
            root = root.child(self.render_context_menu(menu, cx));
        }
        root
    }
}

fn main() {
    let debug_multi =
        cfg!(debug_assertions) && std::env::var_os("WINATELIER_ALLOW_MULTI").is_some();
    if !debug_multi && !wa_app::try_claim_gui_singleton() {
        wa_app::wake_existing_gui();
        std::process::exit(0);
    }
    let start_minimized = std::env::args()
        .skip(1)
        .any(|arg| arg == wa_app::STARTUP_ARG);
    let data_dir = AppCtx::default_data_dir();
    wa_app::install_panic_hook(&data_dir);
    let saved_settings = wa_app::AppSettings::load(&wa_app::settings_path(&data_dir));
    let init_w = saved_settings
        .window_width
        .map(|v| (v as f32).clamp(980.0, 3840.0))
        .unwrap_or(1440.0);
    let init_h = saved_settings
        .window_height
        .map(|v| (v as f32).clamp(640.0, 2160.0))
        .unwrap_or(900.0);

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            cx.bind_keys([
                KeyBinding::new("ctrl-k", OpenCommandPalette, None),
                KeyBinding::new("escape", DismissOverlays, None),
            ]);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(init_w), px(init_h)),
                    cx,
                ))),
                window_min_size: Some(size(px(980.), px(640.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("WinAtelier".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                show: !start_minimized,
                ..WindowOptions::default()
            };
            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| WinAtelierApp::new(window, cx))
            })
            .detach_and_log_err(cx);
        });
}

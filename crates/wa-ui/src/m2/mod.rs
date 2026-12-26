//! Uninstaller & System Maintenance Suite (`m2/`) — 100% parity with `crates/wa-ui/src/m2/`.
//!
//! 4 top tabs:
//! - Programs (virtualized icon list, v46-rc clickable detail card, right-click menu, Uninstall & Leftover Wizard)
//! - Cleaners (HiBit Junk + 17 real browser icons + Registry cleaner + live scan_radar + persistent backup/recycle)
//! - System Managers (Store Apps, Components, Startup, Services, Tasks, Context Menu, Updates, Browser Extensions, Backups)
//! - Tools (Hash & Signature Inspector + Multi-pass File Shredder with native file pickers)

pub mod cleaners;
pub mod managers;
pub mod programs;
pub mod tools;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, OnceLock};

use gpui_kit::component::StyledExt as _;
use gpui_kit::*;
use wa_app::m2::apps::{self, AppListMode, AppSortColumn, default_roots};
use wa_app::m2::backup::list_backups;
use wa_app::m2::cleaners::{JunkCategory, RegCategory, browser_icon_rgba};
use wa_app::m2::data::DataPaths;
use wa_app::m2::managers::{
    BrowserExtItem, ContextMenuItem, StartupEntry, WindowsUpdateItem, list_browser_extensions,
    list_context_menus, list_startup_items, list_windows_updates,
};
use wa_app::m2::tools::FileInspectResult;
use wa_app::m2::{
    ServiceStartType, ServiceState, extract_app_icon_rgba, list_services, list_store_apps,
    list_tasks,
};
use wa_core::m2::{BackupManifest, CleanupItem, InstalledApp};

use crate::i18n::tr;
use crate::icons::{rgba_to_render_image, sliding_tabs};
use crate::theme::pal;
use crate::{GAP, WinAtelierApp};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum M2Tab {
    Programs,
    Cleaners,
    Backups,
    Tools,
}

impl M2Tab {
    pub const ALL: [Self; 4] = [Self::Programs, Self::Cleaners, Self::Backups, Self::Tools];

    pub fn label(self) -> &'static str {
        match self {
            Self::Programs => tr("程序卸载", "Programs"),
            Self::Cleaners => tr("系统清理", "Cleaners"),
            Self::Backups => tr("系统管理", "Managers"),
            Self::Tools => tr("实用工具", "Tools"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanerKind {
    Junk,
    Registry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SysView {
    StoreApps,
    Components,
    Startup,
    Services,
    Tasks,
    ContextMenu,
    Updates,
    BrowserExt,
    Backups,
}

impl SysView {
    pub const ALL: [Self; 9] = [
        Self::StoreApps,
        Self::Components,
        Self::Startup,
        Self::Services,
        Self::Tasks,
        Self::ContextMenu,
        Self::Updates,
        Self::BrowserExt,
        Self::Backups,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::StoreApps => tr("商店应用", "Store Apps"),
            Self::Components => tr("程序组件", "Components"),
            Self::Startup => tr("启动项", "Startup"),
            Self::Services => tr("系统服务", "Services"),
            Self::Tasks => tr("计划任务", "Tasks"),
            Self::ContextMenu => tr("右键菜单", "Context Menu"),
            Self::Updates => tr("系统更新", "Updates"),
            Self::BrowserExt => tr("浏览器扩展", "Extensions"),
            Self::Backups => tr("清理备份", "Backups"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolSubTab {
    Inspect,
    Shred,
}

#[derive(Clone, Debug)]
pub struct StoreAppRow {
    pub display_name: String,
    pub package_full_name: String,
    pub publisher: String,
    pub version: String,
    pub install_location: String,
}

#[derive(Clone, Debug)]
pub struct ServiceRow {
    pub name: String,
    pub display_name: String,
    pub state_label: String,
    pub running: bool,
    pub start_label: String,
    pub start_type: ServiceStartType,
}

#[derive(Clone, Debug)]
pub struct TaskRow {
    pub name: String,
    pub path: String,
    pub enabled: bool,
    pub state: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WizardStep {
    Confirm,
    RunningUninstaller,
    ScanningLeftovers,
    ReviewLeftovers,
    Cleaning,
    Done,
}

pub struct WizardState {
    pub targets: Vec<InstalledApp>,
    pub step: WizardStep,
    pub quiet: bool,
    pub leftovers: Vec<CleanupItem>,
    pub log_lines: Vec<String>,
    pub summary: String,
}

pub struct M2State {
    pub tab: M2Tab,
    pub apps: Vec<InstalledApp>,
    pub hidden_keys: HashSet<String>,
    pub apps_loaded: bool,
    pub apps_loading: bool,
    pub query: String,
    pub mode: AppListMode,
    pub sort_col: AppSortColumn,
    pub sort_desc: bool,
    pub selected_key: Option<String>,
    pub checked_keys: HashSet<String>,
    pub app_scroll: UniformListScrollHandle,
    pub wizard: Option<WizardState>,

    // Cleaners
    pub cleaner_tab: CleanerKind,
    pub junk_cats: HashSet<JunkCategory>,
    pub reg_cats: HashSet<RegCategory>,
    pub cleaner_busy: bool,
    pub cleaner_cleaning: bool,
    pub cleaner_items: Vec<CleanupItem>,
    pub cleaner_warning: Option<String>,
    pub cleaner_scroll: UniformListScrollHandle,

    // System Managers
    pub sys_view: SysView,
    pub sys_query: String,
    pub sys_loading: bool,
    pub store_apps: Vec<StoreAppRow>,
    pub startup_items: Vec<StartupEntry>,
    pub services: Vec<ServiceRow>,
    pub tasks: Vec<TaskRow>,
    pub context_menus: Vec<ContextMenuItem>,
    pub updates: Vec<WindowsUpdateItem>,
    pub browser_exts: Vec<BrowserExtItem>,
    pub backups: Vec<BackupManifest>,
    pub sys_loaded: HashSet<SysView>,

    // Tools
    pub tool_tab: ToolSubTab,
    pub tool_busy: bool,
    pub inspect_path: String,
    pub inspect_result: Option<FileInspectResult>,
    pub shred_path: String,
    pub shred_passes: u8,
    pub shred_confirm: bool,
}

impl M2State {
    pub fn new() -> Self {
        let mut junk_cats = HashSet::new();
        for c in JunkCategory::WINDOWS
            .iter()
            .chain(JunkCategory::BROWSERS.iter())
        {
            if c.default_checked() {
                junk_cats.insert(*c);
            }
        }
        let mut reg_cats = HashSet::new();
        for c in RegCategory::ALL {
            if c.default_checked() {
                reg_cats.insert(c);
            }
        }
        Self {
            tab: M2Tab::Programs,
            apps: Vec::new(),
            hidden_keys: HashSet::new(),
            apps_loaded: false,
            apps_loading: false,
            query: String::new(),
            mode: AppListMode::Main,
            sort_col: AppSortColumn::Name,
            sort_desc: false,
            selected_key: None,
            checked_keys: HashSet::new(),
            app_scroll: UniformListScrollHandle::new(),
            wizard: None,
            cleaner_tab: CleanerKind::Junk,
            junk_cats,
            reg_cats,
            cleaner_busy: false,
            cleaner_cleaning: false,
            cleaner_items: Vec::new(),
            cleaner_warning: None,
            cleaner_scroll: UniformListScrollHandle::new(),
            sys_view: SysView::StoreApps,
            sys_query: String::new(),
            sys_loading: false,
            store_apps: Vec::new(),
            startup_items: Vec::new(),
            services: Vec::new(),
            tasks: Vec::new(),
            context_menus: Vec::new(),
            updates: Vec::new(),
            browser_exts: Vec::new(),
            backups: Vec::new(),
            sys_loaded: HashSet::new(),
            tool_tab: ToolSubTab::Inspect,
            tool_busy: false,
            inspect_path: std::env::var("COMSPEC")
                .unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into()),
            inspect_result: None,
            shred_path: String::new(),
            shred_passes: 3,
            shred_confirm: false,
        }
    }

    pub fn app_by_key(&self, key: &str) -> Option<&InstalledApp> {
        self.apps
            .iter()
            .find(|a| a.reg_key.eq_ignore_ascii_case(key))
    }
}

type AppIconCache = HashMap<(String, i32, u32), Option<Arc<RenderImage>>>;
type RawIconMap = HashMap<JunkCategory, Option<(u32, u32, Vec<u8>)>>;

/// Process-lifetime app icon cache (`RenderImage` with BGRA conversion).
pub fn cached_app_icon(path: &str, index: i32, size: u32) -> Option<Arc<RenderImage>> {
    if path.is_empty() {
        return None;
    }
    thread_local! {
        static APP_ICONS: RefCell<AppIconCache> = RefCell::new(HashMap::new());
    }
    let key = (path.to_ascii_lowercase(), index, size);
    APP_ICONS.with(|c| {
        let mut map = c.borrow_mut();
        if let Some(hit) = map.get(&key) {
            return hit.clone();
        }
        let img = extract_app_icon_rgba(path, index, size)
            .and_then(|(w, h, rgba)| rgba_to_render_image(w, h, rgba));
        map.insert(key, img.clone());
        img
    })
}

/// Background-warmed real browser `.exe` icons for the 17 browser cache cards.
const BROWSER_ICON_CATS: [JunkCategory; 17] = [
    JunkCategory::IeCache,
    JunkCategory::LegacyEdgeCache,
    JunkCategory::EdgeCache,
    JunkCategory::ChromeCache,
    JunkCategory::FirefoxCache,
    JunkCategory::OperaCache,
    JunkCategory::OperaGxCache,
    JunkCategory::UcCache,
    JunkCategory::YandexCache,
    JunkCategory::VivaldiCache,
    JunkCategory::BraveCache,
    JunkCategory::DragonCache,
    JunkCategory::CentBrowserCache,
    JunkCategory::Browser360Cache,
    JunkCategory::WaterfoxCache,
    JunkCategory::FloorpCache,
    JunkCategory::OtherBrowserCache,
];

fn warmed_browser_raw() -> &'static Mutex<RawIconMap> {
    static WARMED: OnceLock<Mutex<RawIconMap>> = OnceLock::new();
    WARMED.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn warm_browser_icons_async(cx: &mut Context<WinAtelierApp>) {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    cx.spawn(async move |this, cx| {
        cx.background_executor()
            .spawn(async move {
                for cat in BROWSER_ICON_CATS {
                    let rgba = browser_icon_rgba(cat);
                    let mut map = warmed_browser_raw()
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    map.insert(cat, rgba);
                }
            })
            .await;
        let _ = this.update(cx, |_, cx| cx.notify());
    })
    .detach();
}

pub fn cached_browser_icon(cat: JunkCategory) -> Option<Arc<RenderImage>> {
    thread_local! {
        static BROWSER_IMGS: RefCell<HashMap<JunkCategory, Option<Arc<RenderImage>>>> =
            RefCell::new(HashMap::new());
    }
    BROWSER_IMGS.with(|c| {
        let mut map = c.borrow_mut();
        if let Some(hit) = map.get(&cat) {
            return hit.clone();
        }
        let raw = {
            let guard = warmed_browser_raw()
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            guard.get(&cat)?.clone()
        };
        let img = raw.and_then(|(w, h, rgba)| rgba_to_render_image(w, h, rgba));
        map.insert(cat, img.clone());
        img
    })
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

impl WinAtelierApp {
    pub fn m2_load_apps(&mut self, cx: &mut Context<Self>) {
        if self.m2.apps_loading {
            return;
        }
        self.m2.apps_loading = true;
        let data_dir = self.ctx.data_dir().to_path_buf();
        cx.spawn(async move |this, cx| {
            let (apps_list, hidden) = cx
                .background_executor()
                .spawn(async move {
                    let paths = DataPaths::new(&data_dir);
                    let hidden = apps::load_hidden(&paths.hidden());
                    let cache = apps::refresh_apps(&paths, &default_roots());
                    (cache.apps, hidden)
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                let valid: std::collections::HashSet<String> =
                    apps_list.iter().map(|a| a.reg_key.clone()).collect();
                app.m2.checked_keys.retain(|k| valid.contains(k));
                app.m2.apps = apps_list;
                app.m2.hidden_keys = hidden;
                app.m2.apps_loaded = true;
                app.m2.apps_loading = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn m2_load_sys_view(&mut self, view: SysView, cx: &mut Context<Self>) {
        if view == SysView::Components {
            self.m2_load_apps(cx);
            self.m2.sys_loaded.insert(SysView::Components);
            return;
        }
        self.m2.sys_loading = true;
        let data_dir = self.ctx.data_dir().to_path_buf();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    match view {
                        SysView::StoreApps => {
                            let rows: Vec<StoreAppRow> = list_store_apps()
                                .into_iter()
                                .map(|a| StoreAppRow {
                                    display_name: a.display_name,
                                    package_full_name: a.full_name,
                                    publisher: a.publisher,
                                    version: a.version,
                                    install_location: a.root_folder.to_string_lossy().to_string(),
                                })
                                .collect();
                            SysLoadResult::StoreApps(rows)
                        }
                        SysView::Components => SysLoadResult::Components,
                        SysView::Startup => SysLoadResult::Startup(list_startup_items()),
                        SysView::Services => {
                            let rows: Vec<ServiceRow> = list_services()
                                .into_iter()
                                .map(|s| {
                                    let running = s.state == ServiceState::Running;
                                    let state_label = match s.state {
                                        ServiceState::Running => "运行中",
                                        ServiceState::Stopped => "已停止",
                                        ServiceState::StartPending => "启动中",
                                        ServiceState::StopPending => "停止中",
                                        ServiceState::Paused => "已暂停",
                                        ServiceState::PausePending => "暂停中",
                                        ServiceState::ContinuePending => "恢复中",
                                        ServiceState::Unknown(_) => "未知",
                                    }
                                    .to_string();
                                    let start_label = match s.start_type {
                                        ServiceStartType::Auto => "自动",
                                        ServiceStartType::Demand => "手动",
                                        ServiceStartType::Disabled => "禁用",
                                        ServiceStartType::Boot => "引导",
                                        ServiceStartType::System => "系统",
                                        ServiceStartType::Unknown(_) => "未知",
                                    }
                                    .to_string();
                                    ServiceRow {
                                        name: s.name,
                                        display_name: s.display_name,
                                        state_label,
                                        running,
                                        start_label,
                                        start_type: s.start_type,
                                    }
                                })
                                .collect();
                            SysLoadResult::Services(rows)
                        }
                        SysView::Tasks => {
                            let rows: Vec<TaskRow> = list_tasks()
                                .into_iter()
                                .map(|t| TaskRow {
                                    name: t.name,
                                    path: t.path,
                                    enabled: t.enabled,
                                    state: t.state.label_zh().to_string(),
                                })
                                .collect();
                            SysLoadResult::Tasks(rows)
                        }
                        SysView::ContextMenu => SysLoadResult::ContextMenu(list_context_menus()),
                        SysView::Updates => SysLoadResult::Updates(list_windows_updates()),
                        SysView::BrowserExt => SysLoadResult::BrowserExt(list_browser_extensions()),
                        SysView::Backups => {
                            let paths = DataPaths::new(&data_dir);
                            SysLoadResult::Backups(list_backups(&paths.backups()))
                        }
                    }
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                match result {
                    SysLoadResult::StoreApps(v) => app.m2.store_apps = v,
                    SysLoadResult::Components => {}
                    SysLoadResult::Startup(v) => app.m2.startup_items = v,
                    SysLoadResult::Services(v) => app.m2.services = v,
                    SysLoadResult::Tasks(v) => app.m2.tasks = v,
                    SysLoadResult::ContextMenu(v) => app.m2.context_menus = v,
                    SysLoadResult::Updates(v) => app.m2.updates = v,
                    SysLoadResult::BrowserExt(v) => app.m2.browser_exts = v,
                    SysLoadResult::Backups(v) => app.m2.backups = v,
                }
                app.m2.sys_loaded.insert(view);
                app.m2.sys_loading = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn render_m2_page(&self, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let active_idx = M2Tab::ALL
            .iter()
            .position(|&t| t == self.m2.tab)
            .unwrap_or(0);

        let top_tabs = sliding_tabs(
            "m2-top-tabs",
            M2Tab::ALL.iter().map(|t| t.label().to_string()).collect(),
            active_idx,
            32.0,
            cx.listener(|this, idx: &usize, _, cx| {
                if let Some(&tab) = M2Tab::ALL.get(*idx) {
                    this.m2.tab = tab;
                    if tab == M2Tab::Cleaners {
                        warm_browser_icons_async(cx);
                    } else if tab == M2Tab::Backups
                        && !this.m2.sys_loaded.contains(&this.m2.sys_view)
                    {
                        let v = this.m2.sys_view;
                        this.m2_load_sys_view(v, cx);
                    }
                    cx.notify();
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
                    .text_size(px(20.))
                    .font_semibold()
                    .text_color(p.fg)
                    .child(tr("卸载与系统清理", "Uninstaller & Cleaner")),
            )
            .child(top_tabs);

        let body: AnyElement = match self.m2.tab {
            M2Tab::Programs => self.render_m2_programs(cx).into_any_element(),
            M2Tab::Cleaners => self.render_m2_cleaners(cx).into_any_element(),
            M2Tab::Backups => self.render_m2_managers(cx).into_any_element(),
            M2Tab::Tools => self.render_m2_tools(cx).into_any_element(),
        };

        let mut root = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(header)
            .child(div().flex_1().min_h_0().w_full().child(body));

        if self.m2.wizard.is_some() {
            root = root.child(self.render_m2_wizard_modal(cx));
        }
        root
    }
}

enum SysLoadResult {
    StoreApps(Vec<StoreAppRow>),
    Components,
    Startup(Vec<StartupEntry>),
    Services(Vec<ServiceRow>),
    Tasks(Vec<TaskRow>),
    ContextMenu(Vec<ContextMenuItem>),
    Updates(Vec<WindowsUpdateItem>),
    BrowserExt(Vec<BrowserExtItem>),
    Backups(Vec<BackupManifest>),
}

//! wa-app — composition root.
//!
//! M1: owns the data directory convention (next to the exe: `data\`) and the
//! process feature service that the UI talks to. The UI never calls Win32.

/// M3 high-risk Defender AV module. Deliberately separate from the reversible
/// registry tweak journal; UI reaches it only through this facade.
pub use wa_feature_defender as defender;
/// M4 power plans (PowerSettingsExplorer port + custom plan creation and
/// plan locking), re-exported so the UI never depends on the feature crate.
pub use wa_feature_powersettings as power;
/// M3 (system tuning) engine, re-exported so `wa-ui` never depends on the
/// feature crate directly.
pub use wa_feature_tweak as tweak;
/// M2 (uninstaller & maintenance suite) engine, re-exported so the UI only
/// depends on `wa-app` (architecture rule: UI never calls lower layers directly).
pub use wa_feature_uninstall as m2;

use std::path::{Path, PathBuf};

use wa_core::{EngineConfig, RuleBook};
use wa_engine::ActionLog;
use wa_feature_defender::DefenderService;
use wa_feature_process::ProcessService;
use wa_feature_tweak::TweakService;

mod daemon;
mod engine;
mod logging;
mod profiles;
mod settings;
mod startup;
mod update;
pub use daemon::{
    hold_gui_singleton, spawn_show_listener, try_claim_gui_singleton, wake_existing_gui,
};
use engine::EngineHandle;
pub use logging::{APP_VERSION, install_panic_hook, log_session_event};
use profiles::ProfileFile;
pub use settings::{AppSettings, LanguageMode, SettingsError, ThemeMode, settings_path};
pub use startup::{
    STARTUP_ARG, STARTUP_SCRIPT_NAME, autostart_enabled, set_autostart, startup_script_path,
};
pub use update::{
    BAIDU_PAN_PWD, BAIDU_PAN_URL, GITHUB_RELEASES_URL, QUARK_PAN_URL, SemVer, UpdateCheckOutcome,
    UpdateRelease, check_for_updates, parse_semver,
};

pub struct AppCtx {
    data_dir: PathBuf,
    processes: ProcessService,
    settings: AppSettings,
    settings_file: PathBuf,
    rules: RuleBook,
    rules_file: PathBuf,
    config: EngineConfig,
    config_file: PathBuf,
    engine: EngineHandle,
    rules_error: Option<String>,
    config_error: Option<String>,
    tweaks: TweakService,
    defender: DefenderService,
}

/// System physical memory usage: `(load_percent, used_bytes, total_bytes)`.
pub fn system_memory_stats() -> (u32, u64, u64) {
    let m = wa_win::memory_status();
    let used = m.total_bytes.saturating_sub(m.avail_bytes);
    (m.load_percent, used, m.total_bytes)
}

pub use wa_win::memreduct::{
    CleanRisk, MemoryCleanReport, MemoryRegion, MemorySnapshot, PRESET_BALANCED, PRESET_DEEP,
    PRESET_GAMING, REDUCT_COMBINE_MEMORY_LISTS, REDUCT_MODIFIED_FILE_CACHE, REDUCT_MODIFIED_LIST,
    REDUCT_REGISTRY_CACHE, REDUCT_STANDBY_LIST, REDUCT_STANDBY_PRIORITY0_LIST,
    REDUCT_SYSTEM_FILE_CACHE, REDUCT_WORKING_SET, RegionCleanOutcome, clean_memory,
    query_memory_snapshot,
};

/// Open a native Windows file chooser dialog.
/// MUST be invoked on a background thread (never synchronously on the GPUI UI thread).
pub fn pick_file_dialog(title: &str) -> Option<String> {
    wa_win::shell::pick_file_dialog(title)
}

/// Open a native Windows file chooser dialog with custom `(label, pattern)` filters.
/// MUST be invoked on a background thread (never synchronously on the GPUI UI thread).
pub fn pick_file_dialog_filtered(title: &str, filter_pairs: &[(&str, &str)]) -> Option<String> {
    wa_win::shell::pick_file_dialog_filtered(title, filter_pairs)
}

/// Native Save dialog used by the Logs page export action.
/// MUST be invoked on a background thread (never synchronously on the GPUI UI thread).
pub fn save_file_dialog(title: &str, suggested_name: &str) -> Option<String> {
    wa_win::shell::save_file_dialog(title, suggested_name)
}

/// Native Save dialog with custom `(label, pattern)` filters and default extension.
/// MUST be invoked on a background thread (never synchronously on the GPUI UI thread).
pub fn save_file_dialog_filtered(
    title: &str,
    suggested_name: &str,
    filter_pairs: &[(&str, &str)],
    default_ext: &str,
) -> Option<String> {
    wa_win::shell::save_file_dialog_filtered(title, suggested_name, filter_pairs, default_ext)
}

/// Export previous + current session logs into `destination`.
/// Open regedit positioned at `full_key` (used by the power settings page).
pub fn open_regedit_key(full_key: &str) -> Result<(), String> {
    wa_win::shell::open_regedit_key(full_key).map_err(|e| e.to_string())
}

/// Open the classic power plan editor for `guid`.
pub fn open_powercfg_editor(guid: &str) -> Result<(), String> {
    wa_win::shell::open_powercfg_editor(guid).map_err(|e| e.to_string())
}

pub fn export_log_to(data_dir: &Path, destination: &Path) -> Result<String, String> {
    logging::export_logs(data_dir, destination)
}

pub fn local_time_string() -> String {
    wa_win::local_time_string()
}

/// Trim WinAtelier's own working set (pages out cold GPU/UI memory when
/// minimized or hidden in tray without interrupting the background engine).
pub fn trim_self_working_set() {
    wa_win::trim_self_working_set();
}

/// Capture and Gaussian-blur the current main window client area for genuine
/// Apple frosted-glass modal backdrops. Returns RGBA8 `(width, height, pixels)`.
pub fn capture_blurred_backdrop(dark: bool) -> Option<(u32, u32, Vec<u8>)> {
    wa_win::capture_blurred_backdrop(dark)
}

/// Real-time physical disk performance matching Windows Task Manager:
/// `(active_percent: 0..=100, read_bytes_per_sec, write_bytes_per_sec)`.
pub fn system_disk_stats() -> (u32, u64, u64) {
    wa_win::system_disk_perf()
}

/// Atomic JSON write (temp file + rename) shared by rules/config/config profiles.
fn write_json_atomic<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json.as_bytes()).map_err(|e| e.to_string())?;
    match std::fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(_) => {
            std::fs::write(path, json.as_bytes()).map_err(|e| e.to_string())?;
            let _ = std::fs::remove_file(&tmp);
            Ok(())
        }
    }
}

fn read_json_report<T: serde::de::DeserializeOwned + Default>(path: &Path) -> (T, Option<String>) {
    let Ok(bytes) = std::fs::read(path) else {
        return (T::default(), None);
    };
    match serde_json::from_slice(&bytes) {
        Ok(value) => (value, None),
        Err(err) => {
            // Keep the unreadable original under `<name>.json.bad` so the
            // next save cannot silently destroy a hand-edited rules/config file.
            let backup = path.with_extension("json.bad");
            if !backup.exists() {
                let _ = std::fs::write(&backup, &bytes);
            }
            let message = format!(
                "{} 解析失败（第 {} 行第 {} 列）：{err}；已将原文件备份为 {}，本次使用默认值",
                path.display(),
                err.line(),
                err.column(),
                backup.display()
            );
            (T::default(), Some(message))
        }
    }
}

#[cfg(test)]
fn read_json<T: serde::de::DeserializeOwned + Default>(path: &Path) -> T {
    read_json_report(path).0
}

impl AppCtx {
    pub fn new(data_dir: impl AsRef<Path>) -> Self {
        Self::new_inner(data_dir.as_ref(), false)
    }

    /// Daemon handoff: continue writing the GUI's current log session until
    /// the next GUI launch rotates it to `previous`.
    pub fn new_continue_session(data_dir: impl AsRef<Path>) -> Self {
        Self::new_inner(data_dir.as_ref(), true)
    }

    fn new_inner(data_dir: &Path, continue_session: bool) -> Self {
        let data_dir = data_dir.to_path_buf();
        // Power-plan lock watchdog: idempotent per process; runs in the GUI
        // (including while hidden in the tray) and in the headless daemon.
        wa_feature_powersettings::spawn_lock_watchdog(data_dir.clone());
        let processes = ProcessService::new(data_dir.join("rollback.json"));
        let settings_file = settings_path(&data_dir);
        let settings = AppSettings::load(&settings_file);
        let rules_file = data_dir.join("rules.json");
        let (mut rules, rules_error): (RuleBook, _) = read_json_report(&rules_file);
        rules.version = 1;
        let config_file = data_dir.join("config.json");
        let (mut config, config_error): (EngineConfig, _) = read_json_report(&config_file);
        config.sanitize();
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "unknown".to_string());
        let os_prod = wa_win::reg::try_read_value(
            wa_win::reg::RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "ProductName",
            wa_win::reg::RegView::View64,
        )
        .ok()
        .flatten()
        .and_then(|d| match d {
            wa_win::reg::RegData::String(s) => Some(s),
            _ => None,
        })
        .unwrap_or_else(|| "Windows".to_string());
        let os_disp = wa_win::reg::try_read_value(
            wa_win::reg::RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "DisplayVersion",
            wa_win::reg::RegView::View64,
        )
        .ok()
        .flatten()
        .and_then(|d| match d {
            wa_win::reg::RegData::String(s) => Some(s),
            _ => None,
        })
        .unwrap_or_default();
        let os_build = wa_win::reg::try_read_value(
            wa_win::reg::RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "CurrentBuildNumber",
            wa_win::reg::RegView::View64,
        )
        .ok()
        .flatten()
        .and_then(|d| match d {
            wa_win::reg::RegData::String(s) => Some(s),
            _ => None,
        })
        .unwrap_or_default();
        let os_ubr = wa_win::reg::read_u32(
            wa_win::reg::RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "UBR",
            wa_win::reg::RegView::View64,
        )
        .map(|u| format!(".{u}"))
        .unwrap_or_default();
        let os_edition = wa_win::reg::try_read_value(
            wa_win::reg::RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "EditionID",
            wa_win::reg::RegView::View64,
        )
        .ok()
        .flatten()
        .and_then(|d| match d {
            wa_win::reg::RegData::String(s) if !s.trim().is_empty() => {
                Some(format!(" [{}]", s.trim()))
            }
            _ => None,
        })
        .unwrap_or_default();
        let cpu_name = wa_win::reg::try_read_value(
            wa_win::reg::RegRoot::LocalMachine,
            r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
            "ProcessorNameString",
            wa_win::reg::RegView::View64,
        )
        .ok()
        .flatten()
        .and_then(|d| match d {
            wa_win::reg::RegData::String(s) => Some(s.trim().to_string()),
            _ => None,
        })
        .unwrap_or_else(|| "Unknown CPU".to_string());
        let mem = wa_win::memory_status();
        let ram_gb = mem.total_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
        let threads = wa_win::active_processor_count();
        let env_lines = vec![
            format!(
                "应用={} PID={} exe={} OS={}/{} 管理员={}",
                logging::APP_VERSION,
                std::process::id(),
                exe,
                std::env::consts::OS,
                std::env::consts::ARCH,
                wa_win::proc_exec::current_process_elevated()
            ),
            format!(
                "系统={} {}{} (Build {}{}) | CPU={} ({} 线程) | 内存={:.1} GB",
                os_prod, os_disp, os_edition, os_build, os_ubr, cpu_name, threads, ram_gb
            ),
            format!(
                "设置：主题={:?} 语言={:?} 关闭到托盘={} 窗口={:?}x{:?}",
                settings.theme,
                settings.language,
                settings.close_to_tray,
                settings.window_width,
                settings.window_height
            ),
            format!(
                "规则与引擎：默认规则={} 条 | 启用常驻规则={} | tick={}ms | 日志启用={} 上限={} bytes",
                rules.default_rules.len(),
                rules.has_autonomous_rules(),
                config.tick_ms,
                config.log_enabled,
                config.log_max_bytes
            ),
            format!("能效模式：{}", wa_win::efficiency_probe_summary()),
        ];
        if let Err(err) = logging::prepare_session(&data_dir, continue_session, &env_lines) {
            eprintln!("WinAtelier logging setup warning: {err}");
        }
        let engine = EngineHandle::spawn(
            logging::current_dir(&data_dir),
            config.clone(),
            rules.clone(),
        );
        let tweaks = TweakService::new(&data_dir);
        let defender = DefenderService::new(&data_dir);
        let ctx = Self {
            data_dir,
            processes,
            settings,
            settings_file,
            rules,
            rules_file,
            config,
            config_file,
            engine,
            rules_error,
            config_error,
            tweaks,
            defender,
        };
        if let Some(err) = &ctx.rules_error {
            ctx.log_event("配置诊断", &format!("rules.json：{err}"));
        }
        if let Some(err) = &ctx.config_error {
            ctx.log_event("配置诊断", &format!("config.json：{err}"));
        }
        ctx
    }

    /// `data\` next to the running exe (绿色便携: no registry, no AppData).
    pub fn default_data_dir() -> PathBuf {
        let base = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("data")
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn processes(&self) -> &ProcessService {
        &self.processes
    }

    pub fn processes_mut(&mut self) -> &mut ProcessService {
        &mut self.processes
    }

    /// Reversible Windows tuning service. All state (journal, UTF-16 `.reg`
    /// snapshots, audit log) lives beside the exe under `data\`.
    pub fn tweaks(&self) -> &TweakService {
        &self.tweaks
    }

    /// High-risk Defender service facade (temporary pause + staged removal).
    pub fn defender(&self) -> &DefenderService {
        &self.defender
    }

    pub fn settings(&self) -> &AppSettings {
        &self.settings
    }

    pub fn settings_mut(&mut self) -> &mut AppSettings {
        &mut self.settings
    }

    /// Persist the current preferences to `data\settings.json`.
    pub fn save_settings(&self) -> Result<(), SettingsError> {
        self.settings.save(&self.settings_file)
    }

    // --- rule book & engine configuration ------------------------------------

    pub fn rules(&self) -> &RuleBook {
        &self.rules
    }

    /// Mutable access for the rule editor. Call [`AppCtx::save_rules`] after
    /// editing so the change is persisted and pushed to the engine.
    pub fn rules_mut(&mut self) -> &mut RuleBook {
        &mut self.rules
    }

    pub fn rules_file(&self) -> &Path {
        &self.rules_file
    }

    pub fn save_rules(&mut self) -> Result<(), String> {
        write_json_atomic(&self.rules_file, &self.rules)?;
        self.engine.reload(&self.config, &self.rules);
        Ok(())
    }

    /// Where `导出规则` writes the shareable copy (inside `data\`, like the
    /// rest of the portable state; no registry, no dialogs).
    pub fn rules_export_path(&self) -> PathBuf {
        self.data_dir.join("rules-export.json")
    }

    /// Write the whole rule book to `data\rules-export.json` (pretty JSON,
    /// same schema as `rules.json`).
    pub fn export_rules(&self) -> Result<PathBuf, String> {
        let path = self.rules_export_path();
        write_json_atomic(&path, &self.rules)?;
        Ok(path)
    }

    /// Replace the current rule book with `data\rules-export.json` (all rule
    /// families). Returns the number of rules imported; on a malformed file
    /// nothing is changed.
    pub fn import_rules(&mut self) -> Result<usize, String> {
        let path = self.rules_export_path();
        let bytes = std::fs::read(&path).map_err(|e| {
            format!(
                "读取 {} 失败：{e}。请先把导出的 rules-export.json 放到 data 目录。",
                path.display()
            )
        })?;
        let mut book: RuleBook = serde_json::from_slice(&bytes)
            .map_err(|e| format!("规则文件格式错误（{}）：{e}", path.display()))?;
        book.version = 1;
        let count = book.total_count();
        self.rules = book;
        self.save_rules()?;
        Ok(count)
    }

    /// Parse diagnostics from the last load of `rules.json` / `config.json`
    /// (shown in the UI so a hand-edited broken file is never silently ignored).
    pub fn rules_error(&self) -> Option<&str> {
        self.rules_error.as_deref()
    }

    pub fn config_error(&self) -> Option<&str> {
        self.config_error.as_deref()
    }

    pub fn config(&self) -> &EngineConfig {
        &self.config
    }

    pub fn config_mut(&mut self) -> &mut EngineConfig {
        &mut self.config
    }

    pub fn config_file(&self) -> &Path {
        &self.config_file
    }

    pub fn save_config(&mut self) -> Result<(), String> {
        self.config.sanitize();
        write_json_atomic(&self.config_file, &self.config)?;
        self.engine.reload(&self.config, &self.rules);
        Ok(())
    }

    pub fn engine_stats(&self) -> wa_feature_process::EngineStats {
        self.engine.stats()
    }

    /// Append a line to the current session log (used by UI-initiated actions).
    pub fn log_event(&self, category: &str, message: &str) {
        if !self.config.log_enabled {
            return;
        }
        let log = ActionLog::new(
            &logging::current_dir(&self.data_dir),
            self.config.log_max_bytes,
        );
        let _ = log.append(&wa_win::local_time_string(), category, message);
    }

    /// Last `limit` lines of the current session log.
    pub fn recent_log(&self, limit: usize) -> Vec<String> {
        logging::recent_current(&self.data_dir, limit)
    }

    /// Last `limit` lines of the immediately preceding usage session.
    pub fn previous_log(&self, limit: usize) -> Vec<String> {
        logging::recent_previous(&self.data_dir, limit)
    }

    /// Cheap fingerprint `(current_bytes, previous_bytes)` for the visible
    /// Logs page to reload only when new lines were appended.
    pub fn log_sizes(&self) -> (u64, u64) {
        logging::log_sizes(&self.data_dir)
    }

    /// Export previous + current sessions into a UTF-8 BOM/CRLF text file.
    pub fn export_log_to(&self, destination: &Path) -> Result<String, String> {
        logging::export_logs(&self.data_dir, destination)
    }

    /// Ask the engine thread to trim working sets right now.
    pub fn trim_now(&self, min_ws_mb: u64) {
        self.engine.trim_now(min_ws_mb);
    }

    /// Manual timed keep-awake ("保持唤醒 N 分钟"; 0 cancels).
    pub fn keep_awake_for(&self, seconds: u64) {
        self.engine.keep_awake_for(seconds);
    }

    // --- configuration profiles ----------------------------------------------

    pub fn list_profiles(&self) -> Vec<String> {
        profiles::list_profiles(&self.data_dir)
    }

    /// Save the current config + rule book as `data\profiles\<name>.json`.
    pub fn save_profile(&mut self, name: &str) -> Result<String, String> {
        let path = profiles::profile_path(&self.data_dir, name)?;
        let clean = name.trim().to_string();
        let profile = ProfileFile {
            name: clean.clone(),
            saved_at: wa_win::local_time_string(),
            config: self.config.clone(),
            rules: self.rules.clone(),
        };
        write_json_atomic(&path, &profile)?;
        self.config.active_profile = clean.clone();
        write_json_atomic(&self.config_file, &self.config)?;
        self.engine.reload(&self.config, &self.rules);
        Ok(format!(
            "已保存配置档案「{clean}」（{} 条规则）到 {}",
            self.rules.total_count(),
            path.display()
        ))
    }

    /// Replace the live config + rules with a stored profile and notify the engine.
    pub fn apply_profile(&mut self, name: &str) -> Result<String, String> {
        let path = profiles::profile_path(&self.data_dir, name)?;
        let bytes = std::fs::read(&path).map_err(|e| format!("读取档案失败：{e}"))?;
        let mut profile: ProfileFile = serde_json::from_slice(&bytes)
            .map_err(|e| format!("档案格式错误（{}）：{e}", path.display()))?;
        profile.config.sanitize();
        profile.config.active_profile = name.trim().to_string();
        profile.rules.version = 1;
        self.config = profile.config;
        self.rules = profile.rules;
        write_json_atomic(&self.rules_file, &self.rules)?;
        write_json_atomic(&self.config_file, &self.config)?;
        self.engine.reload(&self.config, &self.rules);
        Ok(format!(
            "已应用配置档案「{}」（{} 条规则，引擎已重新加载）",
            name.trim(),
            self.rules.total_count()
        ))
    }

    pub fn delete_profile(&mut self, name: &str) -> Result<String, String> {
        let path = profiles::profile_path(&self.data_dir, name)?;
        match std::fs::remove_file(&path) {
            Ok(()) => {
                if self.config.active_profile == name.trim() {
                    self.config.active_profile = "默认".to_string();
                    let _ = write_json_atomic(&self.config_file, &self.config);
                }
                Ok(format!("已删除配置档案「{}」", name.trim()))
            }
            Err(e) => Err(format!("删除档案失败：{e}")),
        }
    }

    /// Prepare a thorough zero-residue uninstall:
    /// 1. Remove user & all-users Startup entries, Start Menu & Desktop shortcuts,
    ///    and any legacy user-profile/temp traces.
    /// 2. Remove WinAtelier-owned registry autostart / StartupApproved / app keys
    ///    and any legacy scheduled tasks (never touching other software).
    /// 3. Spawn a hidden PowerShell helper rooted in `%TEMP%` that waits for this
    ///    PID to exit cleanly, then retries deleting the exe, `data\`, and — when
    ///    inside a dedicated `WinAtelier` folder — the folder itself.
    pub fn uninstall_prepare(&self) -> Result<(), String> {
        // 1. Autostart launcher + Startup / Start Menu / Desktop shortcuts
        let _ = set_autostart(false);
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let base = PathBuf::from(&appdata);
            let _ = std::fs::remove_file(
                base.join(r"Microsoft\Windows\Start Menu\Programs\Startup\WinAtelier.lnk"),
            );
            let _ = std::fs::remove_file(
                base.join(r"Microsoft\Windows\Start Menu\Programs\WinAtelier.lnk"),
            );
            let _ = std::fs::remove_dir_all(base.join("WinAtelier"));
        }
        if let Some(progdata) = std::env::var_os("ProgramData") {
            let startup =
                PathBuf::from(progdata).join(r"Microsoft\Windows\Start Menu\Programs\Startup");
            let _ = std::fs::remove_file(startup.join("WinAtelier.vbs"));
            let _ = std::fs::remove_file(startup.join("WinAtelier.lnk"));
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let base = PathBuf::from(local);
            let _ = std::fs::remove_dir_all(base.join("Programs").join("WinAtelier"));
            let _ = std::fs::remove_dir_all(base.join("WinAtelier"));
        }
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            let _ = std::fs::remove_file(PathBuf::from(profile).join(r"Desktop\WinAtelier.lnk"));
        }
        if let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str()
                    && name.to_ascii_lowercase().starts_with("winatelier-")
                {
                    let p = entry.path();
                    if p.is_dir() {
                        let _ = std::fs::remove_dir_all(p);
                    } else {
                        let _ = std::fs::remove_file(p);
                    }
                }
            }
        }

        // 2. Registry Run / StartupApproved / WinAtelier keys (strictly WinAtelier-owned)
        for root in [
            wa_win::reg::RegRoot::CurrentUser,
            wa_win::reg::RegRoot::LocalMachine,
        ] {
            for view in [wa_win::reg::RegView::View64, wa_win::reg::RegView::View32] {
                let _ = wa_win::reg::delete_value(
                    root,
                    r"Software\Microsoft\Windows\CurrentVersion\Run",
                    "WinAtelier",
                    view,
                );
            }
            let _ = wa_win::reg::delete_key_tree(
                root,
                r"Software\WinAtelier",
                wa_win::reg::RegView::View64,
            );
        }
        for (subkey, value) in [
            (
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
                "WinAtelier.vbs",
            ),
            (
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
                "WinAtelier.lnk",
            ),
            (
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
                "WinAtelier",
            ),
        ] {
            let _ = wa_win::reg::delete_value(
                wa_win::reg::RegRoot::CurrentUser,
                subkey,
                value,
                wa_win::reg::RegView::View64,
            );
        }

        // 3. Any legacy scheduled tasks
        for task in [r"\WinAtelier", r"\WinAtelierAutoStart"] {
            let _ = wa_win::tasks::delete_task(task);
        }

        // 4. Detached PID-waiting cleanup helper (no CWD handle lock, safe for Unicode paths)
        let exe = std::env::current_exe().map_err(|e| format!("无法获取 exe 路径：{e}"))?;
        let dir = exe
            .parent()
            .ok_or_else(|| "无法获取程序目录".to_string())?
            .to_path_buf();
        let data_dir = dir.join("data");
        let build_info = dir.join("BUILD-INFO.txt");
        let dir_name = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let protected = matches!(
            dir_name.as_str(),
            "desktop"
                | "downloads"
                | "documents"
                | "users"
                | "windows"
                | "program files"
                | "program files (x86)"
                | "system32"
        );
        let is_dedicated_folder = !protected
            && dir.parent().is_some()
            && (dir_name.contains("winatelier") || dir_name.contains("windows工坊"));

        let ps_script = concat!(
            "Wait-Process -Id ([int]$env:WA_PID) -Timeout 15 -ErrorAction SilentlyContinue; ",
            "for ($i = 0; $i -lt 30; $i++) { ",
            "  if ($env:WA_DEDICATED -eq '1') { ",
            "    if (Test-Path -LiteralPath $env:WA_DIR) { Remove-Item -LiteralPath $env:WA_DIR -Recurse -Force -ErrorAction SilentlyContinue }; ",
            "    if (-not (Test-Path -LiteralPath $env:WA_DIR)) { break } ",
            "  } else { ",
            "    foreach ($p in @($env:WA_EXE, $env:WA_BUILDINFO, $env:WA_DATA)) { ",
            "      if ($p -and (Test-Path -LiteralPath $p)) { Remove-Item -LiteralPath $p -Recurse -Force -ErrorAction SilentlyContinue } ",
            "    }; ",
            "    if (-not (Test-Path -LiteralPath $env:WA_EXE) -and -not (Test-Path -LiteralPath $env:WA_DATA)) { break } ",
            "  }; ",
            "  Start-Sleep -Milliseconds 300 ",
            "}"
        );

        use std::os::windows::process::CommandExt;
        std::process::Command::new("powershell.exe")
            .current_dir(std::env::temp_dir())
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                ps_script,
            ])
            .env("WA_PID", std::process::id().to_string())
            .env("WA_EXE", &exe)
            .env("WA_DIR", &dir)
            .env("WA_DATA", &data_dir)
            .env("WA_BUILDINFO", &build_info)
            .env("WA_DEDICATED", if is_dedicated_folder { "1" } else { "0" })
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW: never flash a console on uninstall
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| format!("启动卸载清理进程失败：{e}"))?;
        Ok(())
    }

    /// Purge the standby list right now.
    pub fn purge_standby(&self) -> Result<String, String> {
        wa_win::purge_standby_list().map_err(|e| format!("清空待机列表失败：{e}"))?;
        Ok("已请求清空待机列表。".to_string())
    }

    /// Forget the engine's cached max log size after config changes.
    pub fn engine_log_max_bytes(&self) -> u64 {
        self.engine.log_max_bytes()
    }

    #[allow(dead_code)]
    fn engine_stats_handle(
        &self,
    ) -> std::sync::Arc<std::sync::Mutex<wa_feature_process::EngineStats>> {
        self.engine.wrapped_stats()
    }
}

// --- tray bridge (the UI never touches Win32 directly) ----------------------

/// Gracefully close a process's windows (off the UI thread).
pub fn close_process_gracefully(pid: u32, timeout_ms: u32) -> Result<(), String> {
    wa_win::graceful_close(pid, timeout_ms).map_err(|e| e.to_string())
}

/// True when the current user's Windows UI language is Chinese.
pub fn system_prefers_chinese() -> bool {
    wa_win::system_prefers_chinese()
}

/// Number of active processor groups on this machine (1 unless > 64 logical CPUs).
pub fn processor_group_count() -> u16 {
    wa_win::processor_group_count()
}

/// PIDs that currently own at least one visible titled top-level window.
pub fn visible_window_pids() -> std::collections::HashSet<u32> {
    wa_win::visible_window_pids()
}

/// Extract a 16×16 RGBA icon for an executable path (if available).
pub fn extract_process_icon_rgba(exe_path: &str) -> Option<(u32, u32, Vec<u8>)> {
    wa_win::extract_process_icon_rgba(exe_path)
}

/// Whether `SetProcessInformation(ProcessPowerThrottling)` is accepted here
/// (native EcoQoS, the same call Task Manager's efficiency-mode toggle makes).
/// When false, efficiency mode degrades to IDLE-priority soft throttling.
pub fn efficiency_mode_native() -> bool {
    wa_win::efficiency_mode_supported()
}

/// Probe result for the session log, e.g.
/// `EcoQoS=不可用：SetProcessInformation(ProcessPowerThrottling) 失败，错误码 1（…）`.
pub fn efficiency_probe_summary() -> String {
    wa_win::efficiency_probe_summary()
}

/// Open a folder in Explorer (used by the settings page). The folder is
/// created first so a fresh portable copy still has some place to land.
pub fn open_in_explorer(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path).map_err(|e| format!("无法创建目录：{e}"))?;
    std::process::Command::new("explorer")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("无法启动资源管理器：{e}"))
}

/// Install the WM_CLOSE guard once the main window exists and keep re-checking
/// it (iced/winit can reset the window proc during later window setup).
/// The UI calls this rather than touching Win32 itself.
pub fn install_close_guard_when_ready() {
    std::thread::spawn(|| {
        // Fast retries while winit is still creating its windows, then back
        // off to a slow 2 s re-check (winit can replace windows later). The
        // old fixed 200 ms poll ran EnumWindows five times per second forever.
        let mut delay_ms = 120u64;
        loop {
            let guarded = wa_win::ensure_close_guard();
            if guarded {
                delay_ms = 2000;
            }
            std::thread::sleep(std::time::Duration::from_millis(delay_ms));
            if delay_ms < 2000 {
                delay_ms = (delay_ms * 2).min(2000);
            }
        }
    });
}

pub fn feature_title(feature: &dyn wa_feature_api::Feature) -> &'static str {
    feature.title_zh()
}

pub fn is_high_priority(class: wa_core::PriorityClass) -> bool {
    matches!(
        class,
        wa_core::PriorityClass::High | wa_core::PriorityClass::Realtime
    )
}

// --- tray bridge (the UI never touches Win32 directly) ----------------------

pub use wa_win::TrayEvent;

/// Start the tray icon + message loop. Safe to call once at boot.
pub fn start_tray() -> bool {
    wa_win::start_tray()
}

/// Take the tray event receiver for the UI subscription (once).
pub fn take_tray_receiver() -> Option<std::sync::mpsc::Receiver<TrayEvent>> {
    wa_win::take_tray_receiver()
}

/// Hide the main window into the tray (process keeps running).
pub fn hide_main_window() -> bool {
    wa_win::hide_main_window()
}

/// Bring the main window back from the tray.
pub fn show_main_window() -> bool {
    wa_win::show_main_window()
}

/// True while the main window is visible (false when hidden in the tray).
pub fn main_window_visible() -> bool {
    wa_win::main_window_visible()
}

/// True while the main window is minimized (used to pause UI refresh ticks).
pub fn main_window_minimized() -> bool {
    wa_win::main_window_minimized()
}

/// True when the main window is completely covered by another opaque window or
/// lives on an inactive Virtual Desktop (allows zero-CPU hibernation even when
/// not minimized to tray).
pub fn main_window_occluded() -> bool {
    wa_win::main_window_occluded()
}

/// Collect a raw process snapshot on a background thread (paired with
/// `ProcessService::apply_snapshot`).
pub fn snapshot_processes_raw() -> Vec<wa_win::WinProcess> {
    wa_win::snapshot_processes()
}

/// Fast (<2ms) live CPU per-core frequencies & NVIDIA GPU telemetry for live
/// sensor updates on the Hardware Overview page.
pub use wa_win::hardware_native::{
    GpuLiveTelemetry, GpuPcieLink, probe_nvidia_live, query_cpu_live_freqs,
};

/// Remove the tray icon before a real exit.
pub fn remove_tray_icon() {
    wa_win::remove_tray_icon();
}

/// Register a hook that runs right before the close guard force-exits the GUI
/// (lets the app spawn the background daemon on every exit path).
pub fn set_exit_hook(hook: fn()) {
    wa_win::set_exit_hook(hook);
}

/// Whether the tray icon is live (closing can hide instead of exit).
pub fn tray_available() -> bool {
    wa_win::tray_running()
}

/// Logical client-area cursor `(x, y)` inside the main window (for right-click menus).
pub fn cursor_pos_in_main_window() -> Option<(f32, f32)> {
    wa_win::cursor_pos_in_main_window()
}

/// Settings toggle: closing the window hides into the tray or exits.
pub fn set_close_to_tray(enabled: bool) {
    wa_win::set_close_to_tray(enabled);
}

/// Open an external HTTP(S) URL in the user's default browser.
pub fn open_url(url: &str) -> Result<(), String> {
    wa_win::shell::open_url(url).map_err(|e| format!("无法打开浏览器链接：{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wa_core::RuleBook;

    #[test]
    fn broken_rules_json_is_backed_up_before_falling_back() {
        let dir = std::env::temp_dir().join(format!("wa-app-broken-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rules.json");
        std::fs::write(&path, b"{ not json").unwrap();
        let rules: RuleBook = read_json(&path);
        assert!(rules.default_rules.is_empty());
        let backup = dir.join("rules.json.bad");
        assert_eq!(std::fs::read(&backup).unwrap(), b"{ not json");
        // A second failure must not overwrite the preserved original.
        std::fs::write(&path, b"[1,2,3]").unwrap();
        let _: RuleBook = read_json(&path);
        assert_eq!(std::fs::read(&backup).unwrap(), b"{ not json");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rules_export_and_import_roundtrip() {
        let dir = std::env::temp_dir().join(format!("wa-app-rules-io-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut ctx = AppCtx::new(&dir);
        ctx.rules_mut().default_rules.push(wa_core::DefaultRule {
            id: 1,
            matcher: wa_core::Matcher::new("notepad.exe"),
            value: wa_core::RuleValue::Priority(wa_core::PriorityClass::BelowNormal),
            ..Default::default()
        });
        ctx.rules_mut().allowed.push("keep.exe".into());
        ctx.save_rules().unwrap();

        let export_path = ctx.export_rules().unwrap();
        assert_eq!(export_path, dir.join("rules-export.json"));
        assert!(export_path.exists());
        assert_eq!(ctx.rules().total_count(), 2);

        // Wipe the live book, then import the exported copy back.
        ctx.rules_mut().default_rules.clear();
        ctx.rules_mut().allowed.clear();
        ctx.save_rules().unwrap();
        assert_eq!(ctx.rules().total_count(), 0);

        let imported = ctx.import_rules().unwrap();
        assert_eq!(imported, 2);
        assert_eq!(ctx.rules().default_rules.len(), 1);
        assert_eq!(ctx.rules().allowed, vec!["keep.exe".to_string()]);
        // Persisted too: a fresh context sees the imported book.
        let reloaded = AppCtx::new(&dir);
        assert_eq!(reloaded.rules().total_count(), 2);

        // A malformed export file must not clobber the current rules.
        std::fs::write(&export_path, b"{ broken").unwrap();
        assert!(ctx.import_rules().is_err());
        assert_eq!(ctx.rules().total_count(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn config_profiles_roundtrip_apply_and_delete() {
        let dir = std::env::temp_dir().join(format!("wa-app-profiles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut ctx = AppCtx::new(&dir);
        ctx.rules_mut().default_rules.push(wa_core::DefaultRule {
            id: 1,
            matcher: wa_core::Matcher::new("game.exe"),
            value: wa_core::RuleValue::Priority(wa_core::PriorityClass::High),
            ..Default::default()
        });
        ctx.config_mut().probalance.enabled = true;
        ctx.save_rules().unwrap();
        ctx.save_config().unwrap();
        let saved = ctx.save_profile("游戏模式").unwrap();
        assert!(saved.contains("游戏模式"));
        assert_eq!(ctx.list_profiles(), vec!["游戏模式".to_string()]);
        assert_eq!(ctx.config().active_profile, "游戏模式");

        // Change the live state, then apply the profile back.
        ctx.rules_mut().default_rules.clear();
        ctx.config_mut().probalance.enabled = false;
        ctx.save_rules().unwrap();
        ctx.save_config().unwrap();
        ctx.apply_profile("游戏模式").unwrap();
        assert_eq!(ctx.rules().default_rules.len(), 1);
        assert!(ctx.config().probalance.enabled);
        assert_eq!(ctx.config().active_profile, "游戏模式");
        let reloaded = AppCtx::new(&dir);
        assert!(reloaded.rules().default_rules.len() == 1);
        assert!(reloaded.config().probalance.enabled);

        // Bad names are rejected; missing profile is an error.
        assert!(ctx.save_profile("bad/name").is_err());
        assert!(ctx.apply_profile("不存在").is_err());
        ctx.delete_profile("游戏模式").unwrap();
        assert!(ctx.list_profiles().is_empty());
        assert_eq!(ctx.config().active_profile, "默认");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn broken_rules_json_reports_line_and_column() {
        let dir = std::env::temp_dir().join(format!("wa-app-report-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("rules.json"), b"{\n  \"version\": 1,\n  oops\n}").unwrap();
        let ctx = AppCtx::new(&dir);
        let err = ctx.rules_error().expect("diagnostic present");
        assert!(err.contains("第 3 行"), "{err}");
        assert!(err.contains("rules.json.bad"), "{err}");
        assert_eq!(ctx.rules().total_count(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn default_data_dir_stays_beside_exe_never_in_appdata() {
        let data_dir = AppCtx::default_data_dir();
        assert_eq!(data_dir.file_name().and_then(|s| s.to_str()), Some("data"));
        let exe_dir = std::env::current_exe()
            .expect("current_exe")
            .parent()
            .expect("exe parent")
            .to_path_buf();
        assert_eq!(data_dir, exe_dir.join("data"));
        for env_key in ["APPDATA", "LOCALAPPDATA"] {
            if let Some(val) = std::env::var_os(env_key) {
                assert!(
                    !data_dir.starts_with(PathBuf::from(val)),
                    "data_dir must never live under {env_key}: {}",
                    data_dir.display()
                );
            }
        }
    }
}

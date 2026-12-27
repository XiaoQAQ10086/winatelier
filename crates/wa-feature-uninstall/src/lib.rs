//! M2 business logic: uninstaller engine (installed-app enumeration, command
//! construction/execution, leftover scanning, cleanup, backup/restore).
//!
//! Clean-room rules: no `unsafe` in this crate (all OS calls go through
//! `wa-win`), no third-party branding or data files.

pub mod apps;
pub mod backup;
pub mod clean;
pub mod cleaners;
pub mod data;
pub mod leftover;
pub mod managers;
pub mod monitor;
pub mod tools;
pub mod uninstall;

pub use wa_core::m2::*;

/// Open a folder in Explorer (used by the UI).
pub fn open_folder(path: &str) -> Result<(), String> {
    wa_win::shell::open_folder(std::path::Path::new(path)).map_err(|e| e.to_string())
}

/// Open regedit positioned at `key` (used by the UI).
pub fn open_regedit_key(key: &str) -> Result<(), String> {
    wa_win::shell::open_regedit_key(key).map_err(|e| e.to_string())
}

/// Open a URL or file in the default shell handler (used by the UI).
pub fn open_url(url: &str) -> Result<(), String> {
    wa_win::shell::open_url(url).map_err(|e| e.to_string())
}

/// Extract a square RGBA icon (`size`×`size`) from an exe/dll/ico at `index`.
pub fn extract_app_icon_rgba(path: &str, index: i32, size: u32) -> Option<(u32, u32, Vec<u8>)> {
    wa_win::extract_file_icon_rgba(path, index, size)
}

/// True when Windows System Restore (`srclient.dll`) is available on this machine.
pub fn srclient_available() -> bool {
    wa_win::restore::srclient_available()
}

/// Create a Windows System Restore point before uninstalling.
pub fn create_restore_point(description: &str) -> Result<i64, String> {
    wa_win::restore::create_restore_point(
        description,
        wa_win::restore::RestorePointType::ApplicationUninstall,
    )
    .map_err(|e| e.to_string())
}

/// List Windows System Restore points (read-only).
pub fn list_restore_points() -> Vec<wa_win::restore::RestorePointInfo> {
    wa_win::restore::list_restore_points().unwrap_or_default()
}

/// List Windows services and drivers (read-only).
pub fn list_services() -> Vec<wa_win::svc::ServiceInfo> {
    wa_win::svc::enumerate_services().unwrap_or_default()
}

pub fn start_service(name: &str) -> Result<(), String> {
    wa_win::svc::start_service(name, 10_000).map_err(|e| e.to_string())
}

pub fn stop_service(name: &str) -> Result<(), String> {
    wa_win::svc::stop_service(name, 10_000).map_err(|e| e.to_string())
}

pub fn set_service_start_type(
    name: &str,
    start_type: wa_win::svc::ServiceStartType,
) -> Result<(), String> {
    wa_win::svc::set_start_type(name, start_type).map_err(|e| e.to_string())
}

pub fn delete_service(name: &str) -> Result<(), String> {
    wa_win::svc::delete_service(name).map_err(|e| e.to_string())
}

pub use wa_win::svc::{ServiceStartType, ServiceState, service_type_label};

/// List scheduled tasks (read-only).
pub fn list_tasks() -> Vec<wa_win::tasks::ScheduledTask> {
    wa_win::tasks::enumerate_tasks().unwrap_or_default()
}

/// Enable or disable a scheduled task by its full path.
pub fn set_task_enabled(full_path: &str, enabled: bool) -> Result<(), String> {
    wa_win::tasks::set_task_enabled(full_path, enabled).map_err(|e| e.to_string())
}

/// Trigger a scheduled task immediately.
pub fn run_task(full_path: &str) -> Result<(), String> {
    wa_win::tasks::run_task(full_path).map_err(|e| e.to_string())
}

/// Permanently delete a scheduled task by its full path.
pub fn delete_task(full_path: &str) -> Result<(), String> {
    wa_win::tasks::delete_task(full_path).map_err(|e| e.to_string())
}

/// List installed Microsoft Store (Appx) packages for the current user.
pub fn list_store_apps() -> Vec<wa_win::appx::StoreApp> {
    wa_win::appx::list_store_apps().unwrap_or_default()
}

/// Remove a Windows Store (Appx) package by its PackageFullName.
pub fn remove_store_app(package_full_name: &str) -> Result<(), String> {
    wa_win::appx::remove_store_app(package_full_name).map_err(|e| e.to_string())
}

/// Reset a Windows Store (Appx) package (clears app cache/settings).
pub fn reset_store_app(package_full_name: &str) -> Result<(), String> {
    let opts = wa_win::proc_exec::RunOptions {
        show: wa_win::proc_exec::ShowMode::Hidden,
        timeout: Some(std::time::Duration::from_secs(60)),
        kill_on_timeout: true,
        ..Default::default()
    };
    let escaped = package_full_name.replace('\'', "''");
    let res = wa_win::proc_exec::spawn_and_wait(
        "powershell.exe",
        &[
            "-NoProfile".into(),
            "-NonInteractive".into(),
            "-Command".into(),
            format!("try {{ Reset-AppxPackage -Package '{escaped}' -ErrorAction Stop }} catch {{ Write-Error $_; exit 1 }}"),
        ],
        &opts,
    )
    .map_err(|e| e.to_string())?;
    if res.exit_code == Some(0) {
        Ok(())
    } else {
        Err(format!("重置商店应用失败（退出码 {:?}）", res.exit_code))
    }
}

/// Reveal a file in Windows Explorer (`/select,`).
pub fn reveal_in_explorer(path: &str) -> Result<(), String> {
    wa_win::shell::reveal_in_explorer(std::path::Path::new(path)).map_err(|e| e.to_string())
}

/// List active IPv4/IPv6 TCP connections with owning PID (read-only).
pub fn list_tcp_connections() -> Vec<wa_win::net::TcpConnection> {
    wa_win::net::tcp_connections().unwrap_or_default()
}

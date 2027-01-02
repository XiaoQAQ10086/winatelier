//! Per-user autostart without touching the registry (keeps WinAtelier
//! portable-friendly and leaves no service behind): the enabled state is a
//! standard Windows shortcut `WinAtelier.lnk` inside the current user's
//! Startup folder (`%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup`),
//! pointing directly to `winatelier.exe --minimized` with its embedded icon
//! (`winatelier.exe,0`) so Task Manager and Startup Manager display WinAtelier's
//! real app icon instead of a generic VBScript icon.

use std::path::{Path, PathBuf};

pub const STARTUP_LINK_NAME: &str = "WinAtelier.lnk";
/// Legacy VBScript launcher name from earlier builds (cleaned up on toggle/migrate).
pub const STARTUP_SCRIPT_NAME: &str = "WinAtelier.vbs";
pub const STARTUP_ARG: &str = "--minimized";

fn startup_folder() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    if appdata.is_empty() {
        return None;
    }
    Some(
        PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Startup"),
    )
}

/// Full path of the Startup-folder `.lnk` shortcut, or `None` when `APPDATA` is unset.
pub fn startup_link_path() -> Option<PathBuf> {
    startup_folder().map(|d| d.join(STARTUP_LINK_NAME))
}

/// Legacy `.vbs` launcher path (kept for backwards compatibility & cleanup).
pub fn startup_script_path() -> Option<PathBuf> {
    startup_folder().map(|d| d.join(STARTUP_SCRIPT_NAME))
}

/// True when the Startup shortcut (or legacy `.vbs` launcher) currently exists.
pub fn autostart_enabled() -> bool {
    startup_link_path().is_some_and(|p| p.exists())
        || startup_script_path().is_some_and(|p| p.exists())
}

fn clear_startup_approved(entry_name: &str) {
    let _ = wa_win::reg::delete_value(
        wa_win::reg::RegRoot::CurrentUser,
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
        entry_name,
        wa_win::reg::RegView::View64,
    );
}

fn write_shortcut(lnk_path: &Path, exe: &Path) -> Result<(), String> {
    let target = exe.to_string_lossy().to_string();
    let working_dir = exe
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let info = wa_win::shell::ShortcutInfo {
        target: target.clone(),
        arguments: STARTUP_ARG.to_string(),
        working_dir,
        description: "WinAtelier".to_string(),
        icon_path: target,
        icon_index: 0,
        show_cmd: 1,
    };
    wa_win::shell::create_shortcut(lnk_path, &info)
        .map_err(|e| format!("创建开机自启快捷方式失败：{e}"))
}

fn remove_file_if_exists(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("删除启动项失败：{e}")),
    }
}

/// Create or remove the Startup-folder `.lnk` shortcut (cleaning up any legacy
/// `WinAtelier.vbs`). Returns a short Chinese description for the settings notice.
pub fn set_autostart(enabled: bool) -> Result<String, String> {
    let lnk = startup_link_path()
        .ok_or_else(|| "找不到当前用户的启动文件夹（APPDATA 未设置）".to_string())?;
    let legacy_vbs = startup_script_path();
    if enabled {
        let exe = std::env::current_exe().map_err(|e| format!("无法定位当前程序：{e}"))?;
        if let Some(ref vbs) = legacy_vbs {
            let _ = remove_file_if_exists(vbs);
            clear_startup_approved(STARTUP_SCRIPT_NAME);
        }
        write_shortcut(&lnk, &exe)?;
        clear_startup_approved(STARTUP_LINK_NAME);
        Ok(format!("已开启开机自启：{}", lnk.display()))
    } else {
        remove_file_if_exists(&lnk)?;
        clear_startup_approved(STARTUP_LINK_NAME);
        if let Some(ref vbs) = legacy_vbs {
            let _ = remove_file_if_exists(vbs);
            clear_startup_approved(STARTUP_SCRIPT_NAME);
        }
        Ok("已关闭开机自启".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_and_remove_shortcut_roundtrip_preserves_icon_and_minimized_arg() {
        let dir = std::env::temp_dir().join(format!("wa-startup-lnk-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let lnk = dir.join("Startup").join(STARTUP_LINK_NAME);
        let exe = Path::new(r"C:\Apps\WinAtelier\winatelier.exe");

        write_shortcut(&lnk, exe).expect("create startup shortcut");
        assert!(lnk.exists());

        let got = wa_win::shell::resolve_shortcut(&lnk).expect("resolve startup shortcut");
        assert_eq!(got.arguments, STARTUP_ARG);
        assert_eq!(got.description, "WinAtelier");
        assert!(
            got.icon_path
                .eq_ignore_ascii_case(r"C:\Apps\WinAtelier\winatelier.exe"),
            "unexpected icon_path: {}",
            got.icon_path
        );
        assert_eq!(got.icon_index, 0);

        // Removing twice is fine (idempotent off switch).
        remove_file_if_exists(&lnk).unwrap();
        assert!(!lnk.exists());
        remove_file_if_exists(&lnk).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}

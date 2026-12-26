//! Per-user autostart without touching the registry (keeps WinAtelier
//! portable-friendly and leaves no service behind): the enabled state is a
//! tiny `WinAtelier.vbs` launcher inside the current user's Startup folder
//! (`%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup`). Windows runs
//! it at logon and the script starts the exe next to the current binary with
//! `--minimized`, which keeps the main window hidden in the tray.

use std::path::{Path, PathBuf};

pub const STARTUP_SCRIPT_NAME: &str = "WinAtelier.vbs";
pub const STARTUP_ARG: &str = "--minimized";

/// Full path of the Startup-folder launcher, or `None` when `APPDATA` is unset.
pub fn startup_script_path() -> Option<PathBuf> {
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
            .join("Startup")
            .join(STARTUP_SCRIPT_NAME),
    )
}

/// True when the launcher script currently exists.
pub fn autostart_enabled() -> bool {
    startup_script_path().is_some_and(|p| p.exists())
}

/// VBScript body that launches `exe` hidden-ish (window style 1 = normal, the
/// app itself starts minimized to tray because of `--minimized`).
pub fn launcher_script(exe: &Path) -> String {
    let exe = exe.to_string_lossy().replace('"', "\"\"");
    // In VBScript a literal quote inside a string is written as "" — the
    // command passed to Run is: "C:\path\winatelier.exe" --minimized
    format!(
        "' WinAtelier autostart launcher (written by Settings > 开机自动启动).\r\n\
         ' Delete this file or turn the switch off in WinAtelier to disable autostart.\r\n\
         Set shell = CreateObject(\"WScript.Shell\")\r\n\
         shell.Run \"\"\"{exe}\"\" {STARTUP_ARG}\", 1, False\r\n"
    )
}

/// Write or remove the launcher. Returns a short Chinese description of what
/// happened for the settings notice.
pub fn set_autostart(enabled: bool) -> Result<String, String> {
    let path = startup_script_path()
        .ok_or_else(|| "找不到当前用户的启动文件夹（APPDATA 未设置）".to_string())?;
    if enabled {
        let exe = std::env::current_exe().map_err(|e| format!("无法定位当前程序：{e}"))?;
        write_launcher(&path, &exe)?;
        Ok(format!("已开启开机自启：{}", path.display()))
    } else {
        remove_launcher(&path)?;
        Ok("已关闭开机自启".to_string())
    }
}

fn write_launcher(path: &Path, exe: &Path) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("无法创建启动文件夹：{e}"))?;
    }
    std::fs::write(path, launcher_script(exe)).map_err(|e| format!("写入启动脚本失败：{e}"))
}

fn remove_launcher(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("删除启动脚本失败：{e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launcher_script_quotes_path_and_passes_minimized() {
        let script = launcher_script(Path::new(r"D:\AI Work\WinAtelier\winatelier.exe"));
        assert!(script.contains(
            r#"shell.Run """D:\AI Work\WinAtelier\winatelier.exe"" --minimized", 1, False"#
        ));
        assert!(script.contains("CreateObject(\"WScript.Shell\")"));
        assert!(script.contains("\r\n"));
    }

    #[test]
    fn write_and_remove_launcher_roundtrip() {
        let dir = std::env::temp_dir().join(format!("wa-startup-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("Startup").join(STARTUP_SCRIPT_NAME);
        write_launcher(&path, Path::new(r"C:\Apps\WinAtelier\winatelier.exe")).unwrap();
        assert!(path.exists());
        let body = std::fs::read_to_string(&path).unwrap();
        assert!(body.contains(r#""C:\Apps\WinAtelier\winatelier.exe"" --minimized"#));
        // Removing twice is fine (idempotent off switch).
        remove_launcher(&path).unwrap();
        assert!(!path.exists());
        remove_launcher(&path).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn launcher_escapes_embedded_quotes() {
        let script = launcher_script(Path::new(r#"C:\odd"dir\winatelier.exe"#));
        assert!(script.contains(r#"C:\odd""dir\winatelier.exe"#));
    }
}

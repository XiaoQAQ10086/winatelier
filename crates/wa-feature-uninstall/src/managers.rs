//! HiBit-parity system managers for M2:
//! - Startup Manager (registry Run/RunOnce + Startup folders)
//! - Context Menu Manager (shell & shellex handlers)
//! - Windows Updates Manager (installed KB hotfixes via Get-HotFix + wusa)
//! - Browser Extensions Manager (Edge, Chrome, Brave, Vivaldi, Opera, Firefox)

use std::path::{Path, PathBuf};
use std::time::Duration;

use wa_win::fs::expand_env;
use wa_win::proc_exec::{RunOptions, ShowMode, spawn_and_wait};
use wa_win::reg::{RegKey, RegRoot, RegView, full_key_path};
use wa_win::shell::resolve_shortcut;

use crate::clean::protect_registry_reason;

// --- Startup Manager ---------------------------------------------------------

#[derive(Clone, Debug)]
pub struct StartupEntry {
    pub name: String,
    pub command: String,
    pub location: String,
    /// Full registry key path when registry-backed (`HKCU\...` or `HKLM\...`).
    pub reg_key: Option<String>,
    /// Value name inside `reg_key`, or `.lnk` file path when folder-backed.
    pub value_or_file: String,
    pub is_folder: bool,
}

pub fn list_startup_items() -> Vec<StartupEntry> {
    let mut out = Vec::new();
    let reg_sources = [
        (
            RegRoot::CurrentUser,
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            RegView::Native,
            "HKCU Run",
        ),
        (
            RegRoot::CurrentUser,
            r"Software\Microsoft\Windows\CurrentVersion\RunOnce",
            RegView::Native,
            "HKCU RunOnce",
        ),
        (
            RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
            RegView::View64,
            "HKLM Run (64位)",
        ),
        (
            RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
            RegView::View32,
            "HKLM Run (32位)",
        ),
        (
            RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce",
            RegView::View64,
            "HKLM RunOnce",
        ),
    ];

    for (root, sub, view, loc) in reg_sources {
        let Ok(key) = RegKey::open_read(root, sub, view) else {
            continue;
        };
        let Ok(vals) = key.enum_values() else {
            continue;
        };
        let full = full_key_path(root, sub);
        for v in vals {
            let cmd = v.data.as_str().unwrap_or_default().to_string();
            if v.name.is_empty() && cmd.is_empty() {
                continue;
            }
            out.push(StartupEntry {
                name: v.name.clone(),
                command: cmd,
                location: loc.to_string(),
                reg_key: Some(full.clone()),
                value_or_file: v.name,
                is_folder: false,
            });
        }
    }

    let folder_sources = [
        (
            "%APPDATA%\\Microsoft\\Windows\\Start Menu\\Programs\\Startup",
            "当前用户启动文件夹",
        ),
        (
            "%PROGRAMDATA%\\Microsoft\\Windows\\Start Menu\\Programs\\Startup",
            "所有用户启动文件夹",
        ),
    ];
    for (raw, loc) in folder_sources {
        let dir = PathBuf::from(expand_env(raw));
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for ent in rd.flatten() {
            let p = ent.path();
            if !p.is_file() {
                continue;
            }
            let name = p
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            if name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let cmd = if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
                resolve_shortcut(&p)
                    .map(|info| {
                        if info.arguments.is_empty() {
                            info.target
                        } else {
                            format!("{} {}", info.target, info.arguments)
                        }
                    })
                    .unwrap_or_else(|_| p.to_string_lossy().to_string())
            } else {
                p.to_string_lossy().to_string()
            };
            out.push(StartupEntry {
                name,
                command: cmd,
                location: loc.to_string(),
                reg_key: None,
                value_or_file: p.to_string_lossy().to_string(),
                is_folder: true,
            });
        }
    }

    out.sort_by_key(|e| e.name.to_lowercase());
    out
}

pub fn delete_startup_item(entry: &StartupEntry) -> Result<(), String> {
    if entry.is_folder {
        std::fs::remove_file(&entry.value_or_file).map_err(|e| format!("删除启动项文件失败：{e}"))
    } else if let Some(ref full_key) = entry.reg_key {
        let (root, sub) = wa_win::reg::split_full_key(full_key)
            .ok_or_else(|| "无法解析注册表路径".to_string())?;
        let view = if entry.location.contains("32位") {
            RegView::View32
        } else {
            RegView::Native
        };
        wa_win::reg::delete_value(root, &sub, &entry.value_or_file, view)
            .map_err(|e| format!("删除启动项值失败：{e}"))
    } else {
        Err("无效的启动项记录".into())
    }
}

// --- Context Menu Manager ----------------------------------------------------

#[derive(Clone, Debug)]
pub struct ContextMenuItem {
    pub name: String,
    pub scope: String,
    pub kind: String,
    pub command: String,
    pub reg_key: String,
}

pub fn list_context_menus() -> Vec<ContextMenuItem> {
    let mut out = Vec::new();
    let scopes = [
        ("*", "所有文件"),
        ("AllFilesystemObjects", "所有文件系统对象"),
        ("Directory", "文件夹"),
        (r"Directory\Background", "文件夹背景"),
        ("DesktopBackground", "桌面背景"),
        ("Drive", "驱动器"),
        ("lnkfile", "快捷方式"),
    ];

    for (root, prefix) in [
        (RegRoot::ClassesRoot, ""),
        (RegRoot::CurrentUser, r"Software\Classes\"),
    ] {
        for (scope_key, scope_lbl) in scopes {
            // 1. Static shell verbs
            let shell_sub = format!("{prefix}{scope_key}\\shell");
            if let Ok(parent) = RegKey::open_read(root, &shell_sub, RegView::Native)
                && let Ok(verbs) = parent.enum_subkeys()
            {
                for verb in verbs.into_iter().take(60) {
                    let verb_sub = format!("{shell_sub}\\{verb}");
                    let cmd_sub = format!("{verb_sub}\\command");
                    let cmd = RegKey::open_read(root, &cmd_sub, RegView::Native)
                        .ok()
                        .and_then(|k| k.get_string(""))
                        .unwrap_or_default();
                    let label = RegKey::open_read(root, &verb_sub, RegView::Native)
                        .ok()
                        .and_then(|k| k.get_string("MUIVerb").or_else(|| k.get_string("")))
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| verb.clone());
                    out.push(ContextMenuItem {
                        name: label,
                        scope: scope_lbl.to_string(),
                        kind: "Shell 命令".into(),
                        command: cmd,
                        reg_key: full_key_path(root, &verb_sub),
                    });
                }
            }
            // 2. ShellEx ContextMenuHandlers
            let ex_sub = format!("{prefix}{scope_key}\\shellex\\ContextMenuHandlers");
            if let Ok(parent) = RegKey::open_read(root, &ex_sub, RegView::Native)
                && let Ok(handlers) = parent.enum_subkeys()
            {
                for h in handlers.into_iter().take(60) {
                    let h_sub = format!("{ex_sub}\\{h}");
                    let clsid = RegKey::open_read(root, &h_sub, RegView::Native)
                        .ok()
                        .and_then(|k| k.get_string(""))
                        .unwrap_or_default();
                    out.push(ContextMenuItem {
                        name: h,
                        scope: scope_lbl.to_string(),
                        kind: "ShellEx 扩展".into(),
                        command: clsid,
                        reg_key: full_key_path(root, &h_sub),
                    });
                }
            }
        }
    }

    // Deduplicate by reg_key
    let mut seen = std::collections::HashSet::new();
    out.retain(|item| seen.insert(item.reg_key.to_lowercase()));
    out.sort_by(|a, b| {
        a.scope
            .cmp(&b.scope)
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out
}

pub fn delete_context_menu(reg_key: &str) -> Result<(), String> {
    if let Some(reason) = protect_registry_reason(reg_key) {
        return Err(format!("受安全保护禁止删除：{reason}"));
    }
    let (root, sub) =
        wa_win::reg::split_full_key(reg_key).ok_or_else(|| "无法解析注册表键".to_string())?;
    wa_win::reg::delete_key_tree(root, &sub, RegView::Native)
        .map_err(|e| format!("删除右键菜单项失败：{e}"))
}

// --- Windows Updates Manager -------------------------------------------------

#[derive(Clone, Debug)]
pub struct WindowsUpdateItem {
    pub kb_id: String,
    pub description: String,
    pub installed_on: String,
    pub installed_by: String,
}

pub fn list_windows_updates() -> Vec<WindowsUpdateItem> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let script = "Get-HotFix | ForEach-Object { \"$($_.HotFixID)`t$($_.Description)`t$($_.InstalledOn)`t$($_.InstalledBy)\" }";
    let Ok(output) = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return Vec::new();
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut out = Vec::new();
    for line in stdout.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        let kb = parts.first().copied().unwrap_or("").trim();
        if !kb.to_ascii_uppercase().starts_with("KB") {
            continue;
        }
        out.push(WindowsUpdateItem {
            kb_id: kb.to_string(),
            description: parts.get(1).copied().unwrap_or("").trim().to_string(),
            installed_on: parts.get(2).copied().unwrap_or("").trim().to_string(),
            installed_by: parts.get(3).copied().unwrap_or("").trim().to_string(),
        });
    }
    out
}

pub fn uninstall_windows_update(kb_id: &str) -> Result<(), String> {
    let digits: String = kb_id.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return Err("无效的 KB 编号".into());
    }
    let opts = RunOptions {
        show: ShowMode::Normal,
        timeout: Some(Duration::from_secs(120)),
        kill_on_timeout: false,
        ..Default::default()
    };
    let res = spawn_and_wait(
        "wusa.exe",
        &[
            "/uninstall".into(),
            format!("/kb:{digits}"),
            "/norestart".into(),
        ],
        &opts,
    )
    .map_err(|e| format!("启动 wusa.exe 失败：{e}"))?;
    match res.exit_code {
        Some(0) | Some(3010) => Ok(()),
        Some(1223) => Err("用户取消了更新卸载".into()),
        Some(code) => Err(format!("wusa 退出码 {code}")),
        None => Err("卸载更新超时".into()),
    }
}

// --- Browser Extensions Manager ----------------------------------------------

#[derive(Clone, Debug)]
pub struct BrowserExtItem {
    pub browser: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub path: PathBuf,
}

fn read_manifest_field(json: &serde_json::Value, key: &str, ver_dir: &Path) -> String {
    let raw = json
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim();
    if let Some(msg_key) = raw
        .strip_prefix("__MSG_")
        .and_then(|s| s.strip_suffix("__"))
    {
        for locale in ["zh_CN", "zh", "en", "en_US"] {
            let p = ver_dir.join("_locales").join(locale).join("messages.json");
            if let Ok(bytes) = std::fs::read(&p)
                && let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes)
                && let Some(msg) = v
                    .get(msg_key)
                    .or_else(|| v.get(msg_key.to_lowercase()))
                    .and_then(|o| o.get("message"))
                    .and_then(|m| m.as_str())
            {
                return msg.to_string();
            }
        }
    }
    raw.to_string()
}

pub fn list_browser_extensions() -> Vec<BrowserExtItem> {
    let mut out = Vec::new();
    let chromium_roots = [
        ("Microsoft Edge", r"%LOCALAPPDATA%\Microsoft\Edge\User Data"),
        ("Google Chrome", r"%LOCALAPPDATA%\Google\Chrome\User Data"),
        (
            "Brave",
            r"%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data",
        ),
        ("Vivaldi", r"%LOCALAPPDATA%\Vivaldi\User Data"),
        ("Opera", r"%APPDATA%\Opera Software\Opera Stable"),
    ];

    for (browser, raw_root) in chromium_roots {
        let root = PathBuf::from(expand_env(raw_root));
        if !root.is_dir() {
            continue;
        }
        let mut profiles = vec![root.join("Default"), root.clone()];
        if let Ok(rd) = std::fs::read_dir(&root) {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.is_dir()
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("Profile "))
                {
                    profiles.push(p);
                }
            }
        }
        for prof in profiles {
            let ext_dir = prof.join("Extensions");
            let Ok(rd) = std::fs::read_dir(&ext_dir) else {
                continue;
            };
            for ext_ent in rd.flatten() {
                let id_dir = ext_ent.path();
                if !id_dir.is_dir() {
                    continue;
                }
                let id = id_dir
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                if id == "Temp" {
                    continue;
                }
                let Ok(ver_rd) = std::fs::read_dir(&id_dir) else {
                    continue;
                };
                let mut ver_dirs: Vec<PathBuf> = ver_rd
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_dir())
                    .collect();
                ver_dirs.sort();
                let Some(ver_dir) = ver_dirs.pop() else {
                    continue;
                };
                let manifest = ver_dir.join("manifest.json");
                let Ok(bytes) = std::fs::read(&manifest) else {
                    continue;
                };
                let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
                    continue;
                };
                let mut name = read_manifest_field(&json, "name", &ver_dir);
                if name.is_empty() || name.starts_with("__MSG_") {
                    name = id.clone();
                }
                let version = json
                    .get("version")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let desc = read_manifest_field(&json, "description", &ver_dir);
                out.push(BrowserExtItem {
                    browser: browser.to_string(),
                    id,
                    name,
                    version,
                    description: desc,
                    path: id_dir,
                });
            }
        }
    }

    // Firefox profiles
    let ff_profiles = PathBuf::from(expand_env(r"%APPDATA%\Mozilla\Firefox\Profiles"));
    if let Ok(rd) = std::fs::read_dir(&ff_profiles) {
        for ent in rd.flatten() {
            let p = ent.path();
            let ext_json = p.join("extensions.json");
            let Ok(bytes) = std::fs::read(&ext_json) else {
                continue;
            };
            let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
                continue;
            };
            let Some(addons) = json.get("addons").and_then(|v| v.as_array()) else {
                continue;
            };
            for a in addons {
                let loc = a.get("location").and_then(|v| v.as_str()).unwrap_or("");
                if loc == "app-builtin" || loc == "app-system-defaults" {
                    continue;
                }
                let id = a
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let name = a
                    .get("defaultLocale")
                    .and_then(|l| l.get("name"))
                    .and_then(|v| v.as_str())
                    .unwrap_or(&id)
                    .to_string();
                let version = a
                    .get("version")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let desc = a
                    .get("defaultLocale")
                    .and_then(|l| l.get("description"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let Some(path) = a
                    .get("path")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(PathBuf::from)
                else {
                    continue;
                };
                if path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.eq_ignore_ascii_case("extensions"))
                {
                    continue;
                }
                out.push(BrowserExtItem {
                    browser: "Mozilla Firefox".into(),
                    id,
                    name,
                    version,
                    description: desc,
                    path,
                });
            }
        }
    }

    out.sort_by(|a, b| {
        a.browser
            .cmp(&b.browser)
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out
}

pub fn remove_browser_extension(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err("扩展路径不存在".into());
    }
    if path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("extensions"))
    {
        return Err("拒绝删除整个浏览器 Extensions 根目录".into());
    }
    if path.is_dir() {
        std::fs::remove_dir_all(path).map_err(|e| format!("删除扩展目录失败：{e}"))
    } else {
        std::fs::remove_file(path).map_err(|e| format!("删除扩展文件失败：{e}"))
    }
}

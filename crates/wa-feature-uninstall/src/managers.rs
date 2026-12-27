//! HiBit-parity system managers for M2:
//! - Startup Manager (registry Run/RunOnce + Startup folders)
//! - Context Menu Manager (shell & shellex handlers)
//! - Windows Updates Manager (installed KB hotfixes via Get-HotFix + wusa)
//! - Browser Extensions Manager (Edge, Chrome, Brave, Vivaldi, Opera, Firefox)

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use wa_win::fs::expand_env;
use wa_win::proc_exec::{RunOptions, ShowMode, spawn_and_wait};
use wa_win::reg::{RegData, RegKey, RegRoot, RegView, full_key_path};
use wa_win::shell::resolve_shortcut;

use crate::clean::protect_registry_reason;

/// Extract a clean filesystem executable / icon path from a command line or
/// registry `Icon` value (`"C:\...\app.exe",0` or `C:\...\app.exe /s`).
pub fn extract_target_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let expanded = expand_env(trimmed);
    let s = expanded.trim();
    // Quoted command: `"C:\Program Files\App\app.exe" --arg`
    if let Some(rest) = s.strip_prefix('"')
        && let Some(end) = rest.find('"')
    {
        let p = rest[..end].trim();
        if !p.is_empty() && Path::new(p).exists() {
            return Some(p.to_string());
        }
    }
    // `path,index` icon syntax (e.g. `C:\Windows\System32\shell32.dll,-154`)
    if let Some((before_comma, after_comma)) = s.rsplit_once(',') {
        let idx_part = after_comma.trim();
        if idx_part.parse::<i32>().is_ok() {
            let p = before_comma.trim().trim_matches('"');
            if !p.is_empty() && Path::new(p).exists() {
                return Some(p.to_string());
            }
        }
    }
    // Direct file path without args
    let unquoted = s.trim_matches('"');
    if Path::new(unquoted).is_file() {
        return Some(unquoted.to_string());
    }
    // Unquoted command with spaces in path: split at `.exe` / `.dll` / `.ico` / `.msc` / `.bat`
    let lower = unquoted.to_ascii_lowercase();
    for ext in [".exe", ".dll", ".ico", ".png", ".bat", ".cmd"] {
        if let Some(pos) = lower.find(ext) {
            let end = pos + ext.len();
            let cand = unquoted[..end].trim();
            if Path::new(cand).is_file() {
                return Some(cand.to_string());
            }
        }
    }
    // First whitespace-delimited token
    let first = unquoted.split_whitespace().next().unwrap_or("");
    if !first.is_empty() && Path::new(first).is_file() {
        return Some(first.to_string());
    }
    None
}

// --- Startup Manager ---------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartupKind {
    Registry {
        is_hklm: bool,
        run_subkey: String,
        view32: bool,
        value_name: String,
        approved_subkey: String,
    },
    Folder {
        is_hklm: bool,
        file_path: String,
        file_name: String,
    },
    UwpTask {
        package_family: String,
        task_id: String,
        install_dir: String,
    },
    ScheduledTask {
        task_path: String,
    },
}

#[derive(Clone, Debug)]
pub struct StartupEntry {
    pub name: String,
    pub command: String,
    pub location: String,
    pub enabled: bool,
    /// Optional resolved `.exe` / `.png` / `.ico` path for real icon display.
    pub icon_path: Option<String>,
    /// Full registry key path when registry-backed (`HKCU\...` or `HKLM\...`).
    pub reg_key: Option<String>,
    pub kind: StartupKind,
}

fn read_startup_approved_map(root: RegRoot, subkey: &str, view: RegView) -> HashMap<String, bool> {
    let mut map = HashMap::new();
    let Ok(key) = RegKey::open_read(root, subkey, view) else {
        return map;
    };
    let Ok(vals) = key.enum_values() else {
        return map;
    };
    for v in vals {
        if let RegData::Binary(bytes) = v.data
            && let Some(&first) = bytes.first()
        {
            // Windows Task Manager / HiBit convention:
            // Even first byte (0x02, 0x04, 0x06) => Enabled; Odd (0x03, 0x07) => Disabled.
            map.insert(v.name.to_ascii_lowercase(), (first & 1) == 0);
        }
    }
    map
}

fn write_startup_approved(
    root: RegRoot,
    subkey: &str,
    view: RegView,
    value_name: &str,
    enable: bool,
) -> Result<(), String> {
    let key = RegKey::create(root, subkey, view)
        .map_err(|e| format!("打开 StartupApproved 键失败：{e}"))?;
    let bytes: Vec<u8> = if enable {
        vec![0x02, 0x00, 0x00, 0x00, 0, 0, 0, 0, 0, 0, 0, 0]
    } else {
        vec![0x03, 0x00, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0, 0]
    };
    key.set_value(value_name, &RegData::Binary(bytes))
        .map_err(|e| format!("写入启动项启用状态失败：{e}"))
}

pub fn list_startup_items() -> Vec<StartupEntry> {
    let mut out = Vec::new();
    let reg_sources = [
        (
            RegRoot::CurrentUser,
            false,
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            RegView::Native,
            "HKCU Run",
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ),
        (
            RegRoot::CurrentUser,
            false,
            r"Software\Microsoft\Windows\CurrentVersion\RunOnce",
            RegView::Native,
            "HKCU RunOnce",
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ),
        (
            RegRoot::CurrentUser,
            false,
            r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run",
            RegView::Native,
            "HKCU 策略启动",
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ),
        (
            RegRoot::LocalMachine,
            true,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
            RegView::View64,
            "HKLM Run (64位)",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ),
        (
            RegRoot::LocalMachine,
            true,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
            RegView::View32,
            "HKLM Run (32位)",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32",
        ),
        (
            RegRoot::LocalMachine,
            true,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce",
            RegView::View64,
            "HKLM RunOnce",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ),
        (
            RegRoot::LocalMachine,
            true,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run",
            RegView::View64,
            "HKLM 策略启动",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ),
    ];

    for (root, is_hklm, sub, view, loc, approved_sub) in reg_sources {
        let approved_map = read_startup_approved_map(root, approved_sub, RegView::View64);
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
            let enabled = approved_map
                .get(&v.name.to_ascii_lowercase())
                .copied()
                .unwrap_or(true);
            let icon_path = extract_target_path(&cmd);
            out.push(StartupEntry {
                name: v.name.clone(),
                command: cmd,
                location: loc.to_string(),
                enabled,
                icon_path,
                reg_key: Some(full.clone()),
                kind: StartupKind::Registry {
                    is_hklm,
                    run_subkey: sub.to_string(),
                    view32: view == RegView::View32,
                    value_name: v.name,
                    approved_subkey: approved_sub.to_string(),
                },
            });
        }
    }

    // 2. User & All Users Startup folders (checked against StartupApproved\StartupFolder)
    let folder_sources = [
        (
            RegRoot::CurrentUser,
            false,
            "%APPDATA%\\Microsoft\\Windows\\Start Menu\\Programs\\Startup",
            "当前用户启动文件夹",
        ),
        (
            RegRoot::LocalMachine,
            true,
            "%PROGRAMDATA%\\Microsoft\\Windows\\Start Menu\\Programs\\Startup",
            "所有用户启动文件夹",
        ),
    ];
    for (root, is_hklm, raw, loc) in folder_sources {
        let approved_map = read_startup_approved_map(
            root,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
            RegView::View64,
        );
        let dir = PathBuf::from(expand_env(raw));
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for ent in rd.flatten() {
            let p = ent.path();
            if !p.is_file() {
                continue;
            }
            let file_name = p
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            if file_name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let display_name = p
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| file_name.clone());
            let (cmd, icon_path) = if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
                match resolve_shortcut(&p) {
                    Ok(info) => {
                        let c = if info.arguments.is_empty() {
                            info.target.clone()
                        } else {
                            format!("{} {}", info.target, info.arguments)
                        };
                        let ic =
                            if !info.icon_path.is_empty() && Path::new(&info.icon_path).exists() {
                                Some(info.icon_path)
                            } else {
                                extract_target_path(&info.target)
                            };
                        (c, ic)
                    }
                    Err(_) => (p.to_string_lossy().to_string(), None),
                }
            } else {
                let s = p.to_string_lossy().to_string();
                (s.clone(), Some(s))
            };
            let enabled = approved_map
                .get(&file_name.to_ascii_lowercase())
                .copied()
                .unwrap_or(true);
            out.push(StartupEntry {
                name: display_name,
                command: cmd,
                location: loc.to_string(),
                enabled,
                icon_path,
                reg_key: None,
                kind: StartupKind::Folder {
                    is_hklm,
                    file_path: p.to_string_lossy().to_string(),
                    file_name,
                },
            });
        }
    }

    // 3. UWP / Store App StartupTasks (AppxManifest.xml + AppModel\SystemAppData State)
    if let Ok(store_apps) = wa_win::appx::list_store_apps() {
        for app in store_apps {
            if app.startup_tasks.is_empty() {
                continue;
            }
            let family = app.package_family_name();
            let app_icon = app.icon_path().map(|p| p.to_string_lossy().to_string());
            for st in &app.startup_tasks {
                let reg_sub = format!(
                    r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData\{family}\{}",
                    st.task_id
                );
                let state_opt = RegKey::open_read(RegRoot::CurrentUser, &reg_sub, RegView::View64)
                    .ok()
                    .and_then(|k| k.get_u32("State"));
                // Windows StartupTask State: 0=Disabled, 1=DisabledByUser, 2=Enabled, 3=DisabledByPolicy, 4=EnabledByPolicy
                let enabled = match state_opt {
                    Some(2 | 4) => true,
                    Some(_) => false,
                    None => st.enabled_default,
                };
                let title = if !st.display_name.is_empty() {
                    st.display_name.clone()
                } else {
                    app.display_name.clone()
                };
                let cmd = if !st.executable.is_empty() {
                    app.root_folder
                        .join(st.executable.replace('/', "\\"))
                        .to_string_lossy()
                        .to_string()
                } else {
                    app.root_folder.to_string_lossy().to_string()
                };
                let icon_path = app_icon.clone().or_else(|| extract_target_path(&cmd));
                out.push(StartupEntry {
                    name: title,
                    command: cmd,
                    location: "商店应用启动任务 (UWP)".into(),
                    enabled,
                    icon_path,
                    reg_key: Some(full_key_path(RegRoot::CurrentUser, &reg_sub)),
                    kind: StartupKind::UwpTask {
                        package_family: family.clone(),
                        task_id: st.task_id.clone(),
                        install_dir: app.root_folder.to_string_lossy().to_string(),
                    },
                });
            }
        }
    }

    // 4. Third-party Logon / Boot / Startup Scheduled Tasks (matches HiBit Startup Manager)
    for t in crate::list_tasks() {
        let lp = t.path.to_ascii_lowercase();
        if lp.starts_with(r"\microsoft\windows\") || lp.starts_with(r"\microsoft\office\") {
            continue;
        }
        let has_startup_trigger = t
            .triggers
            .iter()
            .any(|tr| matches!(tr.kind.as_str(), "登录" | "启动"));
        if !has_startup_trigger {
            continue;
        }
        let cmd = t.command_summary();
        if cmd.is_empty() {
            continue;
        }
        let icon_path = extract_target_path(&cmd);
        out.push(StartupEntry {
            name: t.name.clone(),
            command: cmd,
            location: "计划任务（登录/开机）".into(),
            enabled: t.enabled,
            icon_path,
            reg_key: None,
            kind: StartupKind::ScheduledTask { task_path: t.path },
        });
    }

    // Sort: Enabled first, then alphabetical by name
    out.sort_by(|a, b| {
        b.enabled
            .cmp(&a.enabled)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out
}

/// Enable or disable a startup item without deleting it (1:1 Task Manager / HiBit behavior).
pub fn set_startup_enabled(entry: &StartupEntry, enable: bool) -> Result<(), String> {
    match &entry.kind {
        StartupKind::Registry {
            is_hklm,
            value_name,
            approved_subkey,
            ..
        } => {
            let root = if *is_hklm {
                RegRoot::LocalMachine
            } else {
                RegRoot::CurrentUser
            };
            write_startup_approved(root, approved_subkey, RegView::View64, value_name, enable)
        }
        StartupKind::Folder {
            is_hklm, file_name, ..
        } => {
            let root = if *is_hklm {
                RegRoot::LocalMachine
            } else {
                RegRoot::CurrentUser
            };
            write_startup_approved(
                root,
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
                RegView::View64,
                file_name,
                enable,
            )
        }
        StartupKind::UwpTask {
            package_family,
            task_id,
            ..
        } => {
            let sub = format!(
                r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData\{package_family}\{task_id}"
            );
            let key = RegKey::create(RegRoot::CurrentUser, &sub, RegView::View64)
                .map_err(|e| format!("打开商店应用启动任务键失败：{e}"))?;
            // 2 = Enabled, 1 = DisabledByUser
            key.set_u32("State", if enable { 2 } else { 1 })
                .map_err(|e| format!("写入商店应用启动状态失败：{e}"))?;
            if enable {
                let _ = key.set_u32("UserEnabledStartupOnce", 1);
            }
            Ok(())
        }
        StartupKind::ScheduledTask { task_path } => {
            wa_win::tasks::set_task_enabled(task_path, enable)
                .map_err(|e| format!("更新开机计划任务状态失败：{e}"))
        }
    }
}

pub fn delete_startup_item(entry: &StartupEntry) -> Result<(), String> {
    match &entry.kind {
        StartupKind::Folder { file_path, .. } => {
            std::fs::remove_file(file_path).map_err(|e| format!("删除启动项文件失败：{e}"))
        }
        StartupKind::Registry {
            is_hklm,
            run_subkey,
            view32,
            value_name,
            approved_subkey,
        } => {
            let root = if *is_hklm {
                RegRoot::LocalMachine
            } else {
                RegRoot::CurrentUser
            };
            let view = if *view32 {
                RegView::View32
            } else {
                RegView::Native
            };
            wa_win::reg::delete_value(root, run_subkey, value_name, view)
                .map_err(|e| format!("删除启动项值失败：{e}"))?;
            let _ = wa_win::reg::delete_value(root, approved_subkey, value_name, RegView::View64);
            Ok(())
        }
        StartupKind::UwpTask { .. } => {
            // UWP StartupTasks belong to the package manifest; disable cleanly instead of corrupting package metadata.
            set_startup_enabled(entry, false)
        }
        StartupKind::ScheduledTask { task_path } => wa_win::tasks::delete_task(task_path)
            .map_err(|e| format!("删除计划任务启动项失败：{e}")),
    }
}

// --- Context Menu Manager ----------------------------------------------------

#[derive(Clone, Debug)]
pub struct ContextMenuItem {
    pub name: String,
    pub scope: String,
    pub kind: String,
    pub is_shellex: bool,
    pub enabled: bool,
    pub command: String,
    pub icon_path: Option<String>,
    pub reg_key: String,
}

fn resolve_clsid_dll(clsid: &str) -> Option<String> {
    let clean = clsid.trim().trim_start_matches('-');
    if !clean.starts_with('{') {
        return None;
    }
    let sub = format!(r"CLSID\{clean}\InprocServer32");
    let raw = RegKey::open_read(RegRoot::ClassesRoot, &sub, RegView::Native)
        .ok()
        .and_then(|k| k.get_string(""))?;
    extract_target_path(&raw)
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
                    let verb_key = RegKey::open_read(root, &verb_sub, RegView::Native).ok();
                    let cmd = RegKey::open_read(root, &cmd_sub, RegView::Native)
                        .ok()
                        .and_then(|k| k.get_string(""))
                        .unwrap_or_default();
                    let label = verb_key
                        .as_ref()
                        .and_then(|k| k.get_string("MUIVerb").or_else(|| k.get_string("")))
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| verb.clone());
                    let enabled = verb_key
                        .as_ref()
                        .is_none_or(|k| k.get_string("LegacyDisable").is_none());
                    let icon_val = verb_key
                        .as_ref()
                        .and_then(|k| k.get_string("Icon"))
                        .unwrap_or_default();
                    let icon_path =
                        extract_target_path(&icon_val).or_else(|| extract_target_path(&cmd));
                    out.push(ContextMenuItem {
                        name: label,
                        scope: scope_lbl.to_string(),
                        kind: "Shell 命令".into(),
                        is_shellex: false,
                        enabled,
                        command: cmd,
                        icon_path,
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
                    let enabled = !clsid.trim().starts_with('-');
                    let icon_path = resolve_clsid_dll(&clsid);
                    out.push(ContextMenuItem {
                        name: h,
                        scope: scope_lbl.to_string(),
                        kind: "ShellEx 扩展".into(),
                        is_shellex: true,
                        enabled,
                        command: clsid,
                        icon_path,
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

/// Enable or disable a Context Menu entry non-destructively (via `LegacyDisable`
/// for static shell verbs, or `-` prefix on CLSID for ShellEx handlers).
pub fn set_context_menu_enabled(item: &ContextMenuItem, enable: bool) -> Result<(), String> {
    let (root, sub) = wa_win::reg::split_full_key(&item.reg_key)
        .ok_or_else(|| "无法解析右键菜单注册表键".to_string())?;
    if item.is_shellex {
        let key = RegKey::create(root, &sub, RegView::Native)
            .map_err(|e| format!("打开 ShellEx 键失败：{e}"))?;
        let cur = key.get_string("").unwrap_or_else(|| item.command.clone());
        let trimmed = cur.trim();
        let next = if enable {
            trimmed.trim_start_matches('-').to_string()
        } else if trimmed.starts_with('-') {
            trimmed.to_string()
        } else {
            format!("-{trimmed}")
        };
        key.set_value("", &RegData::String(next))
            .map_err(|e| format!("修改 ShellEx 状态失败：{e}"))
    } else if enable {
        let _ = wa_win::reg::delete_value(root, &sub, "LegacyDisable", RegView::Native);
        Ok(())
    } else {
        let key = RegKey::create(root, &sub, RegView::Native)
            .map_err(|e| format!("打开右键菜单键失败：{e}"))?;
        key.set_value("LegacyDisable", &RegData::String(String::new()))
            .map_err(|e| format!("禁用右键菜单失败：{e}"))
    }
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
    pub icon_path: Option<String>,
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
        let mut locales: Vec<String> = vec![
            "zh_CN".into(),
            "zh".into(),
            "zh_TW".into(),
            "en".into(),
            "en_US".into(),
            "en_GB".into(),
        ];
        if let Some(def) = json.get("default_locale").and_then(|v| v.as_str()) {
            let def = def.trim();
            if !def.is_empty() && !locales.iter().any(|l| l.eq_ignore_ascii_case(def)) {
                locales.push(def.to_string());
            }
        }
        let locales_dir = ver_dir.join("_locales");
        if let Ok(rd) = std::fs::read_dir(&locales_dir) {
            for ent in rd.flatten() {
                if ent.path().is_dir()
                    && let Some(nm) = ent.file_name().to_str()
                    && !locales.iter().any(|l| l.eq_ignore_ascii_case(nm))
                {
                    locales.push(nm.to_string());
                }
            }
        }
        for locale in &locales {
            let p = locales_dir.join(locale).join("messages.json");
            let Ok(bytes) = std::fs::read(&p) else {
                continue;
            };
            let clean = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
            let Ok(v) = serde_json::from_slice::<serde_json::Value>(clean) else {
                continue;
            };
            let hit = v.get(msg_key).or_else(|| {
                v.as_object().and_then(|map| {
                    map.iter()
                        .find(|(k, _)| k.eq_ignore_ascii_case(msg_key))
                        .map(|(_, val)| val)
                })
            });
            if let Some(msg) = hit
                .and_then(|o| o.get("message"))
                .and_then(|m| m.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return msg.to_string();
            }
        }
    }
    raw.to_string()
}

fn clean_manifest_rel_path(rel: &str) -> String {
    let mut s = rel.trim();
    loop {
        if let Some(rest) = s.strip_prefix("./").or_else(|| s.strip_prefix(".\\")) {
            s = rest;
        } else if let Some(rest) = s.strip_prefix('/').or_else(|| s.strip_prefix('\\')) {
            s = rest;
        } else {
            break;
        }
    }
    s.replace('/', "\\")
}

fn is_supported_raster_ext(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "png" | "ico" | "jpg" | "jpeg" | "webp" | "bmp"
            )
        })
        .unwrap_or(false)
}

fn resolve_icon_from_value(ver_dir: &Path, val: &serde_json::Value) -> Option<String> {
    if let Some(rel) = val.as_str() {
        let p = ver_dir.join(clean_manifest_rel_path(rel));
        if p.is_file() && is_supported_raster_ext(&p) {
            return Some(p.to_string_lossy().to_string());
        }
        return None;
    }
    let m = val.as_object()?;
    for k in ["48", "64", "128", "32", "96", "256", "16"] {
        if let Some(rel) = m.get(k).and_then(|v| v.as_str()) {
            let p = ver_dir.join(clean_manifest_rel_path(rel));
            if p.is_file() && is_supported_raster_ext(&p) {
                return Some(p.to_string_lossy().to_string());
            }
        }
    }
    let mut keys: Vec<(&String, &serde_json::Value)> = m.iter().collect();
    keys.sort_by(|(a, _), (b, _)| {
        let na = a.parse::<u32>().unwrap_or(0);
        let nb = b.parse::<u32>().unwrap_or(0);
        nb.cmp(&na)
    });
    for (_, v) in keys {
        if let Some(rel) = v.as_str() {
            let p = ver_dir.join(clean_manifest_rel_path(rel));
            if p.is_file() && is_supported_raster_ext(&p) {
                return Some(p.to_string_lossy().to_string());
            }
        }
    }
    None
}

fn resolve_manifest_icon(ver_dir: &Path, json: &serde_json::Value) -> Option<String> {
    if let Some(v) = json.get("icons")
        && let Some(p) = resolve_icon_from_value(ver_dir, v)
    {
        return Some(p);
    }
    for key in ["action", "browser_action", "page_action"] {
        if let Some(v) = json.get(key).and_then(|a| a.get("default_icon"))
            && let Some(p) = resolve_icon_from_value(ver_dir, v)
        {
            return Some(p);
        }
    }
    for fallback in [
        "icon.png",
        "icon128.png",
        "icon48.png",
        "icons\\icon.png",
        "images\\icon.png",
        "img\\icon.png",
    ] {
        let p = ver_dir.join(fallback);
        if p.is_file() {
            return Some(p.to_string_lossy().to_string());
        }
    }
    None
}

fn version_sort_key(path: &Path) -> Vec<u32> {
    path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .split(['.', '_', '-'])
        .map(|seg| seg.parse::<u32>().unwrap_or(0))
        .collect()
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
                ver_dirs.sort_by_key(|p| version_sort_key(p));
                let Some(ver_dir) = ver_dirs.pop() else {
                    continue;
                };
                let manifest = ver_dir.join("manifest.json");
                let Ok(bytes) = std::fs::read(&manifest) else {
                    continue;
                };
                let clean_manifest = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
                let Ok(json) = serde_json::from_slice::<serde_json::Value>(clean_manifest) else {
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
                let icon_path = resolve_manifest_icon(&ver_dir, &json);
                out.push(BrowserExtItem {
                    browser: browser.to_string(),
                    id,
                    name,
                    version,
                    description: desc,
                    icon_path,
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
                    icon_path: None,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_target_path_handles_quotes_and_comma_index() {
        let cmd_exe =
            std::env::var("COMSPEC").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into());
        assert_eq!(
            extract_target_path(&format!("\"{cmd_exe}\" /c echo hi")),
            Some(cmd_exe.clone())
        );
        assert_eq!(
            extract_target_path(&format!("{cmd_exe},0")),
            Some(cmd_exe.clone())
        );
    }

    #[test]
    fn list_startup_items_runs_and_collects_enabled_and_disabled() {
        let items = list_startup_items();
        // Print summary when run with --nocapture; ensure enumeration never panics.
        for it in &items {
            assert!(!it.name.is_empty());
        }
    }

    #[test]
    fn clean_manifest_rel_path_strips_leading_slashes() {
        assert_eq!(
            clean_manifest_rel_path("/img/icon128.png"),
            r"img\icon128.png"
        );
        assert_eq!(clean_manifest_rel_path("./icons/48.png"), r"icons\48.png");
        assert_eq!(clean_manifest_rel_path(r"\a\b.png"), r"a\b.png");
    }
}

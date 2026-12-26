//! Cleanup executor: runs cleanup items in a safe order, enforces the
//! protected-path blacklist, deletes via recycle bin / permanently / delayed on
//! reboot, and renders action reports.

use std::path::PathBuf;
use std::time::Duration;

use wa_core::m2::{CleanupItem, CleanupKind};
use wa_win::fs::{DeleteMode, DeleteOutcome, delete_path};
use wa_win::proc_exec::{RunOptions, ShowMode, terminate_pid};

/// Options for [`clean_items`].
#[derive(Clone, Debug)]
pub struct CleanOptions {
    /// Send files/folders to the recycle bin first (falls back to permanent).
    pub recycle_bin: bool,
    /// Locked files are scheduled for deletion on the next reboot.
    pub allow_reboot_delete: bool,
    /// Report what would happen without touching anything.
    pub dry_run: bool,
}

impl Default for CleanOptions {
    fn default() -> Self {
        Self {
            recycle_bin: true,
            allow_reboot_delete: true,
            dry_run: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanStatus {
    Deleted,
    Skipped,
    ScheduledOnReboot,
    Failed,
    Blocked,
}

#[derive(Clone, Debug)]
pub struct CleanResult {
    pub id: u64,
    pub kind: CleanupKind,
    pub path: String,
    pub status: CleanStatus,
    pub message: String,
}

impl CleanResult {
    fn new(item: &CleanupItem, status: CleanStatus, message: impl Into<String>) -> Self {
        Self {
            id: item.id,
            kind: item.kind,
            path: item.path.clone(),
            status,
            message: message.into(),
        }
    }
}

fn norm(path: &str) -> String {
    path.trim()
        .trim_matches('"')
        .replace('/', "\\")
        .to_lowercase()
}

/// Reason why `path` must never be deleted (None = allowed).
pub fn protect_reason(path: &str) -> Option<&'static str> {
    let p = norm(path);
    let p = p.trim_end_matches('\\');
    if p.is_empty() {
        return Some("路径为空");
    }
    // Drive roots: "c:", "c:\".
    if p.len() <= 2 && p.ends_with(':') {
        return Some("驱动器根目录");
    }
    // Protected exact system folders.
    const EXACT: [&str; 12] = [
        "\\windows",
        "\\windows\\system32",
        "\\windows\\syswow64",
        "\\windows\\winsxs",
        "\\windows\\system",
        "\\program files",
        "\\program files (x86)",
        "\\programdata",
        "\\users",
        "\\system volume information",
        "\\$recycle.bin",
        "\\recovery",
    ];
    for suffix in EXACT {
        if p.ends_with(suffix) || p == suffix.trim_start_matches('\\') {
            return Some("系统关键目录");
        }
    }
    // Allow specific safe Windows log/cache subfolders (matching HiBit Junk Cleaner)
    // while keeping the rest of System32 / SysWOW64 / WinSxS strictly protected.
    let safe_sys_cache = [
        "\\windows\\system32\\logfiles\\",
        "\\windows\\system32\\wdi\\",
        "\\windows\\system32\\sru\\",
        "\\windows\\system32\\config\\systemprofile\\appdata\\local\\crashdumps\\",
        "\\windows\\winsxs\\manifestcache\\",
    ]
    .iter()
    .any(|allowed| p.contains(allowed));
    if !safe_sys_cache {
        for protected in [
            "\\windows\\system32\\",
            "\\windows\\syswow64\\",
            "\\windows\\winsxs\\",
            "\\system volume information\\",
        ] {
            if p.contains(protected) {
                return Some("系统关键目录");
            }
        }
    }
    // User profile root itself (e.g. "c:\users\name"): two levels below \users\.
    if let Some(idx) = p.find("\\users\\") {
        let rest = &p[idx + "\\users\\".len()..];
        if !rest.is_empty() && !rest.contains('\\') {
            return Some("用户配置根目录");
        }
    }
    if p.ends_with("\\.git") || p.contains("\\.git\\") {
        return Some("版本库目录");
    }
    // WinAtelier itself: never delete the running exe, its folder or its data.
    if let Ok(exe) = std::env::current_exe() {
        let exe_dir = exe
            .parent()
            .map(|d| d.to_string_lossy().to_lowercase().replace('/', "\\"))
            .unwrap_or_default();
        let exe_path = exe.to_string_lossy().to_lowercase().replace('/', "\\");
        if p == exe_path.trim_end_matches('\\') || p == exe_dir.trim_end_matches('\\') {
            return Some("WinAtelier 自身文件");
        }
        if !exe_dir.is_empty() && p.starts_with(&format!("{exe_dir}\\data")) {
            return Some("WinAtelier 数据目录");
        }
    }
    None
}

/// Registry counterpart of [`protect_reason`]: blocks shallow/key-system keys.
pub fn protect_registry_reason(key_path: &str) -> Option<&'static str> {
    let trimmed = key_path.trim().trim_matches('"');
    if trimmed.is_empty() {
        return Some("注册表路径为空");
    }
    let Some((root, sub)) = wa_win::reg::split_full_key(trimmed) else {
        return Some("无法解析的注册表路径");
    };
    let sub = sub.trim_matches('\\').to_lowercase();
    if sub.is_empty() {
        return Some("注册表根键");
    }
    let parts: Vec<&str> = sub.split('\\').filter(|s| !s.is_empty()).collect();
    let depth = parts.len();
    // Narrow legitimate depth-1/2 cleanup targets:
    // - HKCR\.ext (orphan file extension), HKCR\CLSID\{id}, HKCR\<ProgID>\DefaultIcon
    // - HKCU\Software\<Vendor> / HKLM\SOFTWARE\<Vendor> (excluding protected system containers)
    let narrow_classes_orphan = root == wa_win::reg::RegRoot::ClassesRoot
        && ((depth == 1 && parts[0].starts_with('.'))
            || (depth == 2
                && (matches!(
                    parts[0],
                    "clsid" | "typelib" | "interface" | "appid" | "proxystub"
                ) || parts[1] == "defaulticon")));
    let narrow_software_vendor = matches!(
        root,
        wa_win::reg::RegRoot::CurrentUser | wa_win::reg::RegRoot::LocalMachine
    ) && depth == 2
        && parts[0] == "software"
        && !matches!(
            parts[1],
            "microsoft"
                | "classes"
                | "policies"
                | "wow6432node"
                | "windows"
                | "clients"
                | "registeredapplications"
                | "odbc"
        );
    if depth < 3 && !narrow_classes_orphan && !narrow_software_vendor {
        return Some("关键注册表键");
    }
    // Never delete a whole hive-level system subtree.
    for forbidden in [
        "sam",
        "security",
        "system",
        "software\\classes",
        "software\\microsoft",
    ] {
        if sub == forbidden {
            return Some("关键注册表键");
        }
    }
    None
}

/// Values are narrower than keys: allow removing a specific value on a short
/// HKCR extension key (e.g. `.foo` default ProgID) while still protecting
/// hive-level/system container keys.
fn protect_registry_value_reason(key_path: &str) -> Option<&'static str> {
    let trimmed = key_path.trim().trim_matches('"');
    let Some((_, sub)) = wa_win::reg::split_full_key(trimmed) else {
        return Some("无法解析的注册表路径");
    };
    let sub = sub.trim_matches('\\').to_lowercase();
    if sub.is_empty()
        || matches!(
            sub.as_str(),
            "sam"
                | "security"
                | "system"
                | "software"
                | "software\\classes"
                | "software\\microsoft"
        )
    {
        return Some("关键注册表键");
    }
    None
}

fn registry_key_of(path: &str) -> Option<(&str, Option<&str>)> {
    // "HKEY_...\Key|ValueName" → (key, Some(value)); "HKEY_...\Key" → (key, None)
    match path.rsplit_once('|') {
        Some((key, value))
            if key.to_ascii_uppercase().starts_with("HKEY_") || key.starts_with("HK") =>
        {
            Some((key, Some(value)))
        }
        _ => Some((path, None)),
    }
}

fn run_tool(exe: &str, args: &[String], timeout_secs: u64) -> Result<(), String> {
    let opts = RunOptions {
        show: ShowMode::Hidden,
        timeout: Some(Duration::from_secs(timeout_secs)),
        kill_on_timeout: true,
        ..Default::default()
    };
    match wa_win::proc_exec::spawn_and_wait(exe, args, &opts) {
        Ok(res) if res.exit_code == Some(0) => Ok(()),
        Ok(res) => Err(match res.exit_code {
            Some(code) => format!("退出码 {code}"),
            None => "执行超时".to_string(),
        }),
        Err(e) => Err(e.to_string()),
    }
}

fn delete_one(item: &CleanupItem, opts: &CleanOptions) -> CleanResult {
    let kind = item.kind;
    match kind {
        CleanupKind::Process => {
            let pid = item
                .data
                .split(';')
                .find_map(|p| p.trim().strip_prefix("pid="))
                .and_then(|v| v.trim().parse::<u32>().ok());
            let Some(pid) = pid else {
                return CleanResult::new(item, CleanStatus::Skipped, "缺少进程 ID");
            };
            if pid == std::process::id() {
                return CleanResult::new(item, CleanStatus::Blocked, "不能结束 WinAtelier 自身");
            }
            if opts.dry_run {
                return CleanResult::new(item, CleanStatus::Skipped, "预演：结束进程");
            }
            match terminate_pid(pid, 1) {
                Ok(()) => CleanResult::new(item, CleanStatus::Deleted, format!("已结束进程 {pid}")),
                Err(e) => CleanResult::new(item, CleanStatus::Failed, e.to_string()),
            }
        }
        CleanupKind::Service => {
            if item.path.trim().is_empty() {
                return CleanResult::new(item, CleanStatus::Skipped, "服务名为空");
            }
            if opts.dry_run {
                return CleanResult::new(item, CleanStatus::Skipped, "预演：删除服务");
            }
            match run_tool("sc.exe", &["delete".to_string(), item.path.clone()], 30) {
                Ok(()) => CleanResult::new(item, CleanStatus::Deleted, "已删除服务"),
                Err(e) => CleanResult::new(item, CleanStatus::Failed, e),
            }
        }
        CleanupKind::Task => {
            if opts.dry_run {
                return CleanResult::new(item, CleanStatus::Skipped, "预演：删除计划任务");
            }
            match run_tool(
                "schtasks.exe",
                &[
                    "/Delete".to_string(),
                    "/TN".to_string(),
                    item.path.clone(),
                    "/F".to_string(),
                ],
                30,
            ) {
                Ok(()) => CleanResult::new(item, CleanStatus::Deleted, "已删除计划任务"),
                Err(e) => CleanResult::new(item, CleanStatus::Failed, e),
            }
        }
        CleanupKind::Startup | CleanupKind::RegValue => {
            let Some((key_part, value_name)) = registry_key_of(&item.path) else {
                return CleanResult::new(item, CleanStatus::Skipped, "无法解析注册表值路径");
            };
            // Startup entries may also be .lnk files in a Startup folder.
            if kind == CleanupKind::Startup
                && value_name.is_none()
                && key_part.to_lowercase().ends_with(".lnk")
            {
                return delete_fs(item, key_part, opts, true);
            }
            let Some(value_name) = value_name else {
                return CleanResult::new(item, CleanStatus::Skipped, "无法解析注册表值路径");
            };
            if let Some(reason) = protect_registry_value_reason(key_part) {
                return CleanResult::new(item, CleanStatus::Blocked, reason);
            }
            if opts.dry_run {
                return CleanResult::new(item, CleanStatus::Skipped, "预演：删除注册表值");
            }
            let Some((root, sub)) = wa_win::reg::split_full_key(key_part) else {
                return CleanResult::new(item, CleanStatus::Skipped, "无法解析注册表路径");
            };
            match wa_win::reg::delete_value(root, &sub, value_name, wa_win::reg::RegView::View64) {
                Ok(()) => CleanResult::new(item, CleanStatus::Deleted, "已删除注册表值"),
                Err(e) => CleanResult::new(item, CleanStatus::Failed, e.to_string()),
            }
        }
        CleanupKind::RegKey | CleanupKind::ContextMenu => {
            let Some((key_part, _)) = registry_key_of(&item.path) else {
                return CleanResult::new(item, CleanStatus::Skipped, "无法解析注册表路径");
            };
            if let Some(reason) = protect_registry_reason(key_part) {
                return CleanResult::new(item, CleanStatus::Blocked, reason);
            }
            if opts.dry_run {
                return CleanResult::new(item, CleanStatus::Skipped, "预演：删除注册表键");
            }
            let Some((root, sub)) = wa_win::reg::split_full_key(key_part) else {
                return CleanResult::new(item, CleanStatus::Skipped, "无法解析注册表路径");
            };
            match wa_win::reg::delete_key_tree(root, &sub, wa_win::reg::RegView::View64) {
                Ok(()) => CleanResult::new(item, CleanStatus::Deleted, "已删除注册表键"),
                Err(e) => CleanResult::new(item, CleanStatus::Failed, e.to_string()),
            }
        }
        CleanupKind::RecycleBin => {
            if opts.dry_run {
                return CleanResult::new(item, CleanStatus::Skipped, "预演：清空回收站");
            }
            match wa_win::fs::empty_recycle_bin() {
                Ok(()) => CleanResult::new(item, CleanStatus::Deleted, "已清空回收站"),
                Err(e) => CleanResult::new(item, CleanStatus::Failed, e.to_string()),
            }
        }
        CleanupKind::Shortcut | CleanupKind::File | CleanupKind::Folder => {
            delete_fs(item, &item.path, opts, kind == CleanupKind::Shortcut)
        }
    }
}

fn delete_fs(
    item: &CleanupItem,
    path: &str,
    opts: &CleanOptions,
    _is_shortcut: bool,
) -> CleanResult {
    if let Some(reason) = protect_reason(path) {
        return CleanResult::new(item, CleanStatus::Blocked, reason);
    }
    let p = PathBuf::from(path);
    if !p.exists() {
        return CleanResult::new(item, CleanStatus::Skipped, "对象不存在");
    }
    if opts.dry_run {
        return CleanResult::new(item, CleanStatus::Skipped, "预演：未执行删除");
    }
    let mode = if opts.recycle_bin && item.kind != CleanupKind::Folder {
        DeleteMode::RecycleBin
    } else if opts.allow_reboot_delete {
        DeleteMode::PermanentOrReboot
    } else {
        DeleteMode::Permanent
    };
    match delete_path(&p, mode) {
        DeleteOutcome::Deleted => CleanResult::new(item, CleanStatus::Deleted, "已删除"),
        DeleteOutcome::ScheduledOnReboot => CleanResult::new(
            item,
            CleanStatus::ScheduledOnReboot,
            "文件被占用，已计划重启后删除",
        ),
        DeleteOutcome::Failed(e) => CleanResult::new(item, CleanStatus::Failed, e.to_string()),
    }
}

fn action_label(kind: CleanupKind) -> &'static str {
    match kind {
        CleanupKind::Process => "结束进程",
        CleanupKind::Service => "删除服务",
        CleanupKind::Task => "删除计划任务",
        CleanupKind::Startup => "删除启动项",
        CleanupKind::ContextMenu => "删除右键菜单",
        CleanupKind::RegKey => "删除注册表键",
        CleanupKind::RegValue => "删除注册表值",
        CleanupKind::Shortcut => "删除快捷方式",
        CleanupKind::File => "删除文件",
        CleanupKind::Folder => "删除文件夹",
        CleanupKind::RecycleBin => "清空回收站",
    }
}

/// Execute cleanup for `items` (only selected items should be passed). Order:
/// processes → services → tasks → startup/context-menu → registry values →
/// registry keys → shortcuts → files → folders (deeper paths first).
pub fn clean_items(
    items: &[CleanupItem],
    opts: &CleanOptions,
    cancel: &dyn Fn() -> bool,
) -> Vec<CleanResult> {
    let mut order: Vec<&CleanupItem> = items.iter().collect();
    order.sort_by(|a, b| {
        a.kind.exec_rank().cmp(&b.kind.exec_rank()).then_with(|| {
            if matches!(a.kind, CleanupKind::Folder | CleanupKind::File) {
                b.path.len().cmp(&a.path.len())
            } else {
                std::cmp::Ordering::Equal
            }
        })
    });
    let mut results = Vec::with_capacity(order.len());
    let mut junk_dirs: Vec<PathBuf> = Vec::new();
    let mut canceled = false;
    for item in order {
        if canceled || cancel() {
            canceled = true;
            results.push(CleanResult::new(item, CleanStatus::Skipped, "已取消"));
            continue;
        }
        let res = delete_one(item, opts);
        if !opts.dry_run
            && res.status == CleanStatus::Deleted
            && item.source == "junk_cleaner"
            && item.kind == CleanupKind::File
            && let Some(parent) = std::path::Path::new(&item.path).parent()
        {
            junk_dirs.push(parent.to_path_buf());
        }
        results.push(res);
    }
    // Prune empty subdirectories left behind by junk file cleanup (deepest first;
    // `remove_dir` only removes completely empty directories and skips root caches).
    if !junk_dirs.is_empty() {
        junk_dirs.sort_by_key(|d| std::cmp::Reverse(d.as_os_str().len()));
        junk_dirs.dedup();
        for dir in junk_dirs {
            let s = dir.to_string_lossy().to_lowercase();
            let trimmed = s.trim_end_matches('\\');
            let is_base_root = [
                "\\temp",
                "\\systemtemp",
                "\\prefetch",
                "\\minidump",
                "\\crashdumps",
                "\\recent",
                "\\download",
                "\\installer",
                "\\explorer",
                "\\cache",
                "\\code cache",
                "\\gpucache",
                "\\cache2",
            ]
            .iter()
            .any(|root| trimmed.ends_with(root));
            if !is_base_root && protect_reason(&s).is_none() {
                let _ = std::fs::remove_dir(&dir);
            }
        }
    }
    results
}

/// `YYYY-MM-DD HH:MM:SS` in UTC+8 (the product's home timezone) for reports.
pub fn format_datetime(unix: i64) -> String {
    let local = unix + 8 * 3600;
    let days = local.div_euclid(86400);
    let secs = local.rem_euclid(86400);
    let date = wa_core::m2::format_date(days * 86400).replace('/', "-");
    format!(
        "{date} {:02}:{:02}:{:02}",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

fn status_phrase(r: &CleanResult) -> String {
    let action = action_label(r.kind);
    match r.status {
        CleanStatus::Deleted => format!("{action}成功"),
        CleanStatus::Failed => format!("{action}失败（{}）", r.message),
        CleanStatus::ScheduledOnReboot => format!("{action}成功（已计划重启后删除）"),
        CleanStatus::Skipped => format!("{action}已跳过（{}）", r.message),
        CleanStatus::Blocked => format!("{action}已阻止（{}）", r.message),
    }
}

/// Render the plain-text cleanup report (our own layout).
pub fn format_report(program: &str, results: &[CleanResult], now: i64) -> String {
    let mut out = String::new();
    out.push_str("WinAtelier 清理报告\r\n");
    out.push_str(&format!("时间：{}\r\n", format_datetime(now)));
    out.push_str(&format!("程序：{program}\r\n"));
    out.push_str("----------------------------------------\r\n");
    let (mut ok, mut fail, mut reboot, mut skip) = (0, 0, 0, 0);
    for r in results {
        match r.status {
            CleanStatus::Deleted => ok += 1,
            CleanStatus::Failed => fail += 1,
            CleanStatus::ScheduledOnReboot => reboot += 1,
            CleanStatus::Skipped | CleanStatus::Blocked => skip += 1,
        }
        out.push_str(&format!("{} = {}\r\n", status_phrase(r), r.path));
    }
    out.push_str("----------------------------------------\r\n");
    out.push_str(&format!(
        "汇总：成功 {ok} 项，失败 {fail} 项，重启后删除 {reboot} 项，跳过/阻止 {skip} 项\r\n"
    ));
    out
}

/// Write a report into `dir` as `Report_YYYYMMDD_HHMMSS.txt` (unique suffix on
/// collision) and return its path.
pub fn write_report(
    dir: &std::path::Path,
    program: &str,
    results: &[CleanResult],
    now: i64,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("创建报告目录失败：{e}"))?;
    let stamp: String = format_datetime(now)
        .chars()
        .filter(|c| *c != '-' && *c != ':')
        .map(|c| if c == ' ' { '_' } else { c })
        .collect();
    let mut path = dir.join(format!("Report_{stamp}.txt"));
    let mut n = 1;
    while path.exists() {
        path = dir.join(format!("Report_{stamp}_{n}.txt"));
        n += 1;
    }
    let text = format_report(program, results, now);
    std::fs::write(&path, text.as_bytes()).map_err(|e| format!("写入报告失败：{e}"))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wa_core::m2::CleanupItem;
    use wa_win::reg::{RegKey, RegRoot, RegView, delete_key_tree, key_exists, read_string};

    #[test]
    fn protection_blacklist() {
        assert!(protect_reason("").is_some());
        assert!(protect_reason("C:\\").is_some());
        assert!(protect_reason("D:").is_some());
        assert!(protect_reason(r"C:\Windows").is_some());
        assert!(protect_reason(r"C:\Windows\System32").is_some());
        assert!(protect_reason(r"C:\Windows\System32\drivers\etc\hosts").is_some());
        assert!(protect_reason(r"C:\Windows\WinSxS\Temp\x").is_some());
        assert!(protect_reason(r"C:\Program Files").is_some());
        assert!(protect_reason(r"C:\Program Files (x86)").is_some());
        assert!(protect_reason(r"C:\ProgramData").is_some());
        assert!(protect_reason(r"C:\Users").is_some());
        assert!(protect_reason(r"C:\Users\Alice").is_some());
        assert!(protect_reason(r"D:\Repo\.git").is_some());
        assert!(protect_reason(r"D:\Repo\.git\objects\x").is_some());
        // Normal leftovers are allowed.
        assert!(protect_reason(r"C:\Program Files\Demo\app.exe").is_none());
        assert!(protect_reason(r"C:\Users\Alice\AppData\Local\Demo").is_none());
        assert!(protect_reason(r"D:\Temp\Report.txt").is_none());

        assert!(protect_registry_reason("HKLM").is_some());
        assert!(protect_registry_reason(r"HKCU\Software").is_some());
        assert!(protect_registry_reason(r"HKCU\Software\Microsoft").is_some());
        assert!(protect_registry_reason(r"HKLM\SYSTEM").is_some());
        assert!(protect_registry_reason(r"HKLM\SAM").is_some());
        assert!(protect_registry_reason(r"HKCU\Software\Demo\App").is_none());
        assert!(protect_registry_reason(r"HKCU\Software\Demo\App|Value").is_none());
        assert!(protect_registry_reason("not a key").is_some());
    }

    #[test]
    fn clean_files_registry_and_report() {
        let pid = std::process::id();
        let root = std::env::temp_dir().join(format!(
            "wa-clean-{pid}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("tree").join("inner")).unwrap();
        let file = root.join("a.txt");
        std::fs::write(&file, b"bye").unwrap();
        let nested = root.join("tree").join("inner").join("b.txt");
        std::fs::write(&nested, b"deep").unwrap();

        let reg_sub = format!("Software\\WinAtelierTest\\clean-{pid}");
        let _ = delete_key_tree(RegRoot::CurrentUser, &reg_sub, RegView::View64);
        let key = RegKey::create(RegRoot::CurrentUser, &reg_sub, RegView::View64).unwrap();
        key.set_string("Name", "Demo").unwrap();
        drop(key);
        let reg_full = format!("HKEY_CURRENT_USER\\{reg_sub}");

        let mut items = vec![
            CleanupItem::new(1, CleanupKind::File, file.to_string_lossy().to_string()),
            CleanupItem::new(
                2,
                CleanupKind::Folder,
                root.join("tree").to_string_lossy().to_string(),
            ),
            CleanupItem::new(3, CleanupKind::RegValue, format!("{reg_full}|Name")),
            CleanupItem::new(4, CleanupKind::RegKey, reg_full.clone()),
            CleanupItem::new(
                5,
                CleanupKind::File,
                r"C:\Windows\System32\drivers\etc\hosts".to_string(),
            ),
            CleanupItem::new(
                6,
                CleanupKind::File,
                root.join("missing.txt").to_string_lossy().to_string(),
            ),
        ];
        // Dry run must not touch anything.
        let preview = clean_items(
            &items,
            &CleanOptions {
                dry_run: true,
                ..Default::default()
            },
            &|| false,
        );
        assert!(
            preview
                .iter()
                .all(|r| matches!(r.status, CleanStatus::Skipped | CleanStatus::Blocked))
        );
        assert!(file.exists());
        assert!(key_exists(RegRoot::CurrentUser, &reg_sub, RegView::View64));

        let opts = CleanOptions {
            recycle_bin: false,
            allow_reboot_delete: false,
            dry_run: false,
        };
        // Process items in safe order: the registry value must go before the key.
        items[2].data = String::new();
        let results = clean_items(&items, &opts, &|| false);
        let by_id = |id: u64| results.iter().find(|r| r.id == id).unwrap();
        assert_eq!(by_id(1).status, CleanStatus::Deleted, "{:?}", by_id(1));
        assert_eq!(by_id(2).status, CleanStatus::Deleted, "{:?}", by_id(2));
        assert_eq!(by_id(3).status, CleanStatus::Deleted, "{:?}", by_id(3));
        assert_eq!(by_id(4).status, CleanStatus::Deleted, "{:?}", by_id(4));
        assert_eq!(by_id(5).status, CleanStatus::Blocked);
        assert_eq!(by_id(6).status, CleanStatus::Skipped);
        assert!(!file.exists());
        assert!(!root.join("tree").exists());
        assert!(!key_exists(RegRoot::CurrentUser, &reg_sub, RegView::View64));

        // Cancellation: nothing is executed once cancelled.
        let cancelled = clean_items(&items, &opts, &|| true);
        assert!(cancelled.iter().all(|r| r.status == CleanStatus::Skipped));

        let text = format_report("Demo Tool", &results, 1_800_000_000);
        assert!(text.contains("WinAtelier 清理报告"));
        assert!(text.contains("程序：Demo Tool"));
        assert!(text.contains("删除文件成功 = "));
        assert!(text.contains(
            "删除文件已阻止（系统关键目录） = C:\\Windows\\System32\\drivers\\etc\\hosts"
        ));
        assert!(text.contains("删除文件已跳过（对象不存在） = "));
        assert!(text.contains("成功 4 项，失败 0 项，重启后删除 0 项，跳过/阻止 2 项"));

        let reports = root.join("reports");
        let p1 = write_report(&reports, "Demo Tool", &results, 1_800_000_000).unwrap();
        let p2 = write_report(&reports, "Demo Tool", &results, 1_800_000_000).unwrap();
        assert!(p1.exists() && p2.exists() && p1 != p2);
        assert!(
            p1.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("Report_20270115_")
        );

        // Registered startup value inside a benign key is removed.
        let run_sub = r"Software\WinAtelierTest\clean-run";
        let _ = delete_key_tree(RegRoot::CurrentUser, run_sub, RegView::View64);
        let k = RegKey::create(RegRoot::CurrentUser, run_sub, RegView::View64).unwrap();
        k.set_string("DemoVal", "x").unwrap();
        drop(k);
        let startup = CleanupItem::new(9, CleanupKind::Startup, format!(r"HKCU\{run_sub}|DemoVal"));
        let res = clean_items(&[startup], &opts, &|| false);
        assert_eq!(res[0].status, CleanStatus::Deleted, "{:?}", res[0]);
        assert_eq!(
            read_string(RegRoot::CurrentUser, run_sub, "DemoVal", RegView::View64),
            None
        );
        assert_eq!(format_datetime(0), "1970-01-01 08:00:00");
        let _ = delete_key_tree(RegRoot::CurrentUser, run_sub, RegView::View64);
        let _ = delete_key_tree(RegRoot::CurrentUser, &reg_sub, RegView::View64);
        let _ = std::fs::remove_dir_all(&root);
    }
}

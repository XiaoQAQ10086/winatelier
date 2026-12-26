//! M2 domain model: installed programs, cleanup items, leftover/junk/registry
//! rule tables and the small pure helpers shared by the uninstaller engine and
//! the UI. Nothing here touches the OS.

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Installed programs
// ---------------------------------------------------------------------------

/// One entry discovered under an `...\CurrentVersion\Uninstall` key.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstalledApp {
    /// Full registry key path, e.g. `HKEY_LOCAL_MACHINE\SOFTWARE\...\Uninstall\7-Zip`.
    pub reg_key: String,
    /// Registry root name (`HKEY_LOCAL_MACHINE` / `HKEY_CURRENT_USER`).
    #[serde(default)]
    pub root: String,
    /// Path below the root (without the root name).
    #[serde(default)]
    pub subkey: String,
    /// Registry view the entry was read from: `"64"` or `"32"`.
    #[serde(default)]
    pub view: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub publisher: String,
    #[serde(default)]
    pub comments: String,
    /// Raw `InstallDate` value (`YYYYMMDD`, may be empty or non-standard).
    #[serde(default)]
    pub install_date: String,
    /// Unix seconds derived from `InstallDate`, falling back to the key's
    /// last-write time (`None` when neither is usable).
    #[serde(default)]
    pub install_ts: Option<i64>,
    #[serde(default)]
    pub install_location: String,
    /// Raw `DisplayIcon` value.
    #[serde(default)]
    pub display_icon: String,
    /// Icon file parsed out of `DisplayIcon`.
    #[serde(default)]
    pub icon_path: String,
    #[serde(default)]
    pub icon_index: i32,
    /// Install folder parsed out of `InstallLocation` (or the uninstaller path).
    #[serde(default)]
    pub install_path: String,
    #[serde(default)]
    pub uninstall_string: String,
    #[serde(default)]
    pub quiet_uninstall_string: String,
    #[serde(default)]
    pub modify_path: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub estimated_kb: Option<u32>,
    #[serde(default)]
    pub windows_installer: bool,
    #[serde(default)]
    pub system_component: bool,
    #[serde(default)]
    pub parent_key: String,
    #[serde(default)]
    pub parent_display_name: String,
    #[serde(default)]
    pub release_type: String,
    #[serde(default)]
    pub no_remove: bool,
    /// True when the entry lives in the 64-bit view (or is a native x64 app).
    #[serde(default)]
    pub type64: bool,
    /// Hidden from the main list by the user (still visible in components mode).
    #[serde(default)]
    pub hidden: bool,
    /// Origin of the entry: `"uninstall_reg"` (default).
    #[serde(default)]
    pub source: String,
    /// Install-monitor log id attached to this program (empty = none).
    #[serde(default)]
    pub monitor_log: String,
    /// Appeared since the previous scan.
    #[serde(default)]
    pub recently_installed: bool,
    /// Key last-write time (unix seconds).
    #[serde(default)]
    pub key_time: Option<i64>,
}

impl InstalledApp {
    /// Size in bytes derived from `EstimatedSize` (KB).
    pub fn size_bytes(&self) -> u64 {
        u64::from(self.estimated_kb.unwrap_or(0)) * 1024
    }

    /// Human readable size (`5.64 MB`), empty when unknown.
    pub fn display_size(&self) -> String {
        match self.estimated_kb {
            Some(kb) if kb > 0 => format_kb(u64::from(kb)),
            _ => String::new(),
        }
    }

    pub fn type_label(&self) -> &'static str {
        if self.type64 { "64 位" } else { "32 位" }
    }

    /// `YYYY/MM/DD` install date, empty when unknown.
    pub fn install_date_text(&self) -> String {
        if let Some(ts) = self.install_ts {
            return format_date(ts);
        }
        parse_install_date(&self.install_date)
            .map(format_date)
            .unwrap_or_default()
    }

    /// `今天` / `昨天` / `N 天前` / `N 个月前` / `N 年前` (empty when unknown).
    pub fn relative_date_text(&self, now_unix: i64) -> String {
        let ts = self
            .install_ts
            .or_else(|| parse_install_date(&self.install_date))
            .unwrap_or(0);
        if ts <= 0 {
            return String::new();
        }
        relative_day_text(ts, now_unix)
    }

    /// The `{ProductCode}` for MSI entries (subkey name looks like a GUID).
    pub fn msi_product_code(&self) -> Option<String> {
        let leaf = self.subkey.rsplit('\\').next().unwrap_or(&self.subkey);
        if leaf.starts_with('{') && leaf.ends_with('}') && leaf.len() > 8 {
            Some(leaf.to_string())
        } else {
            None
        }
    }

    /// Case-insensitive substring filter over the visible identity fields.
    pub fn matches_search(&self, query: &str) -> bool {
        let q = query.trim();
        if q.is_empty() {
            return true;
        }
        let q = q.to_lowercase();
        [
            &self.name,
            &self.publisher,
            &self.version,
            &self.comments,
            &self.reg_key,
        ]
        .iter()
        .any(|field| field.to_lowercase().contains(&q))
    }
}

/// Format a KB count the way the uninstaller list shows sizes (`5.64 MB`).
pub fn format_kb(kb: u64) -> String {
    if kb < 1024 {
        format!("{kb} KB")
    } else if kb < 1024 * 1024 {
        format!("{:.2} MB", kb as f64 / 1024.0)
    } else if kb < 1024 * 1024 * 1024 {
        format!("{:.2} GB", kb as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} TB", kb as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

/// Parse `InstallDate` (`YYYYMMDD`, also tolerates `YYYY-MM-DD` / `YYYY/MM/DD`)
/// into unix seconds (UTC midnight). Returns `None` for invalid input.
pub fn parse_install_date(raw: &str) -> Option<i64> {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() != 8 {
        return None;
    }
    let y: i64 = digits[0..4].parse().ok()?;
    let m: i64 = digits[4..6].parse().ok()?;
    let d: i64 = digits[6..8].parse().ok()?;
    if !(1990..=2200).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let days = days_from_civil(y, m, d);
    Some(days * 86400)
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's
/// algorithm, no leap-second edge cases).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Format unix seconds as `YYYY/MM/DD` (UTC, matching the UTC day parsing).
pub fn format_date(unix_secs: i64) -> String {
    let days = unix_secs.div_euclid(86400);
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}/{m:02}/{d:02}")
}

/// `今天` / `昨天` / `N 天前` / `N 个月前` / `N 年前`.
pub fn relative_day_text(ts: i64, now: i64) -> String {
    let days = (now.div_euclid(86400) - ts.div_euclid(86400)).max(0);
    match days {
        0 => "今天".to_string(),
        1 => "昨天".to_string(),
        2..=30 => format!("{days} 天前"),
        31..=364 => format!("{} 个月前", (days / 30).max(1)),
        _ => format!("{} 年前", (days / 365).max(1)),
    }
}

/// Split a `DisplayIcon` value into `(path, index)`.
/// Handles `"C:\a b\x.exe",0`, `C:\x.exe,-101`, `C:\x.ico`, `@C:\x.dll,-5`.
pub fn parse_display_icon(raw: &str) -> (String, i32) {
    let s = raw.trim();
    if s.is_empty() {
        return (String::new(), 0);
    }
    let s = s.strip_prefix('@').unwrap_or(s);
    let (path_part, idx_part) = if let Some(rest) = s.strip_prefix('"') {
        match rest.find('"') {
            Some(end) => {
                let p = &rest[..end];
                let tail = rest[end + 1..].trim_start();
                let idx = tail
                    .strip_prefix(',')
                    .and_then(|t| t.trim().parse::<i32>().ok())
                    .unwrap_or(0);
                (p.to_string(), idx)
            }
            None => (rest.to_string(), 0),
        }
    } else if let Some(pos) = s.rfind(',') {
        let idx = s[pos + 1..].trim().parse::<i32>().unwrap_or(0);
        (s[..pos].trim().to_string(), idx)
    } else {
        (s.to_string(), 0)
    };
    (path_part, idx_part)
}

/// First executable-looking token of a command line, unquoted.
pub fn executable_from_command(cmd: &str) -> String {
    let s = cmd.trim();
    if s.is_empty() {
        return String::new();
    }
    if let Some(rest) = s.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return rest[..end].to_string();
        }
        return rest.to_string();
    }
    // Unquoted: stop at the first space before an option, but keep spaces when
    // the whole string points to an existing-looking path (has a .exe and is
    // not followed by switches). Simple rule: split at the first " /" or " -".
    let lower = s.to_lowercase();
    let exe_end = lower.find(".exe").map(|p| p + 4);
    if let Some(end) = exe_end {
        return s[..end].to_string();
    }
    s.split_whitespace().next().unwrap_or("").to_string()
}

/// Folder part of a path (no trailing slash), empty when there is none.
pub fn parent_folder(path: &str) -> String {
    let p = path.trim().trim_end_matches(['\\', '/']);
    match p.rfind(['\\', '/']) {
        Some(pos) if pos > 2 => p[..pos].to_string(),
        _ => String::new(),
    }
}

// ---------------------------------------------------------------------------
// Cleanup items
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum CleanupKind {
    Process,
    Service,
    Task,
    Startup,
    ContextMenu,
    RegKey,
    RegValue,
    Shortcut,
    File,
    Folder,
    RecycleBin,
}

impl CleanupKind {
    pub const ALL: [CleanupKind; 11] = [
        CleanupKind::File,
        CleanupKind::Folder,
        CleanupKind::RegKey,
        CleanupKind::RegValue,
        CleanupKind::Shortcut,
        CleanupKind::Startup,
        CleanupKind::Service,
        CleanupKind::Task,
        CleanupKind::ContextMenu,
        CleanupKind::Process,
        CleanupKind::RecycleBin,
    ];

    /// Scan category label shown as the tree group.
    pub fn category_label(self) -> &'static str {
        match self {
            CleanupKind::File | CleanupKind::Folder => "文件/文件夹",
            CleanupKind::RegKey | CleanupKind::RegValue => "注册表项",
            CleanupKind::Shortcut => "快捷方式",
            CleanupKind::Startup => "启动项",
            CleanupKind::Service => "服务/驱动",
            CleanupKind::Task => "计划任务",
            CleanupKind::ContextMenu => "右键菜单",
            CleanupKind::Process => "运行中的进程",
            CleanupKind::RecycleBin => "回收站",
        }
    }

    pub fn english_name(self) -> &'static str {
        match self {
            CleanupKind::File => "file",
            CleanupKind::Folder => "folder",
            CleanupKind::RegKey => "reg_key",
            CleanupKind::RegValue => "reg_value",
            CleanupKind::Shortcut => "shortcut",
            CleanupKind::Startup => "startup",
            CleanupKind::Service => "service",
            CleanupKind::Task => "task",
            CleanupKind::ContextMenu => "context_menu",
            CleanupKind::Process => "process",
            CleanupKind::RecycleBin => "recycle_bin",
        }
    }

    pub fn parse(s: &str) -> Option<CleanupKind> {
        let k = s.trim().to_ascii_lowercase();
        Some(match k.as_str() {
            "file" | "files" => CleanupKind::File,
            "folder" | "dir" | "directory" => CleanupKind::Folder,
            "regkey" | "reg_key" | "key" => CleanupKind::RegKey,
            "regvalue" | "reg_value" | "value" => CleanupKind::RegValue,
            "shortcut" => CleanupKind::Shortcut,
            "startup" => CleanupKind::Startup,
            "service" => CleanupKind::Service,
            "task" => CleanupKind::Task,
            "contextmenu" | "context_menu" | "menu" => CleanupKind::ContextMenu,
            "process" => CleanupKind::Process,
            "recyclebin" | "recycle_bin" | "recycle" => CleanupKind::RecycleBin,
            _ => return None,
        })
    }

    /// Execution order: stop processes → services → tasks → startup/context →
    /// registry → shortcuts → files → folders (children before parents by path
    /// depth at execution time).
    pub fn exec_rank(self) -> u8 {
        match self {
            CleanupKind::Process => 0,
            CleanupKind::Service => 1,
            CleanupKind::Task => 2,
            CleanupKind::Startup => 3,
            CleanupKind::ContextMenu => 4,
            CleanupKind::RegValue => 5,
            CleanupKind::RegKey => 6,
            CleanupKind::Shortcut => 7,
            CleanupKind::File => 8,
            CleanupKind::Folder => 9,
            CleanupKind::RecycleBin => 10,
        }
    }
}

/// One candidate left over by uninstalling a program (or found by a cleaner).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CleanupItem {
    pub id: u64,
    pub kind: CleanupKind,
    /// File/folder path, registry key path, or `key\0value` style reference
    /// depending on `kind`.
    pub path: String,
    /// Extra data: registry value data, service ImagePath, task command, etc.
    #[serde(default)]
    pub data: String,
    /// Group/category label (e.g. `文件/文件夹`, `注册表项`).
    #[serde(default)]
    pub category: String,
    /// `true` = high-confidence ("确定"), `false` = needs review ("参考").
    #[serde(default)]
    pub certain: bool,
    #[serde(default)]
    pub checked: bool,
    /// `scan`, `rule`, `monitor_log` or a cleaner-specific tag.
    #[serde(default)]
    pub source: String,
    /// Identifier of the rule that produced this item (for debugging).
    #[serde(default)]
    pub rule: String,
    #[serde(default)]
    pub size_bytes: u64,
}

impl CleanupItem {
    pub fn new(id: u64, kind: CleanupKind, path: impl Into<String>) -> Self {
        Self {
            id,
            kind,
            path: path.into(),
            data: String::new(),
            category: kind.category_label().to_string(),
            certain: true,
            checked: true,
            source: String::new(),
            rule: String::new(),
            size_bytes: 0,
        }
    }
}

// ---------------------------------------------------------------------------
// Leftover rule library (`leftovers.json`)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct LeftoverRule {
    pub kind: CleanupKind,
    /// Path template; `%ENV%` placeholders are expanded at match time, `*`
    /// wildcards in files/paths are matched by the scanner.
    pub path: String,
    #[serde(default)]
    pub data: String,
    /// Defaults to true.
    #[serde(default = "default_true")]
    pub certain: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct LeftoverAppRule {
    /// Our own rule identifier (not copied from any third-party database).
    pub name: String,
    #[serde(default)]
    pub publisher: String,
    /// Any token contained (case-insensitive) in the program name/publisher
    /// selects this rule set.
    #[serde(default)]
    pub match_any: Vec<String>,
    #[serde(default)]
    pub rules: Vec<LeftoverRule>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct LeftoverRuleSet {
    pub schema: u32,
    #[serde(default)]
    pub apps: Vec<LeftoverAppRule>,
}

impl LeftoverRuleSet {
    pub fn empty() -> Self {
        Self {
            schema: 1,
            apps: Vec::new(),
        }
    }

    /// Rules whose app pattern matches `name`/`publisher`.
    pub fn matching_rules<'a>(
        &'a self,
        name: &str,
        publisher: &str,
    ) -> Vec<(&'a LeftoverAppRule, &'a LeftoverRule)> {
        let name_l = name.to_lowercase();
        let pub_l = publisher.to_lowercase();
        let mut out = Vec::new();
        for app in &self.apps {
            if !app.publisher.is_empty() && !pub_l.contains(&app.publisher.to_lowercase()) {
                continue;
            }
            let token_hit = app.match_any.iter().any(|t| {
                let t = t.trim().to_lowercase();
                !t.is_empty() && (name_l.contains(&t) || pub_l.contains(&t))
            });
            let name_hit = app.publisher.is_empty() && !app.name.is_empty() && {
                let n = app.name.to_lowercase();
                name_l == n || name_l.contains(&n)
            };
            if token_hit || name_hit {
                for rule in &app.rules {
                    out.push((app, rule));
                }
            }
        }
        out
    }
}

/// Expand `%VAR%` placeholders with a caller-supplied resolver.
pub fn expand_placeholders(template: &str, resolve: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(template.len());
    let chars: Vec<char> = template.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%'
            && let Some(end) = chars[i + 1..].iter().position(|&c| c == '%')
        {
            let end = end + i + 1;
            let var: String = chars[i + 1..end].iter().collect();
            if !var.is_empty() {
                if let Some(val) = resolve(&var) {
                    out.push_str(&val);
                } else {
                    out.push('%');
                    out.push_str(&var);
                    out.push('%');
                }
                i = end + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

// ---------------------------------------------------------------------------
// Junk cleaner categories (32)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum JunkCategoryId {
    TemporaryFiles,
    WindowsLog,
    ThumbnailCache,
    OldPrefetch,
    FontCache,
    SystemCache,
    InstallerCache,
    MemoryDumps,
    ErrorReporting,
    ChkdskFragments,
    ObsoleteInstaller,
    WindowsUpdate,
    WindowsAppsCache,
    RecycleBin,
    RecentDocument,
    Clipboard,
    Custom,
    IeCache,
    EdgeCache,
    ChromeCache,
    FirefoxCache,
    OperaCache,
    OperaGxCache,
    UcCache,
    YandexCache,
    VivaldiCache,
    BraveCache,
    DragonCache,
    CentBrowserCache,
    Browser360Cache,
    WaterfoxCache,
    FloorpCache,
}

#[derive(Clone, Copy, Debug)]
pub struct JunkCategoryDef {
    pub id: JunkCategoryId,
    pub zh: &'static str,
    pub en: &'static str,
    /// Recommended category (checked by the "Recommended" button).
    pub recommended: bool,
    /// Minimum file age in hours before deletion (0 = no age limit).
    pub min_age_hours: u32,
    /// True when the category is implemented by rules (paths/masks) rather
    /// than by a special action (recycle bin / clipboard / custom folders).
    pub rule_based: bool,
    pub special: bool,
}

const JUNK_DEFS: [JunkCategoryDef; 32] = [
    JunkCategoryDef {
        id: JunkCategoryId::TemporaryFiles,
        zh: "临时文件",
        en: "Temporary Files",
        recommended: true,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::WindowsLog,
        zh: "Windows 日志",
        en: "Windows Logs",
        recommended: true,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::ThumbnailCache,
        zh: "缩略图缓存",
        en: "Thumbnail Cache",
        recommended: true,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::OldPrefetch,
        zh: "旧预读数据",
        en: "Old Prefetch Data",
        recommended: true,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::FontCache,
        zh: "字体缓存",
        en: "Font Cache",
        recommended: true,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::SystemCache,
        zh: "系统缓存",
        en: "System Cache",
        recommended: false,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::InstallerCache,
        zh: "安装器缓存",
        en: "Installer Cache",
        recommended: false,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::MemoryDumps,
        zh: "内存转储",
        en: "Memory Dumps",
        recommended: true,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::ErrorReporting,
        zh: "错误报告",
        en: "Error Reporting",
        recommended: true,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::ChkdskFragments,
        zh: "CHK 碎片",
        en: "CHK Fragments",
        recommended: true,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::ObsoleteInstaller,
        zh: "过期安装器",
        en: "Obsolete Installers",
        recommended: false,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::WindowsUpdate,
        zh: "Windows 更新缓存",
        en: "Windows Update Cache",
        recommended: true,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::WindowsAppsCache,
        zh: "应用商店缓存",
        en: "Store App Cache",
        recommended: true,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::RecycleBin,
        zh: "回收站",
        en: "Recycle Bin",
        recommended: false,
        min_age_hours: 0,
        rule_based: false,
        special: true,
    },
    JunkCategoryDef {
        id: JunkCategoryId::RecentDocument,
        zh: "最近文档",
        en: "Recent Documents",
        recommended: false,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::Clipboard,
        zh: "剪贴板",
        en: "Clipboard",
        recommended: false,
        min_age_hours: 0,
        rule_based: false,
        special: true,
    },
    JunkCategoryDef {
        id: JunkCategoryId::Custom,
        zh: "自定义目录",
        en: "Custom Folders",
        recommended: false,
        min_age_hours: 0,
        rule_based: false,
        special: true,
    },
    JunkCategoryDef {
        id: JunkCategoryId::IeCache,
        zh: "IE 缓存",
        en: "IE Cache",
        recommended: true,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::EdgeCache,
        zh: "旧版 Edge 缓存",
        en: "Legacy Edge Cache",
        recommended: false,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::ChromeCache,
        zh: "Chrome 缓存",
        en: "Chrome Cache",
        recommended: false,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::FirefoxCache,
        zh: "Firefox 缓存",
        en: "Firefox Cache",
        recommended: false,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::OperaCache,
        zh: "Opera 缓存",
        en: "Opera Cache",
        recommended: false,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::OperaGxCache,
        zh: "Opera GX 缓存",
        en: "Opera GX Cache",
        recommended: false,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::UcCache,
        zh: "UC 浏览器缓存",
        en: "UC Browser Cache",
        recommended: false,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::YandexCache,
        zh: "Yandex 浏览器缓存",
        en: "Yandex Cache",
        recommended: false,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::VivaldiCache,
        zh: "Vivaldi 缓存",
        en: "Vivaldi Cache",
        recommended: false,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::BraveCache,
        zh: "Brave 缓存",
        en: "Brave Cache",
        recommended: false,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::DragonCache,
        zh: "龙浏览器缓存",
        en: "Dragon Cache",
        recommended: false,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::CentBrowserCache,
        zh: "Cent Browser 缓存",
        en: "Cent Browser Cache",
        recommended: false,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::Browser360Cache,
        zh: "360 浏览器缓存",
        en: "360 Browser Cache",
        recommended: false,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::WaterfoxCache,
        zh: "Waterfox 缓存",
        en: "Waterfox Cache",
        recommended: false,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
    JunkCategoryDef {
        id: JunkCategoryId::FloorpCache,
        zh: "Floorp 缓存",
        en: "Floorp Cache",
        recommended: false,
        min_age_hours: 0,
        rule_based: true,
        special: false,
    },
];

impl JunkCategoryId {
    pub const ALL: [JunkCategoryId; 32] = [
        JunkCategoryId::TemporaryFiles,
        JunkCategoryId::WindowsLog,
        JunkCategoryId::ThumbnailCache,
        JunkCategoryId::OldPrefetch,
        JunkCategoryId::FontCache,
        JunkCategoryId::SystemCache,
        JunkCategoryId::InstallerCache,
        JunkCategoryId::MemoryDumps,
        JunkCategoryId::ErrorReporting,
        JunkCategoryId::ChkdskFragments,
        JunkCategoryId::ObsoleteInstaller,
        JunkCategoryId::WindowsUpdate,
        JunkCategoryId::WindowsAppsCache,
        JunkCategoryId::RecycleBin,
        JunkCategoryId::RecentDocument,
        JunkCategoryId::Clipboard,
        JunkCategoryId::Custom,
        JunkCategoryId::IeCache,
        JunkCategoryId::EdgeCache,
        JunkCategoryId::ChromeCache,
        JunkCategoryId::FirefoxCache,
        JunkCategoryId::OperaCache,
        JunkCategoryId::OperaGxCache,
        JunkCategoryId::UcCache,
        JunkCategoryId::YandexCache,
        JunkCategoryId::VivaldiCache,
        JunkCategoryId::BraveCache,
        JunkCategoryId::DragonCache,
        JunkCategoryId::CentBrowserCache,
        JunkCategoryId::Browser360Cache,
        JunkCategoryId::WaterfoxCache,
        JunkCategoryId::FloorpCache,
    ];

    pub fn def(self) -> &'static JunkCategoryDef {
        JUNK_DEFS
            .iter()
            .find(|d| d.id == self)
            .expect("every JunkCategoryId has a definition")
    }
}

/// Definition list for UIs that iterate all 32 categories in order.
pub fn junk_category_defs() -> &'static [JunkCategoryDef] {
    &JUNK_DEFS
}

/// One junk scan rule: a root folder + file mask + age limit.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct JunkRule {
    pub category: JunkCategoryId,
    /// Folder template with `%ENV%` placeholders.
    pub root: String,
    /// File mask (`*` / `?`); empty means "whole folder content".
    #[serde(default)]
    pub mask: String,
    #[serde(default)]
    pub min_age_hours: u32,
    /// When true the matched folders themselves are removed (after content).
    #[serde(default)]
    pub remove_dirs: bool,
}

// ---------------------------------------------------------------------------
// Registry cleaner categories (14)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum RegistryCategoryId {
    ActiveXCom,
    FileTypes,
    ApplicationPaths,
    InstalledPrograms,
    HelpFiles,
    HistoryList,
    SharedDlls,
    Fonts,
    FirewallRules,
    StartupPrograms,
    SoundsAppevents,
    WindowsServices,
    ContextMenu,
    ImageFileExecution,
}

#[derive(Clone, Copy, Debug)]
pub struct RegistryCategoryDef {
    pub id: RegistryCategoryId,
    pub zh: &'static str,
    pub en: &'static str,
    /// Safe categories are checked by default and included in "safe only".
    pub safe: bool,
}

const REGISTRY_DEFS: [RegistryCategoryDef; 14] = [
    RegistryCategoryDef {
        id: RegistryCategoryId::ActiveXCom,
        zh: "ActiveX/COM 组件",
        en: "ActiveX/COM Components",
        safe: true,
    },
    RegistryCategoryDef {
        id: RegistryCategoryId::FileTypes,
        zh: "文件类型",
        en: "File Types",
        safe: true,
    },
    RegistryCategoryDef {
        id: RegistryCategoryId::ApplicationPaths,
        zh: "应用程序路径",
        en: "Application Paths",
        safe: true,
    },
    RegistryCategoryDef {
        id: RegistryCategoryId::InstalledPrograms,
        zh: "已安装程序",
        en: "Installed Programs",
        safe: true,
    },
    RegistryCategoryDef {
        id: RegistryCategoryId::HelpFiles,
        zh: "帮助文件",
        en: "Help Files",
        safe: true,
    },
    RegistryCategoryDef {
        id: RegistryCategoryId::HistoryList,
        zh: "历史记录",
        en: "History List",
        safe: false,
    },
    RegistryCategoryDef {
        id: RegistryCategoryId::SharedDlls,
        zh: "共享 DLL",
        en: "Shared DLLs",
        safe: true,
    },
    RegistryCategoryDef {
        id: RegistryCategoryId::Fonts,
        zh: "字体",
        en: "Fonts",
        safe: true,
    },
    RegistryCategoryDef {
        id: RegistryCategoryId::FirewallRules,
        zh: "防火墙规则",
        en: "Firewall Rules",
        safe: false,
    },
    RegistryCategoryDef {
        id: RegistryCategoryId::StartupPrograms,
        zh: "启动程序",
        en: "Startup Programs",
        safe: false,
    },
    RegistryCategoryDef {
        id: RegistryCategoryId::SoundsAppevents,
        zh: "声音事件",
        en: "Sounds and AppEvents",
        safe: false,
    },
    RegistryCategoryDef {
        id: RegistryCategoryId::WindowsServices,
        zh: "Windows 服务",
        en: "Windows Services",
        safe: false,
    },
    RegistryCategoryDef {
        id: RegistryCategoryId::ContextMenu,
        zh: "右键菜单",
        en: "Context Menu",
        safe: false,
    },
    RegistryCategoryDef {
        id: RegistryCategoryId::ImageFileExecution,
        zh: "映像劫持项",
        en: "Image File Execution",
        safe: true,
    },
];

impl RegistryCategoryId {
    pub const ALL: [RegistryCategoryId; 14] = [
        RegistryCategoryId::ActiveXCom,
        RegistryCategoryId::FileTypes,
        RegistryCategoryId::ApplicationPaths,
        RegistryCategoryId::InstalledPrograms,
        RegistryCategoryId::HelpFiles,
        RegistryCategoryId::HistoryList,
        RegistryCategoryId::SharedDlls,
        RegistryCategoryId::Fonts,
        RegistryCategoryId::FirewallRules,
        RegistryCategoryId::StartupPrograms,
        RegistryCategoryId::SoundsAppevents,
        RegistryCategoryId::WindowsServices,
        RegistryCategoryId::ContextMenu,
        RegistryCategoryId::ImageFileExecution,
    ];

    pub fn def(self) -> &'static RegistryCategoryDef {
        REGISTRY_DEFS
            .iter()
            .find(|d| d.id == self)
            .expect("every RegistryCategoryId has a definition")
    }
}

pub fn registry_category_defs() -> &'static [RegistryCategoryDef] {
    &REGISTRY_DEFS
}

/// One issue found by the registry cleaner (or the file finder).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RegistryIssue {
    pub id: u64,
    pub category: RegistryCategoryId,
    /// Short description shown in the "Description" column.
    pub description: String,
    /// Key path (`HKEY_CURRENT_USER\...`) or `key\0value` reference.
    pub location: String,
    /// Value name (empty for default value or whole keys).
    #[serde(default)]
    pub value_name: String,
    #[serde(default)]
    pub value_data: String,
    /// High-confidence problem ("safe").
    #[serde(default)]
    pub safe: bool,
    #[serde(default)]
    pub checked: bool,
}

// ---------------------------------------------------------------------------
// Managers / tools / monitoring / backup models
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct StartupEntry {
    pub name: String,
    pub command: String,
    /// Registry location or startup-folder file path.
    pub location: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub publisher: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub impact: String,
    #[serde(default)]
    pub microsoft: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ServiceEntry {
    pub name: String,
    pub display_name: String,
    pub state: String,
    pub start_type: String,
    pub image_path: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub is_driver: bool,
    #[serde(default)]
    pub microsoft: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct TaskEntry {
    pub name: String,
    pub path: String,
    pub state: String,
    pub action: String,
    #[serde(default)]
    pub trigger: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub last_run: String,
    #[serde(default)]
    pub next_run: String,
    #[serde(default)]
    pub microsoft: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContextMenuEntry {
    pub name: String,
    pub location: String,
    pub command: String,
    #[serde(default)]
    pub is_shell_ex: bool,
    #[serde(default)]
    pub microsoft: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct StoreApp {
    pub name: String,
    pub package_full_name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub publisher: String,
    #[serde(default)]
    pub install_location: String,
    #[serde(default)]
    pub size_bytes: u64,
    #[serde(default)]
    pub install_date: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct WinUpdate {
    pub hotfix_id: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub installed_on: String,
    #[serde(default)]
    pub installed_by: String,
    #[serde(default)]
    pub kb: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct BrowserExtension {
    pub name: String,
    pub browser: String,
    pub version: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub enabled: bool,
}

/// One recorded change of an installation monitored by M2-12.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct MonitorItem {
    pub kind: CleanupKind,
    pub path: String,
    #[serde(default)]
    pub data: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct MonitorLog {
    pub schema: u32,
    pub id: String,
    pub program_name: String,
    #[serde(default)]
    pub program_key: String,
    #[serde(default)]
    pub setup_path: String,
    /// Unix seconds.
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub elapsed_secs: u64,
    #[serde(default)]
    pub items: Vec<MonitorItem>,
}

impl MonitorLog {
    pub fn count_of(&self, kind: CleanupKind) -> usize {
        self.items.iter().filter(|i| i.kind == kind).count()
    }
}

/// Manifest describing one backup package under `data\m2\backups\<id>\`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupManifest {
    pub schema: u32,
    pub id: String,
    /// Unix seconds when the backup was taken.
    pub created_at: i64,
    /// Program/context the backup belongs to.
    #[serde(default)]
    pub label: String,
    /// Registry exports (file name inside the backup folder + key path).
    #[serde(default)]
    pub registry_files: Vec<String>,
    /// Files/folders stored in `files.zip` (original absolute path + whether
    /// the entry is a folder).
    #[serde(default)]
    pub files: Vec<BackupFileEntry>,
    #[serde(default)]
    pub registry_entries: u64,
    #[serde(default)]
    pub total_bytes: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupFileEntry {
    pub path: String,
    #[serde(default)]
    pub is_dir: bool,
    #[serde(default)]
    pub size_bytes: u64,
    /// Entry name inside `files.zip` (empty for directories).
    #[serde(default)]
    pub zip_name: String,
}

/// Result of starting/waiting for an uninstaller command.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct UninstallOutcome {
    pub started: bool,
    pub waited: bool,
    pub exit_code: Option<u32>,
    pub canceled: bool,
    pub timed_out: bool,
    /// MSI-style "reboot required" exit codes (3010 / 1641) or shutdown-blocked.
    pub needs_reboot: bool,
    pub error: Option<String>,
}

/// Which strategy an uninstall command string came from.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UninstallStrategy {
    /// `UninstallString` executed as-is.
    UninstallString,
    /// `MsiExec.exe /X{ProductCode}` from `WindowsInstaller=1`.
    MsiProduct,
    /// `QuietUninstallString` used for silent uninstall.
    QuietString,
    /// `UninstallString` with a per-app silent switch appended.
    SilentSwitch,
    /// `ModifyPath` (MSI `/I{code}`) for the Modify action.
    Modify,
}

/// A resolved command ready to be handed to `wa-win::proc_exec`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct UninstallPlan {
    pub command: String,
    pub exe: String,
    pub params: String,
    pub strategy: UninstallStrategy,
    pub silent: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_app_serde_roundtrip() {
        let app = InstalledApp {
            reg_key:
                "HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\7-Zip"
                    .into(),
            root: "HKEY_LOCAL_MACHINE".into(),
            subkey: "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\7-Zip".into(),
            view: "64".into(),
            name: "7-Zip 26.06 (x64)".into(),
            version: "26.06".into(),
            publisher: "Igor Pavlov".into(),
            install_date: "20261214".into(),
            install_ts: parse_install_date("20261214"),
            estimated_kb: Some(5761),
            uninstall_string: "\"D:\\7-Zip\\Uninstall.exe\"".into(),
            display_icon: "D:\\7-Zip\\7zFM.exe,0".into(),
            icon_path: "D:\\7-Zip\\7zFM.exe".into(),
            type64: true,
            source: "uninstall_reg".into(),
            ..Default::default()
        };
        let json = serde_json::to_string(&app).unwrap();
        let back: InstalledApp = serde_json::from_str(&json).unwrap();
        assert_eq!(app, back);
        assert_eq!(app.display_size(), "5.63 MB");
        assert_eq!(app.install_date_text(), "2026/12/14");
        assert_eq!(app.msi_product_code(), None);
        assert!(app.matches_search("7-zip"));
        assert!(app.matches_search("IGOR"));
        assert!(!app.matches_search("winrar"));
    }

    #[test]
    fn size_formatting_matches_expectations() {
        assert_eq!(format_kb(512), "512 KB");
        assert_eq!(format_kb(5761), "5.63 MB");
        assert_eq!(format_kb(1024), "1.00 MB");
        assert_eq!(format_kb(2 * 1024 * 1024), "2.00 GB");
        let mut app = InstalledApp::default();
        assert_eq!(app.display_size(), "");
        app.estimated_kb = Some(0);
        assert_eq!(app.display_size(), "");
    }

    #[test]
    fn install_dates_and_relative_text() {
        let ts = parse_install_date("20261214").unwrap();
        assert_eq!(format_date(ts), "2026/12/14");
        assert_eq!(parse_install_date("2026-12-14"), Some(ts));
        assert_eq!(parse_install_date("20261314"), None);
        assert_eq!(parse_install_date("junk"), None);
        // 2026-12-20 minus 2026-12-14 = 6 days.
        let now = parse_install_date("20261220").unwrap() + 3600;
        assert_eq!(relative_day_text(ts, now), "6 天前");
        assert_eq!(relative_day_text(now, now), "今天");
        assert_eq!(relative_day_text(now - 86400, now), "昨天");
        assert_eq!(relative_day_text(now - 86400 * 60, now), "2 个月前");
        assert_eq!(relative_day_text(now - 86400 * 800, now), "2 年前");
        // Leap day sanity: 20240229 -> 1970-01-01 + 19782 days.
        assert_eq!(
            days_from_civil(2024, 2, 29) - days_from_civil(2024, 2, 28),
            1
        );
        assert_eq!(format_date(0), "1970/01/01");
    }

    #[test]
    fn display_icon_parsing() {
        assert_eq!(
            parse_display_icon(r#""C:\Program Files\App\app.exe",0"#),
            (r"C:\Program Files\App\app.exe".into(), 0)
        );
        assert_eq!(
            parse_display_icon(r"C:\App\icon.ico"),
            (r"C:\App\icon.ico".into(), 0)
        );
        assert_eq!(
            parse_display_icon(r"C:\App\res.dll,-101"),
            (r"C:\App\res.dll".into(), -101)
        );
        assert_eq!(
            parse_display_icon(r"@C:\App\res.dll,-5"),
            (r"C:\App\res.dll".into(), -5)
        );
        assert_eq!(parse_display_icon(""), (String::new(), 0));
        assert_eq!(
            parse_display_icon(r"C:\a b\c.exe, 3"),
            (r"C:\a b\c.exe".into(), 3)
        );
    }

    #[test]
    fn command_parsing_helpers() {
        assert_eq!(
            executable_from_command(r#""C:\Program Files\X\unins000.exe" /SILENT"#),
            r"C:\Program Files\X\unins000.exe"
        );
        assert_eq!(
            executable_from_command(r"C:\X\unins.exe /S"),
            r"C:\X\unins.exe"
        );
        assert_eq!(
            executable_from_command(r"MsiExec.exe /I{ABC}"),
            "MsiExec.exe"
        );
        assert_eq!(
            parent_folder(r"C:\Program Files\X\app.exe"),
            r"C:\Program Files\X"
        );
        assert_eq!(parent_folder("C:\\"), "");
        assert_eq!(parent_folder("relative.exe"), "");
    }

    #[test]
    fn msi_product_code() {
        let mut app = InstalledApp {
            subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{90160000-008C-0000-1000-0000000FF1CE}".into(),
            ..Default::default()
        };
        assert_eq!(
            app.msi_product_code().as_deref(),
            Some("{90160000-008C-0000-1000-0000000FF1CE}")
        );
        app.subkey = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\7-Zip".into();
        assert!(app.msi_product_code().is_none());
    }

    #[test]
    fn cleanup_kind_order_and_parse() {
        let mut kinds = vec![
            CleanupKind::Folder,
            CleanupKind::Process,
            CleanupKind::RegKey,
            CleanupKind::File,
            CleanupKind::Service,
            CleanupKind::Shortcut,
            CleanupKind::Startup,
            CleanupKind::Task,
            CleanupKind::ContextMenu,
            CleanupKind::RegValue,
        ];
        kinds.sort_by_key(|k| k.exec_rank());
        assert_eq!(
            kinds,
            vec![
                CleanupKind::Process,
                CleanupKind::Service,
                CleanupKind::Task,
                CleanupKind::Startup,
                CleanupKind::ContextMenu,
                CleanupKind::RegValue,
                CleanupKind::RegKey,
                CleanupKind::Shortcut,
                CleanupKind::File,
                CleanupKind::Folder,
            ]
        );
        for k in CleanupKind::ALL {
            assert_eq!(CleanupKind::parse(k.english_name()), Some(k));
            assert!(!k.category_label().is_empty());
        }
        assert_eq!(CleanupKind::parse("nope"), None);
    }

    #[test]
    fn cleanup_item_serde_and_rules() {
        let item = CleanupItem::new(7, CleanupKind::RegValue, r"HKCU\Software\Foo|Bar");
        let json = serde_json::to_string(&item).unwrap();
        let back: CleanupItem = serde_json::from_str(&json).unwrap();
        assert_eq!(item, back);

        let set = LeftoverRuleSet {
            schema: 1,
            apps: vec![LeftoverAppRule {
                name: "demo-app".into(),
                publisher: "Demo Corp".into(),
                match_any: vec!["Demo App".into()],
                rules: vec![
                    LeftoverRule {
                        kind: CleanupKind::Folder,
                        path: r"%LocalAppData%\DemoApp".into(),
                        data: String::new(),
                        certain: true,
                    },
                    LeftoverRule {
                        kind: CleanupKind::RegKey,
                        path: r"HKCU\Software\DemoApp".into(),
                        data: String::new(),
                        certain: false,
                    },
                ],
            }],
        };
        let set2: LeftoverRuleSet =
            serde_json::from_str(&serde_json::to_string(&set).unwrap()).unwrap();
        assert_eq!(set, set2);

        let hits = set.matching_rules("Demo App 2.0", "Demo Corp");
        assert_eq!(hits.len(), 2);
        // Publisher mismatch filters the rule out.
        assert!(set.matching_rules("Demo App 2.0", "Other Corp").is_empty());
        // Publisher filter alone is not enough: a token must also hit the name.
        assert!(set.matching_rules("Something", "demo corp x").is_empty());
        assert_eq!(set.matching_rules("Demo App Pro", "Demo Corp").len(), 2);
        assert!(set.matching_rules("Unrelated", "Nobody").is_empty());

        let expanded = expand_placeholders(r"%LocalAppData%\DemoApp\%Missing%", &|k| {
            if k.eq_ignore_ascii_case("LocalAppData") {
                Some(r"C:\Users\U\AppData\Local".into())
            } else {
                None
            }
        });
        assert_eq!(expanded, r"C:\Users\U\AppData\Local\DemoApp\%Missing%");
        assert_eq!(expand_placeholders("no vars", &|_| None), "no vars");
    }

    #[test]
    fn junk_and_registry_category_tables_are_complete() {
        let junk = junk_category_defs();
        assert_eq!(junk.len(), 32);
        assert_eq!(JunkCategoryId::ALL.len(), 32);
        for (i, d) in junk.iter().enumerate() {
            assert_eq!(d.id, JunkCategoryId::ALL[i], "definition order matches ALL");
            assert!(!d.zh.is_empty() && !d.en.is_empty());
            assert_eq!(d.id.def().zh, d.zh);
        }
        assert_eq!(junk.iter().filter(|d| d.recommended).count(), 11);
        let regs = registry_category_defs();
        assert_eq!(regs.len(), 14);
        for (i, d) in regs.iter().enumerate() {
            assert_eq!(d.id, RegistryCategoryId::ALL[i]);
            assert_eq!(d.id.def().zh, d.zh);
        }
        assert_eq!(regs.iter().filter(|d| d.safe).count(), 8);
        // Every junk category id survives a serde round trip.
        for id in JunkCategoryId::ALL {
            let s = serde_json::to_string(&id).unwrap();
            assert_eq!(serde_json::from_str::<JunkCategoryId>(&s).unwrap(), id);
        }
        for id in RegistryCategoryId::ALL {
            let s = serde_json::to_string(&id).unwrap();
            assert_eq!(serde_json::from_str::<RegistryCategoryId>(&s).unwrap(), id);
        }
    }

    #[test]
    fn manager_and_monitor_models_roundtrip() {
        let log = MonitorLog {
            schema: 1,
            id: "demo".into(),
            program_name: "Demo App".into(),
            created_at: 1_700_000_000,
            items: vec![
                MonitorItem {
                    kind: CleanupKind::File,
                    path: r"C:\X\a.dll".into(),
                    data: String::new(),
                },
                MonitorItem {
                    kind: CleanupKind::RegKey,
                    path: r"HKCU\Software\Demo".into(),
                    data: String::new(),
                },
                MonitorItem {
                    kind: CleanupKind::File,
                    path: r"C:\X\b.dll".into(),
                    data: String::new(),
                },
            ],
            ..Default::default()
        };
        let back: MonitorLog = serde_json::from_str(&serde_json::to_string(&log).unwrap()).unwrap();
        assert_eq!(back, log);
        assert_eq!(log.count_of(CleanupKind::File), 2);
        assert_eq!(log.count_of(CleanupKind::RegKey), 1);
        assert_eq!(log.count_of(CleanupKind::Service), 0);

        let manifest = BackupManifest {
            schema: 1,
            id: "b1".into(),
            created_at: 123,
            label: "Demo App".into(),
            registry_files: vec!["reg-0.reg".into()],
            files: vec![BackupFileEntry {
                path: r"C:\X\a.dll".into(),
                is_dir: false,
                size_bytes: 10,
                zip_name: "f/0-a.dll".into(),
            }],
            registry_entries: 3,
            total_bytes: 10,
        };
        let back: BackupManifest =
            serde_json::from_str(&serde_json::to_string(&manifest).unwrap()).unwrap();
        assert_eq!(back, manifest);

        let outcome = UninstallOutcome {
            started: true,
            waited: true,
            exit_code: Some(3010),
            needs_reboot: true,
            ..Default::default()
        };
        let back: UninstallOutcome =
            serde_json::from_str(&serde_json::to_string(&outcome).unwrap()).unwrap();
        assert_eq!(back, outcome);

        let plan = UninstallPlan {
            command: "MsiExec.exe /X{A}".into(),
            exe: "MsiExec.exe".into(),
            params: "/X{A}".into(),
            strategy: UninstallStrategy::MsiProduct,
            silent: false,
        };
        let back: UninstallPlan =
            serde_json::from_str(&serde_json::to_string(&plan).unwrap()).unwrap();
        assert_eq!(back, plan);
    }
}

//! Installed-program enumeration from the Uninstall registry keys, plus
//! filtering / sorting / hidden + override stores / cache with "recently
//! installed" detection.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use wa_core::m2::{
    InstalledApp, executable_from_command, parent_folder, parse_display_icon, parse_install_date,
};
use wa_win::reg::{RegRoot, RegView, full_key_path, key_last_write_time};

use crate::data::{DataPaths, now_unix, read_json, write_json_atomic};

/// One `...\CurrentVersion\Uninstall` registry location to scan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UninstallRoot {
    pub root: RegRoot,
    pub path: String,
    pub view: RegView,
    /// `"64"` / `"32"` stored on each discovered app.
    pub view_tag: String,
    pub type64: bool,
}

impl UninstallRoot {
    /// Full key path shown in the UI, e.g. `HKEY_LOCAL_MACHINE\SOFTWARE\...`.
    pub fn display_path(&self) -> String {
        full_key_path(self.root, &self.path)
    }
}

/// The four registry roots an uninstaller must look at (64-bit + WOW6432Node
/// for both HKLM and HKCU).
pub fn default_roots() -> Vec<UninstallRoot> {
    vec![
        UninstallRoot {
            root: RegRoot::LocalMachine,
            path: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall".into(),
            view: RegView::View64,
            view_tag: "64".into(),
            type64: true,
        },
        UninstallRoot {
            root: RegRoot::LocalMachine,
            path: r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall".into(),
            view: RegView::View64,
            view_tag: "32".into(),
            type64: false,
        },
        UninstallRoot {
            root: RegRoot::CurrentUser,
            path: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall".into(),
            view: RegView::View64,
            view_tag: "64".into(),
            type64: true,
        },
        UninstallRoot {
            root: RegRoot::CurrentUser,
            path: r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall".into(),
            view: RegView::View64,
            view_tag: "32".into(),
            type64: false,
        },
    ]
}

/// Convert a Windows FILETIME (100 ns ticks since 1601) to unix seconds.
pub fn filetime_to_unix(ft: u64) -> i64 {
    (ft / 10_000_000) as i64 - 11_644_473_600
}

/// Convert a standard MSI GUID `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}` into
/// the packed 32-hex-char product code used under `Installer\Products\`.
fn pack_msi_guid(guid: &str) -> Option<String> {
    let inner = guid.trim().strip_prefix('{')?.strip_suffix('}')?;
    let parts: Vec<&str> = inner.split('-').collect();
    if parts.len() != 5
        || parts[0].len() != 8
        || parts[1].len() != 4
        || parts[2].len() != 4
        || parts[3].len() != 4
        || parts[4].len() != 12
    {
        return None;
    }
    let mut out = String::with_capacity(32);
    for p in &parts[..3] {
        out.extend(p.chars().rev());
    }
    for p in &parts[3..] {
        let bytes = p.as_bytes();
        let mut i = 0;
        while i + 1 < bytes.len() {
            out.push(bytes[i + 1] as char);
            out.push(bytes[i] as char);
            i += 2;
        }
    }
    if out.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(out.to_ascii_uppercase())
    } else {
        None
    }
}

fn extract_guid(s: &str) -> Option<&str> {
    let start = s.find('{')?;
    let rest = &s[start..];
    let end = rest.find('}')?;
    let candidate = &rest[..=end];
    if candidate.len() == 38 {
        Some(candidate)
    } else {
        None
    }
}

fn msi_product_icon(subkey: &str, uninstall_string: &str) -> Option<(String, i32)> {
    let guid = extract_guid(subkey).or_else(|| extract_guid(uninstall_string))?;
    let packed = pack_msi_guid(guid)?;
    let key_path = format!(r"SOFTWARE\Classes\Installer\Products\{packed}");
    let key =
        wa_win::reg::RegKey::open_read(RegRoot::LocalMachine, &key_path, RegView::View64).ok()?;
    let raw = key.get_string("ProductIcon")?;
    let (mut path, idx) = parse_display_icon(&raw);
    if path.contains('%') {
        path = wa_win::fs::expand_env(&path);
    }
    if !path.is_empty() && std::path::Path::new(&path).exists() {
        Some((path, idx))
    } else {
        None
    }
}

fn resolve_exe_path(exe: &str) -> String {
    let trimmed = exe.trim();
    if trimmed.is_empty() || std::path::Path::new(trimmed).exists() {
        return trimmed.to_string();
    }
    if !trimmed.contains(['\\', '/']) {
        let sys_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        for sub in ["System32", "SysWOW64"] {
            let cand = format!(r"{sys_root}\{sub}\{trimmed}");
            if std::path::Path::new(&cand).exists() {
                return cand;
            }
        }
    }
    trimmed.to_string()
}

/// Scan one registry location for uninstall entries. Read-only.
pub fn scan_root(root: &UninstallRoot) -> Vec<InstalledApp> {
    let mut out = Vec::new();
    let Ok(key) = wa_win::reg::RegKey::open_read(root.root, &root.path, root.view) else {
        return out;
    };
    let Ok(subkeys) = key.enum_subkeys() else {
        return out;
    };
    for sub in subkeys {
        let Ok(entry) = key.open_subkey(&sub) else {
            continue;
        };
        let get = |name: &str| entry.get_string(name).unwrap_or_default();
        let name = get("DisplayName").trim().to_string();
        if name.is_empty() {
            // Entries without a display name are not listed by any uninstaller.
            continue;
        }
        let subkey_path = format!("{}\\{}", root.path, sub);
        let key_time = key_last_write_time(root.root, &subkey_path, root.view)
            .map(filetime_to_unix)
            .filter(|&t| t > 0);

        let install_date = get("InstallDate").trim().to_string();
        let mut install_ts = parse_install_date(&install_date);
        if install_ts.is_none() {
            install_ts = key_time;
        }

        let display_icon = get("DisplayIcon").trim().to_string();
        let (mut icon_path, mut icon_index) = parse_display_icon(&display_icon);
        if icon_path.contains('%') {
            icon_path = wa_win::fs::expand_env(&icon_path);
        }

        let install_location = get("InstallLocation").trim().trim_matches('"').to_string();
        let uninstall_string = get("UninstallString").trim().to_string();

        if icon_path.is_empty() || !std::path::Path::new(&icon_path).exists() {
            if let Some((msi_path, msi_idx)) = msi_product_icon(&sub, &uninstall_string) {
                icon_path = msi_path;
                icon_index = msi_idx;
            } else if icon_path.is_empty() && !uninstall_string.is_empty() {
                let exe = resolve_exe_path(&executable_from_command(&uninstall_string));
                if exe.to_lowercase().ends_with(".exe") {
                    icon_path = exe;
                }
            } else if !icon_path.is_empty() {
                let resolved = resolve_exe_path(&icon_path);
                if std::path::Path::new(&resolved).exists() {
                    icon_path = resolved;
                }
            }
        }

        let mut install_path = install_location.trim_end_matches(['\\', '/']).to_string();
        if install_path.is_empty() {
            let exe = executable_from_command(&uninstall_string);
            if exe.to_lowercase().ends_with(".exe") {
                install_path = parent_folder(&exe);
            }
        }

        let system_component = entry.get_u32("SystemComponent").unwrap_or(0) == 1;
        let windows_installer = entry.get_u32("WindowsInstaller").unwrap_or(0) == 1;
        let no_remove = entry.get_u32("NoRemove").unwrap_or(0) == 1;

        let app = InstalledApp {
            reg_key: full_key_path(root.root, &subkey_path),
            root: root.root.name().to_string(),
            subkey: subkey_path,
            view: root.view_tag.clone(),
            name,
            version: get("DisplayVersion").trim().to_string(),
            publisher: get("Publisher").trim().to_string(),
            comments: get("Comments").trim().to_string(),
            install_date,
            install_ts,
            install_location,
            display_icon,
            icon_path,
            icon_index,
            install_path,
            uninstall_string,
            quiet_uninstall_string: get("QuietUninstallString").trim().to_string(),
            modify_path: get("ModifyPath").trim().to_string(),
            url: get("URLInfoAbout").trim().to_string(),
            estimated_kb: entry.get_u32("EstimatedSize"),
            windows_installer,
            system_component,
            parent_key: get("ParentKeyName").trim().to_string(),
            parent_display_name: get("ParentDisplayName").trim().to_string(),
            release_type: get("ReleaseType").trim().to_string(),
            no_remove,
            type64: root.type64,
            hidden: false,
            source: "uninstall_reg".into(),
            monitor_log: String::new(),
            recently_installed: false,
            key_time,
        };
        out.push(app);
    }
    out
}

/// Scan all given roots; duplicate keys (same full path) are removed.
pub fn scan_roots(roots: &[UninstallRoot]) -> Vec<InstalledApp> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for root in roots {
        for app in scan_root(root) {
            if seen.insert(app.reg_key.to_lowercase()) {
                out.push(app);
            }
        }
    }
    out
}

/// Scan the real machine (HKLM/HKCU × 64-bit/WOW6432Node).
pub fn scan_registry() -> Vec<InstalledApp> {
    scan_roots(&default_roots())
}

/// Which entries a view shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppListMode {
    /// Main uninstaller list: no hidden entries, no system components, no
    /// child/update entries.
    Main,
    /// Component manager: entries excluded from the main list (hidden,
    /// `SystemComponent=1`, child entries).
    Components,
    /// Everything.
    All,
}

/// True when the app belongs to the main list.
pub fn in_main_list(app: &InstalledApp, hidden: &HashSet<String>) -> bool {
    !hidden.contains(&app.reg_key.to_lowercase())
        && !app.system_component
        && app.parent_key.is_empty()
        && app.parent_display_name.is_empty()
}

/// Filter entries according to `mode`; hidden keys are matched case-insensitively.
pub fn filter_apps(
    apps: &[InstalledApp],
    hidden: &HashSet<String>,
    mode: AppListMode,
) -> Vec<InstalledApp> {
    apps.iter()
        .filter(|a| {
            let main = in_main_list(a, hidden);
            match mode {
                AppListMode::Main => main,
                AppListMode::Components => !main,
                AppListMode::All => true,
            }
        })
        .cloned()
        .collect()
}

/// Editable per-app overrides (`overrides.json`), keyed by lowercased `reg_key`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppOverride {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub publisher: Option<String>,
    #[serde(default)]
    pub comments: Option<String>,
    #[serde(default)]
    pub icon_path: Option<String>,
    #[serde(default)]
    pub icon_index: Option<i32>,
}

impl AppOverride {
    pub fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.publisher.is_none()
            && self.comments.is_none()
            && self.icon_path.is_none()
            && self.icon_index.is_none()
    }
}

/// Apply overrides in place.
pub fn apply_overrides(apps: &mut [InstalledApp], overrides: &HashMap<String, AppOverride>) {
    for app in apps.iter_mut() {
        if let Some(ov) = overrides.get(&app.reg_key.to_lowercase()) {
            if let Some(name) = &ov.name
                && !name.trim().is_empty()
            {
                app.name = name.trim().to_string();
            }
            if let Some(publisher) = &ov.publisher {
                app.publisher = publisher.trim().to_string();
            }
            if let Some(comments) = &ov.comments {
                app.comments = comments.trim().to_string();
            }
            if let Some(icon_path) = &ov.icon_path
                && !icon_path.trim().is_empty()
            {
                app.icon_path = icon_path.trim().to_string();
                if let Some(idx) = ov.icon_index {
                    app.icon_index = idx;
                }
            }
        }
    }
}

/// Flag entries whose key was not present in `previous_keys`; returns the
/// keys that are new.
pub fn mark_newly_installed(
    apps: &mut [InstalledApp],
    previous_keys: &HashSet<String>,
) -> Vec<String> {
    let mut new_keys = Vec::new();
    for app in apps.iter_mut() {
        let k = app.reg_key.to_lowercase();
        if !previous_keys.contains(&k) {
            app.recently_installed = true;
            if !new_keys.contains(&k) {
                new_keys.push(k);
            }
        }
    }
    new_keys
}

/// Sort column for the program list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppSortColumn {
    Name,
    Publisher,
    Version,
    Size,
    Type,
    InstallDate,
}

/// Sort in place; ties fall back to name. `None` dates sort last.
pub fn sort_apps(apps: &mut [InstalledApp], column: AppSortColumn, descending: bool) {
    use std::cmp::Ordering;
    apps.sort_by(|a, b| {
        let ord = match column {
            AppSortColumn::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            AppSortColumn::Publisher => a.publisher.to_lowercase().cmp(&b.publisher.to_lowercase()),
            AppSortColumn::Version => natural_cmp(&a.version, &b.version),
            AppSortColumn::Size => a
                .estimated_kb
                .unwrap_or(0)
                .cmp(&b.estimated_kb.unwrap_or(0)),
            AppSortColumn::Type => a.type64.cmp(&b.type64),
            AppSortColumn::InstallDate => match (a.install_ts, b.install_ts) {
                (Some(x), Some(y)) => x.cmp(&y),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            },
        };
        let ord = if descending { ord.reverse() } else { ord };
        ord.then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
}

/// Compare strings treating digit runs numerically (`1.10` > `1.9`).
fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let a: Vec<char> = a.to_lowercase().chars().collect();
    let b: Vec<char> = b.to_lowercase().chars().collect();
    let (mut i, mut j) = (0usize, 0usize);
    while i < a.len() && j < b.len() {
        if a[i].is_ascii_digit() && b[j].is_ascii_digit() {
            let si = i;
            while i < a.len() && a[i].is_ascii_digit() {
                i += 1;
            }
            let sj = j;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            let na: String = a[si..i].iter().collect();
            let nb: String = b[sj..j].iter().collect();
            let na = na.trim_start_matches('0');
            let nb = nb.trim_start_matches('0');
            let ord = na.len().cmp(&nb.len()).then_with(|| na.cmp(nb));
            if ord != Ordering::Equal {
                return ord;
            }
        } else {
            let ord = a[i].cmp(&b[i]);
            if ord != Ordering::Equal {
                return ord;
            }
            i += 1;
            j += 1;
        }
    }
    (a.len() - i).cmp(&(b.len() - j))
}

/// Cached scan result (`apps-cache.json`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AppCache {
    pub schema: u32,
    pub scanned_at: i64,
    pub apps: Vec<InstalledApp>,
}

pub fn load_cache(path: &std::path::Path) -> Option<AppCache> {
    read_json::<AppCache>(path).filter(|c| c.schema == 1)
}

/// Load hidden keys (stored lowercased).
pub fn load_hidden(path: &std::path::Path) -> HashSet<String> {
    read_json::<Vec<String>>(path)
        .map(|v| v.into_iter().map(|s| s.to_lowercase()).collect())
        .unwrap_or_default()
}

pub fn save_hidden(path: &std::path::Path, hidden: &HashSet<String>) -> Result<(), String> {
    let mut v: Vec<String> = hidden.iter().cloned().collect();
    v.sort();
    write_json_atomic(path, &v)
}

pub fn load_overrides(path: &std::path::Path) -> HashMap<String, AppOverride> {
    let map: HashMap<String, AppOverride> = read_json(path).unwrap_or_default();
    map.into_iter()
        .map(|(k, v)| (k.to_lowercase(), v))
        .collect()
}

pub fn save_overrides(
    path: &std::path::Path,
    overrides: &HashMap<String, AppOverride>,
) -> Result<(), String> {
    write_json_atomic(path, overrides)
}

/// Full refresh: scan, diff against the previous cache (marking new entries),
/// apply overrides + hidden flags, persist the cache. Returns the cache that
/// was written.
pub fn refresh_apps(paths: &DataPaths, roots: &[UninstallRoot]) -> AppCache {
    let previous = load_cache(&paths.apps_cache());
    let hidden = load_hidden(&paths.hidden());
    let overrides = load_overrides(&paths.overrides());

    let mut apps = scan_roots(roots);

    if let Some(prev) = &previous {
        let prev_keys: HashSet<String> =
            prev.apps.iter().map(|a| a.reg_key.to_lowercase()).collect();
        mark_newly_installed(&mut apps, &prev_keys);
    }
    for app in apps.iter_mut() {
        app.hidden = hidden.contains(&app.reg_key.to_lowercase());
    }
    apply_overrides(&mut apps, &overrides);

    let cache = AppCache {
        schema: 1,
        scanned_at: now_unix(),
        apps,
    };
    let _ = write_json_atomic(&paths.apps_cache(), &cache);
    cache
}

#[cfg(test)]
mod tests {
    use super::*;
    use wa_core::m2::CleanupKind;
    use wa_win::reg::{RegKey, RegRoot, RegView, delete_key_tree, full_key_path};

    struct TestReg {
        path: String,
    }

    impl TestReg {
        fn new(tag: &str) -> Self {
            let path = format!(
                "Software\\WinAtelierTest\\apps-{tag}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0)
            );
            let _ = delete_key_tree(RegRoot::CurrentUser, &path, RegView::View64);
            Self { path }
        }
        fn root(&self) -> UninstallRoot {
            UninstallRoot {
                root: RegRoot::CurrentUser,
                path: format!("{}\\Uninstall", self.path),
                view: RegView::View64,
                view_tag: "64".into(),
                type64: true,
            }
        }
    }

    impl Drop for TestReg {
        fn drop(&mut self) {
            let _ = delete_key_tree(RegRoot::CurrentUser, &self.path, RegView::View64);
        }
    }

    fn sample(
        name: &str,
        publisher: &str,
        kb: Option<u32>,
        ts: Option<i64>,
        t64: bool,
    ) -> InstalledApp {
        InstalledApp {
            reg_key: format!("HKEY_CURRENT_USER\\Software\\X\\{name}"),
            name: name.into(),
            publisher: publisher.into(),
            version: "1.0".into(),
            estimated_kb: kb,
            install_ts: ts,
            type64: t64,
            ..Default::default()
        }
    }

    #[test]
    fn scan_custom_root_reads_fixture_entry() {
        let test = TestReg::new("scan");
        let uninstall = format!("{}\\Uninstall", test.path);
        let entry = RegKey::create(
            RegRoot::CurrentUser,
            &format!("{uninstall}\\自动测试 应用"),
            RegView::View64,
        )
        .unwrap();
        entry
            .set_string("DisplayName", "自动测试 应用 2.0")
            .unwrap();
        entry.set_string("DisplayVersion", "2.0.1").unwrap();
        entry.set_string("Publisher", "测试发布者").unwrap();
        entry.set_string("InstallDate", "20261201").unwrap();
        entry.set_u32("EstimatedSize", 20480).unwrap();
        entry
            .set_string("InstallLocation", r"C:\Temp\自动测试\")
            .unwrap();
        entry
            .set_string("DisplayIcon", r#""C:\Temp\自动测试\app.exe",3"#)
            .unwrap();
        entry
            .set_string(
                "UninstallString",
                r#""C:\Temp\自动测试\unins000.exe" /SILENT"#,
            )
            .unwrap();
        entry
            .set_string(
                "QuietUninstallString",
                r#""C:\Temp\自动测试\unins000.exe" /VERYSILENT"#,
            )
            .unwrap();
        entry
            .set_string("URLInfoAbout", "https://example.invalid")
            .unwrap();
        entry.set_u32("WindowsInstaller", 1).unwrap();
        drop(entry);

        // An entry without DisplayName is skipped.
        let unnamed = RegKey::create(
            RegRoot::CurrentUser,
            &format!("{uninstall}\\NoName"),
            RegView::View64,
        )
        .unwrap();
        unnamed.set_string("Publisher", "X").unwrap();
        drop(unnamed);

        // A system component + a child entry.
        let comp = RegKey::create(
            RegRoot::CurrentUser,
            &format!("{uninstall}\\Comp"),
            RegView::View64,
        )
        .unwrap();
        comp.set_string("DisplayName", "组件").unwrap();
        comp.set_u32("SystemComponent", 1).unwrap();
        drop(comp);
        let child = RegKey::create(
            RegRoot::CurrentUser,
            &format!("{uninstall}\\Child"),
            RegView::View64,
        )
        .unwrap();
        child.set_string("DisplayName", "子项").unwrap();
        child.set_string("ParentKeyName", "Parent").unwrap();
        drop(child);

        let apps = scan_roots(&[test.root()]);
        assert_eq!(
            apps.len(),
            3,
            "entries: {:?}",
            apps.iter().map(|a| &a.name).collect::<Vec<_>>()
        );

        let app = apps.iter().find(|a| a.name == "自动测试 应用 2.0").unwrap();
        assert_eq!(app.version, "2.0.1");
        assert_eq!(app.publisher, "测试发布者");
        assert_eq!(app.install_date, "20261201");
        assert_eq!(app.install_ts, parse_install_date("20261201"));
        assert_eq!(app.estimated_kb, Some(20480));
        assert_eq!(app.display_size(), "20.00 MB");
        assert_eq!(app.install_location, r"C:\Temp\自动测试\");
        assert_eq!(app.icon_path, r"C:\Temp\自动测试\app.exe");
        assert_eq!(app.icon_index, 3);
        assert_eq!(app.install_path, r"C:\Temp\自动测试");
        assert_eq!(
            app.uninstall_string,
            r#""C:\Temp\自动测试\unins000.exe" /SILENT"#
        );
        assert_eq!(
            app.quiet_uninstall_string,
            r#""C:\Temp\自动测试\unins000.exe" /VERYSILENT"#
        );
        assert_eq!(app.url, "https://example.invalid");
        assert!(app.windows_installer);
        assert!(app.type64, "view tag drives type");
        assert_eq!(app.view, "64");
        assert_eq!(
            app.reg_key,
            full_key_path(RegRoot::CurrentUser, &format!("{uninstall}\\自动测试 应用"))
        );
        assert!(app.key_time.is_some());
        assert!(app.install_ts.is_some());

        // Filtering: main = the one normal app; components = system comp + child + hidden.
        let hidden: HashSet<String> = HashSet::new();
        let main = filter_apps(&apps, &hidden, AppListMode::Main);
        assert_eq!(main.len(), 1);
        let comps = filter_apps(&apps, &hidden, AppListMode::Components);
        assert_eq!(comps.len(), 2);
        let hidden_set: HashSet<String> = [app.reg_key.to_lowercase()].into_iter().collect();
        assert!(filter_apps(&apps, &hidden_set, AppListMode::Main).is_empty());
        assert_eq!(filter_apps(&apps, &hidden, AppListMode::All).len(), 3);
    }

    #[test]
    fn real_scan_finds_programs_with_core_fields() {
        let apps = scan_registry();
        assert!(!apps.is_empty(), "expected at least one installed program");
        for app in &apps {
            assert!(!app.name.is_empty());
            assert!(app.reg_key.starts_with("HKEY_"));
            assert!(app.view == "64" || app.view == "32");
            assert!(app.install_date_text().is_empty() || app.install_date_text().contains('/'));
        }
        // The scan must be deterministic enough to survive a second run.
        let again = scan_registry();
        assert_eq!(apps.len(), again.len());
    }

    #[test]
    fn filtering_sorting_searching_are_pure() {
        let apps = vec![
            InstalledApp {
                name: "Beta".into(),
                publisher: "Zed".into(),
                estimated_kb: Some(100),
                install_ts: Some(300),
                type64: false,
                version: "1.9".into(),
                ..sample("Beta", "Zed", Some(100), Some(300), false)
            },
            InstalledApp {
                name: "alpha".into(),
                publisher: "abc".into(),
                estimated_kb: Some(500),
                install_ts: Some(100),
                type64: true,
                version: "1.10".into(),
                ..sample("alpha", "abc", Some(500), Some(100), true)
            },
            InstalledApp {
                name: "Gamma".into(),
                publisher: "Mid".into(),
                estimated_kb: None,
                install_ts: None,
                type64: true,
                version: "2.0".into(),
                ..sample("Gamma", "Mid", None, None, true)
            },
        ];
        let hidden: HashSet<String> = HashSet::new();
        assert_eq!(filter_apps(&apps, &hidden, AppListMode::Main).len(), 3);

        let mut by_name = apps.clone();
        sort_apps(&mut by_name, AppSortColumn::Name, false);
        assert_eq!(
            by_name.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(),
            vec!["alpha", "Beta", "Gamma"]
        );
        sort_apps(&mut by_name, AppSortColumn::Name, true);
        assert_eq!(
            by_name.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(),
            vec!["Gamma", "Beta", "alpha"]
        );

        let mut by_size = apps.clone();
        sort_apps(&mut by_size, AppSortColumn::Size, true);
        assert_eq!(by_size[0].name, "alpha");
        assert_eq!(by_size[2].name, "Gamma");

        let mut by_date = apps.clone();
        sort_apps(&mut by_date, AppSortColumn::InstallDate, false);
        assert_eq!(by_date[0].name, "alpha");
        assert_eq!(by_date[2].name, "Gamma", "None dates sort last");

        let mut by_ver = apps.clone();
        sort_apps(&mut by_ver, AppSortColumn::Version, false);
        assert_eq!(by_ver[0].version, "1.9");
        assert_eq!(by_ver[1].version, "1.10");
        assert_eq!(by_ver[2].version, "2.0");

        assert!(apps[0].matches_search("beta"));
        assert!(apps[0].matches_search("zed"));
        assert!(!apps[0].matches_search("alpha"));
    }

    #[test]
    fn overrides_hidden_and_new_detection() {
        let mut apps = vec![
            sample("AppA", "PubA", Some(1), None, true),
            sample("AppB", "PubB", Some(2), None, false),
        ];
        let key_a = apps[0].reg_key.to_lowercase();
        let mut overrides = HashMap::new();
        overrides.insert(
            key_a.clone(),
            AppOverride {
                name: Some("改名后的 A".into()),
                publisher: Some("新发布者".into()),
                icon_path: Some(r"C:\Icons\a.ico".into()),
                icon_index: Some(2),
                ..Default::default()
            },
        );
        apply_overrides(&mut apps, &overrides);
        assert_eq!(apps[0].name, "改名后的 A");
        assert_eq!(apps[0].publisher, "新发布者");
        assert_eq!(apps[0].icon_path, r"C:\Icons\a.ico");
        assert_eq!(apps[0].icon_index, 2);
        assert_eq!(apps[1].name, "AppB");

        let prev: HashSet<String> = [apps[1].reg_key.to_lowercase()].into_iter().collect();
        let new_keys = mark_newly_installed(&mut apps, &prev);
        assert_eq!(new_keys, vec![key_a.clone()]);
        assert!(apps[0].recently_installed);
        assert!(!apps[1].recently_installed);

        // Serde roundtrip of overrides + cache.
        let json = serde_json::to_string(&overrides).unwrap();
        let back: HashMap<String, AppOverride> = serde_json::from_str(&json).unwrap();
        assert_eq!(back, overrides);
        let cache = AppCache {
            schema: 1,
            scanned_at: 7,
            apps: apps.clone(),
        };
        let back: AppCache = serde_json::from_str(&serde_json::to_string(&cache).unwrap()).unwrap();
        assert_eq!(back.apps, apps);
        assert!(!overrides[&key_a].is_empty());
        assert!(AppOverride::default().is_empty());
    }

    #[test]
    fn cache_refresh_marks_new_and_persists() {
        let dir = std::env::temp_dir().join(format!(
            "wa-uninst-cache-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let paths = DataPaths::new(&dir);
        let first = refresh_apps(&paths, &[]);
        assert_eq!(first.apps.len(), 0);
        assert!(first.scanned_at > 0);
        let loaded = load_cache(&paths.apps_cache()).expect("cache written");
        assert_eq!(loaded.apps.len(), 0);
        assert_eq!(CleanupKind::parse("reg_key"), Some(CleanupKind::RegKey));

        // Hidden + overrides persistence.
        let hidden: HashSet<String> = ["hklm\\software\\x".to_string()].into_iter().collect();
        save_hidden(&paths.hidden(), &hidden).unwrap();
        assert!(load_hidden(&paths.hidden()).contains("hklm\\software\\x"));
        let mut ov = HashMap::new();
        ov.insert(
            "k".to_string(),
            AppOverride {
                name: Some("n".into()),
                ..Default::default()
            },
        );
        save_overrides(&paths.overrides(), &ov).unwrap();
        assert_eq!(load_overrides(&paths.overrides()).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

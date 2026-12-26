//! Leftover scanner: finds files/folders, registry entries, shortcuts,
//! startup entries, services, running processes, scheduled tasks and context
//! menu handlers left behind by a program. Read-only: produces
//! [`CleanupItem`]s; deletion lives in `clean.rs`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use wa_core::m2::{
    CleanupItem, CleanupKind, InstalledApp, LeftoverRuleSet, executable_from_command,
    expand_placeholders,
};
use wa_win::fs::{dir_size, expand_env, walk_dir, wildcard_match};
use wa_win::reg::{RegRoot, RegView, full_key_path, key_exists, read_value, split_full_key};

/// Options controlling what a scan looks at.
#[derive(Clone, Debug)]
pub struct ScanOptions {
    /// Deeper matching: folder names containing any name token become
    /// candidates with `certain = false`.
    pub advanced: bool,
    /// Environment overrides (`LOCALAPPDATA` → fixture dir in tests). Keys are
    /// matched case-insensitively.
    pub env: HashMap<String, String>,
    /// Optional install-monitor log merged into the result.
    pub monitor_log: Option<wa_core::m2::MonitorLog>,
    /// Include running-process matching (default true).
    pub include_processes: bool,
    /// Include services/tasks/context-menu scans (default true).
    pub include_system: bool,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            advanced: false,
            env: HashMap::new(),
            monitor_log: None,
            include_processes: true,
            include_system: true,
        }
    }
}

fn resolve_env(opts: &ScanOptions, name: &str) -> Option<String> {
    if let Some(v) = opts.env.get(&name.to_lowercase()) {
        return Some(v.clone());
    }
    std::env::var(name).ok()
}

fn expand(opts: &ScanOptions, text: &str) -> String {
    if opts.env.is_empty() {
        return expand_env(text);
    }
    expand_placeholders(text, &|name| resolve_env(opts, name))
}

fn norm(path: &str) -> String {
    path.trim()
        .trim_matches('"')
        .replace('/', "\\")
        .to_lowercase()
}

/// True when `path` equals `dir` or lies inside it.
pub fn path_under(path: &str, dir: &str) -> bool {
    let p = norm(path);
    let d = norm(dir);
    let d = d.trim_end_matches('\\');
    if d.is_empty() || p.is_empty() {
        return false;
    }
    p == d || p.starts_with(&format!("{d}\\"))
}

/// Candidate name tokens derived from a display name: full name, name without
/// parenthetical suffix, and word chunks of 3+ characters that are not pure
/// version numbers. Lowercased.
pub fn name_tokens(name: &str) -> Vec<String> {
    let mut raw = name.trim().to_lowercase();
    for open in ['(', '（', '['] {
        if let Some(pos) = raw.find(open) {
            raw.truncate(pos);
        }
    }
    let raw = raw.trim().trim_end_matches('-').trim().to_string();
    let mut tokens: Vec<String> = Vec::new();
    let push = |tokens: &mut Vec<String>, t: String| {
        let t = t.trim().to_string();
        if t.chars().count() >= 3 && !tokens.contains(&t) {
            tokens.push(t);
        }
    };
    push(&mut tokens, raw.clone());
    for chunk in raw.split(|c: char| c.is_whitespace() || c == ',' || c == ';' || c == '|') {
        let chunk = chunk.trim_matches(|c: char| !c.is_alphanumeric());
        if chunk.chars().count() < 3 || !chunk.chars().any(|c| c.is_alphabetic()) {
            continue;
        }
        push(&mut tokens, chunk.to_string());
    }
    tokens
}

fn text_has_token(text: &str, tokens: &[String]) -> bool {
    let lower = text.to_lowercase();
    tokens
        .iter()
        .any(|t| !t.is_empty() && lower.contains(t.as_str()))
}

/// Does a command line / registry command point at the program?
pub fn command_matches(cmd: &str, install_path: &str, tokens: &[String]) -> bool {
    if cmd.trim().is_empty() {
        return false;
    }
    let exe = executable_from_command(cmd);
    if !install_path.is_empty() && path_under(&exe, install_path) {
        return true;
    }
    // Also look at quoted targets anywhere in the command (e.g. `rundll32 x.dll,func`).
    let unquoted = cmd.replace('"', " ");
    for part in unquoted.split_whitespace() {
        if !install_path.is_empty() && path_under(part, install_path) {
            return true;
        }
        let part = part.split(',').next().unwrap_or(part);
        if !install_path.is_empty() && path_under(part, install_path) {
            return true;
        }
    }
    text_has_token(cmd, tokens)
}

fn lnk_files(root: &Path, max_depth: usize, cancel: &dyn Fn() -> bool) -> Vec<PathBuf> {
    if !root.is_dir() {
        return Vec::new();
    }
    let walk_opts = wa_win::fs::WalkOptions {
        max_depth: Some(max_depth),
        max_entries: Some(20_000),
        skip_hidden_system: false,
    };
    walk_dir(root, &walk_opts, cancel)
        .entries
        .into_iter()
        .filter(|e| !e.is_dir && e.name.to_lowercase().ends_with(".lnk"))
        .map(|e| e.path)
        .collect()
}

struct Collector {
    items: Vec<CleanupItem>,
    seen: HashSet<(u8, String)>,
    next_id: u64,
}

impl Collector {
    fn new() -> Self {
        Self {
            items: Vec::new(),
            seen: HashSet::new(),
            next_id: 1,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn add(
        &mut self,
        kind: CleanupKind,
        path: String,
        data: String,
        certain: bool,
        source: &str,
        rule: &str,
        size: u64,
    ) {
        let key = (kind as u8, path.to_lowercase());
        if !self.seen.insert(key) {
            return;
        }
        let id = self.next_id;
        self.next_id += 1;
        let mut item = CleanupItem::new(id, kind, path);
        item.data = data;
        item.certain = certain;
        item.checked = certain;
        item.source = source.to_string();
        item.rule = rule.to_string();
        item.size_bytes = size;
        self.items.push(item);
    }
}

fn reg_root_of(tag: &str) -> RegRoot {
    if tag.eq_ignore_ascii_case("HKCU") {
        RegRoot::CurrentUser
    } else if tag.eq_ignore_ascii_case("HKU") {
        RegRoot::Users
    } else {
        RegRoot::LocalMachine
    }
}

/// Scan everything left over for `app`. Read-only; cancellable via `cancel`.
pub fn scan_leftovers(
    app: &InstalledApp,
    rules: &LeftoverRuleSet,
    opts: &ScanOptions,
    cancel: &dyn Fn() -> bool,
) -> Vec<CleanupItem> {
    let mut c = Collector::new();
    let install_path = expand(opts, &app.install_path);
    let mut tokens = name_tokens(&app.name);
    if !install_path.is_empty()
        && let Some(leaf) = Path::new(&install_path).file_name()
    {
        let leaf = leaf.to_string_lossy().to_lowercase();
        if leaf.chars().count() >= 3 && !tokens.contains(&leaf) {
            tokens.push(leaf);
        }
    }

    // 1. Files / folders ----------------------------------------------------
    if !install_path.is_empty() && Path::new(&install_path).is_dir() {
        let (size, _) = dir_size(Path::new(&install_path), cancel);
        c.add(
            CleanupKind::Folder,
            install_path.clone(),
            String::new(),
            true,
            "install_dir",
            "",
            size,
        );
    }

    // Rule-based files/folders/registry entries from the leftover rule library.
    for (app_rule, rule) in rules.matching_rules(&app.name, &app.publisher) {
        if cancel() {
            return c.items;
        }
        let path = expand(opts, &rule.path);
        match rule.kind {
            CleanupKind::Folder => {
                let p = Path::new(&path);
                if p.is_dir() && !path_under(&path, &install_path) {
                    let (size, _) = dir_size(p, cancel);
                    c.add(
                        CleanupKind::Folder,
                        path,
                        String::new(),
                        rule.certain,
                        "rule",
                        &app_rule.name,
                        size,
                    );
                }
            }
            CleanupKind::File => {
                if path.contains('*') || path.contains('?') {
                    let p = Path::new(&path);
                    if let (Some(parent), Some(mask)) = (p.parent(), p.file_name()) {
                        let mask = mask.to_string_lossy().to_string();
                        if let Ok(rd) = std::fs::read_dir(parent) {
                            for entry in rd.flatten() {
                                let name = entry.file_name().to_string_lossy().to_string();
                                if wildcard_match(&mask, &name, true) {
                                    let meta = entry.metadata().ok();
                                    if meta.as_ref().is_some_and(|m| m.is_file()) {
                                        let size = meta.map(|m| m.len()).unwrap_or(0);
                                        c.add(
                                            CleanupKind::File,
                                            entry.path().to_string_lossy().to_string(),
                                            String::new(),
                                            rule.certain,
                                            "rule",
                                            &app_rule.name,
                                            size,
                                        );
                                    }
                                }
                            }
                        }
                    }
                } else if Path::new(&path).is_file() {
                    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                    c.add(
                        CleanupKind::File,
                        path,
                        String::new(),
                        rule.certain,
                        "rule",
                        &app_rule.name,
                        size,
                    );
                }
            }
            CleanupKind::RegKey => {
                if let Some((root, sub)) = split_full_key(&path)
                    && key_exists(root, &sub, RegView::View64)
                {
                    c.add(
                        CleanupKind::RegKey,
                        full_key_path(root, &sub),
                        String::new(),
                        rule.certain,
                        "rule",
                        &app_rule.name,
                        0,
                    );
                }
            }
            CleanupKind::RegValue => {
                if let Some((key_path, value_name)) = path.rsplit_once('|')
                    && let Some((root, sub)) = split_full_key(key_path)
                    && let Some(data) = read_value(root, &sub, value_name, RegView::View64)
                {
                    c.add(
                        CleanupKind::RegValue,
                        format!("{}|{}", full_key_path(root, &sub), value_name),
                        data.display(),
                        rule.certain,
                        "rule",
                        &app_rule.name,
                        0,
                    );
                }
            }
            CleanupKind::Startup => {
                if let Some((key_path, value_name)) = path.rsplit_once('|')
                    && let Some((root, sub)) = split_full_key(key_path)
                    && let Some(data) = read_value(root, &sub, value_name, RegView::View64)
                {
                    c.add(
                        CleanupKind::Startup,
                        format!("{}|{}", full_key_path(root, &sub), value_name),
                        data.display(),
                        rule.certain,
                        "rule",
                        &app_rule.name,
                        0,
                    );
                }
            }
            _ => {}
        }
    }

    // Name-based search in the per-user / machine data roots (depth 1).
    let roots: [(&str, &str); 8] = [
        ("LOCALAPPDATA", ""),
        ("APPDATA", ""),
        ("PROGRAMDATA", ""),
        ("LOCALAPPDATA", "Programs"),
        ("PROGRAMFILES", ""),
        ("PROGRAMFILES(X86)", ""),
        ("PROGRAMW6432", ""),
        ("COMMONPROGRAMFILES", ""),
    ];
    for (var, sub) in roots {
        if cancel() {
            return c.items;
        }
        let Some(base) = resolve_env(opts, var) else {
            continue;
        };
        let base = if sub.is_empty() {
            PathBuf::from(base)
        } else {
            PathBuf::from(base).join(sub)
        };
        let Ok(rd) = std::fs::read_dir(&base) else {
            continue;
        };
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_lowercase();
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if !is_dir {
                continue;
            }
            let path = entry.path().to_string_lossy().to_string();
            if !install_path.is_empty()
                && (path_under(&path, &install_path) || path_under(&install_path, &path))
            {
                continue;
            }
            let exact = tokens.contains(&lower);
            let partial = tokens
                .iter()
                .any(|t| t.chars().count() >= 4 && lower.contains(t.as_str()));
            if exact || (opts.advanced && partial) {
                let (size, _) = dir_size(&entry.path(), cancel);
                c.add(
                    CleanupKind::Folder,
                    path,
                    String::new(),
                    exact,
                    "generic",
                    "",
                    size,
                );
            }
        }
    }

    // Advanced deep file scan: vendor\app directories under roaming/local
    // data and ProgramData are often one level below the vendor name, which
    // the top-level loop above cannot see. Bounded walk + manual review only.
    if opts.advanced {
        for (var, sub) in [("LOCALAPPDATA", ""), ("APPDATA", ""), ("PROGRAMDATA", "")] {
            if cancel() {
                return c.items;
            }
            let Some(base) = resolve_env(opts, var) else {
                continue;
            };
            let root = if sub.is_empty() {
                PathBuf::from(base)
            } else {
                PathBuf::from(base).join(sub)
            };
            let walk_opts = wa_win::fs::WalkOptions {
                max_depth: Some(2),
                max_entries: Some(6000),
                skip_hidden_system: false,
            };
            let res = walk_dir(&root, &walk_opts, cancel);
            for entry in res.entries {
                if cancel() {
                    return c.items;
                }
                if !entry.is_dir || entry.is_reparse_point() {
                    continue;
                }
                let lower = entry.name.to_lowercase();
                if lower == "microsoft" || lower == "windows" || lower == "packages" {
                    continue;
                }
                let partial = tokens
                    .iter()
                    .any(|t| t.chars().count() >= 4 && lower.contains(t.as_str()));
                if !partial {
                    continue;
                }
                let path = entry.path.to_string_lossy().to_string();
                if !install_path.is_empty() && path_under(&path, &install_path) {
                    continue;
                }
                c.add(
                    CleanupKind::Folder,
                    path,
                    String::new(),
                    false,
                    "advanced_name",
                    "",
                    0,
                );
            }
        }
    }

    // 2. Registry ------------------------------------------------------------
    if let Some((root, sub)) = split_full_key(&app.reg_key) {
        let view = if app.view == "32" {
            RegView::View32
        } else {
            RegView::View64
        };
        if key_exists(root, &sub, view) {
            c.add(
                CleanupKind::RegKey,
                full_key_path(root, &sub),
                format!("卸载项：{}", app.name),
                true,
                "uninstall_key",
                "",
                0,
            );
        }
    }
    // HKCU\Software\<token>, HKLM\SOFTWARE\<token> and the WOW6432Node mirror.
    for token in &tokens {
        if token.chars().count() < 3 {
            continue;
        }
        for (root, base) in [
            (RegRoot::CurrentUser, "Software"),
            (RegRoot::LocalMachine, "SOFTWARE"),
            (RegRoot::LocalMachine, "SOFTWARE\\WOW6432Node"),
        ] {
            let Ok(key) = wa_win::reg::RegKey::open_read(root, base, RegView::View64) else {
                continue;
            };
            let Ok(subs) = key.enum_subkeys() else {
                continue;
            };
            for sub in subs {
                if sub.to_lowercase() == *token && !sub.eq_ignore_ascii_case("WinAtelier") {
                    let full = full_key_path(root, &format!("{base}\\{sub}"));
                    c.add(
                        CleanupKind::RegKey,
                        full,
                        String::new(),
                        true,
                        "generic",
                        "",
                        0,
                    );
                }
            }
        }
    }

    // 2b. Nested vendor\\app keys (Software\<Vendor>\<App>, WOW6432Node).
    // HiBit's deep scan finds these; exact one-level Software\<token> misses
    // them. Candidates are always certain=false so the user reviews them.
    {
        let skip = [
            "microsoft",
            "windows",
            "classes",
            "policies",
            "registeredapplications",
            "clients",
            "winatelier",
        ];
        for (root, base, view) in [
            (RegRoot::CurrentUser, "Software", RegView::View64),
            (RegRoot::LocalMachine, "SOFTWARE", RegView::View64),
            (
                RegRoot::LocalMachine,
                r"SOFTWARE\WOW6432Node",
                RegView::View64,
            ),
        ] {
            if cancel() {
                return c.items;
            }
            let mut stack: Vec<(String, usize)> = vec![(base.to_string(), 0)];
            let mut visited = 0usize;
            while let Some((path, depth)) = stack.pop() {
                if cancel() || visited > 12_000 {
                    break;
                }
                visited += 1;
                let Ok(key) = wa_win::reg::RegKey::open_read(root, &path, view) else {
                    continue;
                };
                if depth > 0 {
                    let lower = path.rsplit('\\').next().unwrap_or("").to_lowercase();
                    if skip.contains(&lower.as_str()) {
                        continue;
                    }
                    let exact = tokens.contains(&lower);
                    let partial = opts.advanced
                        && tokens
                            .iter()
                            .any(|t| t.chars().count() >= 4 && lower.contains(t.as_str()));
                    if exact || partial {
                        let full = full_key_path(root, &path);
                        c.add(
                            CleanupKind::RegKey,
                            full,
                            String::new(),
                            false,
                            "nested_registry",
                            "",
                            0,
                        );
                    }
                }
                if depth < 3
                    && let Ok(subs) = key.enum_subkeys()
                {
                    for sub in subs.into_iter().take(400) {
                        let lower = sub.to_lowercase();
                        if skip.contains(&lower.as_str()) {
                            continue;
                        }
                        stack.push((format!("{path}\\{sub}"), depth + 1));
                    }
                }
            }
        }
    }

    // 2c. Additional Uninstall entries and App Paths pointing at this app's
    // install path/tokens (hidden duplicates and stale registrations).
    for (root, base, view, paths) in [
        (
            RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
            RegView::View64,
            false,
        ),
        (
            RegRoot::LocalMachine,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
            RegView::View64,
            false,
        ),
        (
            RegRoot::CurrentUser,
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
            RegView::View64,
            false,
        ),
        (
            RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths",
            RegView::View64,
            true,
        ),
        (
            RegRoot::LocalMachine,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\App Paths",
            RegView::View64,
            true,
        ),
        (
            RegRoot::CurrentUser,
            r"Software\Microsoft\Windows\CurrentVersion\App Paths",
            RegView::View64,
            true,
        ),
    ] {
        if cancel() {
            return c.items;
        }
        let Ok(parent) = wa_win::reg::RegKey::open_read(root, base, view) else {
            continue;
        };
        let Ok(subs) = parent.enum_subkeys() else {
            continue;
        };
        for name in subs.into_iter().take(5000) {
            if cancel() {
                return c.items;
            }
            let path = format!("{base}\\{name}");
            let Ok(child) = wa_win::reg::RegKey::open_read(root, &path, view) else {
                continue;
            };
            let full = full_key_path(root, &path);
            if !app.reg_key.is_empty() && full.eq_ignore_ascii_case(&app.reg_key) {
                continue;
            }
            let hit = if paths {
                child
                    .get_default()
                    .or_else(|| child.get_string(""))
                    .map(|value| command_matches(&expand(opts, &value), &install_path, &tokens))
                    .unwrap_or(false)
                    || child.get_string("Path").is_some_and(|p| {
                        !install_path.is_empty() && path_under(&expand(opts, &p), &install_path)
                    })
            } else {
                let install_loc = child.get_string("InstallLocation").unwrap_or_default();
                let uninstall = child.get_string("UninstallString").unwrap_or_default();
                let disp = child.get_string("DisplayName").unwrap_or_default();
                (!install_path.is_empty() && path_under(&expand(opts, &install_loc), &install_path))
                    || command_matches(&expand(opts, &uninstall), &install_path, &tokens)
                    || (!disp.is_empty() && text_has_token(&disp, &tokens))
            };
            if hit {
                c.add(
                    CleanupKind::RegKey,
                    full,
                    String::new(),
                    false,
                    if paths { "app_path" } else { "uninstall_ref" },
                    "",
                    0,
                );
            }
        }
    }

    // 3. Shortcuts -----------------------------------------------------------
    let mut lnk_dirs: Vec<PathBuf> = Vec::new();
    if let Some(profile) = resolve_env(opts, "USERPROFILE") {
        lnk_dirs.push(Path::new(&profile).join("Desktop"));
    }
    if let Some(public) = resolve_env(opts, "PUBLIC") {
        lnk_dirs.push(Path::new(&public).join("Desktop"));
    }
    if let Some(appdata) = resolve_env(opts, "APPDATA") {
        lnk_dirs.push(Path::new(&appdata).join(r"Microsoft\Windows\Start Menu"));
    }
    if let Some(programdata) = resolve_env(opts, "PROGRAMDATA") {
        lnk_dirs.push(Path::new(&programdata).join(r"Microsoft\Windows\Start Menu"));
    }
    for dir in &lnk_dirs {
        for lnk in lnk_files(dir, 6, cancel) {
            if cancel() {
                return c.items;
            }
            let Ok(info) = wa_win::shell::resolve_shortcut(&lnk) else {
                continue;
            };
            let target = expand(opts, &info.target);
            let args = expand(opts, &info.arguments);
            let matched = (!install_path.is_empty() && path_under(&target, &install_path))
                || command_matches(&format!("{target} {args}"), &install_path, &tokens)
                || (!info.working_dir.is_empty()
                    && !install_path.is_empty()
                    && path_under(&expand(opts, &info.working_dir), &install_path));
            if matched {
                c.add(
                    CleanupKind::Shortcut,
                    lnk.to_string_lossy().to_string(),
                    format!("目标：{}", info.target),
                    true,
                    "shortcut",
                    "",
                    0,
                );
            }
        }
    }

    // 4. Startup entries -----------------------------------------------------
    let run_keys: [(&str, &str); 18] = [
        ("HKCU", r"Software\Microsoft\Windows\CurrentVersion\Run"),
        ("HKCU", r"Software\Microsoft\Windows\CurrentVersion\RunOnce"),
        (
            "HKCU",
            r"Software\Microsoft\Windows\CurrentVersion\RunServices",
        ),
        (
            "HKCU",
            r"Software\Microsoft\Windows\CurrentVersion\RunServicesOnce",
        ),
        (
            "HKCU",
            r"Software\Microsoft\Windows\CurrentVersion\RunOnceEx",
        ),
        (
            "HKCU",
            r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run",
        ),
        ("HKLM", r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run"),
        ("HKLM", r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce"),
        (
            "HKLM",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunServices",
        ),
        (
            "HKLM",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunServicesOnce",
        ),
        (
            "HKLM",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnceEx",
        ),
        (
            "HKLM",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run",
        ),
        (
            "HKLM",
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run",
        ),
        (
            "HKLM",
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\RunOnce",
        ),
        (
            "HKLM",
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\RunOnceEx",
        ),
        (
            "HKLM",
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run",
        ),
        (
            "HKU",
            r".DEFAULT\Software\Microsoft\Windows\CurrentVersion\Run",
        ),
        (
            "HKU",
            r".DEFAULT\Software\Microsoft\Windows\CurrentVersion\RunOnce",
        ),
    ];
    for (root_tag, sub) in run_keys {
        let root = reg_root_of(root_tag);
        let Ok(key) = wa_win::reg::RegKey::open_read(root, sub, RegView::View64) else {
            continue;
        };
        let Ok(values) = key.enum_values() else {
            continue;
        };
        for v in values {
            if v.name.is_empty() {
                continue;
            }
            let data = expand(opts, &v.data.display());
            if command_matches(&data, &install_path, &tokens) {
                c.add(
                    CleanupKind::Startup,
                    format!("{}|{}", full_key_path(root, sub), v.name),
                    data,
                    true,
                    "startup",
                    "",
                    0,
                );
            }
        }
    }
    for (var, sub) in [
        ("APPDATA", r"Microsoft\Windows\Start Menu\Programs\Startup"),
        (
            "PROGRAMDATA",
            r"Microsoft\Windows\Start Menu\Programs\Startup",
        ),
    ] {
        if let Some(base) = resolve_env(opts, var) {
            let dir = Path::new(&base).join(sub);
            for lnk in lnk_files(&dir, 1, cancel) {
                if let Ok(info) = wa_win::shell::resolve_shortcut(&lnk) {
                    let target = expand(opts, &info.target);
                    let cmd = expand(opts, &format!("{} {}", target, info.arguments));
                    if (!install_path.is_empty() && path_under(&target, &install_path))
                        || command_matches(&cmd, &install_path, &tokens)
                    {
                        c.add(
                            CleanupKind::Startup,
                            lnk.to_string_lossy().to_string(),
                            info.target,
                            true,
                            "startup",
                            "",
                            0,
                        );
                    }
                }
            }
        }
    }

    if opts.include_system {
        // 5. Services / drivers (registry view; read-only) ------------------
        if let Ok(key) = wa_win::reg::RegKey::open_read(
            RegRoot::LocalMachine,
            r"SYSTEM\CurrentControlSet\Services",
            RegView::View64,
        ) && let Ok(subs) = key.enum_subkeys()
        {
            for name in subs {
                if cancel() {
                    return c.items;
                }
                let Ok(svc) = key.open_subkey(&name) else {
                    continue;
                };
                let image = expand(opts, &svc.get_string("ImagePath").unwrap_or_default());
                if command_matches(&image, &install_path, &tokens) {
                    c.add(
                        CleanupKind::Service,
                        name.clone(),
                        image,
                        true,
                        "service",
                        "",
                        0,
                    );
                }
            }
        }

        // 6. Scheduled tasks (task XML files under System32\Tasks) ----------
        if let Some(sysroot) = resolve_env(opts, "SystemRoot") {
            let tasks_dir = Path::new(&sysroot).join(r"System32\Tasks");
            if tasks_dir.is_dir() {
                let walk = wa_win::fs::WalkOptions {
                    max_depth: Some(5),
                    max_entries: Some(5000),
                    skip_hidden_system: false,
                };
                let res = walk_dir(&tasks_dir, &walk, cancel);
                for e in res.entries.iter().filter(|e| !e.is_dir) {
                    if e.size > 2 * 1024 * 1024 {
                        continue;
                    }
                    let Ok(bytes) = std::fs::read(&e.path) else {
                        continue;
                    };
                    let text = decode_task_text(&bytes);
                    let lower = text.to_lowercase();
                    let hit = (!install_path.is_empty() && lower.contains(&norm(&install_path)))
                        || tokens.iter().any(|t| lower.contains(t.as_str()));
                    if hit {
                        let rel = e
                            .path
                            .strip_prefix(&tasks_dir)
                            .unwrap_or(&e.path)
                            .to_string_lossy()
                            .to_string();
                        c.add(CleanupKind::Task, rel, String::new(), true, "task", "", 0);
                    }
                }
            }
        }

        // 7. Context menu handlers ------------------------------------------
        let classes_roots = [
            (RegRoot::CurrentUser, r"Software\Classes"),
            (RegRoot::LocalMachine, r"SOFTWARE\Classes"),
        ];
        let cm_paths = [
            r"*\shell",
            r"*\shellex\ContextMenuHandlers",
            r"Directory\shell",
            r"Directory\shellex\ContextMenuHandlers",
            r"Folder\shell",
            r"Folder\shellex\ContextMenuHandlers",
            r"Drive\shell",
            r"AllFilesystemObjects\shell",
            r"AllFilesystemObjects\shellex\ContextMenuHandlers",
        ];
        for (root, base) in classes_roots {
            for cm in cm_paths {
                if cancel() {
                    return c.items;
                }
                let path = format!("{base}\\{cm}");
                let Ok(key) = wa_win::reg::RegKey::open_read(root, &path, RegView::View64) else {
                    continue;
                };
                let Ok(subs) = key.enum_subkeys() else {
                    continue;
                };
                let is_handler_list = cm.ends_with("ContextMenuHandlers");
                for sub in subs {
                    let full = format!("{}\\{}", full_key_path(root, &path), sub);
                    if is_handler_list {
                        let Ok(h) = key.open_subkey(&sub) else {
                            continue;
                        };
                        let clsid_raw = h
                            .get_default()
                            .unwrap_or_default()
                            .trim()
                            .trim_matches('"')
                            .trim_matches('{')
                            .trim_matches('}')
                            .to_string();
                        if clsid_raw.is_empty() {
                            continue;
                        }
                        let inproc = format!("CLSID\\{{{clsid_raw}}}\\InprocServer32");
                        let dll_path = wa_win::reg::RegKey::open_read(
                            RegRoot::ClassesRoot,
                            &inproc,
                            RegView::View64,
                        )
                        .ok()
                        .and_then(|k| k.get_default())
                        .unwrap_or_default();
                        let dll_exp = expand(opts, &dll_path);
                        if (!install_path.is_empty() && path_under(&dll_exp, &install_path))
                            || text_has_token(&dll_exp, &tokens)
                        {
                            c.add(
                                CleanupKind::ContextMenu,
                                full,
                                dll_exp,
                                true,
                                "context_menu",
                                "",
                                0,
                            );
                        }
                    } else {
                        let Ok(v) = key.open_subkey(&sub) else {
                            continue;
                        };
                        let Ok(cmd_key) = v.open_subkey("command") else {
                            continue;
                        };
                        let cmd_exp = expand(opts, &cmd_key.get_default().unwrap_or_default());
                        if command_matches(&cmd_exp, &install_path, &tokens) {
                            c.add(
                                CleanupKind::ContextMenu,
                                full,
                                cmd_exp,
                                true,
                                "context_menu",
                                "",
                                0,
                            );
                        }
                    }
                }
            }
        }
    }

    // 8. Running processes ---------------------------------------------------
    if opts.include_processes && !cancel() {
        for p in wa_win::snapshot_processes() {
            if cancel() {
                return c.items;
            }
            let Some(exe) = p.path.clone() else {
                continue;
            };
            let hit = (!install_path.is_empty() && path_under(&exe, &install_path))
                || text_has_token(&p.name, &tokens);
            if hit {
                c.add(
                    CleanupKind::Process,
                    exe,
                    format!("pid={};name={}", p.pid, p.name),
                    true,
                    "process",
                    "",
                    0,
                );
            }
        }
    }

    // 9. Monitor log items ---------------------------------------------------
    if let Some(log) = &opts.monitor_log {
        for item in &log.items {
            c.add(
                item.kind,
                item.path.clone(),
                item.data.clone(),
                true,
                "monitor_log",
                &log.id,
                0,
            );
        }
    }

    c.items
}

fn decode_task_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    if bytes.len() >= 4 && bytes[1] == 0 && bytes[3] == 0 {
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    String::from_utf8_lossy(bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use wa_core::m2::{LeftoverAppRule, LeftoverRule, MonitorItem, MonitorLog};
    use wa_win::reg::{RegKey, delete_key_tree, delete_value};
    use wa_win::shell::{ShortcutInfo, create_shortcut};

    #[test]
    fn tokens_and_matching_rules() {
        assert_eq!(
            name_tokens("7-Zip 26.06 (x64)"),
            vec!["7-zip 26.06", "7-zip"]
        );
        let t = name_tokens("WinAtelier 夹具程序");
        assert!(t.iter().any(|x| x == "winatelier 夹具程序"));
        assert!(t.iter().any(|x| x == "winatelier"));
        assert!(t.iter().any(|x| x == "夹具程序"));
        assert!(name_tokens("ab").is_empty());

        assert!(path_under(
            r"C:\Program Files\App\app.exe",
            r"C:\Program Files\App"
        ));
        assert!(path_under(r"C:\Program Files\App", "c:/program files/app/"));
        assert!(!path_under(
            r"C:\Program Files\App2\app.exe",
            r"C:\Program Files\App"
        ));
        assert!(!path_under("", r"C:\X"));
        assert!(!path_under(r"C:\X", ""));

        let tokens = name_tokens("Demo Tool");
        assert!(command_matches(
            r#""C:\X\Demo Tool\app.exe" --startup"#,
            r"C:\X\Demo Tool",
            &tokens
        ));
        assert!(command_matches(
            r#"rundll32 "C:\X\Demo Tool\hook.dll",Entry"#,
            "",
            &tokens
        ));
        assert!(command_matches(
            r#""C:\Other\demo tool helper.exe""#,
            r"C:\Nope",
            &tokens
        ));
        assert!(!command_matches(
            r#""C:\Windows\notepad.exe""#,
            r"C:\X\Demo Tool",
            &tokens
        ));
        assert!(!command_matches("", r"C:\X", &tokens));
    }

    struct Fixture {
        root: PathBuf,
        reg_rel: String,
        app: InstalledApp,
        opts: ScanOptions,
        rules: LeftoverRuleSet,
        lnk_good: PathBuf,
        lnk_other: PathBuf,
        run_value: String,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = delete_key_tree(RegRoot::CurrentUser, &self.reg_rel, RegView::View64);
            let _ = delete_value(
                RegRoot::CurrentUser,
                r"Software\Microsoft\Windows\CurrentVersion\Run",
                &self.run_value,
                RegView::View64,
            );
            for verb in ["WinAtelierDemoVerb", "WinAtelierOtherVerb"] {
                let _ = delete_key_tree(
                    RegRoot::CurrentUser,
                    &format!("Software\\Classes\\*\\shell\\{verb}-{}", std::process::id()),
                    RegView::View64,
                );
            }
            let _ = wa_win::fs::delete_permanent(&self.root);
        }
    }

    fn build_fixture(tag: &str) -> Fixture {
        let pid = std::process::id();
        let base = std::env::temp_dir().join(format!(
            "wa-leftover-{tag}-{pid}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&base);
        let reg_rel = format!("Software\\WinAtelierTest\\lo-{tag}-{pid}");
        let _ = delete_key_tree(RegRoot::CurrentUser, &reg_rel, RegView::View64);

        // Directory layout under the fixture root (env vars point here).
        let app_dir = base.join("App");
        std::fs::create_dir_all(app_dir.join("data")).unwrap();
        std::fs::write(app_dir.join("fakeapp.exe"), b"fake exe").unwrap();
        std::fs::write(app_dir.join("data").join("f.txt"), b"data").unwrap();
        std::fs::create_dir_all(base.join("AppData").join("Demo Tool")).unwrap();
        std::fs::write(
            base.join("AppData").join("Demo Tool").join("cache.bin"),
            b"xyz",
        )
        .unwrap();
        std::fs::create_dir_all(base.join("AppData").join("Unrelated")).unwrap();
        std::fs::create_dir_all(base.join("Roaming")).unwrap();
        std::fs::create_dir_all(base.join("ProgramData")).unwrap();
        std::fs::create_dir_all(base.join("ProgramFiles")).unwrap();
        std::fs::create_dir_all(base.join("Desktop")).unwrap();
        std::fs::create_dir_all(base.join("System32").join("Tasks")).unwrap();
        std::fs::write(
            base.join("System32").join("Tasks").join("WinAtelierDemoTask"),
            format!(
                "<Task><Actions><Exec><Command>{}</Command><Arguments>--task</Arguments></Exec></Actions></Task>",
                app_dir.join("fakeapp.exe").display()
            ),
        )
        .unwrap();
        std::fs::write(
            base.join("System32").join("Tasks").join("UnrelatedTask"),
            "<Task>notepad.exe</Task>",
        )
        .unwrap();

        let lnk_good = base.join("Desktop").join("Demo Tool.lnk");
        create_shortcut(
            &lnk_good,
            &ShortcutInfo {
                target: app_dir.join("fakeapp.exe").to_string_lossy().to_string(),
                arguments: "--startup".into(),
                working_dir: app_dir.to_string_lossy().to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let lnk_other = base.join("Desktop").join("Other.lnk");
        create_shortcut(
            &lnk_other,
            &ShortcutInfo {
                target: r"C:\Windows\System32\notepad.exe".into(),
                ..Default::default()
            },
        )
        .unwrap();

        // Registry layout (all user-writable HKCU keys; test root + real Run
        // value / shell verbs with unique names that Drop removes).
        let k = RegKey::create(
            RegRoot::CurrentUser,
            &format!("{reg_rel}\\Uninstall\\DemoTool"),
            RegView::View64,
        )
        .unwrap();
        k.set_string("DisplayName", "Demo Tool").unwrap();
        k.set_string("Publisher", "Demo Publisher").unwrap();
        k.set_string("InstallLocation", &format!("{}\\", app_dir.display()))
            .unwrap();
        k.set_string(
            "UninstallString",
            &format!("\"{}\"", app_dir.join("unins000.exe").display()),
        )
        .unwrap();
        drop(k);
        let appdata_key = format!("{reg_rel}\\AppData");
        let k = RegKey::create(RegRoot::CurrentUser, &appdata_key, RegView::View64).unwrap();
        k.set_string("AppName", "Demo Tool").unwrap();
        drop(k);

        let run_value = format!("WinAtelierDemoStartup-{tag}-{pid}");
        let run_data = format!("\"{}\" --startup", app_dir.join("fakeapp.exe").display());
        let k = RegKey::create(
            RegRoot::CurrentUser,
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            RegView::View64,
        )
        .unwrap();
        k.set_string(&run_value, &run_data).unwrap();
        drop(k);

        let verb_key = format!("Software\\Classes\\*\\shell\\WinAtelierDemoVerb-{pid}");
        let k = RegKey::create(
            RegRoot::CurrentUser,
            &format!("{verb_key}\\command"),
            RegView::View64,
        )
        .unwrap();
        k.set_string(
            "",
            &format!("\"{}\" \"%1\"", app_dir.join("fakeapp.exe").display()),
        )
        .unwrap();
        drop(k);
        let other_verb = format!("Software\\Classes\\*\\shell\\WinAtelierOtherVerb-{pid}");
        let k = RegKey::create(
            RegRoot::CurrentUser,
            &format!("{other_verb}\\command"),
            RegView::View64,
        )
        .unwrap();
        k.set_string("", r#""C:\Windows\System32\notepad.exe" "%1""#)
            .unwrap();
        drop(k);

        let mut env = HashMap::new();
        env.insert(
            "localappdata".to_string(),
            base.join("AppData").to_string_lossy().to_string(),
        );
        env.insert(
            "appdata".to_string(),
            base.join("Roaming").to_string_lossy().to_string(),
        );
        env.insert(
            "programdata".to_string(),
            base.join("ProgramData").to_string_lossy().to_string(),
        );
        env.insert(
            "programfiles".to_string(),
            base.join("ProgramFiles").to_string_lossy().to_string(),
        );
        env.insert("systemroot".to_string(), base.to_string_lossy().to_string());
        env.insert(
            "userprofile".to_string(),
            base.to_string_lossy().to_string(),
        );
        env.insert(
            "public".to_string(),
            base.join("Public").to_string_lossy().to_string(),
        );

        let app = InstalledApp {
            reg_key: format!("HKEY_CURRENT_USER\\{reg_rel}\\Uninstall\\DemoTool"),
            root: "HKEY_CURRENT_USER".into(),
            subkey: format!("{reg_rel}\\Uninstall\\DemoTool"),
            view: "64".into(),
            name: "Demo Tool".into(),
            publisher: "Demo Publisher".into(),
            install_location: app_dir.to_string_lossy().to_string(),
            install_path: app_dir.to_string_lossy().to_string(),
            uninstall_string: format!("\"{}\"", app_dir.join("unins000.exe").display()),
            type64: true,
            ..Default::default()
        };
        let rules = LeftoverRuleSet {
            schema: 1,
            apps: vec![LeftoverAppRule {
                name: "demo-tool".into(),
                publisher: String::new(),
                match_any: vec!["Demo Tool".into()],
                rules: vec![
                    LeftoverRule {
                        kind: CleanupKind::RegKey,
                        path: format!("HKCU\\{appdata_key}"),
                        data: String::new(),
                        certain: true,
                    },
                    LeftoverRule {
                        kind: CleanupKind::Folder,
                        path: r"%LOCALAPPDATA%\Demo Tool".into(),
                        data: String::new(),
                        certain: true,
                    },
                    LeftoverRule {
                        kind: CleanupKind::RegValue,
                        path: format!(
                            "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run|{run_value}"
                        ),
                        data: String::new(),
                        certain: true,
                    },
                    LeftoverRule {
                        kind: CleanupKind::File,
                        path: r"%LOCALAPPDATA%\Demo Tool\*.bin".into(),
                        data: String::new(),
                        certain: true,
                    },
                ],
            }],
        };
        let opts = ScanOptions {
            env,
            include_processes: false,
            ..Default::default()
        };
        Fixture {
            root: base,
            reg_rel,
            app,
            opts,
            rules,
            lnk_good,
            lnk_other,
            run_value,
        }
    }

    #[test]
    fn scan_finds_all_categories_and_ignores_unrelated() {
        let fx = build_fixture("all");
        let items = scan_leftovers(&fx.app, &fx.rules, &fx.opts, &|| false);
        let kinds: HashSet<CleanupKind> = items.iter().map(|i| i.kind).collect();
        for expected in [
            CleanupKind::Folder,
            CleanupKind::File,
            CleanupKind::RegKey,
            CleanupKind::RegValue,
            CleanupKind::Shortcut,
            CleanupKind::Startup,
            CleanupKind::Task,
            CleanupKind::ContextMenu,
        ] {
            assert!(
                kinds.contains(&expected),
                "missing {expected:?} in {:?}",
                items.iter().map(|i| (i.kind, &i.path)).collect::<Vec<_>>()
            );
        }

        let has = |kind: CleanupKind, needle: &str| {
            items
                .iter()
                .any(|i| i.kind == kind && i.path.to_lowercase().contains(&needle.to_lowercase()))
        };
        assert!(has(
            CleanupKind::Folder,
            &fx.root.join("App").to_string_lossy()
        ));
        assert!(has(
            CleanupKind::Folder,
            &fx.root.join("AppData").join("Demo Tool").to_string_lossy()
        ));
        assert!(has(CleanupKind::File, "cache.bin"));
        assert!(has(CleanupKind::RegKey, "\\uninstall\\demotool"));
        assert!(has(CleanupKind::RegKey, "\\appdata"));
        assert!(has(CleanupKind::RegValue, "\\run|winatelierdemostartup"));
        assert!(has(CleanupKind::Startup, "\\run|winatelierdemostartup"));
        assert!(has(CleanupKind::Shortcut, "demo tool.lnk"));
        assert!(has(CleanupKind::Task, "winatelierdemotask"));
        assert!(has(CleanupKind::ContextMenu, "winatelierdemoverb"));

        assert!(
            !items
                .iter()
                .any(|i| i.path.to_lowercase().contains("unrelated"))
        );
        assert!(
            !items
                .iter()
                .any(|i| i.path.to_lowercase().contains("other.lnk"))
        );
        assert!(
            !items
                .iter()
                .any(|i| i.path.to_lowercase().contains("winatelierotherverb"))
        );
        assert!(
            !items.iter().any(
                |i| i.kind == CleanupKind::Shortcut && i.path == fx.lnk_other.to_string_lossy()
            )
        );
        assert!(items.iter().any(|i| i.kind == CleanupKind::Shortcut && i.path == fx.lnk_good.to_string_lossy()));

        let ids: HashSet<u64> = items.iter().map(|i| i.id).collect();
        assert_eq!(ids.len(), items.len());
        assert!(items.iter().all(|i| i.checked == i.certain));

        let canceled = scan_leftovers(&fx.app, &fx.rules, &fx.opts, &|| true);
        assert!(canceled.len() <= items.len());

        let mut opts = fx.opts.clone();
        opts.monitor_log = Some(MonitorLog {
            schema: 1,
            id: "log-1".into(),
            program_name: "Demo Tool".into(),
            items: vec![MonitorItem {
                kind: CleanupKind::File,
                path: r"C:\Logged\file.dat".into(),
                data: String::new(),
            }],
            ..Default::default()
        });
        let merged = scan_leftovers(&fx.app, &fx.rules, &opts, &|| false);
        assert!(
            merged
                .iter()
                .any(|i| i.source == "monitor_log" && i.path == r"C:\Logged\file.dat")
        );
        assert!(
            merged
                .iter()
                .any(|i| i.source == "rule" && i.path.ends_with("cache.bin"))
        );
    }

    #[test]
    fn advanced_mode_promotes_partial_name_matches() {
        let fx = build_fixture("adv");
        let partial = fx.root.join("AppData").join("Demo Tool Extra");
        std::fs::create_dir_all(&partial).unwrap();
        std::fs::write(partial.join("x.dat"), b"1").unwrap();
        let normal = scan_leftovers(&fx.app, &fx.rules, &fx.opts, &|| false);
        let needle = partial.to_string_lossy().to_lowercase();
        assert!(
            !normal
                .iter()
                .any(|i| i.kind == CleanupKind::Folder && i.path.to_lowercase() == needle)
        );
        let mut adv = fx.opts.clone();
        adv.advanced = true;
        let deep = scan_leftovers(&fx.app, &fx.rules, &adv, &|| false);
        let found = deep
            .iter()
            .find(|i| i.kind == CleanupKind::Folder && i.path.to_lowercase() == needle)
            .expect("advanced scan finds partial folder");
        assert!(!found.certain, "partial matches need review");
        assert!(!found.checked);
        assert!(found.size_bytes >= 1);
        assert!(!fx.run_value.is_empty());
    }
}

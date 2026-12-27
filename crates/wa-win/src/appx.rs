//! Microsoft Store (Appx/MSIX) package inspection: enumerate per-user
//! registered packages from the AppModel repository registry key, parse each
//! package's `AppxManifest.xml`, and remove a package with a hidden PowerShell
//! helper (user-initiated only).
//!
//! No PowerShell is needed for enumeration: names, roots and manifests come
//! straight from the registry + files on disk.

use std::path::{Path, PathBuf};

use crate::WinError;
use crate::proc_exec::{RunOptions, ShowMode, run_exe};
use crate::reg::{RegKey, RegRoot, RegView};

const PACKAGES_KEY: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";

/// Parsed `Name_Version_Arch_ResourceId_PublisherId` package full name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedPackageName {
    pub name: String,
    pub version: String,
    pub architecture: String,
    pub resource_id: String,
    pub publisher_id: String,
}

/// Parse a package full name; returns `None` for malformed names.
pub fn parse_package_full_name(full_name: &str) -> Option<ParsedPackageName> {
    // Split from the right: publisher id (13 chars) is last, then resource id,
    // architecture, version, and the remainder is the package name (which may
    // itself contain dots and dashes but not underscores).
    let mut parts: Vec<&str> = full_name.rsplitn(5, '_').collect();
    if parts.len() < 5 {
        return None;
    }
    parts.reverse();
    // parts: [name, version, arch, resource_id, publisher_id]
    let name = parts[0];
    let version = parts[1];
    let architecture = parts[2];
    let resource_id = parts[3];
    let publisher_id = parts[4];
    if name.is_empty() || version.is_empty() || architecture.is_empty() || publisher_id.is_empty() {
        return None;
    }
    if !version.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(ParsedPackageName {
        name: name.to_string(),
        version: version.to_string(),
        architecture: architecture.to_string(),
        resource_id: resource_id.to_string(),
        publisher_id: publisher_id.to_string(),
    })
}

/// One `<Application>` from the manifest.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppEntry {
    pub id: String,
    pub executable: String,
}

/// One `<uap5:StartupTask>` / `<desktop:StartupTask>` declared in `AppxManifest.xml`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ManifestStartupTask {
    pub task_id: String,
    pub display_name: String,
    pub enabled_default: bool,
    pub executable: String,
}

/// Facts extracted from an `AppxManifest.xml`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ManifestInfo {
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub architecture: String,
    /// Raw `<DisplayName>` (often a `ms-resource:` reference).
    pub display_name_raw: String,
    /// Raw `<PublisherDisplayName>` (often a `ms-resource:` reference).
    pub publisher_display_raw: String,
    /// Relative `<Logo>` path from `<Properties>`.
    pub logo: String,
    /// Relative `Square44x44Logo` from `<uap:VisualElements>`.
    pub square44_logo: String,
    pub applications: Vec<AppEntry>,
    pub startup_tasks: Vec<ManifestStartupTask>,
}

impl ManifestInfo {
    /// Best human-readable name: literal display name when it is plain text,
    /// otherwise the identity name.
    pub fn display_name(&self) -> String {
        resolve_text(&self.display_name_raw).unwrap_or_else(|| self.name.clone())
    }

    pub fn publisher_display(&self) -> Option<String> {
        resolve_text(&self.publisher_display_raw)
    }
}

/// A resource reference (`ms-resource:...`, `@{...}`) is not a literal name.
fn resolve_text(raw: &str) -> Option<String> {
    let t = raw.trim();
    if t.is_empty() || t.starts_with("ms-resource:") || t.starts_with("@{") {
        None
    } else {
        Some(t.to_string())
    }
}

fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Extract the value of attribute `attr` from an XML tag slice.
fn attr_value(tag: &str, attr: &str) -> Option<String> {
    let mut search = tag;
    loop {
        let lower = search.to_ascii_lowercase();
        let needle = format!("{}=", attr.to_ascii_lowercase());
        let pos = lower.find(&needle)?;
        // Ensure the match starts at an attribute boundary (preceded by
        // whitespace or '<' or the start).
        let boundary_ok = pos == 0
            || search.as_bytes()[pos - 1].is_ascii_whitespace()
            || search.as_bytes()[pos - 1] == b'<';
        if !boundary_ok {
            search = &search[pos + needle.len()..];
            continue;
        }
        let rest = search[pos + needle.len()..].trim_start();
        let quote = rest.chars().next()?;
        if quote != '"' && quote != '\'' {
            search = &search[pos + needle.len()..];
            continue;
        }
        let after = &rest[1..];
        let end = after.find(quote)?;
        return Some(xml_unescape(&after[..end]));
    }
}

/// Text content of the first `<tag ...>text</tag>` (namespace-prefix
/// agnostic; matches the local name exactly when followed by whitespace, `>`
/// or `/`).
fn element_text(xml: &str, local_name: &str) -> Option<String> {
    let open_variants = [format!("<{local_name}>"), format!("<{local_name} ")];
    for pat in &open_variants {
        let Some(start) = xml.find(pat.as_str()) else {
            continue;
        };
        let after_open = &xml[start + pat.len()..];
        let body = if pat.ends_with('>') {
            after_open
        } else {
            let gt = after_open.find('>')?;
            &after_open[gt + 1..]
        };
        let close = format!("</{local_name}>");
        let end = body.find(&close)?;
        return Some(xml_unescape(body[..end].trim()));
    }
    None
}

/// Parse the pieces of `AppxManifest.xml` we need.
pub fn parse_manifest(xml: &str) -> ManifestInfo {
    let mut info = ManifestInfo::default();
    // Identity element (first occurrence).
    if let Some(idx) = xml.find("<Identity")
        && let Some(rel_end) = xml[idx..].find('>')
    {
        let tag = &xml[idx..idx + rel_end];
        info.name = attr_value(tag, "Name").unwrap_or_default();
        info.publisher = attr_value(tag, "Publisher").unwrap_or_default();
        info.version = attr_value(tag, "Version").unwrap_or_default();
        info.architecture = attr_value(tag, "ProcessorArchitecture").unwrap_or_default();
    }
    // <Properties> block: display names & package logo live there.
    if let Some(pstart) = xml.find("<Properties") {
        let pend = xml[pstart..]
            .find("</Properties>")
            .map(|i| pstart + i)
            .unwrap_or(xml.len());
        let block = &xml[pstart..pend];
        info.display_name_raw = element_text(block, "DisplayName").unwrap_or_default();
        info.publisher_display_raw =
            element_text(block, "PublisherDisplayName").unwrap_or_default();
        info.logo = element_text(block, "Logo").unwrap_or_default();
    }
    // Extract first Square44x44Logo from VisualElements.
    if let Some(vstart) = xml.find("VisualElements")
        && let Some(rel_end) = xml[vstart..].find('>')
    {
        let tag = &xml[vstart..vstart + rel_end];
        if let Some(sq) = attr_value(tag, "Square44x44Logo") {
            info.square44_logo = sq;
        }
    }
    // Applications: take Id + Executable attributes from each <Application ...>.
    let mut search_from = 0usize;
    while let Some(rel) = xml[search_from..].find("<Application")
        && info.applications.len() < 64
    {
        let abs = search_from + rel;
        // Must not match <Applications>
        let after = &xml[abs + "<Application".len()..];
        let first = after.chars().next().unwrap_or(' ');
        if !(first.is_ascii_whitespace() || first == '>' || first == '/') {
            search_from = abs + 1;
            continue;
        }
        let Some(end_rel) = xml[abs..].find('>') else {
            break;
        };
        let tag = &xml[abs..abs + end_rel];
        let id = attr_value(tag, "Id").unwrap_or_default();
        let executable = attr_value(tag, "Executable").unwrap_or_default();
        if !id.is_empty() || !executable.is_empty() {
            info.applications.push(AppEntry { id, executable });
        }
        search_from = abs + end_rel + 1;
    }
    // StartupTask entries (`<uap5:StartupTask ...>` or `<desktop:StartupTask ...>`).
    let mut st_from = 0usize;
    while let Some(rel) = xml[st_from..].find("StartupTask")
        && info.startup_tasks.len() < 16
    {
        let abs = st_from + rel;
        // Ensure this is an opening XML tag (`<...StartupTask `).
        let tag_start = xml[..abs].rfind('<');
        let Some(tstart) = tag_start else {
            st_from = abs + "StartupTask".len();
            continue;
        };
        let prefix = &xml[tstart + 1..abs];
        let valid_prefix = prefix.is_empty() || prefix.ends_with(':');
        let Some(end_rel) = xml[abs..].find('>') else {
            break;
        };
        if valid_prefix && !prefix.starts_with('/') {
            let tag = &xml[tstart..abs + end_rel];
            if let Some(task_id) = attr_value(tag, "TaskId")
                && !task_id.is_empty()
            {
                let display_name = attr_value(tag, "DisplayName")
                    .and_then(|v| resolve_text(&v))
                    .unwrap_or_default();
                let enabled_default =
                    attr_value(tag, "Enabled").is_some_and(|v| v.eq_ignore_ascii_case("true"));
                // Look backwards slightly for the enclosing Extension's Executable attr.
                let lookback_start = tstart.saturating_sub(320);
                let lookback = &xml[lookback_start..tstart];
                let ext_exec = lookback
                    .rfind("windows.startupTask")
                    .and_then(|p| attr_value(&lookback[p..], "Executable"))
                    .unwrap_or_default();
                info.startup_tasks.push(ManifestStartupTask {
                    task_id,
                    display_name,
                    enabled_default,
                    executable: ext_exec,
                });
            }
        }
        st_from = abs + end_rel + 1;
    }
    info
}

/// Installed Store package (one registry entry of the current user).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StoreApp {
    /// Package family/identity name (`Microsoft.WindowsCalculator`).
    pub name: String,
    pub full_name: String,
    pub version: String,
    pub architecture: String,
    pub resource_id: String,
    pub publisher_id: String,
    pub root_folder: PathBuf,
    /// Raw DisplayName value from the registry (may be a resource ref).
    pub display_name_raw: String,
    /// Resolved display name (falls back to the manifest/identity name).
    pub display_name: String,
    pub publisher: String,
    pub publisher_display: String,
    /// First application executable from the manifest (relative to root).
    pub executable: String,
    /// Relative logo paths from `AppxManifest.xml`.
    pub logo: String,
    pub square44_logo: String,
    /// Startup tasks declared in `AppxManifest.xml`.
    pub startup_tasks: Vec<ManifestStartupTask>,
    /// Manifest path when the manifest was readable.
    pub manifest_path: Option<PathBuf>,
}

fn resolve_scaled_asset(root: &Path, rel: &str) -> Option<PathBuf> {
    let clean = rel.trim().replace('/', "\\");
    if clean.is_empty() {
        return None;
    }
    let direct = root.join(&clean);
    if direct.is_file() {
        return Some(direct);
    }
    let parent = direct.parent()?;
    let stem = direct.file_stem()?.to_string_lossy();
    let ext = direct
        .extension()
        .map(|e| e.to_string_lossy().to_string())
        .unwrap_or_else(|| "png".into());
    for suffix in [
        "targetsize-48",
        "targetsize-32",
        "targetsize-48_altform-unplated",
        "targetsize-32_altform-unplated",
        "targetsize-48_altform-lightunplated",
        "targetsize-32_altform-lightunplated",
        "scale-200",
        "scale-150",
        "scale-125",
        "scale-100",
    ] {
        let candidate = parent.join(format!("{stem}.{suffix}.{ext}"));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

impl StoreApp {
    /// `true` when the package declares a launchable application entry.
    pub fn has_application(&self) -> bool {
        !self.executable.is_empty()
    }

    /// Package Family Name (`<Name>_<PublisherId>`), used under `AppModel\SystemAppData`.
    pub fn package_family_name(&self) -> String {
        if self.publisher_id.is_empty() {
            self.name.clone()
        } else {
            format!("{}_{}", self.name, self.publisher_id)
        }
    }

    /// Best display icon path (manifest logo PNG / scaled asset / executable fallback).
    pub fn icon_path(&self) -> Option<PathBuf> {
        if let Some(p) = resolve_scaled_asset(&self.root_folder, &self.square44_logo) {
            return Some(p);
        }
        if let Some(p) = resolve_scaled_asset(&self.root_folder, &self.logo) {
            return Some(p);
        }
        for folder in ["Assets", "assets"] {
            let assets = self.root_folder.join(folder);
            if !assets.is_dir() {
                continue;
            }
            for name in [
                "Square44x44Logo.png",
                "icon.png",
                "Square150x150Logo.png",
                "Logo.png",
            ] {
                if let Some(p) = resolve_scaled_asset(&assets, name) {
                    return Some(p);
                }
            }
        }
        if !self.executable.is_empty() {
            let exe = self.root_folder.join(self.executable.replace('/', "\\"));
            if exe.is_file() {
                return Some(exe);
            }
        }
        None
    }
}

fn read_package_manifest(root: &Path) -> Option<ManifestInfo> {
    let manifest = root.join("AppxManifest.xml");
    let bytes = std::fs::read(&manifest).ok()?;
    // Manifest is UTF-8 (BOM optional).
    let text = String::from_utf8_lossy(&bytes);
    Some(parse_manifest(text.trim_start_matches('\u{feff}')))
}

/// Enumerate the current user's registered Store packages (read-only).
pub fn list_store_apps() -> Result<Vec<StoreApp>, WinError> {
    let key = match RegKey::open_read(RegRoot::CurrentUser, PACKAGES_KEY, RegView::View64) {
        Ok(k) => k,
        // No packages registered for this user / key absent.
        Err(_) => return Ok(Vec::new()),
    };
    let mut out = Vec::new();
    for full_name in key.enum_subkeys().unwrap_or_default() {
        let Ok(sub) = key.open_subkey(&full_name) else {
            continue;
        };
        let parsed = parse_package_full_name(&full_name);
        let root = sub
            .get_string("PackageRootFolder")
            .map(PathBuf::from)
            .unwrap_or_default();
        let raw_display = sub.get_string("DisplayName").unwrap_or_default();
        let manifest = if root.is_dir() {
            read_package_manifest(&root)
        } else {
            None
        };
        let name = parsed
            .as_ref()
            .map(|p| p.name.clone())
            .or_else(|| manifest.as_ref().map(|m| m.name.clone()))
            .unwrap_or_else(|| full_name.clone());
        let display_name = resolve_text(&raw_display)
            .or_else(|| {
                manifest
                    .as_ref()
                    .and_then(|m| resolve_text(&m.display_name_raw))
            })
            .unwrap_or_else(|| name.clone());
        let publisher = manifest
            .as_ref()
            .map(|m| m.publisher.clone())
            .unwrap_or_default();
        let publisher_display = manifest
            .as_ref()
            .and_then(|m| m.publisher_display())
            .unwrap_or_default();
        let executable = manifest
            .as_ref()
            .and_then(|m| m.applications.first())
            .map(|a| a.executable.clone())
            .unwrap_or_default();
        let logo = manifest
            .as_ref()
            .map(|m| m.logo.clone())
            .unwrap_or_default();
        let square44_logo = manifest
            .as_ref()
            .map(|m| m.square44_logo.clone())
            .unwrap_or_default();
        let startup_tasks = manifest
            .as_ref()
            .map(|m| m.startup_tasks.clone())
            .unwrap_or_default();
        out.push(StoreApp {
            name,
            full_name: full_name.clone(),
            version: parsed
                .as_ref()
                .map(|p| p.version.clone())
                .or_else(|| manifest.as_ref().map(|m| m.version.clone()))
                .unwrap_or_default(),
            architecture: parsed
                .as_ref()
                .map(|p| p.architecture.clone())
                .or_else(|| manifest.as_ref().map(|m| m.architecture.clone()))
                .unwrap_or_default(),
            resource_id: parsed
                .as_ref()
                .map(|p| p.resource_id.clone())
                .unwrap_or_default(),
            publisher_id: parsed
                .as_ref()
                .map(|p| p.publisher_id.clone())
                .unwrap_or_default(),
            root_folder: root.clone(),
            display_name_raw: raw_display,
            display_name,
            publisher,
            publisher_display,
            executable,
            logo,
            square44_logo,
            startup_tasks,
            manifest_path: root
                .join("AppxManifest.xml")
                .is_file()
                .then(|| root.join("AppxManifest.xml")),
        });
    }
    out.sort_by(|a, b| {
        a.display_name
            .to_lowercase()
            .cmp(&b.display_name.to_lowercase())
    });
    Ok(out)
}

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// Deeply uninstall a Store (Appx/MSIX) package with zero leftovers:
/// 1. Terminates any running processes launched from the package's install root.
/// 2. Removes the Appx package (`-AllUsers` + current user fallback) and any
///    matching provisioned package (`Remove-AppxProvisionedPackage -Online`) so
///    Windows will not silently reinstall it.
/// 3. Deletes residual app data directories (`%LOCALAPPDATA%\Packages\<Family>`
///    and `%PROGRAMDATA%\Packages\<Family>`) and per-user AppModel registry
///    leftovers for that exact package.
pub fn remove_store_app(full_name: &str) -> Result<(), WinError> {
    let parsed = parse_package_full_name(full_name).ok_or(WinError(87))?;
    let family_name = format!("{}_{}", parsed.name, parsed.publisher_id);

    // 1. Read install location before uninstalling so we can stop running app processes.
    let pkg_subkey = format!("{PACKAGES_KEY}\\{full_name}");
    let install_root = RegKey::open_read(RegRoot::CurrentUser, &pkg_subkey, RegView::Native)
        .ok()
        .and_then(|k| k.get_string("PackageRootFolder"))
        .map(|s| s.trim().trim_end_matches('\\').to_lowercase())
        .filter(|s| s.len() > 10 && !s.contains("\\system32"));
    if let Some(ref root_dir) = install_root {
        let prefix = format!("{root_dir}\\");
        let self_pid = std::process::id();
        for pr in crate::snapshot_processes() {
            if pr.pid == self_pid || pr.pid <= 4 {
                continue;
            }
            if let Some(ref ep) = pr.path
                && ep.to_lowercase().starts_with(&prefix)
            {
                let _ = crate::proc_exec::terminate_pid(pr.pid, 1);
            }
        }
    }

    // 2. Uninstall for all users + current user + remove provisioned package.
    let ps_script = format!(
        concat!(
            "$full = {full}; $name = {name}; ",
            "$err = $null; ",
            "try {{ Remove-AppxPackage -Package $full -AllUsers -ErrorAction SilentlyContinue }} catch {{}} ",
            "$still = Get-AppxPackage -Name $name -ErrorAction SilentlyContinue | Where-Object {{ $_.PackageFullName -eq $full }}; ",
            "if ($still) {{ try {{ $still | Remove-AppxPackage -ErrorAction Stop }} catch {{ $err = $_.Exception.Message }} }} ",
            "try {{ Get-AppxProvisionedPackage -Online -ErrorAction SilentlyContinue | Where-Object {{ $_.DisplayName -eq $name }} | Remove-AppxProvisionedPackage -Online -ErrorAction SilentlyContinue | Out-Null }} catch {{}} ",
            "if ($err) {{ Write-Error $err; exit 1 }}"
        ),
        full = ps_quote(full_name),
        name = ps_quote(&parsed.name),
    );
    let cmd = format!(
        "-NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command \"{}\"",
        ps_script.replace('"', "\\\"")
    );
    let opts = RunOptions {
        show: ShowMode::Hidden,
        timeout: Some(std::time::Duration::from_secs(120)),
        kill_on_timeout: true,
        ..RunOptions::default()
    };
    let res = run_exe("powershell.exe", &cmd, &opts)?;
    match res.exit_code {
        Some(0) => {}
        Some(code) => return Err(WinError(code)),
        None => return Err(WinError(if res.timed_out { 258 } else { 1223 })),
    }

    // 3. Remove residual package data folders (`%LOCALAPPDATA%\Packages\<Family>` & `%PROGRAMDATA%\Packages\<Family>`).
    if !family_name.is_empty() && !family_name.contains(['\\', '/', ':', '*']) {
        for base_var in ["%LOCALAPPDATA%", "%PROGRAMDATA%"] {
            let expanded = crate::fs::expand_env(base_var);
            if !expanded.is_empty() && !expanded.contains('%') {
                let dir = PathBuf::from(&expanded).join("Packages").join(&family_name);
                if dir.exists() {
                    let _ = crate::fs::delete_path(&dir, crate::fs::DeleteMode::PermanentOrReboot);
                }
            }
        }
    }

    // 4. Clean residual per-user AppModel / ActivatableClasses registry entries for this exact package.
    let _ = crate::reg::delete_key_tree(RegRoot::CurrentUser, &pkg_subkey, RegView::Native);
    let sys_app_data = format!(
        r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData\{family_name}"
    );
    let _ = crate::reg::delete_key_tree(RegRoot::CurrentUser, &sys_app_data, RegView::Native);
    let activatable = format!(r"Software\Classes\ActivatableClasses\Package\{full_name}");
    let _ = crate::reg::delete_key_tree(RegRoot::CurrentUser, &activatable, RegView::Native);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_package_full_names() {
        let p =
            parse_package_full_name("Microsoft.WindowsCalculator_11.2210.0.0_x64__8wekyb3d8bbwe")
                .expect("valid package name");
        assert_eq!(p.name, "Microsoft.WindowsCalculator");
        assert_eq!(p.version, "11.2210.0.0");
        assert_eq!(p.architecture, "x64");
        assert_eq!(p.resource_id, "");
        assert_eq!(p.publisher_id, "8wekyb3d8bbwe");
        // Names with dashes and multiple dots survive rsplitn(5).
        let p = parse_package_full_name(
            "Microsoft.Win32App.my-app_1.0.0.0_neutral_zh-CN_1234567890abc",
        )
        .unwrap();
        assert_eq!(p.name, "Microsoft.Win32App.my-app");
        assert_eq!(p.architecture, "neutral");
        assert_eq!(p.resource_id, "zh-CN");
        assert_eq!(p.publisher_id, "1234567890abc");
        assert!(parse_package_full_name("malformed").is_none());
        assert!(parse_package_full_name("a_b_c_d_").is_none());
        assert!(parse_package_full_name("name_notaversion_x64__pub").is_none());
    }

    #[test]
    fn parses_manifest_identity_properties_and_applications() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10">
  <Identity Name="Contoso.Notes" Publisher="CN=Contoso &amp; Co" ProcessorArchitecture="x64" Version="2.1.0.0" />
  <Properties>
    <DisplayName>Contoso Notes</DisplayName>
    <PublisherDisplayName>Contoso</PublisherDisplayName>
  </Properties>
  <Applications>
    <Application Id="App" Executable="app\notes.exe" EntryPoint="Windows.FullTrustApplication" />
    <Application Id="Viewer" Executable="app\viewer.exe" />
  </Applications>
</Package>"#;
        let m = parse_manifest(xml);
        assert_eq!(m.name, "Contoso.Notes");
        assert_eq!(m.version, "2.1.0.0");
        assert_eq!(m.architecture, "x64");
        assert_eq!(m.publisher, "CN=Contoso & Co");
        assert_eq!(m.display_name(), "Contoso Notes");
        assert_eq!(m.publisher_display().as_deref(), Some("Contoso"));
        assert_eq!(m.applications.len(), 2);
        assert_eq!(m.applications[0].id, "App");
        assert_eq!(m.applications[0].executable, "app\\notes.exe");
        assert_eq!(m.applications[1].executable, "app\\viewer.exe");

        // Resource references fall back to the identity name.
        let res = parse_manifest(
            r#"<Package><Identity Name="Microsoft.AAD.BrokerPlugin" Version="1.0.0.0" />
               <Properties><DisplayName>ms-resource:AppName</DisplayName></Properties></Package>"#,
        );
        assert_eq!(res.display_name(), "Microsoft.AAD.BrokerPlugin");
        assert!(res.publisher_display().is_none());
    }

    #[test]
    fn lists_registered_store_packages_read_only() {
        let apps = list_store_apps().expect("store app enumeration");
        // On a fresh/Server SKU the list can be empty; every listed entry must
        // still parse and carry a non-empty identity.
        for app in &apps {
            assert!(!app.name.is_empty());
            assert!(
                parse_package_full_name(&app.full_name).is_some(),
                "{}",
                app.full_name
            );
            assert!(!app.display_name.is_empty());
        }
        // Malformed names are rejected before spawning anything.
        assert_eq!(remove_store_app("not a package").unwrap_err().0, 87);
    }
}

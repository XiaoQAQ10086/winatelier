//! M2 System Cleaners:
//! - Junk file scanner: 32 HiBit-informed filesystem/browser cache classes
//! - Registry cleaner: HiBit's 14 official categories + two safe extras
//!
//! Empty-folder and broken-shortcut cleaners were intentionally retired in
//! v35 (their scanners and UI tabs no longer exist).
//!
//! All scanners are strictly read-only and emit `CleanupItem` entries that go
//! through the existing `backup::create_backup` + `clean::clean_items` pipeline.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use wa_core::m2::{CleanupItem, CleanupKind, InstalledApp, executable_from_command};
use wa_win::fs::{WalkOptions, expand_env, walk_dir};
use wa_win::reg::{RegKey, RegRoot, RegView, full_key_path};

use crate::apps::{default_roots, scan_roots};
use crate::clean::{protect_reason, protect_registry_reason};

/// HiBit-style junk cleaner categories. Covers all filesystem-backed HiBit
/// classes plus modern Chromium Edge; the unclear Clipboard/Custom classes are
/// intentionally not offered (clipboard data cannot be backed up/restored).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum JunkCategory {
    TempFiles,
    WindowsLogs,
    ThumbnailCache,
    OldPrefetch,
    FontCache,
    SystemCache,
    InstallerCache,
    MemoryDumps,
    ErrorReporting,
    ChkdskFragments,
    ObsoleteInstaller,
    WindowsUpdateCache,
    WindowsAppsCache,
    RecycleBin,
    RecentDocs,
    IeCache,
    LegacyEdgeCache,
    // Web browsers (modern Edge is an extra class beyond HiBit's legacy Edge).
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
    OtherBrowserCache,
}

impl JunkCategory {
    pub const WINDOWS: [Self; 17] = [
        Self::TempFiles,
        Self::WindowsLogs,
        Self::ThumbnailCache,
        Self::OldPrefetch,
        Self::FontCache,
        Self::SystemCache,
        Self::InstallerCache,
        Self::MemoryDumps,
        Self::ErrorReporting,
        Self::ChkdskFragments,
        Self::ObsoleteInstaller,
        Self::WindowsUpdateCache,
        Self::WindowsAppsCache,
        Self::RecycleBin,
        Self::RecentDocs,
        Self::IeCache,
        Self::LegacyEdgeCache,
    ];

    pub const BROWSERS: [Self; 15] = [
        Self::EdgeCache,
        Self::ChromeCache,
        Self::FirefoxCache,
        Self::OperaCache,
        Self::OperaGxCache,
        Self::UcCache,
        Self::YandexCache,
        Self::VivaldiCache,
        Self::BraveCache,
        Self::DragonCache,
        Self::CentBrowserCache,
        Self::Browser360Cache,
        Self::WaterfoxCache,
        Self::FloorpCache,
        Self::OtherBrowserCache,
    ];

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EdgeCache => "Microsoft Edge 缓存 (Chromium)",
            Self::OtherBrowserCache => "其他 Chromium 浏览器缓存 (Chromium/Thorium)",
            _ => self.core_id().def().zh,
        }
    }

    pub fn label_en(self) -> &'static str {
        match self {
            Self::EdgeCache => "Microsoft Edge Cache (Chromium)",
            Self::OtherBrowserCache => "Other Chromium Browser Cache (Chromium/Thorium)",
            _ => self.core_id().def().en,
        }
    }

    /// Shared core metadata drives labels and minimum file ages.
    fn core_id(self) -> wa_core::m2::JunkCategoryId {
        use wa_core::m2::JunkCategoryId as C;
        match self {
            Self::TempFiles => C::TemporaryFiles,
            Self::WindowsLogs => C::WindowsLog,
            Self::ThumbnailCache => C::ThumbnailCache,
            Self::OldPrefetch => C::OldPrefetch,
            Self::FontCache => C::FontCache,
            Self::SystemCache => C::SystemCache,
            Self::InstallerCache => C::InstallerCache,
            Self::MemoryDumps => C::MemoryDumps,
            Self::ErrorReporting => C::ErrorReporting,
            Self::ChkdskFragments => C::ChkdskFragments,
            Self::ObsoleteInstaller => C::ObsoleteInstaller,
            Self::WindowsUpdateCache => C::WindowsUpdate,
            Self::WindowsAppsCache => C::WindowsAppsCache,
            Self::RecycleBin => C::RecycleBin,
            Self::RecentDocs => C::RecentDocument,
            Self::IeCache => C::IeCache,
            Self::LegacyEdgeCache => C::EdgeCache,
            Self::EdgeCache => C::Browser360Cache,
            Self::ChromeCache => C::ChromeCache,
            Self::FirefoxCache => C::FirefoxCache,
            Self::OperaCache => C::OperaCache,
            Self::OperaGxCache => C::OperaGxCache,
            Self::UcCache => C::UcCache,
            Self::YandexCache => C::YandexCache,
            Self::VivaldiCache => C::VivaldiCache,
            Self::BraveCache => C::BraveCache,
            Self::DragonCache => C::DragonCache,
            Self::CentBrowserCache => C::CentBrowserCache,
            Self::Browser360Cache => C::Browser360Cache,
            Self::WaterfoxCache => C::WaterfoxCache,
            Self::FloorpCache => C::FloorpCache,
            Self::OtherBrowserCache => C::Browser360Cache,
        }
    }

    /// Default checked categories: safe Windows junk only. All Web Browsers
    /// (including IE / Legacy Edge / Chrome / Edge / Firefox / etc.) are
    /// unchecked by default so users never accidentally clear browser caches
    /// or session data unless explicitly selected.
    pub fn default_checked(self) -> bool {
        matches!(
            self,
            Self::TempFiles
                | Self::WindowsLogs
                | Self::ThumbnailCache
                | Self::FontCache
                | Self::MemoryDumps
                | Self::ErrorReporting
                | Self::ChkdskFragments
                | Self::WindowsUpdateCache
                | Self::WindowsAppsCache
        )
    }

    /// No artificial age threshold: any detected junk file is eligible immediately
    /// (locked files in active use are skipped or scheduled safely by `clean_items`).
    pub fn min_age_hours(self) -> u32 {
        0
    }
}

/// Collect lowercase paths of all `.msi` / `.msp` files actively referenced by
/// Windows Installer (`LocalPackage`) so `ObsoleteInstaller` only removes true
/// orphan packages (matching HiBit Uninstaller semantics).
fn referenced_msi_packages() -> HashSet<String> {
    let mut refs = HashSet::new();
    let user_data = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Installer\UserData";
    let Ok(root) = RegKey::open_read(RegRoot::LocalMachine, user_data, RegView::View64) else {
        return refs;
    };
    let Ok(sids) = root.enum_subkeys() else {
        return refs;
    };
    for sid in sids {
        // Products\*\InstallProperties -> LocalPackage
        let prod_base = format!("{user_data}\\{sid}\\Products");
        if let Ok(prods) = RegKey::open_read(RegRoot::LocalMachine, &prod_base, RegView::View64)
            && let Ok(guids) = prods.enum_subkeys()
        {
            for g in guids {
                let ip = format!("{prod_base}\\{g}\\InstallProperties");
                if let Ok(k) = RegKey::open_read(RegRoot::LocalMachine, &ip, RegView::View64)
                    && let Some(lp) = k.get_string("LocalPackage")
                {
                    let norm = lp.trim().trim_matches('"').to_lowercase();
                    if !norm.is_empty() {
                        refs.insert(norm);
                    }
                }
            }
        }
        // Patches\* -> LocalPackage
        let patch_base = format!("{user_data}\\{sid}\\Patches");
        if let Ok(patches) = RegKey::open_read(RegRoot::LocalMachine, &patch_base, RegView::View64)
            && let Ok(guids) = patches.enum_subkeys()
        {
            for g in guids {
                let pk = format!("{patch_base}\\{g}");
                if let Ok(k) = RegKey::open_read(RegRoot::LocalMachine, &pk, RegView::View64)
                    && let Some(lp) = k.get_string("LocalPackage")
                {
                    let norm = lp.trim().trim_matches('"').to_lowercase();
                    if !norm.is_empty() {
                        refs.insert(norm);
                    }
                }
            }
        }
    }
    refs
}

/// Detect currently running browsers that overlap with the selected junk
/// categories so the UI can warn the user that locked cache files may remain.
pub fn running_browsers_for_categories(categories: &[JunkCategory]) -> Vec<String> {
    let running: HashSet<String> = wa_win::snapshot_processes()
        .into_iter()
        .map(|p| p.name.to_lowercase())
        .collect();
    if running.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    let mut seen_exe = HashSet::new();
    for &cat in categories {
        for &(_, tail) in browser_exe_tails(cat) {
            let exe = Path::new(tail)
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if !exe.is_empty() && running.contains(&exe) && seen_exe.insert(exe.clone()) {
                found.push(format!("{} ({exe})", cat.label_zh()));
            }
        }
    }
    found
}

fn env_dir(var: &str, tail: &str) -> Option<PathBuf> {
    let base = expand_env(&format!("%{var}%"));
    if base.is_empty() {
        return None;
    }
    let p = if tail.is_empty() {
        PathBuf::from(base)
    } else {
        PathBuf::from(base).join(tail)
    };
    p.is_dir().then_some(p)
}

fn push_unique(out: &mut Vec<PathBuf>, p: PathBuf) {
    if p.is_dir() && !out.iter().any(|x| x.eq(&p)) {
        out.push(p);
    }
}

const CHROMIUM_CACHE_DIRS: [&str; 9] = [
    "Cache",
    "Code Cache",
    "GPUCache",
    "ShaderCache",
    "GrShaderCache",
    "GraphiteDawnCache",
    "component_crx_cache",
    "extensions_crx_cache",
    "Service Worker\\CacheStorage",
];

/// All `Default` / `Profile N` cache directories below a Chromium User Data root.
fn chromium_caches(out: &mut Vec<PathBuf>, user_data: &Path) {
    if !user_data.is_dir() {
        return;
    }
    let mut profiles = vec![user_data.join("Default")];
    if let Ok(rd) = std::fs::read_dir(user_data) {
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.to_lowercase().starts_with("profile ") {
                profiles.push(entry.path());
            }
        }
    }
    for profile in profiles {
        for sub in CHROMIUM_CACHE_DIRS {
            push_unique(out, profile.join(sub));
        }
    }
}

fn firefox_caches(out: &mut Vec<PathBuf>, profiles_root: &Path) {
    if !profiles_root.is_dir() {
        return;
    }
    if let Ok(rd) = std::fs::read_dir(profiles_root) {
        for entry in rd.flatten() {
            if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            for sub in ["cache2", "startupCache", "jumpListCache", "TempState"] {
                push_unique(out, entry.path().join(sub));
            }
        }
    }
}

fn opera_caches(out: &mut Vec<PathBuf>, profile: &str) {
    for (var, tail) in [
        ("LOCALAPPDATA", format!(r"Opera Software\{profile}")),
        ("APPDATA", format!(r"Opera Software\{profile}")),
    ] {
        if let Some(base) = env_dir(var, &tail) {
            for sub in [
                "Cache",
                "Media Cache",
                "GPUCache",
                "ShaderCache",
                "Code Cache",
                "System Cache",
                "temporary_downloads",
                "opcache",
            ] {
                push_unique(out, base.join(sub));
            }
        }
    }
}

fn junk_roots(cat: JunkCategory) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut add_env = |var: &str, tail: &str| {
        if let Some(p) = env_dir(var, tail) {
            push_unique(&mut out, p);
        }
    };
    match cat {
        JunkCategory::TempFiles => {
            for p in [
                std::env::temp_dir(),
                PathBuf::from(expand_env("%SYSTEMROOT%\\Temp")),
                PathBuf::from(expand_env("%SYSTEMROOT%\\SystemTemp")),
            ] {
                push_unique(&mut out, p);
            }
        }
        JunkCategory::WindowsLogs => {
            for tail in [
                "System32\\LogFiles",
                "System32\\sru",
                "System32\\WDI",
                "Logs",
            ] {
                add_env("SYSTEMROOT", tail);
            }
            add_env("LOCALAPPDATA", "Diagnostics");
            add_env("PROGRAMDATA", r"USOShared\Logs");
        }
        JunkCategory::ThumbnailCache => add_env("LOCALAPPDATA", r"Microsoft\Windows\Explorer"),
        JunkCategory::OldPrefetch => add_env("SYSTEMROOT", "Prefetch"),
        JunkCategory::FontCache => {
            add_env(
                "SYSTEMROOT",
                r"ServiceProfiles\LocalService\AppData\Local\FontCache",
            );
            add_env("LOCALAPPDATA", r"Microsoft\Windows\FontCache");
        }
        JunkCategory::SystemCache => {
            for (var, tail) in [
                ("SYSTEMROOT", r"WinSxS\ManifestCache"),
                ("LOCALAPPDATA", r"D3DSCache"),
                (
                    "LOCALAPPDATA",
                    r"Microsoft\Windows\DeliveryOptimization\Cache",
                ),
                ("LOCALAPPDATA", r"Microsoft\Terminal Server Client\Cache"),
                ("LOCALAPPDATA", r"Microsoft\Windows\WebCache"),
                ("LOCALAPPDATA", r"Microsoft\Windows\Caches"),
                (
                    "LOCALAPPDATA",
                    r"Microsoft\Windows\INetCache\CryptnetUrlCache\Content",
                ),
                (
                    "LOCALAPPDATA",
                    r"Microsoft\Windows\INetCache\CryptnetUrlCache\MetaData",
                ),
                ("LOCALAPPDATA", r"NVIDIA\DXCache"),
                ("LOCALAPPDATA", r"NVIDIA\GLCache"),
                ("LOCALAPPDATA", r"Intel\ShaderCache"),
                ("LOCALAPPDATA", r"Microsoft\TokenBroker\Cache"),
                (
                    "PROGRAMDATA",
                    r"Microsoft\Windows\Power Efficiency Diagnostics",
                ),
            ] {
                add_env(var, tail);
            }
        }
        JunkCategory::InstallerCache => {
            for (var, tail) in [
                ("SYSTEMROOT", r"Installer\$PatchCache$"),
                ("PROGRAMDATA", r"Package Cache"),
                ("LOCALAPPDATA", r"Package Cache"),
                ("APPDATA", r"Microsoft\Installer"),
            ] {
                add_env(var, tail);
            }
        }
        JunkCategory::MemoryDumps => {
            add_env("SYSTEMROOT", "Minidump");
            add_env("LOCALAPPDATA", "CrashDumps");
            add_env(
                "SYSTEMROOT",
                r"System32\config\systemprofile\AppData\Local\CrashDumps",
            );
            add_env(
                "SYSTEMROOT",
                r"ServiceProfiles\LocalService\AppData\Local\CrashDumps",
            );
        }
        JunkCategory::ErrorReporting => {
            for (var, tail) in [
                ("LOCALAPPDATA", r"Microsoft\Windows\WER\ReportArchive"),
                ("LOCALAPPDATA", r"Microsoft\Windows\WER\ReportQueue"),
                ("LOCALAPPDATA", r"Microsoft\Windows\WER\Temp"),
                ("PROGRAMDATA", r"Microsoft\Windows\WER\ReportArchive"),
                ("PROGRAMDATA", r"Microsoft\Windows\WER\ReportQueue"),
                ("PROGRAMDATA", r"Microsoft\Windows\WER\Temp"),
            ] {
                add_env(var, tail);
            }
        }
        JunkCategory::ChkdskFragments => {
            if let Some(drive) = env_dir("SYSTEMDRIVE", "") {
                push_unique(&mut out, drive.clone());
                push_unique(&mut out, drive.join("found.000"));
            }
        }
        JunkCategory::ObsoleteInstaller => add_env("SYSTEMROOT", "Installer"),
        JunkCategory::WindowsUpdateCache => add_env("SYSTEMROOT", r"SoftwareDistribution\Download"),
        JunkCategory::WindowsAppsCache => {
            if let Some(packages) = env_dir("LOCALAPPDATA", "Packages")
                && let Ok(rd) = std::fs::read_dir(packages)
            {
                for entry in rd.flatten() {
                    let name = entry.file_name().to_string_lossy().to_lowercase();
                    if name.starts_with("microsoft.windows.search_")
                        || name.starts_with("microsoft.windows.cortana_")
                        || name.starts_with("microsoftwindows.client.webexperience_")
                        || name.starts_with("microsoft.windows.devhome_")
                    {
                        for sub in [
                            r"LocalState\AppIconCache\100",
                            r"AC\INetCache",
                            r"AC\AppCache",
                            r"LocalState\EBWebView\Default\Code Cache",
                            r"LocalState\TempState",
                        ] {
                            push_unique(&mut out, entry.path().join(sub));
                        }
                    }
                }
            }
        }
        JunkCategory::RecentDocs => add_env("APPDATA", r"Microsoft\Windows\Recent"),
        JunkCategory::IeCache => {
            add_env("LOCALAPPDATA", r"Microsoft\Windows\INetCache");
            add_env("LOCALAPPDATA", r"Packages\windows_ie_ac_001\AC\INetCache");
        }
        JunkCategory::LegacyEdgeCache => {
            for sub in [
                r"AC\#!001\MicrosoftEdge\Cache",
                r"AC\#!002\MicrosoftEdge\Cache",
                r"AC\#!00x\MicrosoftEdge\Cache",
                r"AC\#!001\MicrosoftEdge\User\Default\TemporaryFiles",
                r"AC\#!001\MicrosoftEdge\AppCache",
                r"AC\#!001\MicrosoftEdge\Temp",
            ] {
                add_env(
                    "LOCALAPPDATA",
                    &format!(r"Packages\Microsoft.MicrosoftEdge_8wekyb3d8bbwe\{sub}"),
                );
            }
        }
        JunkCategory::RecycleBin => {}
        JunkCategory::EdgeCache => {
            if let Some(p) = env_dir("LOCALAPPDATA", r"Microsoft\Edge\User Data") {
                chromium_caches(&mut out, &p);
            }
        }
        JunkCategory::ChromeCache => {
            if let Some(p) = env_dir("LOCALAPPDATA", r"Google\Chrome\User Data") {
                chromium_caches(&mut out, &p);
            }
        }
        JunkCategory::FirefoxCache => {
            if let Some(p) = env_dir("LOCALAPPDATA", r"Mozilla\Firefox\Profiles") {
                firefox_caches(&mut out, &p);
            }
        }
        JunkCategory::OperaCache => opera_caches(&mut out, "Opera Stable"),
        JunkCategory::OperaGxCache => opera_caches(&mut out, "Opera GX Stable"),
        JunkCategory::UcCache => {
            if let Some(p) = env_dir("LOCALAPPDATA", r"UCBrowser\User Data_i18n\Default") {
                for sub in ["Cache", "GPUCache", "Code Cache"] {
                    push_unique(&mut out, p.join(sub));
                }
            }
        }
        JunkCategory::YandexCache => {
            if let Some(p) = env_dir("LOCALAPPDATA", r"Yandex\YandexBrowser\User Data") {
                chromium_caches(&mut out, &p);
            }
        }
        JunkCategory::VivaldiCache => {
            if let Some(p) = env_dir("LOCALAPPDATA", r"Vivaldi\User Data") {
                chromium_caches(&mut out, &p);
            }
        }
        JunkCategory::BraveCache => {
            if let Some(p) = env_dir("LOCALAPPDATA", r"BraveSoftware\Brave-Browser\User Data") {
                chromium_caches(&mut out, &p);
            }
        }
        JunkCategory::DragonCache => {
            if let Some(p) = env_dir("LOCALAPPDATA", r"Comodo\Dragon\User Data") {
                chromium_caches(&mut out, &p);
            }
        }
        JunkCategory::CentBrowserCache => {
            if let Some(p) = env_dir("LOCALAPPDATA", r"CentBrowser\User Data") {
                chromium_caches(&mut out, &p);
            }
        }
        JunkCategory::Browser360Cache => {
            for tail in [
                r"360Chrome\Chrome\User Data",
                r"360ChromeX\Chrome\User Data",
            ] {
                if let Some(p) = env_dir("LOCALAPPDATA", tail) {
                    chromium_caches(&mut out, &p);
                }
            }
        }
        JunkCategory::WaterfoxCache => {
            for (var, tail) in [
                ("LOCALAPPDATA", r"Waterfox\Profiles"),
                ("APPDATA", r"Waterfox\Profiles"),
            ] {
                if let Some(p) = env_dir(var, tail) {
                    firefox_caches(&mut out, &p);
                }
            }
        }
        JunkCategory::FloorpCache => {
            for (var, tail) in [
                ("LOCALAPPDATA", r"Floorp\Profiles"),
                ("APPDATA", r"Floorp\Profiles"),
            ] {
                if let Some(p) = env_dir(var, tail) {
                    firefox_caches(&mut out, &p);
                }
            }
        }
        JunkCategory::OtherBrowserCache => {
            for tail in [r"Chromium\User Data", r"Thorium\User Data"] {
                if let Some(p) = env_dir("LOCALAPPDATA", tail) {
                    chromium_caches(&mut out, &p);
                }
            }
        }
    }
    out
}

/// Known install locations (env var, relative tail) of the executable whose
/// real icon represents a browser cache category. Order matters: portable /
/// per-user installs first where vendors install there by default.
fn browser_exe_tails(cat: JunkCategory) -> &'static [(&'static str, &'static str)] {
    use JunkCategory as J;
    match cat {
        J::IeCache => &[
            ("ProgramFiles", r"Internet Explorer\iexplore.exe"),
            ("ProgramFiles(x86)", r"Internet Explorer\iexplore.exe"),
        ],
        J::LegacyEdgeCache | J::EdgeCache => &[
            (
                "ProgramFiles(x86)",
                r"Microsoft\Edge\Application\msedge.exe",
            ),
            ("ProgramFiles", r"Microsoft\Edge\Application\msedge.exe"),
            ("LOCALAPPDATA", r"Microsoft\Edge\Application\msedge.exe"),
        ],
        J::ChromeCache => &[
            ("ProgramFiles", r"Google\Chrome\Application\chrome.exe"),
            ("ProgramFiles(x86)", r"Google\Chrome\Application\chrome.exe"),
            ("LOCALAPPDATA", r"Google\Chrome\Application\chrome.exe"),
        ],
        J::FirefoxCache => &[
            ("ProgramFiles", r"Mozilla Firefox\firefox.exe"),
            ("ProgramFiles(x86)", r"Mozilla Firefox\firefox.exe"),
            ("LOCALAPPDATA", r"Mozilla Firefox\firefox.exe"),
        ],
        J::OperaCache => &[
            ("LOCALAPPDATA", r"Programs\Opera\opera.exe"),
            ("LOCALAPPDATA", r"Programs\Opera\launcher.exe"),
            ("ProgramFiles", r"Opera\opera.exe"),
            ("ProgramFiles(x86)", r"Opera\opera.exe"),
        ],
        J::OperaGxCache => &[
            ("LOCALAPPDATA", r"Programs\Opera GX\opera.exe"),
            ("LOCALAPPDATA", r"Programs\Opera GX\launcher.exe"),
            ("ProgramFiles", r"Opera GX\opera.exe"),
        ],
        J::UcCache => &[
            ("LOCALAPPDATA", r"UCBrowser\Application\UCBrowser.exe"),
            ("LOCALAPPDATA", r"UCBrowser\UCBrowser.exe"),
            ("ProgramFiles(x86)", r"UCBrowser\UCBrowser.exe"),
            ("ProgramFiles", r"UCBrowser\UCBrowser.exe"),
        ],
        J::YandexCache => &[
            (
                "LOCALAPPDATA",
                r"Yandex\YandexBrowser\Application\browser.exe",
            ),
            (
                "ProgramFiles",
                r"Yandex\YandexBrowser\Application\browser.exe",
            ),
            (
                "ProgramFiles(x86)",
                r"Yandex\YandexBrowser\Application\browser.exe",
            ),
        ],
        J::VivaldiCache => &[
            ("LOCALAPPDATA", r"Vivaldi\Application\vivaldi.exe"),
            ("ProgramFiles", r"Vivaldi\Application\vivaldi.exe"),
        ],
        J::BraveCache => &[
            (
                "LOCALAPPDATA",
                r"BraveSoftware\Brave-Browser\Application\brave.exe",
            ),
            (
                "ProgramFiles",
                r"BraveSoftware\Brave-Browser\Application\brave.exe",
            ),
        ],
        J::DragonCache => &[
            ("ProgramFiles", r"Comodo\Dragon\dragon.exe"),
            ("ProgramFiles(x86)", r"Comodo\Dragon\dragon.exe"),
        ],
        J::CentBrowserCache => &[
            ("LOCALAPPDATA", r"CentBrowser\Application\chrome.exe"),
            ("ProgramFiles", r"CentBrowser\Application\chrome.exe"),
            ("ProgramFiles(x86)", r"CentBrowser\Application\chrome.exe"),
        ],
        J::Browser360Cache => &[
            (
                "LOCALAPPDATA",
                r"360Chrome\Chrome\Application\360chrome.exe",
            ),
            (
                "LOCALAPPDATA",
                r"360ChromeX\Chrome\Application\360chrome.exe",
            ),
            (
                "LOCALAPPDATA",
                r"360ChromeX\Chrome\Application\360chromex.exe",
            ),
            (
                "ProgramFiles(x86)",
                r"360\360Chrome\Chrome\Application\360chrome.exe",
            ),
        ],
        J::WaterfoxCache => &[
            ("ProgramFiles", r"Waterfox\waterfox.exe"),
            ("LOCALAPPDATA", r"Waterfox\waterfox.exe"),
        ],
        J::FloorpCache => &[
            ("ProgramFiles", r"Floorp\floorp.exe"),
            ("LOCALAPPDATA", r"Floorp\floorp.exe"),
            ("ProgramFiles", r"Floorp\Application\floorp.exe"),
        ],
        J::OtherBrowserCache => &[
            ("LOCALAPPDATA", r"Chromium\Application\chrome.exe"),
            ("LOCALAPPDATA", r"Thorium\Application\thorium.exe"),
            ("ProgramFiles", r"Chromium\Application\chrome.exe"),
            ("ProgramFiles", r"Thorium\Application\thorium.exe"),
        ],
        _ => &[],
    }
}

fn browser_exe_candidates(cat: JunkCategory) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for (var, tail) in browser_exe_tails(cat) {
        if let Some(base) = std::env::var_os(var).filter(|v| !v.is_empty()) {
            out.push(PathBuf::from(base).join(tail));
        }
    }
    out
}

/// Extract the real branded icon of the browser behind a junk category from
/// its installed executable. Returns `None` when that browser is absent (or
/// has no extractable icon), so the UI can fall back to a neutral glyph.
pub fn browser_icon_rgba(cat: JunkCategory) -> Option<(u32, u32, Vec<u8>)> {
    for path in browser_exe_candidates(cat) {
        if !path.is_file() {
            continue;
        }
        if let Some(icon) = wa_win::extract_file_icon_rgba(&path.to_string_lossy(), 0, 32) {
            return Some(icon);
        }
    }
    None
}

/// Scan only the user-selected junk categories. Scans are read-only; deletion
/// still goes through the review wizard, backup, recycle-bin option and
/// lock-aware `clean_items` pipeline. No 2048-entry truncation.
pub fn scan_junk_categories(
    categories: &[JunkCategory],
    cancel: &dyn Fn() -> bool,
) -> Vec<CleanupItem> {
    let mut out = Vec::new();
    let mut next_id = 1u64;
    let mut seen = HashSet::new();
    let active_msi_refs = if categories.contains(&JunkCategory::ObsoleteInstaller) {
        referenced_msi_packages()
    } else {
        HashSet::new()
    };

    for &cat in categories {
        if cancel() {
            break;
        }
        if cat == JunkCategory::RecycleBin {
            if let Ok((bytes, items)) = wa_win::fs::query_recycle_bin()
                && items > 0
            {
                let mut item = CleanupItem::new(next_id, CleanupKind::RecycleBin, "回收站");
                next_id += 1;
                item.category = cat.label_zh().into();
                item.certain = true;
                item.checked = true;
                item.source = "junk_cleaner".into();
                item.size_bytes = bytes;
                item.data = format!("{items} 个项目");
                out.push(item);
            }
            continue;
        }
        // If we could not read the Windows Installer package database at all,
        // skip ObsoleteInstaller rather than risking deletion of active MSI packages.
        if cat == JunkCategory::ObsoleteInstaller && active_msi_refs.is_empty() {
            continue;
        }
        for root in junk_roots(cat) {
            if cancel() || !root.is_dir() {
                continue;
            }
            let direct_only = matches!(
                cat,
                JunkCategory::ChkdskFragments | JunkCategory::ObsoleteInstaller
            );
            let opts = WalkOptions {
                max_depth: direct_only.then_some(0),
                // HiBit-size stores can contain >2048 files; the old cap left
                // visible junk behind and made cleaning look incomplete.
                max_entries: Some(200_000),
                ..Default::default()
            };
            let res = walk_dir(&root, &opts, cancel);
            for ent in res.entries {
                if cancel() || ent.is_dir {
                    continue;
                }
                let fname = ent.name.to_lowercase();
                if cat == JunkCategory::ThumbnailCache
                    && !(fname.starts_with("thumbcache_")
                        || fname.starts_with("iconcache")
                        || fname == "thumbcachetodelete"
                        || fname == "iconcachetodelete")
                {
                    continue;
                }
                if cat == JunkCategory::OldPrefetch
                    && !(fname.ends_with(".pf") || fname == "snapshot.etl")
                {
                    continue;
                }
                if cat == JunkCategory::ChkdskFragments && !fname.ends_with(".chk") {
                    continue;
                }
                if cat == JunkCategory::ObsoleteInstaller {
                    if !(fname.ends_with(".msi") || fname.ends_with(".msp")) {
                        continue;
                    }
                    let full_lower = ent.path.to_string_lossy().to_lowercase();
                    if active_msi_refs.contains(&full_lower) {
                        continue;
                    }
                }
                let path_str = ent.path.to_string_lossy().to_string();
                let norm = path_str.to_lowercase();
                if !seen.insert(norm)
                    || protect_reason(&path_str).is_some()
                    || wa_win::fs::is_file_acl_locked(&ent.path)
                {
                    continue;
                }
                let mut item = CleanupItem::new(next_id, CleanupKind::File, path_str);
                next_id += 1;
                item.category = cat.label_zh().into();
                item.certain = true;
                item.checked = true;
                item.source = "junk_cleaner".into();
                item.size_bytes = ent.size;
                out.push(item);
            }
        }
    }
    out
}

/// HiBit-style checkable Registry Cleaner categories: all 14 official groups
/// in the reference order, plus MUI cache and AppCompat as explicit extras.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RegCategory {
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
    MuiCache,
    AppCompat,
}

impl RegCategory {
    pub const ALL: [Self; 16] = [
        Self::ActiveXCom,
        Self::FileTypes,
        Self::ApplicationPaths,
        Self::InstalledPrograms,
        Self::HelpFiles,
        Self::HistoryList,
        Self::SharedDlls,
        Self::Fonts,
        Self::FirewallRules,
        Self::StartupPrograms,
        Self::SoundsAppevents,
        Self::WindowsServices,
        Self::ContextMenu,
        Self::ImageFileExecution,
        Self::MuiCache,
        Self::AppCompat,
    ];

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ActiveXCom => "ActiveX/COM 组件",
            Self::FileTypes => "文件类型",
            Self::ApplicationPaths => "应用程序路径",
            Self::InstalledPrograms => "已安装程序",
            Self::HelpFiles => "帮助文件",
            Self::HistoryList => "历史记录",
            Self::SharedDlls => "共享 DLL",
            Self::Fonts => "字体",
            Self::FirewallRules => "防火墙规则",
            Self::StartupPrograms => "启动程序",
            Self::SoundsAppevents => "声音和事件",
            Self::WindowsServices => "Windows 服务",
            Self::ContextMenu => "右键菜单",
            Self::ImageFileExecution => "映像劫持项",
            Self::MuiCache => "MUI 名称缓存（附加）",
            Self::AppCompat => "兼容性记录（附加）",
        }
    }

    pub fn label_en(self) -> &'static str {
        match self {
            Self::ActiveXCom => "ActiveX/COM Components",
            Self::FileTypes => "File Types",
            Self::ApplicationPaths => "Application Paths",
            Self::InstalledPrograms => "Installed Programs",
            Self::HelpFiles => "Help Files",
            Self::HistoryList => "History List",
            Self::SharedDlls => "Shared DLLs",
            Self::Fonts => "Fonts",
            Self::FirewallRules => "Firewall Rules",
            Self::StartupPrograms => "Startup Programs",
            Self::SoundsAppevents => "Sounds and AppEvents",
            Self::WindowsServices => "Windows Services",
            Self::ContextMenu => "Context Menu",
            Self::ImageFileExecution => "Image File Execution",
            Self::MuiCache => "MUI Name Cache (extra)",
            Self::AppCompat => "Compatibility Records (extra)",
        }
    }

    /// Safe categories default-checked; high-risk history/startup/services/
    /// context-menu/firewall/sound groups are opt-in and individually reviewable.
    pub fn default_checked(self) -> bool {
        !matches!(
            self,
            Self::ActiveXCom
                | Self::HistoryList
                | Self::FirewallRules
                | Self::StartupPrograms
                | Self::SoundsAppevents
                | Self::WindowsServices
                | Self::ContextMenu
                | Self::AppCompat
        )
    }

    fn from_tag(tag: &str) -> Option<Self> {
        Some(match tag {
            "ActiveX/COM 组件" => Self::ActiveXCom,
            "文件类型" => Self::FileTypes,
            "应用程序路径" | "失效的应用路径 (App Paths)" => Self::ApplicationPaths,
            "已安装程序" | "失效的卸载注册表项" => Self::InstalledPrograms,
            "帮助文件" => Self::HelpFiles,
            "历史记录" => Self::HistoryList,
            "共享 DLL" | "失效的共享 DLL 记录" => Self::SharedDlls,
            "字体" => Self::Fonts,
            "防火墙规则" | "失效的防火墙规则" => Self::FirewallRules,
            "启动程序" | "失效的启动项" => Self::StartupPrograms,
            "声音和事件" => Self::SoundsAppevents,
            "Windows 服务" => Self::WindowsServices,
            "右键菜单" => Self::ContextMenu,
            "映像劫持项" => Self::ImageFileExecution,
            "失效的 MUI 名称缓存" | "MUI 名称缓存（附加）" => Self::MuiCache,
            "失效的兼容性助手记录" | "失效的兼容性设置" | "兼容性记录（附加）" => {
                Self::AppCompat
            }
            _ => return None,
        })
    }
}

/// Scan only the user-selected registry cleaner categories.
pub fn scan_registry_categories(
    categories: &[RegCategory],
    cancel: &dyn Fn() -> bool,
) -> Vec<CleanupItem> {
    let set: HashSet<RegCategory> = categories.iter().copied().collect();
    if set.is_empty() {
        return Vec::new();
    }
    scan_registry_issues_filtered(Some(&set), cancel)
        .into_iter()
        .filter(|item| {
            RegCategory::from_tag(item.category.as_str()).is_none_or(|cat| set.contains(&cat))
        })
        .collect()
}

/// Scan safe junk locations (`%TEMP%`, `%LOCALAPPDATA%\Temp`, crash dumps).
pub fn scan_junk_files(extra_roots: &[PathBuf], cancel: &dyn Fn() -> bool) -> Vec<CleanupItem> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if extra_roots.is_empty() {
        for var in ["%TEMP%", "%LOCALAPPDATA%\\CrashDumps"] {
            let expanded = expand_env(var);
            let p = PathBuf::from(&expanded);
            if p.is_dir()
                && !roots
                    .iter()
                    .any(|r| r.to_string_lossy().eq_ignore_ascii_case(&expanded))
            {
                roots.push(p);
            }
        }
    } else {
        roots.extend(extra_roots.iter().cloned());
    }

    let mut out = Vec::new();
    let mut next_id = 1u64;
    let mut seen = HashSet::new();

    for root in roots {
        if cancel() || !root.is_dir() {
            break;
        }
        let opts = WalkOptions {
            max_entries: Some(4096),
            ..Default::default()
        };
        let res = walk_dir(&root, &opts, cancel);
        for ent in res.entries {
            if cancel() || ent.is_dir {
                continue;
            }
            let path_str = ent.path.to_string_lossy().to_string();
            let norm = path_str.to_lowercase();
            if !seen.insert(norm) || protect_reason(&path_str).is_some() {
                continue;
            }
            let mut item = CleanupItem::new(next_id, CleanupKind::File, path_str);
            next_id += 1;
            item.category = "临时与垃圾文件".into();
            item.certain = true;
            item.checked = true;
            item.source = "junk_cleaner".into();
            item.size_bytes = ent.size;
            out.push(item);
        }
    }
    out
}

fn strip_icon_index(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('"');
    if let Some((path, suffix)) = trimmed.rsplit_once(',') {
        let s = suffix.trim();
        if !s.is_empty()
            && s.strip_prefix('-')
                .unwrap_or(s)
                .chars()
                .all(|c| c.is_ascii_digit())
        {
            return path.trim().trim_matches('"').to_string();
        }
    }
    trimmed.to_string()
}

fn is_under_system_root(path: &str) -> bool {
    let windir = expand_env("%SystemRoot%").to_lowercase();
    let prefix = format!("{}\\", windir.trim_end_matches('\\'));
    path.to_lowercase().starts_with(&prefix)
}

fn is_missing_local_file(raw: &str) -> Option<String> {
    let mut text = raw.trim().trim_matches('"').to_string();
    let lower = text.to_lowercase();
    if let Some(rest) = lower.strip_prefix(r"\??\") {
        // NT device-looking prefix in service ImagePath: `\??\C:\...`.
        text = text[text.len() - rest.len()..].to_string();
    }
    let lower = text.to_lowercase();
    if let Some(rest) = lower
        .strip_prefix(r"\systemroot\")
        .or_else(|| lower.strip_prefix(r"\system32\"))
    {
        let root = expand_env("%SystemRoot%");
        let join = if lower.starts_with(r"\system32\") {
            Path::new(&root)
                .join("System32")
                .join(&text[text.len() - rest.len()..])
        } else {
            Path::new(&root).join(&text[text.len() - rest.len()..])
        };
        text = join.to_string_lossy().to_string();
    } else if let Some(rest) = lower.strip_prefix("system32\\") {
        text = Path::new(&expand_env("%SystemRoot%"))
            .join("System32")
            .join(&text[text.len() - rest.len()..])
            .to_string_lossy()
            .to_string();
    }
    let expanded = expand_env(&text);
    let p = Path::new(&expanded);
    // Only check local drive paths like `C:\...` (skip UNC/network/removable/relative).
    let bytes = expanded.as_bytes();
    if bytes.len() < 4 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' || bytes[2] != b'\\' {
        return None;
    }
    // Skip paths on disconnected/non-existent drive letters (e.g. unplugged USB).
    let drive_root = &expanded[..3];
    if !Path::new(drive_root).exists() {
        return None;
    }
    if p.exists() { None } else { Some(expanded) }
}

/// Scan broken registry references across common Windows orphan locations
/// (Uninstall, Run/RunOnce, SharedDLLs, App Paths, MuiCache, AppCompatFlags,
/// FirewallRules). Strictly read-only; every emitted item goes through backup +
/// user review before deletion.
pub fn scan_registry_issues(cancel: &dyn Fn() -> bool) -> Vec<CleanupItem> {
    scan_registry_issues_filtered(None, cancel)
}

fn scan_registry_issues_filtered(
    filter: Option<&HashSet<RegCategory>>,
    cancel: &dyn Fn() -> bool,
) -> Vec<CleanupItem> {
    let want = |cat: RegCategory| filter.is_none_or(|s| s.contains(&cat));
    let mut out = Vec::new();
    let mut next_id = 1u64;
    let mut seen: HashSet<String> = HashSet::new();

    let mut push_item =
        |kind: CleanupKind, path: String, category: &'static str, data: String, certain: bool| {
            let norm = path.to_lowercase();
            if !seen.insert(norm) {
                return;
            }
            // Skip TrustedInstaller / ACL-locked Windows keys & values at scan time
            // so users never see items that would fail with ERROR_ACCESS_DENIED (5).
            match kind {
                CleanupKind::RegKey | CleanupKind::ContextMenu => {
                    let key_part = path.split('|').next().unwrap_or(&path);
                    let Some((r, sub)) = wa_win::reg::split_full_key(key_part) else {
                        return;
                    };
                    if !wa_win::reg::can_delete_key_tree(r, &sub, RegView::View64) {
                        return;
                    }
                }
                CleanupKind::RegValue | CleanupKind::Startup => {
                    let key_part = path.rsplit_once('|').map(|(k, _)| k).unwrap_or(&path);
                    let Some((r, sub)) = wa_win::reg::split_full_key(key_part) else {
                        return;
                    };
                    if !wa_win::reg::can_write_value(r, &sub, RegView::View64) {
                        return;
                    }
                }
                _ => {}
            }
            let mut item = CleanupItem::new(next_id, kind, path);
            next_id += 1;
            item.category = category.into();
            item.data = data;
            item.certain = certain;
            // Default-select every cleanable item returned by the scan.
            item.checked = true;
            item.source = "registry_cleaner".into();
            out.push(item);
        };

    // 1. Uninstall keys pointing to a missing executable & missing install folder.
    if want(RegCategory::InstalledPrograms) {
        let apps = scan_roots(&default_roots());
        for app in apps {
            if cancel() {
                return out;
            }
            if app.system_component || app.windows_installer {
                continue;
            }
            if protect_registry_reason(&app.reg_key).is_some() {
                continue;
            }
            let exe = executable_from_command(&app.uninstall_string);
            let exe_missing = !exe.is_empty()
                && !exe.to_lowercase().contains("msiexec")
                && !exe.to_lowercase().contains("rundll32")
                && is_missing_local_file(&exe).is_some();
            let dir_missing =
                !app.install_path.is_empty() && !Path::new(&app.install_path).exists();
            if exe_missing && (app.install_path.is_empty() || dir_missing) {
                push_item(
                    CleanupKind::RegKey,
                    app.reg_key,
                    "失效的卸载注册表项",
                    format!("{}（卸载程序缺失：{exe}）", app.name),
                    false,
                );
            }
        }
    }

    // 2. Startup Run / RunOnce / RunServices / Policies entries (HKCU + HKLM 64/32 + HKU\.DEFAULT).
    if want(RegCategory::StartupPrograms) {
        for (root, sub, view) in [
            (
                RegRoot::CurrentUser,
                r"Software\Microsoft\Windows\CurrentVersion\Run",
                RegView::Native,
            ),
            (
                RegRoot::CurrentUser,
                r"Software\Microsoft\Windows\CurrentVersion\RunOnce",
                RegView::Native,
            ),
            (
                RegRoot::LocalMachine,
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
                RegView::View64,
            ),
            (
                RegRoot::LocalMachine,
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
                RegView::View32,
            ),
            (
                RegRoot::LocalMachine,
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce",
                RegView::View64,
            ),
            (
                RegRoot::LocalMachine,
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce",
                RegView::View32,
            ),
            (
                RegRoot::CurrentUser,
                r"Software\Microsoft\Windows\CurrentVersion\RunServices",
                RegView::Native,
            ),
            (
                RegRoot::CurrentUser,
                r"Software\Microsoft\Windows\CurrentVersion\RunServicesOnce",
                RegView::Native,
            ),
            (
                RegRoot::CurrentUser,
                r"Software\Microsoft\Windows\CurrentVersion\RunOnceEx",
                RegView::Native,
            ),
            (
                RegRoot::CurrentUser,
                r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run",
                RegView::Native,
            ),
            (
                RegRoot::LocalMachine,
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunServices",
                RegView::View64,
            ),
            (
                RegRoot::LocalMachine,
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunServices",
                RegView::View32,
            ),
            (
                RegRoot::LocalMachine,
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunServicesOnce",
                RegView::View64,
            ),
            (
                RegRoot::LocalMachine,
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunServicesOnce",
                RegView::View32,
            ),
            (
                RegRoot::LocalMachine,
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnceEx",
                RegView::View64,
            ),
            (
                RegRoot::LocalMachine,
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnceEx",
                RegView::View32,
            ),
            (
                RegRoot::LocalMachine,
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run",
                RegView::View64,
            ),
            (
                RegRoot::LocalMachine,
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run",
                RegView::View32,
            ),
            (
                RegRoot::Users,
                r".DEFAULT\Software\Microsoft\Windows\CurrentVersion\Run",
                RegView::Native,
            ),
            (
                RegRoot::Users,
                r".DEFAULT\Software\Microsoft\Windows\CurrentVersion\RunOnce",
                RegView::Native,
            ),
        ] {
            if cancel() {
                return out;
            }
            if let Ok(key) = RegKey::open_read(root, sub, view)
                && let Ok(vals) = key.enum_values()
            {
                let key_full = if view == RegView::View32 && root == RegRoot::LocalMachine {
                    let wow_sub = sub
                        .strip_prefix(r"SOFTWARE\")
                        .map(|r| format!(r"SOFTWARE\WOW6432Node\{r}"))
                        .unwrap_or_else(|| sub.to_string());
                    full_key_path(root, &wow_sub)
                } else {
                    full_key_path(root, sub)
                };
                for v in vals {
                    if cancel() {
                        return out;
                    }
                    let Some(raw) = v.data.as_str() else {
                        continue;
                    };
                    if raw.trim().is_empty() && !v.name.is_empty() {
                        push_item(
                            CleanupKind::Startup,
                            format!("{key_full}|{}", v.name),
                            "失效的启动项",
                            "空启动项值".to_string(),
                            true,
                        );
                        continue;
                    }
                    let cmd = expand_env(raw);
                    let exe = executable_from_command(&cmd);
                    if let Some(missing) = is_missing_local_file(&exe) {
                        push_item(
                            CleanupKind::Startup,
                            format!("{key_full}|{}", v.name),
                            "失效的启动项",
                            format!("目标缺失：{missing}"),
                            true,
                        );
                    }
                }
            }
        }
    }

    // 3. SharedDLLs pointing to missing files (full scan, no truncation).
    if want(RegCategory::SharedDlls) {
        for view in [RegView::View64, RegView::View32] {
            if cancel() {
                return out;
            }
            let sub = r"SOFTWARE\Microsoft\Windows\CurrentVersion\SharedDLLs";
            if let Ok(key) = RegKey::open_read(RegRoot::LocalMachine, sub, view)
                && let Ok(vals) = key.enum_values()
            {
                let key_full = if view == RegView::View32 {
                    full_key_path(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\SharedDLLs",
                    )
                } else {
                    full_key_path(RegRoot::LocalMachine, sub)
                };
                for v in vals {
                    if cancel() {
                        return out;
                    }
                    if let Some(missing) = is_missing_local_file(&v.name) {
                        push_item(
                            CleanupKind::RegValue,
                            format!("{key_full}|{}", v.name),
                            "失效的共享 DLL 记录",
                            format!("文件不存在：{missing}"),
                            true,
                        );
                    }
                }
            }
        }
    }

    // 4. App Paths subkeys whose default exe no longer exists.
    if want(RegCategory::ApplicationPaths) {
        for (root, sub) in [
            (
                RegRoot::LocalMachine,
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths",
            ),
            (
                RegRoot::CurrentUser,
                r"Software\Microsoft\Windows\CurrentVersion\App Paths",
            ),
            (
                RegRoot::LocalMachine,
                r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\App Paths",
            ),
            (
                RegRoot::CurrentUser,
                r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\App Paths",
            ),
        ] {
            if cancel() {
                return out;
            }
            if let Ok(parent) = RegKey::open_read(root, sub, RegView::Native)
                && let Ok(subkeys) = parent.enum_subkeys()
            {
                for name in subkeys {
                    if cancel() {
                        return out;
                    }
                    let child_sub = format!("{sub}\\{name}");
                    let Ok(child) = RegKey::open_read(root, &child_sub, RegView::Native) else {
                        continue;
                    };
                    let Some(default_val) = child.get_string("") else {
                        continue;
                    };
                    let exe = executable_from_command(&expand_env(&default_val));
                    if let Some(missing) = is_missing_local_file(&exe) {
                        let full = full_key_path(root, &child_sub);
                        if protect_registry_reason(&full).is_none() {
                            push_item(
                                CleanupKind::RegKey,
                                full,
                                "失效的应用路径 (App Paths)",
                                format!("目标不存在：{missing}"),
                                true,
                            );
                        }
                    }
                }
            }
        }
    }

    // 5. Shell MuiCache entries for executables that no longer exist (full scan).
    if want(RegCategory::MuiCache) {
        let sub = r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache";
        if let Ok(key) = RegKey::open_read(RegRoot::CurrentUser, sub, RegView::Native)
            && let Ok(vals) = key.enum_values()
        {
            let key_full = full_key_path(RegRoot::CurrentUser, sub);
            for v in vals {
                if cancel() {
                    return out;
                }
                let exe_part = v
                    .name
                    .strip_suffix(".FriendlyAppName")
                    .or_else(|| v.name.strip_suffix(".ApplicationCompany"));
                let Some(exe_part) = exe_part else {
                    continue;
                };
                if let Some(missing) = is_missing_local_file(exe_part) {
                    push_item(
                        CleanupKind::RegValue,
                        format!("{key_full}|{}", v.name),
                        "失效的 MUI 名称缓存",
                        format!("程序已移除：{missing}"),
                        true,
                    );
                }
            }
        }
    }

    // 6. Compatibility Assistant Store & AppCompatFlags Layers for missing exes (full scan).
    if want(RegCategory::AppCompat) {
        for (root, sub, cat) in [
            (
                RegRoot::CurrentUser,
                r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Compatibility Assistant\Store",
                "失效的兼容性助手记录",
            ),
            (
                RegRoot::CurrentUser,
                r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers",
                "失效的兼容性设置",
            ),
            (
                RegRoot::LocalMachine,
                r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers",
                "失效的兼容性设置",
            ),
        ] {
            if cancel() {
                return out;
            }
            if let Ok(key) = RegKey::open_read(root, sub, RegView::Native)
                && let Ok(vals) = key.enum_values()
            {
                let key_full = full_key_path(root, sub);
                for v in vals {
                    if cancel() {
                        return out;
                    }
                    if let Some(missing) = is_missing_local_file(&v.name) {
                        push_item(
                            CleanupKind::RegValue,
                            format!("{key_full}|{}", v.name),
                            cat,
                            format!("程序已移除：{missing}"),
                            true,
                        );
                    }
                }
            }
        }
    }

    // 7. Windows Firewall rules referencing an uninstalled executable (full scan).
    if want(RegCategory::FirewallRules) {
        let sub = r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules";
        if let Ok(key) = RegKey::open_read(RegRoot::LocalMachine, sub, RegView::Native)
            && let Ok(vals) = key.enum_values()
        {
            let key_full = full_key_path(RegRoot::LocalMachine, sub);
            for v in vals {
                if cancel() {
                    return out;
                }
                let Some(raw) = v.data.as_str() else {
                    continue;
                };
                let app_path = raw.split('|').find_map(|seg| {
                    seg.strip_prefix("App=")
                        .or_else(|| seg.strip_prefix("app="))
                });
                let Some(app_path) = app_path else {
                    continue;
                };
                if app_path.eq_ignore_ascii_case("System") {
                    continue;
                }
                if let Some(missing) = is_missing_local_file(app_path) {
                    push_item(
                        CleanupKind::RegValue,
                        format!("{key_full}|{}", v.name),
                        "失效的防火墙规则",
                        format!("程序已移除：{missing}"),
                        false,
                    );
                }
            }
        }
    }

    // 8. ActiveX/COM: 64-bit & WOW6432Node CLSID, TypeLib, Interface, AppID (matching HiBit).
    if want(RegCategory::ActiveXCom) {
        for clsid_base in ["CLSID", r"WOW6432Node\CLSID"] {
            if cancel() {
                return out;
            }
            if let Ok(clsids) = RegKey::open_read(RegRoot::ClassesRoot, clsid_base, RegView::Native)
                && let Ok(subs) = clsids.enum_subkeys()
            {
                for name in subs {
                    if cancel() {
                        return out;
                    }
                    let sub = format!("{clsid_base}\\{name}");
                    let Ok(key) = RegKey::open_read(RegRoot::ClassesRoot, &sub, RegView::Native)
                    else {
                        continue;
                    };
                    let server = ["InprocServer32", "LocalServer32"].iter().find_map(|srv| {
                        key.open_subkey(srv)
                            .ok()
                            .and_then(|k| k.get_default())
                            .filter(|v| !v.trim().is_empty())
                    });
                    let mut flagged = false;
                    if let Some(server) = server {
                        let exe = executable_from_command(&expand_env(&server));
                        let candidate = if exe.is_empty() {
                            server.trim_matches('"').to_string()
                        } else {
                            exe
                        };
                        if let Some(missing) = is_missing_local_file(&candidate)
                            && !is_under_system_root(&missing)
                        {
                            let full = full_key_path(RegRoot::ClassesRoot, &sub);
                            if protect_registry_reason(&full).is_none() {
                                push_item(
                                    CleanupKind::RegKey,
                                    full,
                                    "ActiveX/COM 组件",
                                    format!("服务器文件不存在：{missing}"),
                                    false,
                                );
                                flagged = true;
                            }
                        }
                    }
                    // Check dangling TypeLib reference on CLSID.
                    if !flagged
                        && let Ok(tl_key) = key.open_subkey("TypeLib")
                        && let Some(tl_guid) = tl_key.get_default()
                    {
                        let tl_guid = tl_guid.trim();
                        if tl_guid.starts_with('{')
                            && tl_guid.ends_with('}')
                            && !wa_win::reg::key_exists(
                                RegRoot::ClassesRoot,
                                &format!("TypeLib\\{tl_guid}"),
                                RegView::Native,
                            )
                        {
                            let full = full_key_path(RegRoot::ClassesRoot, &sub);
                            if protect_registry_reason(&full).is_none() {
                                push_item(
                                    CleanupKind::RegKey,
                                    full,
                                    "ActiveX/COM 组件",
                                    format!("引用的 TypeLib 无效：{tl_guid}"),
                                    false,
                                );
                            }
                        }
                    }
                }
            }
        }

        // 8b. TypeLib entries pointing to missing `.tlb`/`.dll`/`.exe` files.
        if !cancel()
            && let Ok(tlibs) = RegKey::open_read(RegRoot::ClassesRoot, "TypeLib", RegView::Native)
            && let Ok(guids) = tlibs.enum_subkeys()
        {
            for guid in guids {
                if cancel() {
                    return out;
                }
                let Ok(gkey) = tlibs.open_subkey(&guid) else {
                    continue;
                };
                let Ok(vers) = gkey.enum_subkeys() else {
                    continue;
                };
                for ver in vers {
                    let Ok(vkey) = gkey.open_subkey(&ver) else {
                        continue;
                    };
                    let Ok(lcids) = vkey.enum_subkeys() else {
                        continue;
                    };
                    for lcid in lcids {
                        if !lcid.chars().all(|c| c.is_ascii_hexdigit()) {
                            continue;
                        }
                        let Ok(lkey) = vkey.open_subkey(&lcid) else {
                            continue;
                        };
                        for arch in ["win64", "win32"] {
                            if let Ok(akey) = lkey.open_subkey(arch)
                                && let Some(path) = akey.get_default()
                                && let Some(missing) =
                                    is_missing_local_file(&strip_icon_index(&path))
                                && !is_under_system_root(&missing)
                            {
                                let sub = format!("TypeLib\\{guid}\\{ver}");
                                let full = full_key_path(RegRoot::ClassesRoot, &sub);
                                if protect_registry_reason(&full).is_none() {
                                    push_item(
                                        CleanupKind::RegKey,
                                        full,
                                        "ActiveX/COM 组件",
                                        format!("TypeLib 文件不存在：{missing}"),
                                        false,
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }

        // 8c. Interface entries referencing a non-existent ProxyStubClsid32 or TypeLib.
        if !cancel()
            && let Ok(ifaces) =
                RegKey::open_read(RegRoot::ClassesRoot, "Interface", RegView::Native)
            && let Ok(guids) = ifaces.enum_subkeys()
        {
            for guid in guids {
                if cancel() {
                    return out;
                }
                let Ok(ikey) = ifaces.open_subkey(&guid) else {
                    continue;
                };
                let mut bad_ref: Option<String> = None;
                if let Ok(ps) = ikey.open_subkey("ProxyStubClsid32")
                    && let Some(ps_guid) = ps.get_default()
                {
                    let g = ps_guid.trim();
                    if g.starts_with('{')
                        && g.ends_with('}')
                        && !wa_win::reg::key_exists(
                            RegRoot::ClassesRoot,
                            &format!("CLSID\\{g}"),
                            RegView::Native,
                        )
                        && !wa_win::reg::key_exists(
                            RegRoot::ClassesRoot,
                            &format!("WOW6432Node\\CLSID\\{g}"),
                            RegView::Native,
                        )
                    {
                        bad_ref = Some(format!("ProxyStubClsid32 不存在：{g}"));
                    }
                }
                if bad_ref.is_none()
                    && let Ok(tl) = ikey.open_subkey("TypeLib")
                    && let Some(tl_guid) = tl.get_default()
                {
                    let g = tl_guid.trim();
                    if g.starts_with('{')
                        && g.ends_with('}')
                        && !wa_win::reg::key_exists(
                            RegRoot::ClassesRoot,
                            &format!("TypeLib\\{g}"),
                            RegView::Native,
                        )
                    {
                        bad_ref = Some(format!("接口引用的 TypeLib 不存在：{g}"));
                    }
                }
                if let Some(reason) = bad_ref {
                    let sub = format!("Interface\\{guid}");
                    let full = full_key_path(RegRoot::ClassesRoot, &sub);
                    if protect_registry_reason(&full).is_none() {
                        push_item(CleanupKind::RegKey, full, "ActiveX/COM 组件", reason, false);
                    }
                }
            }
        }

        // 8d. AppID entries referencing a removed LocalService.
        if !cancel()
            && let Ok(appids) = RegKey::open_read(RegRoot::ClassesRoot, "AppID", RegView::Native)
            && let Ok(subs) = appids.enum_subkeys()
        {
            for name in subs {
                if cancel() {
                    return out;
                }
                let Ok(akey) = appids.open_subkey(&name) else {
                    continue;
                };
                if let Some(svc) = akey.get_string("LocalService") {
                    let svc = svc.trim();
                    if !svc.is_empty()
                        && !wa_win::reg::key_exists(
                            RegRoot::LocalMachine,
                            &format!(r"SYSTEM\CurrentControlSet\Services\{svc}"),
                            RegView::Native,
                        )
                    {
                        let sub = format!("AppID\\{name}");
                        let full = full_key_path(RegRoot::ClassesRoot, &sub);
                        if protect_registry_reason(&full).is_none() {
                            push_item(
                                CleanupKind::RegKey,
                                full,
                                "ActiveX/COM 组件",
                                format!("AppID 关联服务不存在：{svc}"),
                                false,
                            );
                        }
                    }
                }
            }
        }
    }

    // 9. File Types: `.ext` missing ProgID + ProgID missing shell command or DefaultIcon (full scan).
    if want(RegCategory::FileTypes)
        && !cancel()
        && let Ok(classes) = RegKey::open_read(RegRoot::ClassesRoot, "", RegView::Native)
        && let Ok(subs) = classes.enum_subkeys()
    {
        for entry in subs {
            if cancel() {
                return out;
            }
            if entry.starts_with('.') {
                let Ok(key) = RegKey::open_read(RegRoot::ClassesRoot, &entry, RegView::Native)
                else {
                    continue;
                };
                let Some(progid) = key.get_default() else {
                    continue;
                };
                let progid = progid.trim().trim_matches('"');
                if progid.is_empty() || progid.starts_with('.') || progid.contains('\\') {
                    continue;
                }
                if !wa_win::reg::key_exists(RegRoot::ClassesRoot, progid, RegView::Native) {
                    let full = full_key_path(RegRoot::ClassesRoot, &entry);
                    if protect_registry_reason(&full).is_none() {
                        push_item(
                            CleanupKind::RegValue,
                            format!("{full}|"),
                            "文件类型",
                            format!("默认 ProgID 不存在：{progid}"),
                            true,
                        );
                    }
                }
            } else {
                let lower = entry.to_lowercase();
                if matches!(
                    lower.as_str(),
                    "*" | "allfilesystemobjects"
                        | "appid"
                        | "clsid"
                        | "component categories"
                        | "directory"
                        | "directshow"
                        | "drive"
                        | "folder"
                        | "interface"
                        | "media type"
                        | "mime"
                        | "systemfileassociations"
                        | "typelib"
                        | "wow6432node"
                ) {
                    continue;
                }
                let Ok(pkey) = RegKey::open_read(RegRoot::ClassesRoot, &entry, RegView::Native)
                else {
                    continue;
                };
                // Check `DefaultIcon` missing local file.
                if let Ok(icon_key) = pkey.open_subkey("DefaultIcon")
                    && let Some(raw_icon) = icon_key.get_default()
                {
                    let icon_path = strip_icon_index(&expand_env(&raw_icon));
                    if let Some(missing) = is_missing_local_file(&icon_path)
                        && !is_under_system_root(&missing)
                    {
                        let full =
                            full_key_path(RegRoot::ClassesRoot, &format!("{entry}\\DefaultIcon"));
                        if protect_registry_reason(&full).is_none() {
                            push_item(
                                CleanupKind::RegKey,
                                full,
                                "文件类型",
                                format!("文件类型图标缺失：{missing}"),
                                true,
                            );
                        }
                    }
                }
                // Check `shell\<verb>\command` missing local executable.
                if let Ok(shell_key) = pkey.open_subkey("shell")
                    && let Ok(verbs) = shell_key.enum_subkeys()
                {
                    for verb in verbs {
                        if let Ok(vkey) = shell_key.open_subkey(&verb)
                            && let Ok(ckey) = vkey.open_subkey("command")
                            && let Some(raw_cmd) = ckey.get_default()
                        {
                            let exe = executable_from_command(&expand_env(&raw_cmd));
                            if !exe.is_empty()
                                && let Some(missing) = is_missing_local_file(&exe)
                                && !is_under_system_root(&missing)
                            {
                                let full = full_key_path(
                                    RegRoot::ClassesRoot,
                                    &format!("{entry}\\shell\\{verb}"),
                                );
                                if protect_registry_reason(&full).is_none() {
                                    push_item(
                                        CleanupKind::RegKey,
                                        full,
                                        "文件类型",
                                        format!("关联打开程序缺失：{missing}"),
                                        true,
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 10. Installed Help registrations (64/32-bit) with missing CHM/HLP files (full scan).
    if want(RegCategory::HelpFiles) {
        for (view, sub) in [
            (RegView::View64, r"SOFTWARE\Microsoft\Windows\Help"),
            (RegView::View64, r"SOFTWARE\Microsoft\Windows\HTML Help"),
            (RegView::View32, r"SOFTWARE\Microsoft\Windows\Help"),
            (RegView::View32, r"SOFTWARE\Microsoft\Windows\HTML Help"),
        ] {
            if cancel() {
                return out;
            }
            let Ok(key) = RegKey::open_read(RegRoot::LocalMachine, sub, view) else {
                continue;
            };
            let Ok(values) = key.enum_values() else {
                continue;
            };
            let full = if view == RegView::View32 {
                full_key_path(
                    RegRoot::LocalMachine,
                    &sub.replacen(r"SOFTWARE\", r"SOFTWARE\WOW6432Node\", 1),
                )
            } else {
                full_key_path(RegRoot::LocalMachine, sub)
            };
            for value in values {
                if cancel() {
                    return out;
                }
                let Some(name) = value.data.as_str() else {
                    continue;
                };
                let raw = name.trim().trim_matches('"');
                if raw.is_empty() {
                    continue;
                }
                let candidate = if raw.contains(':') || raw.contains('\\') || raw.contains('/') {
                    raw.to_string()
                } else {
                    format!(r"%SystemRoot%\Help\{raw}")
                };
                if let Some(missing) = is_missing_local_file(&candidate) {
                    push_item(
                        CleanupKind::RegValue,
                        format!("{full}|{}", value.name),
                        "帮助文件",
                        format!("帮助文件不存在：{missing}"),
                        true,
                    );
                }
            }
        }
    }

    // 11. Fonts registered in HKLM (64/32-bit) whose font file is gone (full scan).
    if want(RegCategory::Fonts) {
        for view in [RegView::View64, RegView::View32] {
            if cancel() {
                return out;
            }
            let sub = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts";
            let Ok(key) = RegKey::open_read(RegRoot::LocalMachine, sub, view) else {
                continue;
            };
            let Ok(values) = key.enum_values() else {
                continue;
            };
            let full = if view == RegView::View32 {
                full_key_path(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\WOW6432Node\Microsoft\Windows NT\CurrentVersion\Fonts",
                )
            } else {
                full_key_path(RegRoot::LocalMachine, sub)
            };
            for value in values {
                if cancel() {
                    return out;
                }
                let Some(data) = value.data.as_str() else {
                    continue;
                };
                let raw = data.trim().trim_matches('"');
                if raw.is_empty() {
                    continue;
                }
                let candidate = if raw.contains(':') || raw.contains('\\') || raw.contains('/') {
                    raw.to_string()
                } else {
                    format!(r"%SystemRoot%\Fonts\{raw}")
                };
                if let Some(missing) = is_missing_local_file(&candidate) {
                    push_item(
                        CleanupKind::RegValue,
                        format!("{full}|{}", value.name),
                        "字体",
                        format!("字体文件不存在：{missing}"),
                        true,
                    );
                }
            }
        }
    }

    // 12. MRU/history values: privacy candidates, never auto-selected (full scan).
    if want(RegCategory::HistoryList) && !cancel() {
        let bases = [
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\ComDlg32\OpenSavePidlMRU",
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\ComDlg32\LastUsedPidlMRU",
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\RecentDocs",
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\WordWheelQuery",
        ];
        for base in bases {
            if cancel() {
                return out;
            }
            let Ok(parent) = RegKey::open_read(RegRoot::CurrentUser, base, RegView::Native) else {
                continue;
            };
            let mut paths = vec![base.to_string()];
            if let Ok(subs) = parent.enum_subkeys() {
                for s in subs {
                    paths.push(format!("{base}\\{s}"));
                }
            }
            for path in paths {
                if cancel() {
                    return out;
                }
                let Ok(key) = RegKey::open_read(RegRoot::CurrentUser, &path, RegView::Native)
                else {
                    continue;
                };
                let Ok(values) = key.enum_values() else {
                    continue;
                };
                let full = full_key_path(RegRoot::CurrentUser, &path);
                for value in values {
                    if value.name.eq_ignore_ascii_case("MRUListEx") || value.name.is_empty() {
                        continue;
                    }
                    push_item(
                        CleanupKind::RegValue,
                        format!("{full}|{}", value.name),
                        "历史记录",
                        format!("MRU 历史记录（可选隐私清理，共 {}）", value.data.display()),
                        false,
                    );
                }
            }
        }
    }

    // 13. Sound scheme references under HKCU\AppEvents\Schemes\Apps pointing to missing `.wav` files.
    if want(RegCategory::SoundsAppevents) && !cancel() {
        let base = r"AppEvents\Schemes\Apps";
        let mut stack: Vec<(String, usize)> = vec![(base.to_string(), 0)];
        let mut refs: Vec<(String, String)> = Vec::new();
        while let Some((path, depth)) = stack.pop() {
            if cancel() {
                return out;
            }
            let Ok(key) = RegKey::open_read(RegRoot::CurrentUser, &path, RegView::Native) else {
                continue;
            };
            let lower = path.to_lowercase();
            if (lower.ends_with("\\.current") || lower.ends_with("\\.default"))
                && let Some(sound) = key.get_default()
            {
                let raw = sound.trim().trim_matches('"');
                if !raw.is_empty() {
                    let candidate = if raw.contains(':') || raw.contains('\\') || raw.contains('/')
                    {
                        raw.to_string()
                    } else {
                        format!(r"%SystemRoot%\Media\{raw}")
                    };
                    if let Some(missing) = is_missing_local_file(&candidate) {
                        refs.push((full_key_path(RegRoot::CurrentUser, &path), missing));
                    }
                }
            }
            if depth < 5
                && let Ok(subs) = key.enum_subkeys()
            {
                for sub in subs {
                    stack.push((format!("{path}\\{sub}"), depth + 1));
                }
            }
        }
        for (full, missing) in refs {
            push_item(
                CleanupKind::RegValue,
                format!("{full}|"),
                "声音和事件",
                format!("声音文件不存在：{missing}"),
                false,
            );
        }
    }

    // 14. Services/drivers ImagePath and svchost ServiceDll pointing to missing files.
    if want(RegCategory::WindowsServices) && !cancel() {
        let base = r"SYSTEM\CurrentControlSet\Services";
        if let Ok(key) = RegKey::open_read(RegRoot::LocalMachine, base, RegView::Native)
            && let Ok(subs) = key.enum_subkeys()
        {
            for name in subs {
                if cancel() {
                    return out;
                }
                let sub = format!("{base}\\{name}");
                let full = full_key_path(RegRoot::LocalMachine, &sub);
                if let Ok(svc) = key.open_subkey(&name) {
                    let image = svc.get_string("ImagePath").unwrap_or_default();
                    if !image.trim().is_empty() {
                        let expanded = expand_env(&image);
                        let exe = executable_from_command(&expanded);
                        let candidate = if exe.is_empty() {
                            expanded
                                .split_whitespace()
                                .next()
                                .unwrap_or("")
                                .trim_matches('"')
                                .to_string()
                        } else {
                            exe
                        };
                        if let Some(missing) = is_missing_local_file(&candidate) {
                            push_item(
                                CleanupKind::RegKey,
                                full.clone(),
                                "Windows 服务",
                                format!("ImagePath={image}；文件不存在：{missing}"),
                                false,
                            );
                        }
                    }
                    if let Ok(params) = svc.open_subkey("Parameters") {
                        let dll = params.get_string("ServiceDll").unwrap_or_default();
                        if !dll.trim().is_empty()
                            && let Some(missing) = is_missing_local_file(&expand_env(&dll))
                        {
                            push_item(
                                CleanupKind::RegValue,
                                format!("{full}\\Parameters|ServiceDll"),
                                "Windows 服务",
                                format!("ServiceDll={dll}；文件不存在：{missing}"),
                                false,
                            );
                        }
                    }
                }
            }
        }
    }

    // 15. Shell verbs and context-menu handlers whose command/DLL is gone.
    if want(RegCategory::ContextMenu) && !cancel() {
        let classes_roots = [
            (RegRoot::CurrentUser, r"Software\Classes"),
            (RegRoot::LocalMachine, r"SOFTWARE\Classes"),
        ];
        let cm_paths = [
            r"*\shell",
            r"*\shellex\ContextMenuHandlers",
            r"*\shellex\DragDropHandlers",
            r"AllFilesystemObjects\shell",
            r"AllFilesystemObjects\shellex\ContextMenuHandlers",
            r"Directory\shell",
            r"Directory\shellex\ContextMenuHandlers",
            r"Directory\Background\shell",
            r"Folder\shell",
            r"Folder\shellex\ContextMenuHandlers",
            r"Drive\shell",
            r"Drive\shellex\ContextMenuHandlers",
            r"exefile\shell",
            r"lnkfile\shellex\ContextMenuHandlers",
        ];
        for (root, base) in classes_roots {
            for cm in cm_paths {
                if cancel() {
                    return out;
                }
                let path = format!("{base}\\{cm}");
                let Ok(key) = RegKey::open_read(root, &path, RegView::Native) else {
                    continue;
                };
                let Ok(subs) = key.enum_subkeys() else {
                    continue;
                };
                let is_handler = cm.contains("shellex");
                for sub in subs {
                    let full = format!("{}\\{sub}", full_key_path(root, &path));
                    let Ok(item_key) = key.open_subkey(&sub) else {
                        continue;
                    };
                    if is_handler {
                        let Some(raw_clsid) = item_key.get_default() else {
                            continue;
                        };
                        let clsid = raw_clsid
                            .trim()
                            .trim_matches('"')
                            .trim_matches('{')
                            .trim_matches('}');
                        if clsid.is_empty() {
                            continue;
                        }
                        let mut missing_dll = false;
                        for srv in ["InprocServer32", "LocalServer32"] {
                            if let Ok(k) = RegKey::open_read(
                                RegRoot::ClassesRoot,
                                &format!("CLSID\\{{{clsid}}}\\{srv}"),
                                RegView::Native,
                            ) && let Some(default) = k.get_default()
                            {
                                let exe = executable_from_command(&expand_env(&default));
                                let cand = if exe.is_empty() {
                                    default.trim_matches('"').to_string()
                                } else {
                                    exe
                                };
                                if is_missing_local_file(&cand).is_some() {
                                    missing_dll = true;
                                }
                            }
                        }
                        if missing_dll && protect_registry_reason(&full).is_none() {
                            push_item(
                                CleanupKind::RegKey,
                                full,
                                "右键菜单",
                                format!("处理器 DLL 不存在：CLSID {{{clsid}}}"),
                                false,
                            );
                        }
                    } else if let Ok(cmd_key) = item_key.open_subkey("command")
                        && let Some(cmd) = cmd_key.get_default()
                    {
                        let expanded = expand_env(&cmd);
                        let exe = executable_from_command(&expanded);
                        let cand = if exe.is_empty() {
                            expanded.split_whitespace().next().unwrap_or("").to_string()
                        } else {
                            exe
                        };
                        if let Some(missing) = is_missing_local_file(&cand)
                            && protect_registry_reason(&full).is_none()
                        {
                            push_item(
                                CleanupKind::RegKey,
                                full,
                                "右键菜单",
                                format!("命令文件不存在：{missing}"),
                                false,
                            );
                        }
                    }
                }
            }
        }
    }

    // 16. Image File Execution Options Debugger values pointing at missing exes.
    if want(RegCategory::ImageFileExecution) {
        for view in [RegView::View64, RegView::View32] {
            if cancel() {
                return out;
            }
            let sub = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options";
            if let Ok(parent) = RegKey::open_read(RegRoot::LocalMachine, sub, view)
                && let Ok(subs) = parent.enum_subkeys()
            {
                for name in subs {
                    if cancel() {
                        return out;
                    }
                    let path = format!("{sub}\\{name}");
                    let Ok(key) = parent.open_subkey(&name) else {
                        continue;
                    };
                    let Some(debugger) = key.get_string("Debugger") else {
                        continue;
                    };
                    let exe = executable_from_command(&expand_env(&debugger));
                    let cand = if exe.is_empty() {
                        debugger
                            .split_whitespace()
                            .next()
                            .unwrap_or("")
                            .trim_matches('"')
                            .to_string()
                    } else {
                        exe
                    };
                    if let Some(missing) = is_missing_local_file(&cand) {
                        let full = if view == RegView::View32 {
                            full_key_path(
                                RegRoot::LocalMachine,
                                &path.replacen(r"SOFTWARE\", r"SOFTWARE\WOW6432Node\", 1),
                            )
                        } else {
                            full_key_path(RegRoot::LocalMachine, &path)
                        };
                        push_item(
                            CleanupKind::RegValue,
                            format!("{full}|Debugger"),
                            "映像劫持项",
                            format!("Debugger 不存在：{missing}"),
                            true,
                        );
                    }
                }
            }
        }
    }

    // 17. Empty unused software keys under HKCU\Software (HiBit EmptyRegkey).
    if want(RegCategory::InstalledPrograms)
        && !cancel()
        && let Ok(sw) = RegKey::open_read(RegRoot::CurrentUser, "Software", RegView::Native)
        && let Ok(vendors) = sw.enum_subkeys()
    {
        for vendor in vendors {
            if cancel() {
                return out;
            }
            let lower = vendor.to_lowercase();
            if matches!(
                lower.as_str(),
                "microsoft"
                    | "classes"
                    | "policies"
                    | "registeredapplications"
                    | "clients"
                    | "wow6432node"
                    | "odbc"
                    | "windows"
            ) {
                continue;
            }
            let Ok(vkey) = sw.open_subkey(&vendor) else {
                continue;
            };
            let subs = vkey.enum_subkeys().unwrap_or_default();
            let vals = vkey.enum_values().unwrap_or_default();
            if subs.is_empty() && vals.is_empty() {
                let full = full_key_path(RegRoot::CurrentUser, &format!("Software\\{vendor}"));
                if protect_registry_reason(&full).is_none() {
                    push_item(
                        CleanupKind::RegKey,
                        full,
                        "已安装程序",
                        "空注册表项（无键值与子项）".to_string(),
                        false,
                    );
                }
            }
        }
    }

    out
}

/// Export installed program list to a UTF-8 BOM CSV file under `reports_dir`.
pub fn export_apps_csv(
    reports_dir: &Path,
    apps: &[InstalledApp],
    now: i64,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(reports_dir).map_err(|e| format!("创建导出目录失败：{e}"))?;
    let path = reports_dir.join(format!("InstalledPrograms_{now}.csv"));
    let mut csv = String::from("\u{FEFF}名称,发布者,版本,安装日期,大小,类型,安装目录,注册表项\r\n");
    let esc = |s: &str| {
        if s.contains([',', '"', '\r', '\n']) {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s.to_string()
        }
    };
    for a in apps {
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{}\r\n",
            esc(&a.name),
            esc(&a.publisher),
            esc(&a.version),
            esc(&a.install_date_text()),
            esc(&a.display_size()),
            esc(a.type_label()),
            esc(&a.install_path),
            esc(&a.reg_key),
        ));
    }
    std::fs::write(&path, csv.as_bytes()).map_err(|e| format!("写入 CSV 失败：{e}"))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn junk_has_32_unique_icon_categories_and_expected_defaults() {
        assert_eq!(JunkCategory::WINDOWS.len(), 17);
        assert_eq!(JunkCategory::BROWSERS.len(), 15);
        let mut labels = std::collections::HashSet::new();
        for cat in JunkCategory::WINDOWS
            .iter()
            .chain(JunkCategory::BROWSERS.iter())
        {
            assert!(labels.insert(cat.label_zh()), "duplicate label {:?}", cat);
            assert!(!cat.label_en().is_empty());
        }
        assert!(!JunkCategory::RecycleBin.default_checked());
        assert!(!JunkCategory::ObsoleteInstaller.default_checked());
        assert!(JunkCategory::TempFiles.default_checked());
        assert!(!JunkCategory::ChromeCache.default_checked());
        assert!(!JunkCategory::EdgeCache.default_checked());
        assert!(!JunkCategory::FirefoxCache.default_checked());
        assert!(!JunkCategory::IeCache.default_checked());
        assert_eq!(JunkCategory::TempFiles.min_age_hours(), 0);
        assert_eq!(JunkCategory::OldPrefetch.min_age_hours(), 0);
        assert_eq!(JunkCategory::MemoryDumps.min_age_hours(), 0);
        assert_eq!(JunkCategory::ObsoleteInstaller.min_age_hours(), 0);
        assert_eq!(
            strip_icon_index(r#""C:\Program Files\App\app.exe",-101"#),
            r"C:\Program Files\App\app.exe"
        );
        assert_eq!(strip_icon_index(r"C:\App\icon.ico,0"), r"C:\App\icon.ico");
        assert_eq!(RegCategory::ALL.len(), 16);
        assert!(!RegCategory::ActiveXCom.default_checked());
        assert!(!RegCategory::WindowsServices.default_checked());
    }

    #[test]
    fn browser_categories_have_real_exe_icon_candidates() {
        for cat in JunkCategory::BROWSERS
            .iter()
            .copied()
            .chain([JunkCategory::IeCache, JunkCategory::LegacyEdgeCache])
        {
            let tails = browser_exe_tails(cat);
            assert!(!tails.is_empty(), "no exe candidates for {:?}", cat);
            assert!(tails.iter().all(|(_, t)| t.ends_with(".exe")));
        }
        assert!(browser_exe_tails(JunkCategory::TempFiles).is_empty());
    }

    #[test]
    fn junk_file_scanner_and_csv_work_on_temp_fixture() {
        let root = std::env::temp_dir().join(format!("wa-cleaners-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let files = root.join("junk_sub");
        std::fs::create_dir_all(&files).unwrap();
        std::fs::write(files.join("a.tmp"), b"hello junk").unwrap();

        let junk = scan_junk_files(std::slice::from_ref(&files), &|| false);
        assert_eq!(junk.len(), 1);
        assert_eq!(junk[0].size_bytes, 10);

        let csv_path = export_apps_csv(
            &root,
            &[InstalledApp {
                name: "Demo, \"App\"".into(),
                version: "1.0".into(),
                ..Default::default()
            }],
            12345,
        )
        .unwrap();
        let text = std::fs::read_to_string(&csv_path).unwrap();
        assert!(text.contains("\"Demo, \"\"App\"\"\""));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    #[ignore = "read-only live registry performance/diagnostic"]
    fn live_registry_scan_all_categories_is_read_only_smoke() {
        let started = std::time::Instant::now();
        let items = scan_registry_categories(&RegCategory::ALL, &|| false);
        let mut counts = std::collections::HashMap::new();
        for item in &items {
            *counts.entry(item.category.clone()).or_insert(0usize) += 1;
        }
        println!(
            "live registry read-only scan: {} candidates in {:?}: {:?}",
            items.len(),
            started.elapsed(),
            counts
        );
        // Must never include protected hive/container roots.
        for item in &items {
            let key = item.path.split('|').next().unwrap_or("");
            assert!(
                protect_registry_reason(key).is_none()
                    || key.to_ascii_lowercase().contains("\\clsid\\")
                    || item.kind == CleanupKind::RegValue,
                "unexpected protected key candidate: {key}"
            );
        }
    }
}

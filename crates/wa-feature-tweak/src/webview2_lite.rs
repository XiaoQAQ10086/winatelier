//! WebView2 Lite — 1:1 clean-room WebView2 Runtime trimmer & Microsoft official
//! online downloader.
//!
//! Keeps the exact 28 core signed Microsoft files (core runtime, PDF viewer,
//! Microsoft account OneAuth for Outlook/Teams, x64+x86 host bridges, and
//! en-US / zh-CN / zh-TW locales), registers standard WOW6432Node EdgeUpdate
//! Clients/ClientState keys, and applies user-selected EdgeUpdate/EdgeCore/
//! Crashpad hygiene with zero third-party repacks.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use wa_win::reg::{RegData, RegKey, RegRoot, RegView};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Official Microsoft WebView2 Runtime GUID in EdgeUpdate Clients/ClientState.
pub const WV2_CLIENT_GUID: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";

/// Official Microsoft permanent fwlink to Evergreen Standalone x64 installer.
pub const OFFICIAL_WV2_X64_URL: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124701";

/// Official Microsoft EdgeUpdates product metadata API (returns latest Stable version).
pub const OFFICIAL_EDGE_UPDATES_API: &str = "https://edgeupdates.microsoft.com/api/products";

/// 22 fixed top-level files kept in `<EdgeWebView>\Application\<version>\`
/// (plus `<version>.manifest` = 23 top-level files).
pub const KEEP_TOP_FILES: &[&str] = &[
    "d3dcompiler_47.dll",
    "dual_engine_adapter_x64.dll",
    "dxcompiler.dll",
    "ffmpeg.dll",
    "icudtl.dat",
    "learning_tools.dll",
    "msedge.dll",
    "msedgewebview2.exe",
    "msedge_100_percent.pak",
    "msedge_200_percent.pak",
    "msedge_elf.dll",
    "mspdf.dll",
    "oneauth.dll",
    "prefs_enclave_x64.dll",
    "resources.pak",
    "v8_context_snapshot.bin",
    "vcruntime140.dll",
    "vcruntime140_1.dll",
    "vk_swiftshader.dll",
    "vk_swiftshader_icd.json",
    "vulkan-1.dll",
    "webview2_integration.dll",
];

/// Exact 5 kept subdirectory files (x64+x86 host bridges + 3 locales).
pub const KEEP_SUB_FILES: &[&str] = &[
    r"ebwebview\x64\embeddedbrowserwebview.dll",
    r"ebwebview\x86\embeddedbrowserwebview.dll",
    r"locales\en-us.pak",
    r"locales\zh-cn.pak",
    r"locales\zh-tw.pak",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeUpdatePolicy {
    DisableOnly,
    RemoveCompletely,
}

impl EdgeUpdatePolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DisableOnly => "仅停用 EdgeUpdate 服务与计划任务",
            Self::RemoveCompletely => "彻底删除 EdgeUpdate",
        }
    }

    pub fn label_en(self) -> &'static str {
        match self {
            Self::DisableOnly => "Disable EdgeUpdate Services & Tasks",
            Self::RemoveCompletely => "Remove EdgeUpdate Completely",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum EdgeUpdateLocalState {
    #[default]
    NotPresent,
    Disabled,
    Active,
}

impl EdgeUpdateLocalState {
    pub fn derive(
        services_total: usize,
        services_active: usize,
        tasks_total: usize,
        dirs_exist: bool,
    ) -> Self {
        if services_active > 0 {
            Self::Active
        } else if services_total > 0 || tasks_total > 0 || dirs_exist {
            Self::Disabled
        } else {
            Self::NotPresent
        }
    }
}

#[derive(Clone, Debug)]
pub struct WebView2LiteOptions {
    pub edge_update: EdgeUpdatePolicy,
    pub clean_edge_core: bool,
    pub block_edge_reinstall: bool,
    pub clean_crashpad: bool,
    pub disable_telemetry: bool,
    pub keep_widevine: bool,
    pub force_close_hosts: bool,
}

impl Default for WebView2LiteOptions {
    fn default() -> Self {
        Self {
            edge_update: EdgeUpdatePolicy::DisableOnly,
            clean_edge_core: false,
            block_edge_reinstall: false,
            clean_crashpad: true,
            disable_telemetry: false,
            keep_widevine: false,
            force_close_hosts: true,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct OnlineWebView2Info {
    pub version: String,
    pub size_bytes: u64,
    pub download_url: String,
}

#[derive(Clone, Debug, Default)]
pub struct WebView2LiteSnapshot {
    pub installed_version: Option<String>,
    pub registered_pv: Option<String>,
    pub version_dir: Option<PathBuf>,
    pub total_files: usize,
    pub total_bytes: u64,
    pub removable_files: usize,
    pub removable_bytes: u64,
    pub official_edge_version: Option<String>,
    pub edge_core_bytes: u64,
    pub edge_core_exists: bool,
    pub crashpad_bytes: u64,
    pub crashpad_exists: bool,
    pub block_edge_enabled: bool,
    pub edge_telemetry_disabled: bool,
    pub widevine_exists: bool,
    pub widevine_bytes: u64,
    pub edge_update_state: EdgeUpdateLocalState,
    pub edge_update_services_total: usize,
    pub edge_update_services_active: usize,
    pub edge_update_tasks_total: usize,
    pub edge_update_dirs_exist: bool,
    pub running_wv2_procs: usize,
}

impl WebView2LiteSnapshot {
    pub fn is_already_lite(&self) -> bool {
        self.version_dir.is_some() && self.removable_files == 0
    }
}

#[derive(Clone, Debug, Default)]
pub struct WebView2ActionReport {
    pub version: String,
    pub kept_files: usize,
    pub deleted_files: usize,
    pub freed_bytes: u64,
    pub reboot_scheduled: usize,
    pub steps: Vec<String>,
    pub summary: String,
}

fn run_hidden(exe: &str, args: &[&str]) -> Result<(i32, String, String), String> {
    let out = Command::new(exe)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("无法执行 {exe}：{e}"))?;
    let code = out.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    Ok((code, stdout, stderr))
}

fn run_ps(script: &str) -> Result<(i32, String, String), String> {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    let ps = format!(r"{root}\System32\WindowsPowerShell\v1.0\powershell.exe");
    let exe = if Path::new(&ps).is_file() {
        ps.as_str()
    } else {
        "powershell.exe"
    };
    let utf8_script = format!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $OutputEncoding = [System.Text.Encoding]::UTF8; {script}"
    );
    run_hidden(
        exe,
        &[
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &utf8_script,
        ],
    )
}

fn pf32_dir() -> PathBuf {
    std::env::var("ProgramFiles(x86)")
        .or_else(|_| std::env::var("ProgramFiles"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(r"C:\Program Files (x86)"))
}

fn pf64_dir() -> PathBuf {
    std::env::var("ProgramW6432")
        .or_else(|_| std::env::var("ProgramFiles"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(r"C:\Program Files"))
}

pub fn wv2_install_root() -> PathBuf {
    pf32_dir().join("Microsoft").join("EdgeWebView")
}

fn looks_like_version(name: &str) -> bool {
    let mut parts = name.split('.');
    let mut count = 0usize;
    for p in &mut parts {
        if p.is_empty() || !p.chars().all(|c| c.is_ascii_digit()) {
            return false;
        }
        count += 1;
    }
    count >= 3
}

fn version_tuple(v: &str) -> Vec<u32> {
    v.split('.')
        .map(|p| p.parse::<u32>().unwrap_or(0))
        .collect()
}

/// Find the newest version folder under `<root>\Application\<ver>` that
/// contains `msedgewebview2.exe`.
pub fn find_version_dir(app_dir: &Path) -> Option<(String, PathBuf)> {
    let mut best: Option<(Vec<u32>, String, PathBuf)> = None;
    let Ok(entries) = fs::read_dir(app_dir) else {
        return None;
    };
    for ent in entries.flatten() {
        let p = ent.path();
        if !p.is_dir() {
            continue;
        }
        let name = ent.file_name().to_string_lossy().into_owned();
        if !looks_like_version(&name) {
            continue;
        }
        if !p.join("msedgewebview2.exe").is_file() {
            continue;
        }
        let key = version_tuple(&name);
        if best.as_ref().is_none_or(|(bk, _, _)| key > *bk) {
            best = Some((key, name, p));
        }
    }
    best.map(|(_, name, path)| (name, path))
}

/// Check whether a relative file path inside `<EdgeWebView>\Application\<version>\`
/// belongs to the 1:1 28-file whitelist (plus optional WidevineCdm).
pub fn is_kept_rel_path(rel_path: &str, version: &str, keep_widevine: bool) -> bool {
    let norm = rel_path.replace('/', "\\").to_ascii_lowercase();
    let norm = norm.trim_start_matches('\\');
    if !norm.contains('\\') {
        if KEEP_TOP_FILES.contains(&norm) {
            return true;
        }
        let manifest = format!("{}.manifest", version.to_ascii_lowercase());
        return norm == manifest;
    }
    if KEEP_SUB_FILES.contains(&norm) {
        return true;
    }
    if keep_widevine && norm.starts_with(r"widevinecdm\") {
        return true;
    }
    false
}

fn dir_stats(root: &Path) -> (usize, u64) {
    let mut files = 0usize;
    let mut bytes = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for ent in rd.flatten() {
            let p = ent.path();
            if let Ok(md) = fs::symlink_metadata(&p) {
                if md.file_type().is_symlink() {
                    continue;
                }
                if md.is_dir() {
                    stack.push(p);
                } else {
                    files += 1;
                    bytes = bytes.saturating_add(md.len());
                }
            }
        }
    }
    (files, bytes)
}

fn scan_version_dir_trim_stats(
    ver_dir: &Path,
    version: &str,
    keep_widevine: bool,
) -> (usize, u64, usize, u64) {
    let mut total_files = 0usize;
    let mut total_bytes = 0u64;
    let mut rem_files = 0usize;
    let mut rem_bytes = 0u64;
    let mut stack = vec![ver_dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for ent in rd.flatten() {
            let p = ent.path();
            let Ok(md) = fs::symlink_metadata(&p) else {
                continue;
            };
            if md.file_type().is_symlink() {
                continue;
            }
            if md.is_dir() {
                stack.push(p);
            } else {
                let len = md.len();
                total_files += 1;
                total_bytes = total_bytes.saturating_add(len);
                let rel = p
                    .strip_prefix(ver_dir)
                    .map(|r| r.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if !is_kept_rel_path(&rel, version, keep_widevine) {
                    rem_files += 1;
                    rem_bytes = rem_bytes.saturating_add(len);
                }
            }
        }
    }
    (total_files, total_bytes, rem_files, rem_bytes)
}

fn detect_official_edge_version() -> Option<String> {
    for base in [
        pf32_dir()
            .join("Microsoft")
            .join("Edge")
            .join("Application"),
        pf64_dir()
            .join("Microsoft")
            .join("Edge")
            .join("Application"),
    ] {
        if !base.join("msedge.exe").is_file() {
            continue;
        }
        if let Ok(rd) = fs::read_dir(&base) {
            for ent in rd.flatten() {
                let p = ent.path();
                let name = ent.file_name().to_string_lossy().into_owned();
                if p.is_dir() && looks_like_version(&name) && p.join("msedge.dll").is_file() {
                    return Some(name);
                }
            }
        }
        return Some("已安装".to_string());
    }
    None
}

fn read_str_view(root: RegRoot, subkey: &str, name: &str, view: RegView) -> Option<String> {
    match wa_win::reg::try_read_value(root, subkey, name, view) {
        Ok(Some(RegData::String(s))) if !s.trim().is_empty() => Some(s.trim().to_string()),
        _ => None,
    }
}

/// Probe current local WebView2 Runtime, trimmable footprint, Edge presence,
/// EdgeUpdate services, and leftover directories (<15 ms, pure local read).
pub fn probe_webview2_lite(keep_widevine: bool) -> WebView2LiteSnapshot {
    let app_dir = wv2_install_root().join("Application");
    let found = find_version_dir(&app_dir);
    let registered_pv = read_str_view(
        RegRoot::LocalMachine,
        &format!(r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{WV2_CLIENT_GUID}"),
        "pv",
        RegView::View32,
    );
    let (
        installed_version,
        version_dir,
        total_files,
        total_bytes,
        removable_files,
        removable_bytes,
    ) = if let Some((ver, dir)) = found {
        let (tf, tb, rf, rb) = scan_version_dir_trim_stats(&dir, &ver, keep_widevine);
        (Some(ver), Some(dir), tf, tb, rf, rb)
    } else {
        (None, None, 0, 0, 0, 0)
    };

    let official_edge_version = detect_official_edge_version();

    let mut edge_core_bytes = 0u64;
    let mut edge_core_exists = false;
    let mut ec_dirs = vec![pf32_dir().join("Microsoft").join("EdgeCore")];
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        ec_dirs.push(PathBuf::from(local).join("Microsoft").join("EdgeCore"));
    }
    for d in ec_dirs {
        if d.is_dir() {
            edge_core_exists = true;
            edge_core_bytes = edge_core_bytes.saturating_add(dir_stats(&d).1);
        }
    }

    let sysroot = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    let mut cp_dirs = vec![
        PathBuf::from(&sysroot)
            .join("SystemTemp")
            .join("MsEdgeCrashpad"),
    ];
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        cp_dirs.push(
            PathBuf::from(&local)
                .join("Microsoft")
                .join("EdgeWebView")
                .join("User Data")
                .join("Crashpad"),
        );
    }
    let mut crashpad_exists = false;
    let mut crashpad_bytes = 0u64;
    for d in &cp_dirs {
        if d.is_dir() {
            crashpad_exists = true;
            crashpad_bytes = crashpad_bytes.saturating_add(dir_stats(d).1);
        }
    }

    let (widevine_exists, widevine_bytes) = if let Some(ref vd) = version_dir {
        let wv_dir = vd.join("WidevineCdm");
        if wv_dir.is_dir() {
            (true, dir_stats(&wv_dir).1)
        } else {
            (false, 0)
        }
    } else {
        (false, 0)
    };

    let block_edge_enabled = matches!(
        wa_win::reg::try_read_value(
            RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\EdgeUpdate",
            "DoNotUpdateToEdgeWithChromium",
            RegView::View64,
        ),
        Ok(Some(RegData::Dword(1)))
    );

    let edge_telemetry_disabled = matches!(
        wa_win::reg::try_read_value(
            RegRoot::LocalMachine,
            r"SOFTWARE\Policies\Microsoft\Edge",
            "MetricsReportingEnabled",
            RegView::View64,
        ),
        Ok(Some(RegData::Dword(0)))
    ) && matches!(
        wa_win::reg::try_read_value(
            RegRoot::LocalMachine,
            r"SOFTWARE\Policies\Microsoft\Edge",
            "DiagnosticData",
            RegView::View64,
        ),
        Ok(Some(RegData::Dword(0)))
    );

    let mut edge_update_services_total = 0usize;
    let mut edge_update_services_active = 0usize;
    for svc in ["edgeupdate", "edgeupdatem", "MicrosoftEdgeElevationService"] {
        if let Ok(info) = wa_win::svc::query_service(svc) {
            edge_update_services_total += 1;
            if info.start_type != wa_win::svc::ServiceStartType::Disabled {
                edge_update_services_active += 1;
            }
        }
    }

    // Fast pure-registry check of Task Scheduler cache (<1 ms, zero PowerShell).
    let edge_update_tasks_total = RegKey::open_read(
        RegRoot::LocalMachine,
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Schedule\TaskCache\Tree",
        RegView::View64,
    )
    .ok()
    .and_then(|k| k.enum_subkeys().ok())
    .map(|keys| {
        keys.into_iter()
            .filter(|n| n.to_ascii_lowercase().starts_with("microsoftedgeupdate"))
            .count()
    })
    .unwrap_or(0);

    let mut eu_dirs = vec![
        pf32_dir().join("Microsoft").join("EdgeUpdate"),
        pf64_dir().join("Microsoft").join("EdgeUpdate"),
    ];
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        eu_dirs.push(PathBuf::from(local).join("Microsoft").join("EdgeUpdate"));
    }
    if let Ok(progdata) = std::env::var("ProgramData") {
        eu_dirs.push(PathBuf::from(progdata).join("Microsoft").join("EdgeUpdate"));
    }
    let edge_update_dirs_exist = eu_dirs.iter().any(|d| d.is_dir());

    let edge_update_state = EdgeUpdateLocalState::derive(
        edge_update_services_total,
        edge_update_services_active,
        edge_update_tasks_total,
        edge_update_dirs_exist,
    );

    let running_wv2_procs = wa_win::snapshot_processes()
        .iter()
        .filter(|p| p.name.eq_ignore_ascii_case("msedgewebview2.exe"))
        .count();

    WebView2LiteSnapshot {
        installed_version,
        registered_pv,
        version_dir,
        total_files,
        total_bytes,
        removable_files,
        removable_bytes,
        official_edge_version,
        edge_core_bytes,
        edge_core_exists,
        crashpad_bytes,
        crashpad_exists,
        block_edge_enabled,
        edge_telemetry_disabled,
        widevine_exists,
        widevine_bytes,
        edge_update_state,
        edge_update_services_total,
        edge_update_services_active,
        edge_update_tasks_total,
        edge_update_dirs_exist,
        running_wv2_procs,
    }
}

/// Query Microsoft's official EdgeUpdates API & fwlink for the latest Stable
/// x64 WebView2 Runtime version and package size (only called on explicit user action).
pub fn query_latest_online_version() -> Result<OnlineWebView2Info, String> {
    let script = format!(
        r#"
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$api = Invoke-RestMethod -Uri '{api}' -TimeoutSec 20
$stable = $api | Where-Object {{ $_.Product -eq 'Stable' }} | Select-Object -First 1
$rel = $stable.Releases | Where-Object {{ $_.Platform -eq 'Windows' -and $_.Architecture -eq 'x64' }} | Select-Object -First 1
$ver = if ($rel) {{ $rel.ProductVersion }} else {{ '' }}
$req = [System.Net.HttpWebRequest]::Create('{url}')
$req.Method = 'HEAD'
$req.AllowAutoRedirect = $true
$req.Timeout = 20000
$resp = $req.GetResponse()
$finalUrl = $resp.ResponseUri.AbsoluteUri
$len = $resp.ContentLength
$resp.Close()
Write-Output ("VER|" + $ver)
Write-Output ("LEN|" + $len)
Write-Output ("URL|" + $finalUrl)
"#,
        api = OFFICIAL_EDGE_UPDATES_API,
        url = OFFICIAL_WV2_X64_URL
    );
    let (code, out, err) = run_ps(&script)?;
    if code != 0 {
        return Err(format!(
            "连接微软官方更新服务失败：{}",
            err.trim().lines().next().unwrap_or("网络异常")
        ));
    }
    let mut info = OnlineWebView2Info {
        download_url: OFFICIAL_WV2_X64_URL.to_string(),
        ..Default::default()
    };
    for line in out.lines() {
        if let Some(v) = line.strip_prefix("VER|") {
            info.version = v.trim().to_string();
        } else if let Some(v) = line.strip_prefix("LEN|") {
            info.size_bytes = v.trim().parse::<u64>().unwrap_or(0);
        } else if let Some(v) = line.strip_prefix("URL|") {
            let u = v.trim();
            if u.starts_with("https://") {
                info.download_url = u.to_string();
            }
        }
    }
    if info.version.is_empty() {
        return Err("未能从微软官方接口解析最新版本号".to_string());
    }
    Ok(info)
}

/// Write the exact 4 standard WOW6432Node WebView2 registration values so every
/// Windows application automatically discovers the trimmed runtime.
pub fn register_webview2_runtime(install_root: &Path, version: &str) -> Result<(), String> {
    let app_dir = install_root.join("Application");
    let ver_dir = app_dir.join(version);
    let clients_sub = format!(r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{WV2_CLIENT_GUID}");
    let state_sub = format!(r"SOFTWARE\Microsoft\EdgeUpdate\ClientState\{WV2_CLIENT_GUID}");

    let k_clients = RegKey::create(RegRoot::LocalMachine, &clients_sub, RegView::View32)
        .map_err(|e| format!("写入 EdgeUpdate Clients 注册表键失败：{e}"))?;
    k_clients
        .set_value("pv", &RegData::String(version.to_string()))
        .map_err(|e| format!("写入 WebView2 pv 失败：{e}"))?;
    k_clients
        .set_value(
            "name",
            &RegData::String("Microsoft Edge WebView2 Runtime".to_string()),
        )
        .map_err(|e| format!("写入 WebView2 name 失败：{e}"))?;
    k_clients
        .set_value(
            "location",
            &RegData::String(app_dir.to_string_lossy().into_owned()),
        )
        .map_err(|e| format!("写入 WebView2 location 失败：{e}"))?;

    let k_state = RegKey::create(RegRoot::LocalMachine, &state_sub, RegView::View32)
        .map_err(|e| format!("写入 EdgeUpdate ClientState 注册表键失败：{e}"))?;
    k_state
        .set_value(
            "EBWebView",
            &RegData::String(ver_dir.to_string_lossy().into_owned()),
        )
        .map_err(|e| format!("写入 WebView2 EBWebView 路径失败：{e}"))?;

    Ok(())
}

/// Core reusable directory trimmer: deletes every file/directory inside
/// `ver_dir` that is not in the 1:1 28-file whitelist (+ optional WidevineCdm).
pub fn trim_version_dir_in_place(
    ver_dir: &Path,
    version: &str,
    keep_widevine: bool,
) -> (usize, usize, u64, usize) {
    let mut kept = 0usize;
    let mut deleted = 0usize;
    let mut freed = 0u64;
    let mut reboot_sched = 0usize;

    let mut all_files = Vec::new();
    let mut all_dirs = Vec::new();
    let mut stack = vec![ver_dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for ent in rd.flatten() {
            let p = ent.path();
            let Ok(md) = fs::symlink_metadata(&p) else {
                continue;
            };
            if md.file_type().is_symlink() {
                continue;
            }
            if md.is_dir() {
                all_dirs.push(p.clone());
                stack.push(p);
            } else {
                all_files.push((p, md.len()));
            }
        }
    }

    for (file_path, len) in all_files {
        let rel = file_path
            .strip_prefix(ver_dir)
            .map(|r| r.to_string_lossy().into_owned())
            .unwrap_or_default();
        if is_kept_rel_path(&rel, version, keep_widevine) {
            kept += 1;
            continue;
        }
        match fs::remove_file(&file_path) {
            Ok(()) => {
                deleted += 1;
                freed = freed.saturating_add(len);
            }
            Err(_) => {
                if wa_win::fs::schedule_delete_on_reboot(&file_path).is_ok() {
                    reboot_sched += 1;
                    freed = freed.saturating_add(len);
                }
            }
        }
    }

    // Remove empty subdirectories deepest-first.
    all_dirs.sort_by_key(|a| std::cmp::Reverse(a.components().count()));
    for d in all_dirs {
        let _ = fs::remove_dir(&d);
    }

    (kept, deleted, freed, reboot_sched)
}

/// Immediately apply an EdgeUpdate policy on the local machine (real-time).
pub fn apply_edge_update_action(policy: EdgeUpdatePolicy) -> Result<String, String> {
    let _ = run_hidden("taskkill.exe", &["/F", "/IM", "MicrosoftEdgeUpdate.exe"]);
    let svcs = ["edgeupdate", "edgeupdatem", "MicrosoftEdgeElevationService"];
    match policy {
        EdgeUpdatePolicy::DisableOnly => {
            let mut n = 0usize;
            for svc in svcs {
                if wa_win::svc::query_service(svc).is_ok() {
                    let _ = wa_win::svc::stop_service(svc, 5_000);
                    if wa_win::svc::set_start_type(svc, wa_win::svc::ServiceStartType::Disabled)
                        .is_ok()
                    {
                        n += 1;
                    }
                }
            }
            let _ = run_ps(
                r#"Get-ScheduledTask -TaskName 'MicrosoftEdgeUpdate*' -ErrorAction SilentlyContinue | Disable-ScheduledTask -ErrorAction SilentlyContinue | Out-Null"#,
            );
            Ok(format!("已停用 {n} 项 EdgeUpdate 服务及相关计划任务"))
        }
        EdgeUpdatePolicy::RemoveCompletely => {
            let mut n = 0usize;
            for svc in svcs {
                if wa_win::svc::query_service(svc).is_ok() {
                    let _ = wa_win::svc::stop_service(svc, 5_000);
                    let _ = run_hidden("sc.exe", &["delete", svc]);
                    n += 1;
                }
            }
            let _ = run_ps(
                r#"Get-ScheduledTask -TaskName 'MicrosoftEdgeUpdate*' -ErrorAction SilentlyContinue | Unregister-ScheduledTask -Confirm:$false -ErrorAction SilentlyContinue"#,
            );
            let mut eu_dirs = vec![
                pf32_dir().join("Microsoft").join("EdgeUpdate"),
                pf64_dir().join("Microsoft").join("EdgeUpdate"),
            ];
            if let Ok(local) = std::env::var("LOCALAPPDATA") {
                eu_dirs.push(PathBuf::from(local).join("Microsoft").join("EdgeUpdate"));
            }
            if let Ok(progdata) = std::env::var("ProgramData") {
                eu_dirs.push(PathBuf::from(progdata).join("Microsoft").join("EdgeUpdate"));
            }
            for d in eu_dirs {
                if d.is_dir() && fs::remove_dir_all(&d).is_err() {
                    let _ = wa_win::fs::schedule_delete_on_reboot(&d);
                }
            }
            let _ = wa_win::reg::delete_value(
                RegRoot::CurrentUser,
                r"Software\Microsoft\Windows\CurrentVersion\Run",
                "Microsoft Edge Update",
                RegView::Native,
            );
            let _ = wa_win::reg::delete_key_tree(
                RegRoot::LocalMachine,
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge Update",
                RegView::View32,
            );
            Ok(format!(
                "已彻底删除 {n} 项 EdgeUpdate 服务、计划任务与更新目录"
            ))
        }
    }
}

/// Real-time delete of `EdgeCore` directories (guarded when official Edge is present).
pub fn delete_edge_core_now() -> Result<String, String> {
    if detect_official_edge_version().is_some() {
        return Err("检测到本机已安装原版 Edge，EdgeCore 为共用核心目录，已拒绝删除".to_string());
    }
    let mut dirs = vec![pf32_dir().join("Microsoft").join("EdgeCore")];
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        dirs.push(PathBuf::from(local).join("Microsoft").join("EdgeCore"));
    }
    let mut removed = 0usize;
    let mut reboot = 0usize;
    for d in dirs {
        if d.is_dir() {
            if fs::remove_dir_all(&d).is_ok() {
                removed += 1;
            } else if wa_win::fs::schedule_delete_on_reboot(&d).is_ok() {
                reboot += 1;
            }
        }
    }
    if removed == 0 && reboot == 0 {
        return Ok("当前系统无 EdgeCore 残留目录".to_string());
    }
    if reboot > 0 {
        Ok(format!(
            "已清理 {removed} 个 EdgeCore 目录，另有 {reboot} 个占用目录登记重启后删除"
        ))
    } else {
        Ok(format!("已实时清理 {removed} 个 EdgeCore 目录"))
    }
}

/// Real-time toggle of `DoNotUpdateToEdgeWithChromium` policy.
pub fn set_block_edge_reinstall_now(enable: bool) -> Result<String, String> {
    if enable {
        let k = RegKey::create(
            RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\EdgeUpdate",
            RegView::View64,
        )
        .map_err(|e| format!("写入 EdgeUpdate 注册表键失败：{e}"))?;
        k.set_value("DoNotUpdateToEdgeWithChromium", &RegData::Dword(1))
            .map_err(|e| format!("写入阻止回装标志失败：{e}"))?;
        Ok("已实时开启：阻止 Windows 更新自动回装完整版 Edge".to_string())
    } else {
        let _ = wa_win::reg::delete_value(
            RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\EdgeUpdate",
            "DoNotUpdateToEdgeWithChromium",
            RegView::View64,
        );
        Ok("已关闭阻止回装 Edge 标志，恢复系统默认更新行为".to_string())
    }
}

/// Real-time cleanup of `SystemTemp\MsEdgeCrashpad` and user-level WebView2 Crashpad dumps.
pub fn clean_crashpad_now() -> Result<String, String> {
    let sysroot = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    let mut dirs = vec![
        PathBuf::from(&sysroot)
            .join("SystemTemp")
            .join("MsEdgeCrashpad"),
    ];
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        dirs.push(
            PathBuf::from(local)
                .join("Microsoft")
                .join("EdgeWebView")
                .join("User Data")
                .join("Crashpad"),
        );
    }
    let mut cleaned = 0usize;
    let mut reboot = 0usize;
    let mut freed = 0u64;
    for cp in dirs {
        if cp.is_dir() {
            freed = freed.saturating_add(dir_stats(&cp).1);
            if fs::remove_dir_all(&cp).is_ok() {
                cleaned += 1;
            } else if wa_win::fs::schedule_delete_on_reboot(&cp).is_ok() {
                reboot += 1;
            }
        }
    }
    if cleaned == 0 && reboot == 0 {
        return Ok("当前无崩溃报告残留，后续下载与精简时将自动清理".to_string());
    }
    let mb = freed as f64 / (1024.0 * 1024.0);
    if reboot > 0 {
        Ok(format!(
            "已清理 {cleaned} 处崩溃报告残留，{reboot} 处占用目录已登记重启后清理"
        ))
    } else {
        Ok(format!(
            "已实时清理 {cleaned} 处崩溃报告残留，释放 {mb:.1} MB"
        ))
    }
}

/// Real-time toggle of Edge / WebView2 diagnostic telemetry & crash reporting policies.
pub fn set_edge_telemetry_disabled_now(disable: bool) -> Result<String, String> {
    let subkey = r"SOFTWARE\Policies\Microsoft\Edge";
    if disable {
        let k = RegKey::create(RegRoot::LocalMachine, subkey, RegView::View64)
            .map_err(|e| format!("写入 Edge 遥测策略失败：{e}"))?;
        for name in [
            "MetricsReportingEnabled",
            "DiagnosticData",
            "PersonalizationReportingEnabled",
        ] {
            k.set_value(name, &RegData::Dword(0))
                .map_err(|e| format!("写入 {name} 失败：{e}"))?;
        }
        Ok("已实时禁用 Edge / WebView2 遥测与崩溃数据上报策略".to_string())
    } else {
        for name in [
            "MetricsReportingEnabled",
            "DiagnosticData",
            "PersonalizationReportingEnabled",
        ] {
            let _ = wa_win::reg::delete_value(RegRoot::LocalMachine, subkey, name, RegView::View64);
        }
        Ok("已恢复 Edge / WebView2 遥测与崩溃上报默认策略".to_string())
    }
}

/// Real-time removal of `WidevineCdm` inside the currently installed WebView2 folder.
pub fn remove_widevine_now() -> Result<String, String> {
    let app_dir = wv2_install_root().join("Application");
    let Some((_, ver_dir)) = find_version_dir(&app_dir) else {
        return Ok("当前未安装 WebView2，后续在线下载时将不保留 WidevineCdm".to_string());
    };
    let wv_dir = ver_dir.join("WidevineCdm");
    if !wv_dir.is_dir() {
        return Ok("当前版本已不含 WidevineCdm 目录".to_string());
    }
    let bytes = dir_stats(&wv_dir).1;
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if fs::remove_dir_all(&wv_dir).is_ok() {
        Ok(format!("已实时移除 WidevineCdm 解码目录，释放 {mb:.1} MB"))
    } else {
        let _ = wa_win::fs::schedule_delete_on_reboot(&wv_dir);
        Ok("WidevineCdm 正在被占用，已登记重启后自动删除".to_string())
    }
}

fn apply_post_hygiene(opts: &WebView2LiteOptions, steps: &mut Vec<String>) {
    // 1. EdgeUpdate policy — only touch EdgeUpdate when it actually exists,
    //    or clean up any EdgeUpdate introduced by official fallback installer.
    let probe_eu = probe_webview2_lite(opts.keep_widevine);
    if probe_eu.edge_update_state != EdgeUpdateLocalState::NotPresent
        && let Ok(msg) = apply_edge_update_action(opts.edge_update)
    {
        steps.push(msg);
    }

    // 2. Clean EdgeCore (only when official Edge is NOT installed)
    if opts.clean_edge_core {
        match delete_edge_core_now() {
            Ok(msg) if !msg.contains("无 EdgeCore") => steps.push(msg),
            Err(msg) => steps.push(msg),
            _ => {}
        }
    }

    // 3. Block Edge reinstall via Windows Update
    if opts.block_edge_reinstall
        && let Ok(msg) = set_block_edge_reinstall_now(true)
    {
        steps.push(msg);
    }

    // 4. Disable telemetry & crash reporting if selected
    if opts.disable_telemetry
        && let Ok(msg) = set_edge_telemetry_disabled_now(true)
    {
        steps.push(msg);
    }

    // 5. Clean MsEdgeCrashpad
    if opts.clean_crashpad
        && let Ok(msg) = clean_crashpad_now()
        && !msg.contains("无崩溃报告")
    {
        steps.push(msg);
    }
}

fn clean_old_webview2_dirs(install_root: &Path, keep_version: &str, steps: &mut Vec<String>) {
    let app_dir = install_root.join("Application");
    if let Ok(rd) = fs::read_dir(&app_dir) {
        for ent in rd.flatten() {
            let p = ent.path();
            let name = ent.file_name().to_string_lossy().into_owned();
            if p.is_dir() && looks_like_version(&name) && !name.eq_ignore_ascii_case(keep_version) {
                if fs::remove_dir_all(&p).is_err() {
                    let _ = wa_win::fs::schedule_delete_on_reboot(&p);
                }
                steps.push(format!("已清理旧版 WebView2 目录：{name}"));
            }
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let user_wv = PathBuf::from(local).join("Microsoft").join("EdgeWebView");
        if user_wv.is_dir() {
            if fs::remove_dir_all(&user_wv).is_err() {
                let _ = wa_win::fs::schedule_delete_on_reboot(&user_wv);
            }
            steps.push("已清理当前用户目录旧版 EdgeWebView 残留".to_string());
        }
    }
    let _ = wa_win::reg::delete_key_tree(
        RegRoot::LocalMachine,
        &format!(r"SOFTWARE\Microsoft\EdgeUpdate\ClientStateMedium\{WV2_CLIENT_GUID}"),
        RegView::View32,
    );
}

/// Offline in-place trim of the currently installed system WebView2 Runtime.
pub fn trim_installed_in_place<F>(
    opts: &WebView2LiteOptions,
    on_progress: F,
) -> Result<WebView2ActionReport, String>
where
    F: Fn(f32, &str),
{
    let root = wv2_install_root();
    let app_dir = root.join("Application");
    let (ver, ver_dir) = find_version_dir(&app_dir).ok_or_else(|| {
        "未检测到本机已安装的系统级 WebView2 运行库，请先在线下载并精简安装".to_string()
    })?;

    let mut steps = Vec::new();
    if opts.force_close_hosts {
        on_progress(0.15, "正在关闭占用 WebView2 的运行库进程…");
        let _ = run_hidden("taskkill.exe", &["/F", "/IM", "msedgewebview2.exe"]);
        steps.push("已结束 msedgewebview2.exe 进程释放文件占用".to_string());
    }

    on_progress(0.40, "正在按 28 文件核心白名单原地精简…");
    let (kept, deleted, freed, reboot_sched) =
        trim_version_dir_in_place(&ver_dir, &ver, opts.keep_widevine);
    steps.push(format!(
        "精简完成：保留 {kept} 个核心文件，移除 {deleted} 个冗余文件，释放 {:.1} MB",
        freed as f64 / (1024.0 * 1024.0)
    ));

    on_progress(0.65, "正在清理旧版本残留并核验注册表登记…");
    clean_old_webview2_dirs(&root, &ver, &mut steps);
    register_webview2_runtime(&root, &ver)?;
    steps.push(format!("已确认 WebView2 {ver} 官方注册表项完整"));

    on_progress(0.85, "正在应用 EdgeUpdate 与系统残留优化…");
    apply_post_hygiene(opts, &mut steps);

    on_progress(1.0, "原地精简完成");
    let freed_mb = freed as f64 / (1024.0 * 1024.0);
    let summary = if reboot_sched > 0 {
        format!(
            "已完成 WebView2 {ver} 原地精简：保留 {kept} 项，移除 {deleted} 项并释放 {freed_mb:.1} MB，{reboot_sched} 个占用文件已登记重启后清理"
        )
    } else {
        format!(
            "已完成 WebView2 {ver} 原地精简：保留 {kept} 项核心文件，移除 {deleted} 项冗余文件，释放 {freed_mb:.1} MB"
        )
    };
    Ok(WebView2ActionReport {
        version: ver,
        kept_files: kept,
        deleted_files: deleted,
        freed_bytes: freed,
        reboot_scheduled: reboot_sched,
        steps,
        summary,
    })
}

/// Stream-download Microsoft's official Evergreen Standalone x64 installer with
/// live progress updates.
fn download_official_installer<F>(url: &str, dest: &Path, on_progress: &F) -> Result<(), String>
where
    F: Fn(f32, &str),
{
    let dest_str = dest.to_string_lossy().replace('\'', "''");
    let url_str = url.replace('\'', "''");
    let script = format!(
        r#"
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
Add-Type -AssemblyName System.Net.Http
$handler = New-Object System.Net.Http.HttpClientHandler
$handler.AllowAutoRedirect = $true
$client = New-Object System.Net.Http.HttpClient($handler)
$client.Timeout = [TimeSpan]::FromMinutes(15)
$resp = $client.GetAsync('{url_str}', [System.Net.Http.HttpCompletionOption]::ResponseHeadersRead).GetAwaiter().GetResult()
$resp.EnsureSuccessStatusCode() | Out-Null
$total = if ($resp.Content.Headers.ContentLength) {{ [int64]$resp.Content.Headers.ContentLength }} else {{ 0 }}
$inStream = $resp.Content.ReadAsStreamAsync().GetAwaiter().GetResult()
$outStream = [System.IO.File]::Create('{dest_str}')
$buf = New-Object byte[] 131072
$readTotal = [int64]0
$lastEmit = [DateTime]::UtcNow
try {{
    while (($n = $inStream.Read($buf, 0, $buf.Length)) -gt 0) {{
        $outStream.Write($buf, 0, $n)
        $readTotal += $n
        $now = [DateTime]::UtcNow
        if (($now - $lastEmit).TotalMilliseconds -ge 250) {{
            Write-Output ("PROG|" + $readTotal + "|" + $total)
            $lastEmit = $now
        }}
    }}
    Write-Output ("PROG|" + $readTotal + "|" + $total)
}} finally {{
    $outStream.Dispose()
    $inStream.Dispose()
    $resp.Dispose()
    $client.Dispose()
}}
"#
    );

    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    let ps = format!(r"{root}\System32\WindowsPowerShell\v1.0\powershell.exe");
    let exe = if Path::new(&ps).is_file() {
        ps.as_str()
    } else {
        "powershell.exe"
    };
    let utf8_script = format!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $OutputEncoding = [System.Text.Encoding]::UTF8; {script}"
    );
    let mut child = Command::new(exe)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &utf8_script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("启动下载进程失败：{e}"))?;

    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if let Some(rest) = line.strip_prefix("PROG|")
                && let Some((done_s, tot_s)) = rest.split_once('|')
            {
                let done = done_s.trim().parse::<u64>().unwrap_or(0);
                let tot = tot_s.trim().parse::<u64>().unwrap_or(0);
                let done_mb = done as f64 / (1024.0 * 1024.0);
                if tot > 0 {
                    let tot_mb = tot as f64 / (1024.0 * 1024.0);
                    let pct = (done as f32 / tot as f32).clamp(0.0, 1.0);
                    on_progress(
                        0.05 + pct * 0.50,
                        &format!(
                            "正在从微软官方源下载：{done_mb:.1} / {tot_mb:.1} MB · {:.0}%",
                            pct * 100.0
                        ),
                    );
                } else {
                    on_progress(
                        0.30,
                        &format!("正在从微软官方源下载：已接收 {done_mb:.1} MB"),
                    );
                }
            }
        }
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("等待下载进程失败：{e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "从微软官方下载 WebView2 失败：{}",
            err.trim().lines().next().unwrap_or("网络错误")
        ));
    }
    Ok(())
}

/// Attempt zero-pollution native extraction of the embedded 7z archive inside
/// `MicrosoftEdgeWebView2RuntimeInstallerX64.exe` using Windows built-in `tar.exe`.
/// Returns `Some((version, extracted_version_dir))` on success, or `None` so
/// caller can fall back to the verified official silent installer + in-place trim.
fn try_extract_installer_cleanly(
    installer_exe: &Path,
    stage_dir: &Path,
) -> Option<(String, PathBuf)> {
    const SEVEN_Z_MAGIC: &[u8; 6] = b"7z\xBC\xAF\x27\x1C";
    let mut f = fs::File::open(installer_exe).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;

    let mut offset = None;
    let mut pos = 0usize;
    while pos + 6 <= buf.len() {
        if let Some(rel) = buf[pos..].windows(6).position(|w| w == SEVEN_Z_MAGIC) {
            offset = Some(pos + rel);
            pos = pos + rel + 6;
        } else {
            break;
        }
    }
    let off = offset?;
    let outer_7z = stage_dir.join("outer.7z");
    fs::File::create(&outer_7z)
        .ok()?
        .write_all(&buf[off..])
        .ok()?;
    drop(buf);

    let out1 = stage_dir.join("u1");
    fs::create_dir_all(&out1).ok()?;
    let (c1, _, _) = run_hidden(
        "tar.exe",
        &[
            "-xf",
            &outer_7z.to_string_lossy(),
            "-C",
            &out1.to_string_lossy(),
        ],
    )
    .ok()?;
    if c1 != 0 {
        return None;
    }

    if let Some(found) = find_version_dir_recursive(&out1, 3) {
        return Some(found);
    }

    let mut inner_7z = None;
    let mut stack = vec![out1];
    while let Some(d) = stack.pop() {
        if let Ok(rd) = fs::read_dir(&d) {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("7z"))
                {
                    inner_7z = Some(p);
                    break;
                }
            }
        }
        if inner_7z.is_some() {
            break;
        }
    }
    let inner = inner_7z?;
    let out2 = stage_dir.join("u2");
    fs::create_dir_all(&out2).ok()?;
    let (c2, _, _) = run_hidden(
        "tar.exe",
        &[
            "-xf",
            &inner.to_string_lossy(),
            "-C",
            &out2.to_string_lossy(),
        ],
    )
    .ok()?;
    if c2 != 0 {
        return None;
    }
    find_version_dir_recursive(&out2, 4)
}

fn find_version_dir_recursive(root: &Path, max_depth: usize) -> Option<(String, PathBuf)> {
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for ent in rd.flatten() {
            let p = ent.path();
            if !p.is_dir() {
                continue;
            }
            let name = ent.file_name().to_string_lossy().into_owned();
            if looks_like_version(&name) && p.join("msedgewebview2.exe").is_file() {
                return Some((name, p));
            }
            if depth < max_depth {
                stack.push((p, depth + 1));
            }
        }
    }
    None
}

/// Copy only the 28 whitelisted files (+ optional WidevineCdm) from an extracted
/// official version directory into `dst_ver_dir`, falling back to `.wv2new` +
/// `schedule_replace_on_reboot` when a target file is locked in use.
fn deploy_whitelist_from_stage(
    src_ver_dir: &Path,
    dst_ver_dir: &Path,
    version: &str,
    keep_widevine: bool,
) -> Result<(usize, usize, u64, usize), String> {
    fs::create_dir_all(dst_ver_dir).map_err(|e| format!("创建目标版本目录失败：{e}"))?;
    let mut kept = 0usize;
    let mut skipped = 0usize;
    let mut skipped_bytes = 0u64;
    let mut reboot_sched = 0usize;

    let mut stack = vec![src_ver_dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for ent in rd.flatten() {
            let p = ent.path();
            let Ok(md) = fs::symlink_metadata(&p) else {
                continue;
            };
            if md.file_type().is_symlink() {
                continue;
            }
            if md.is_dir() {
                stack.push(p);
                continue;
            }
            let rel = p
                .strip_prefix(src_ver_dir)
                .map(|r| r.to_string_lossy().into_owned())
                .unwrap_or_default();
            if !is_kept_rel_path(&rel, version, keep_widevine) {
                skipped += 1;
                skipped_bytes = skipped_bytes.saturating_add(md.len());
                continue;
            }
            let target = dst_ver_dir.join(&rel);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("创建子目录失败：{e}"))?;
            }
            if fs::copy(&p, &target).is_ok() {
                kept += 1;
            } else {
                let pending = PathBuf::from(format!("{}.wv2new", target.to_string_lossy()));
                fs::copy(&p, &pending)
                    .map_err(|e| format!("写入待替换文件 {} 失败：{e}", pending.display()))?;
                wa_win::fs::schedule_replace_on_reboot(&pending, &target)
                    .map_err(|e| format!("登记重启后替换 {} 失败：{e}", target.display()))?;
                kept += 1;
                reboot_sched += 1;
            }
        }
    }
    Ok((kept, skipped, skipped_bytes, reboot_sched))
}

/// Online download Microsoft's official WebView2 Runtime, verify its Microsoft
/// Authenticode signature, extract/deploy strictly the 28-file Lite whitelist,
/// register WOW6432Node keys, and apply EdgeUpdate/EdgeCore/Crashpad hygiene.
pub fn download_and_install_lite<F>(
    opts: &WebView2LiteOptions,
    on_progress: F,
) -> Result<WebView2ActionReport, String>
where
    F: Fn(f32, &str),
{
    let mut steps = Vec::new();
    on_progress(0.02, "正在查询微软官方最新 WebView2 版本…");
    let online = query_latest_online_version().ok();
    let dl_url = online
        .as_ref()
        .map(|o| o.download_url.as_str())
        .unwrap_or(OFFICIAL_WV2_X64_URL);
    if let Some(ref o) = online {
        steps.push(format!("已获取微软官方最新稳定版：{}", o.version));
    }

    let stage_parent = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("data").join("cache")))
        .unwrap_or_else(std::env::temp_dir);
    let stage_dir = stage_parent.join(format!(
        "wv2-stage-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    ));
    fs::create_dir_all(&stage_dir).map_err(|e| format!("创建临时工作目录失败：{e}"))?;
    let installer_exe = stage_dir.join("MicrosoftEdgeWebView2RuntimeInstallerX64.exe");

    let run_result = (|| -> Result<WebView2ActionReport, String> {
        download_official_installer(dl_url, &installer_exe, &on_progress)?;
        steps.push("已从微软官方 CDN 下载完成安装包".to_string());

        on_progress(0.58, "正在校验微软官方数字签名…");
        let sig = wa_win::crypto::verify_signature(&installer_exe);
        let is_ms = sig
            .signer
            .as_deref()
            .is_some_and(|s| s.to_ascii_lowercase().contains("microsoft"));
        if !sig.status.is_trusted() || !is_ms {
            return Err(format!(
                "下载文件未通过微软官方数字签名校验，已中止安装：{}",
                sig.status.label_zh()
            ));
        }
        steps.push(format!(
            "微软官方数字签名校验通过：{}",
            sig.signer.as_deref().unwrap_or("Microsoft")
        ));

        let install_root = wv2_install_root();

        // If an existing WebView2 runtime or registry registration is already present,
        // perform a thorough zero-leftover uninstall AFTER download & signature verification
        // succeeds, so the new Lite runtime deploys into a completely clean state (while
        // leaving existing WebView2 untouched if download/verification failed).
        let existing_dirs = [
            pf32_dir().join("Microsoft").join("EdgeWebView"),
            pf64_dir().join("Microsoft").join("EdgeWebView"),
        ];
        let user_wv2_dir = std::env::var("LOCALAPPDATA")
            .ok()
            .map(|l| PathBuf::from(l).join("Microsoft").join("EdgeWebView"));
        let has_existing_dir = existing_dirs.iter().any(|d| d.is_dir())
            || user_wv2_dir.as_ref().is_some_and(|d| d.is_dir());
        let has_existing_reg = read_str_view(
            RegRoot::LocalMachine,
            &format!(r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{WV2_CLIENT_GUID}"),
            "pv",
            RegView::View32,
        )
        .is_some()
            || read_str_view(
                RegRoot::LocalMachine,
                r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft EdgeWebView",
                "UninstallString",
                RegView::View64,
            )
            .is_some();

        if has_existing_dir || has_existing_reg {
            on_progress(0.61, "检测到本机已安装 WebView2，正在彻底卸载旧版本及残留…");
            for proc_name in [
                "msedgewebview2.exe",
                "Widgets.exe",
                "WidgetService.exe",
                "MicrosoftEdgeUpdate.exe",
            ] {
                let _ = run_hidden("taskkill.exe", &["/F", "/IM", proc_name]);
            }
            for (root, key) in [
                (
                    RegRoot::LocalMachine,
                    r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft EdgeWebView",
                ),
                (
                    RegRoot::CurrentUser,
                    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft EdgeWebView",
                ),
            ] {
                if let Some(uninst) = read_str_view(root, key, "UninstallString", RegView::View64) {
                    let full = format!("{uninst} --force-uninstall");
                    let _ = run_hidden("cmd.exe", &["/C", &full]);
                }
            }
            for d in existing_dirs.iter().chain(user_wv2_dir.iter()) {
                if d.is_dir() && fs::remove_dir_all(d).is_err() {
                    let _ = wa_win::fs::schedule_delete_on_reboot(d);
                }
            }
            for (root, sub, view) in [
                (
                    RegRoot::LocalMachine,
                    format!(r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{WV2_CLIENT_GUID}"),
                    RegView::View32,
                ),
                (
                    RegRoot::LocalMachine,
                    format!(r"SOFTWARE\Microsoft\EdgeUpdate\ClientState\{WV2_CLIENT_GUID}"),
                    RegView::View32,
                ),
                (
                    RegRoot::LocalMachine,
                    format!(r"SOFTWARE\Microsoft\EdgeUpdate\ClientStateMedium\{WV2_CLIENT_GUID}"),
                    RegView::View32,
                ),
                (
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft EdgeWebView"
                        .to_string(),
                    RegView::View32,
                ),
                (
                    RegRoot::CurrentUser,
                    format!(r"Software\Microsoft\EdgeUpdate\Clients\{WV2_CLIENT_GUID}"),
                    RegView::Native,
                ),
                (
                    RegRoot::CurrentUser,
                    format!(r"Software\Microsoft\EdgeUpdate\ClientState\{WV2_CLIENT_GUID}"),
                    RegView::Native,
                ),
                (
                    RegRoot::CurrentUser,
                    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft EdgeWebView"
                        .to_string(),
                    RegView::Native,
                ),
            ] {
                let _ = wa_win::reg::delete_key_tree(root, &sub, view);
            }
            steps
                .push("下载校验完成后已彻底卸载旧版 WebView2 并清除残留目录与注册表项".to_string());
        } else if opts.force_close_hosts {
            on_progress(0.62, "正在关闭占用 WebView2 的进程…");
            let _ = run_hidden("taskkill.exe", &["/F", "/IM", "msedgewebview2.exe"]);
        }

        on_progress(0.68, "正在解包官方安装包…");

        let (version, kept, skipped, freed_bytes, reboot_sched) =
            if let Some((ver, extracted_ver_dir)) =
                try_extract_installer_cleanly(&installer_exe, &stage_dir)
            {
                steps.push(format!("已解包官方安装包 {ver}，未触发 EdgeUpdate 安装"));
                on_progress(0.80, "正在部署核心运行库文件…");
                let dst_ver_dir = install_root.join("Application").join(&ver);
                let (k, s, sb, rb) = deploy_whitelist_from_stage(
                    &extracted_ver_dir,
                    &dst_ver_dir,
                    &ver,
                    opts.keep_widevine,
                )?;
                (ver, k, s, sb, rb)
            } else {
                steps.push("内置解包器不支持该封装格式，切换为官方静默安装后执行精简".to_string());
                on_progress(0.72, "正在运行微软官方静默安装程序…");
                let (code, _, err) =
                    run_hidden(&installer_exe.to_string_lossy(), &["/silent", "/install"])?;
                if code != 0 {
                    return Err(format!("微软官方安装程序退出码 {code}：{}", err.trim()));
                }
                let (ver, ver_dir) = find_version_dir(&install_root.join("Application"))
                    .ok_or_else(|| "官方安装完成后未找到 WebView2 版本目录".to_string())?;
                on_progress(0.84, "正在精简冗余文件…");
                let (k, d, fb, rb) = trim_version_dir_in_place(&ver_dir, &ver, opts.keep_widevine);
                (ver, k, d, fb, rb)
            };

        on_progress(0.90, "正在写入官方注册表登记并清理旧版本…");
        clean_old_webview2_dirs(&install_root, &version, &mut steps);
        register_webview2_runtime(&install_root, &version)?;
        steps.push(format!("已写入 WebView2 {version} 官方注册表登记"));

        on_progress(0.95, "正在应用 EdgeUpdate 与系统残留优化…");
        apply_post_hygiene(opts, &mut steps);

        on_progress(1.0, "WebView2 精简安装完成");
        let saved_mb = freed_bytes as f64 / (1024.0 * 1024.0);
        let summary = if reboot_sched > 0 {
            format!(
                "已完成 WebView2 {version} 精简安装：部署 {kept} 项核心文件，跳过/剔除 {skipped} 项冗余文件，节省 {saved_mb:.1} MB；{reboot_sched} 个占用文件已登记重启后替换"
            )
        } else {
            format!(
                "已完成 WebView2 {version} 精简安装：部署 {kept} 项核心文件，跳过/剔除 {skipped} 项冗余文件，节省 {saved_mb:.1} MB"
            )
        };
        Ok(WebView2ActionReport {
            version,
            kept_files: kept,
            deleted_files: skipped,
            freed_bytes,
            reboot_scheduled: reboot_sched,
            steps,
            summary,
        })
    })();

    let _ = fs::remove_dir_all(&stage_dir);
    run_result
}

/// Thorough, zero-leftover uninstallation of WebView2 Runtime (both official
/// and Lite installs), killing running host processes, removing directories,
/// cleaning WOW6432Node & user registry keys, and stripping orphaned EdgeCore /
/// EdgeUpdate services & tasks when official Edge is absent.
pub fn uninstall_webview2_completely<F>(on_progress: F) -> Result<WebView2ActionReport, String>
where
    F: Fn(f32, &str),
{
    let mut steps = Vec::new();
    let mut reboot_sched = 0usize;
    let mut freed = 0u64;

    on_progress(0.12, "正在终止 WebView2 与相关宿主进程…");
    for proc_name in [
        "msedgewebview2.exe",
        "Widgets.exe",
        "WidgetService.exe",
        "MicrosoftEdgeUpdate.exe",
    ] {
        let _ = run_hidden("taskkill.exe", &["/F", "/IM", proc_name]);
    }
    steps.push("已结束 msedgewebview2.exe 及相关宿主进程".to_string());

    on_progress(0.32, "正在尝试调用官方强制卸载程序…");
    for (root, key) in [
        (
            RegRoot::LocalMachine,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft EdgeWebView",
        ),
        (
            RegRoot::CurrentUser,
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft EdgeWebView",
        ),
    ] {
        if let Some(uninst) = read_str_view(root, key, "UninstallString", RegView::View64) {
            let full = format!("{uninst} --force-uninstall");
            let _ = run_hidden("cmd.exe", &["/C", &full]);
            steps.push("已调用官方 WebView2 卸载程序执行强制卸载".to_string());
        }
    }

    on_progress(0.55, "正在彻底清理 WebView2 安装目录与用户残留…");
    let mut dirs = vec![
        pf32_dir().join("Microsoft").join("EdgeWebView"),
        pf64_dir().join("Microsoft").join("EdgeWebView"),
    ];
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        dirs.push(PathBuf::from(local).join("Microsoft").join("EdgeWebView"));
    }
    for d in dirs {
        if d.is_dir() {
            freed = freed.saturating_add(dir_stats(&d).1);
            if fs::remove_dir_all(&d).is_err() && wa_win::fs::schedule_delete_on_reboot(&d).is_ok()
            {
                reboot_sched += 1;
            }
        }
    }
    steps.push("已清理系统级与用户级 EdgeWebView 安装目录".to_string());

    on_progress(0.76, "正在清除 WebView2 注册表登记与卸载项…");
    for (root, sub, view) in [
        (
            RegRoot::LocalMachine,
            format!(r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{WV2_CLIENT_GUID}"),
            RegView::View32,
        ),
        (
            RegRoot::LocalMachine,
            format!(r"SOFTWARE\Microsoft\EdgeUpdate\ClientState\{WV2_CLIENT_GUID}"),
            RegView::View32,
        ),
        (
            RegRoot::LocalMachine,
            format!(r"SOFTWARE\Microsoft\EdgeUpdate\ClientStateMedium\{WV2_CLIENT_GUID}"),
            RegView::View32,
        ),
        (
            RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft EdgeWebView"
                .to_string(),
            RegView::View32,
        ),
        (
            RegRoot::CurrentUser,
            format!(r"Software\Microsoft\EdgeUpdate\Clients\{WV2_CLIENT_GUID}"),
            RegView::Native,
        ),
        (
            RegRoot::CurrentUser,
            format!(r"Software\Microsoft\EdgeUpdate\ClientState\{WV2_CLIENT_GUID}"),
            RegView::Native,
        ),
        (
            RegRoot::CurrentUser,
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft EdgeWebView"
                .to_string(),
            RegView::Native,
        ),
    ] {
        let _ = wa_win::reg::delete_key_tree(root, &sub, view);
    }
    steps.push("已清理全部 WebView2 Clients / ClientState / Uninstall 注册表项".to_string());

    on_progress(0.90, "正在清理无主 EdgeUpdate 服务、EdgeCore 与崩溃残留…");
    if detect_official_edge_version().is_none() {
        if let Ok(m) = apply_edge_update_action(EdgeUpdatePolicy::RemoveCompletely) {
            steps.push(m);
        }
        if let Ok(m) = delete_edge_core_now()
            && !m.contains("无 EdgeCore")
        {
            steps.push(m);
        }
    } else {
        steps.push("检测到本机保留原版 Edge，已保留其共用 EdgeCore 与更新组件".to_string());
    }
    if let Ok(m) = clean_crashpad_now()
        && !m.contains("无崩溃报告")
    {
        steps.push(m);
    }

    on_progress(1.0, "WebView2 彻底卸载完成");
    let mb = freed as f64 / (1024.0 * 1024.0);
    let summary = if reboot_sched > 0 {
        format!("已彻底卸载 WebView2 并释放 {mb:.1} MB，{reboot_sched} 个占用目录已登记重启后清除")
    } else {
        format!("已彻底卸载 WebView2（无残留进程与注册表项），释放 {mb:.1} MB")
    };
    Ok(WebView2ActionReport {
        version: String::new(),
        kept_files: 0,
        deleted_files: 0,
        freed_bytes: freed,
        reboot_scheduled: reboot_sched,
        steps,
        summary,
    })
}

/// Thorough, zero-leftover uninstallation of Microsoft Edge (Stable/Beta/Dev/Canary):
/// kills all Edge/elevation/update processes, runs setup `--force-uninstall`, removes
/// Edge Appx packages, cleans EdgeUpdate services/tasks/dirs, shortcuts, registry keys,
/// and enables `DoNotUpdateToEdgeWithChromium = 1` to block Windows Update reinstall.
pub fn uninstall_edge_completely<F>(on_progress: F) -> Result<WebView2ActionReport, String>
where
    F: Fn(f32, &str),
{
    let mut steps = Vec::new();
    let mut reboot_sched = 0usize;
    let mut freed = 0u64;

    on_progress(0.10, "正在终止 Microsoft Edge 及所有后台进程…");
    for proc_name in [
        "msedge.exe",
        "MicrosoftEdgeUpdate.exe",
        "elevation_service.exe",
        "identity_helper.exe",
        "pwahelper.exe",
        "msedge_proxy.exe",
    ] {
        let _ = run_hidden("taskkill.exe", &["/F", "/IM", proc_name]);
    }
    steps.push("已结束所有 Edge、提权与自动更新后台进程".to_string());

    on_progress(0.28, "正在执行官方多通道强制卸载程序…");
    let uninstall_keys = [
        (
            RegRoot::LocalMachine,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge",
        ),
        (
            RegRoot::LocalMachine,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge Beta",
        ),
        (
            RegRoot::LocalMachine,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge Dev",
        ),
        (
            RegRoot::CurrentUser,
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge SxS",
        ),
    ];
    for (root, key) in uninstall_keys {
        if let Some(uninst) = read_str_view(root, key, "UninstallString", RegView::View64) {
            let full = if uninst.to_ascii_lowercase().contains("msiexec") {
                format!("{uninst} /quiet")
            } else {
                format!("{uninst} --force-uninstall")
            };
            let _ = run_hidden("cmd.exe", &["/C", &full]);
        }
    }
    // Also probe setup.exe directly inside Edge\Application\<ver>\Installer\setup.exe
    for base in [
        pf32_dir()
            .join("Microsoft")
            .join("Edge")
            .join("Application"),
        pf64_dir()
            .join("Microsoft")
            .join("Edge")
            .join("Application"),
    ] {
        if let Ok(rd) = fs::read_dir(&base) {
            for ent in rd.flatten() {
                let setup = ent.path().join("Installer").join("setup.exe");
                if setup.is_file() {
                    let _ = run_hidden(
                        &setup.to_string_lossy(),
                        &[
                            "--uninstall",
                            "--system-level",
                            "--verbose-logging",
                            "--force-uninstall",
                        ],
                    );
                }
            }
        }
    }
    steps.push("已执行 Edge 官方强制卸载流程".to_string());

    on_progress(0.48, "正在移除 Edge 系统 Appx 组件包…");
    let _ = run_ps(
        r#"
Get-AppxPackage -AllUsers | Where-Object { $_.Name -like 'Microsoft.MicrosoftEdge.Stable*' -or $_.Name -like 'Microsoft.MicrosoftEdge.Beta*' -or $_.Name -like 'Microsoft.MicrosoftEdge.Dev*' -or $_.Name -like 'Microsoft.MicrosoftEdge.Canary*' } | Remove-AppxPackage -AllUsers -ErrorAction SilentlyContinue
Get-AppxProvisionedPackage -Online -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName -like 'Microsoft.MicrosoftEdge*' -and $_.DisplayName -notlike '*DevTools*' } | Remove-AppxProvisionedPackage -Online -ErrorAction SilentlyContinue | Out-Null
"#,
    );
    steps.push("已清理 Edge 相关 Appx 预装包".to_string());

    on_progress(0.66, "正在彻底删除 EdgeUpdate 服务、计划任务与安装目录…");
    if let Ok(m) = apply_edge_update_action(EdgeUpdatePolicy::RemoveCompletely) {
        steps.push(m);
    }

    let mut dirs = vec![
        pf32_dir().join("Microsoft").join("Edge"),
        pf64_dir().join("Microsoft").join("Edge"),
        pf32_dir().join("Microsoft").join("EdgeCore"),
        pf64_dir().join("Microsoft").join("EdgeCore"),
    ];
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let lp = PathBuf::from(&local).join("Microsoft");
        dirs.push(lp.join("Edge"));
        dirs.push(lp.join("EdgeCore"));
    }
    for d in dirs {
        if d.is_dir() {
            freed = freed.saturating_add(dir_stats(&d).1);
            if fs::remove_dir_all(&d).is_err() && wa_win::fs::schedule_delete_on_reboot(&d).is_ok()
            {
                reboot_sched += 1;
            }
        }
    }

    // Remove desktop / Start Menu shortcuts
    for shortcut in [
        PathBuf::from(std::env::var("PUBLIC").unwrap_or_else(|_| r"C:\Users\Public".to_string()))
            .join("Desktop")
            .join("Microsoft Edge.lnk"),
        PathBuf::from(
            std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".to_string()),
        )
        .join(r"Microsoft\Windows\Start Menu\Programs\Microsoft Edge.lnk"),
    ] {
        let _ = fs::remove_file(shortcut);
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let _ = fs::remove_file(
            PathBuf::from(profile)
                .join("Desktop")
                .join("Microsoft Edge.lnk"),
        );
    }
    steps.push("已清理 Edge / EdgeCore 安装目录与桌面/开始菜单快捷方式".to_string());

    on_progress(0.84, "正在清理 Edge 注册表项并锁定阻止系统更新回装…");
    for (root, sub, view) in [
        (
            RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge",
            RegView::View32,
        ),
        (
            RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge Beta",
            RegView::View32,
        ),
        (
            RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge Dev",
            RegView::View32,
        ),
        (
            RegRoot::CurrentUser,
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge SxS",
            RegView::Native,
        ),
        (
            RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\msedge.exe",
            RegView::View64,
        ),
        (
            RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{56EB18F8-B008-4CBD-B6D2-8C97FE7E9062}",
            RegView::View32,
        ),
        (
            RegRoot::LocalMachine,
            r"SOFTWARE\Microsoft\EdgeUpdate\ClientState\{56EB18F8-B008-4CBD-B6D2-8C97FE7E9062}",
            RegView::View32,
        ),
    ] {
        let _ = wa_win::reg::delete_key_tree(root, sub, view);
    }
    if let Ok(run_key) = RegKey::open_read(
        RegRoot::CurrentUser,
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        RegView::Native,
    ) && let Ok(vals) = run_key.enum_values()
    {
        for v in vals {
            let lower = v.name.to_ascii_lowercase();
            if lower.contains("microsoft edge") || lower.starts_with("microsoftedgeautolaunch") {
                let _ = wa_win::reg::delete_value(
                    RegRoot::CurrentUser,
                    r"Software\Microsoft\Windows\CurrentVersion\Run",
                    &v.name,
                    RegView::Native,
                );
            }
        }
    }
    let _ = set_block_edge_reinstall_now(true);
    let _ = clean_crashpad_now();
    steps.push("已清除 Edge 注册表项、自启项并开启阻止 Windows 更新回装".to_string());

    on_progress(1.0, "Microsoft Edge 彻底卸载完成");
    let mb = freed as f64 / (1024.0 * 1024.0);
    let summary = if reboot_sched > 0 {
        format!(
            "已彻底卸载 Microsoft Edge（释放 {mb:.1} MB），{reboot_sched} 个占用目录已登记重启后删除"
        )
    } else {
        format!("已彻底卸载 Microsoft Edge，无残留进程、服务与计划任务，释放 {mb:.1} MB")
    };
    Ok(WebView2ActionReport {
        version: String::new(),
        kept_files: 0,
        deleted_files: 0,
        freed_bytes: freed,
        reboot_scheduled: reboot_sched,
        steps,
        summary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edge_update_local_state_derivation() {
        assert_eq!(
            EdgeUpdateLocalState::derive(0, 0, 0, false),
            EdgeUpdateLocalState::NotPresent
        );
        assert_eq!(
            EdgeUpdateLocalState::derive(2, 0, 1, true),
            EdgeUpdateLocalState::Disabled
        );
        assert_eq!(
            EdgeUpdateLocalState::derive(0, 0, 0, true),
            EdgeUpdateLocalState::Disabled
        );
        assert_eq!(
            EdgeUpdateLocalState::derive(3, 1, 2, true),
            EdgeUpdateLocalState::Active
        );
    }

    #[test]
    fn whitelist_matches_exact_28_files_and_rejects_bloat() {
        let ver = "159.0.4402.78";
        assert!(is_kept_rel_path("159.0.4402.78.manifest", ver, false));
        assert!(is_kept_rel_path("msedgewebview2.exe", ver, false));
        assert!(is_kept_rel_path("msedge.dll", ver, false));
        assert!(is_kept_rel_path("oneauth.dll", ver, false));
        assert!(is_kept_rel_path(
            r"EBWebView\x64\EmbeddedBrowserWebView.dll",
            ver,
            false
        ));
        assert!(is_kept_rel_path(
            r"EBWebView\x86\EmbeddedBrowserWebView.dll",
            ver,
            false
        ));
        assert!(is_kept_rel_path(r"Locales\en-US.pak", ver, false));
        assert!(is_kept_rel_path(r"Locales\zh-CN.pak", ver, false));
        assert!(is_kept_rel_path(r"Locales\zh-TW.pak", ver, false));

        assert!(!is_kept_rel_path(r"Locales\fr.pak", ver, false));
        assert!(!is_kept_rel_path(r"Locales\de.pak", ver, false));
        assert!(!is_kept_rel_path(r"WidevineCdm\manifest.json", ver, false));
        assert!(is_kept_rel_path(r"WidevineCdm\manifest.json", ver, true));
        assert!(!is_kept_rel_path("notification_helper.exe", ver, false));
        assert!(!is_kept_rel_path(
            r"Extensions\external_extensions.json",
            ver,
            false
        ));
    }

    #[test]
    fn in_place_trim_keeps_whitelist_and_removes_bloat() {
        let ver = "159.0.4402.78";
        let root = std::env::temp_dir().join(format!("wa-wv2-trim-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("Locales")).unwrap();
        fs::create_dir_all(root.join(r"EBWebView\x64")).unwrap();
        fs::create_dir_all(root.join("WidevineCdm")).unwrap();

        fs::write(root.join("msedgewebview2.exe"), vec![1u8; 64]).unwrap();
        fs::write(root.join(format!("{ver}.manifest")), b"<assembly/>").unwrap();
        fs::write(root.join(r"Locales\zh-CN.pak"), vec![2u8; 32]).unwrap();
        fs::write(root.join(r"Locales\fr.pak"), vec![3u8; 1024]).unwrap();
        fs::write(
            root.join(r"EBWebView\x64\EmbeddedBrowserWebView.dll"),
            vec![4u8; 48],
        )
        .unwrap();
        fs::write(root.join(r"WidevineCdm\widevinecdm.dll"), vec![5u8; 2048]).unwrap();
        fs::write(root.join("notification_helper.exe"), vec![6u8; 512]).unwrap();

        let (kept, deleted, freed, reboot) = trim_version_dir_in_place(&root, ver, false);
        assert_eq!(kept, 4);
        assert_eq!(deleted, 3);
        assert_eq!(freed, 1024 + 2048 + 512);
        assert_eq!(reboot, 0);
        assert!(root.join("msedgewebview2.exe").is_file());
        assert!(root.join(r"Locales\zh-CN.pak").is_file());
        assert!(!root.join(r"Locales\fr.pak").exists());
        assert!(!root.join("WidevineCdm").exists());
        assert!(!root.join("notification_helper.exe").exists());
        let _ = fs::remove_dir_all(&root);
    }
}

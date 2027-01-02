//! Command-based & utility system tweaks from Win11EasyConfig (clean-room Rust):
//! - System switches: VBS, TCP BBR2, DEP, Reserved Storage, Hibernate (also
//!   covers Dism++ #155 without duplication), Memory Compression, Application
//!   PreLaunch, Page Combining, UCPD driver, SearchHost outbound firewall block.
//! - Numeric settings: MMAgent MaxOperationAPIFiles (1..8192, default 512,
//!   fixing the upstream parsing bug) & Remote Desktop port (1000..65535,
//!   default 3389, with optional inbound firewall rule sync).
//! - Read-only Edge & WebView2 channel/version detector.
//! - System maintenance actions (Empty Recycle Bin, Restart Explorer, Refresh
//!   Icon Cache, Flush DNS) and 16 quick system management launchers.

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

use wa_win::reg::{RegData, RegKey, RegRoot, RegView};

use crate::catalog::{RestartNeed, RiskLevel};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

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

// =============================================================================
// 1. System command switches (10 items)
// =============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum SysSwitchId {
    PcaSvc,
    DpsSvc,
    SysMainSvc,
    WSearchSvc,
    Vbs,
    Bbr2,
    Dep,
    ReservedStorage,
    Hibernate,
    MemoryCompression,
    AppPreLaunch,
    PageCombining,
    UcpdDriver,
    BlockSearchFirewall,
}

impl SysSwitchId {
    pub const ALL: [Self; 14] = [
        Self::PcaSvc,
        Self::DpsSvc,
        Self::SysMainSvc,
        Self::WSearchSvc,
        Self::Vbs,
        Self::Bbr2,
        Self::Dep,
        Self::ReservedStorage,
        Self::Hibernate,
        Self::MemoryCompression,
        Self::AppPreLaunch,
        Self::PageCombining,
        Self::UcpdDriver,
        Self::BlockSearchFirewall,
    ];

    pub fn meta(self) -> SysSwitchMeta {
        match self {
            Self::PcaSvc => SysSwitchMeta {
                id: self,
                title_zh: "程序兼容性助手服务（PcaSvc）",
                title_en: "Program Compatibility Assistant (PcaSvc)",
                summary_zh: "控制程序兼容性助手服务（PcaSvc）的启停与启动类型",
                summary_en: "Toggle Program Compatibility Assistant service (PcaSvc)",
                first_zh: "启用并运行",
                first_en: "Enable & Start",
                second_zh: "停止并禁用",
                second_en: "Stop & Disable",
                risk: RiskLevel::Safe,
                restart: RestartNeed::None,
            },
            Self::DpsSvc => SysSwitchMeta {
                id: self,
                title_zh: "诊断策略服务（DPS）",
                title_en: "Diagnostic Policy Service (DPS)",
                summary_zh: "控制 Windows 诊断策略服务（DPS）的启停与启动类型",
                summary_en: "Toggle Diagnostic Policy Service (DPS)",
                first_zh: "启用并运行",
                first_en: "Enable & Start",
                second_zh: "停止并禁用",
                second_en: "Stop & Disable",
                risk: RiskLevel::Safe,
                restart: RestartNeed::None,
            },
            Self::SysMainSvc => SysSwitchMeta {
                id: self,
                title_zh: "SysMain 服务（超级预读）",
                title_en: "SysMain Service (Superfetch)",
                summary_zh: "控制 SysMain 服务；关闭后下方 MMAgent 内存压缩、应用预启动与预取设置将不可调整",
                summary_en: "Toggle SysMain service (required for MMAgent compression/prelaunch)",
                first_zh: "启用并运行",
                first_en: "Enable & Start",
                second_zh: "停止并禁用",
                second_en: "Stop & Disable",
                risk: RiskLevel::Safe,
                restart: RestartNeed::None,
            },
            Self::WSearchSvc => SysSwitchMeta {
                id: self,
                title_zh: "Windows Search 搜索索引服务",
                title_en: "Windows Search Indexing Service (WSearch)",
                summary_zh: "停止并禁用可减少后台磁盘索引占用，恢复则设为延迟自动并启动",
                summary_en: "Stop & disable or restore Windows Search indexing service (WSearch)",
                first_zh: "延迟自动并启动",
                first_en: "Restore & Start",
                second_zh: "停止并禁用",
                second_en: "Stop & Disable",
                risk: RiskLevel::Advanced,
                restart: RestartNeed::None,
            },
            Self::Vbs => SysSwitchMeta {
                id: self,
                title_zh: "基于虚拟化的安全性（VBS）",
                title_en: "Virtualization-based Security (VBS)",
                summary_zh: "高危：修改 DeviceGuard 策略与 BCD hypervisorlaunchtype/vsmlaunchtype（关闭可提升部分游戏帧率，但会降低内核安全并停用 WSL2/Hyper-V）",
                summary_en: "Toggle DeviceGuard policy and BCD hypervisorlaunchtype/vsmlaunchtype",
                first_zh: "由系统决定（默认）",
                first_en: "System default",
                second_zh: "强制禁用（高危）",
                second_en: "Force disable",
                risk: RiskLevel::High,
                restart: RestartNeed::Reboot,
            },
            Self::Bbr2 => SysSwitchMeta {
                id: self,
                title_zh: "TCP 网络拥塞控制（BBR2）",
                title_en: "TCP Congestion Provider (BBR2)",
                summary_zh: "将 5 个 TCP 模板切换为 BBR2 并关闭 Loopback Large MTU（规避 Steam/VSCode 冲突），或恢复系统默认 CUBIC",
                summary_en: "Switch 5 TCP templates to BBR2 (with loopbacklargemtu disabled) or restore CUBIC",
                first_zh: "系统默认（CUBIC）",
                first_en: "Default (CUBIC)",
                second_zh: "开启 BBR2",
                second_en: "Enable BBR2",
                risk: RiskLevel::Advanced,
                restart: RestartNeed::None,
            },
            Self::Dep => SysSwitchMeta {
                id: self,
                title_zh: "数据执行保护（DEP）",
                title_en: "Data Execution Prevention (DEP)",
                summary_zh: "高危：修改 BCD nx 策略（OptIn / AlwaysOff；开启 UEFI 安全启动时可能被系统拒绝）",
                summary_en: "Toggle BCD nx policy between OptIn and AlwaysOff",
                first_zh: "启用（OptIn）",
                first_en: "Enabled (OptIn)",
                second_zh: "关闭（AlwaysOff）",
                second_en: "Disabled (AlwaysOff)",
                risk: RiskLevel::High,
                restart: RestartNeed::Reboot,
            },
            Self::ReservedStorage => SysSwitchMeta {
                id: self,
                title_zh: "Windows 系统保留的存储",
                title_en: "Windows Reserved Storage",
                summary_zh: "通过 DISM 关闭或开启约 7GB 的更新预留存储空间（释放 C 盘空间）",
                summary_en: "Enable or disable Windows Reserved Storage via DISM",
                first_zh: "启用（默认）",
                first_en: "Enabled",
                second_zh: "禁用释放空间",
                second_en: "Disabled",
                risk: RiskLevel::Advanced,
                restart: RestartNeed::None,
            },
            Self::Hibernate => SysSwitchMeta {
                id: self,
                title_zh: "系统休眠（hiberfil.sys）",
                title_en: "System Hibernation (hiberfil.sys)",
                summary_zh: "执行 powercfg /h on|off；关闭可释放数 GB C 盘空间，但会同时停用「快速启动」",
                summary_en: "Toggle powercfg /h (disabling frees hiberfil.sys and disables Fast Startup)",
                first_zh: "开启休眠",
                first_en: "Enabled",
                second_zh: "关闭休眠",
                second_en: "Disabled",
                risk: RiskLevel::Safe,
                restart: RestartNeed::None,
            },
            Self::MemoryCompression => SysSwitchMeta {
                id: self,
                title_zh: "内存压缩（MMAgent）",
                title_en: "Memory Compression (MMAgent)",
                summary_zh: "小内存机器建议开启；32GB+ 大内存游戏主机关闭可减少少量 CPU 压缩开销",
                summary_en: "Toggle Windows Memory Compression via MMAgent",
                first_zh: "开启（默认）",
                first_en: "Enabled",
                second_zh: "关闭",
                second_en: "Disabled",
                risk: RiskLevel::Safe,
                restart: RestartNeed::None,
            },
            Self::AppPreLaunch => SysSwitchMeta {
                id: self,
                title_zh: "应用预启动（ApplicationPreLaunch）",
                title_en: "Application PreLaunch (MMAgent)",
                summary_zh: "控制 Windows 是否在后台提前预热常用应用（依赖 SysMain 服务）",
                summary_en: "Toggle MMAgent ApplicationPreLaunch (requires SysMain)",
                first_zh: "开启（默认）",
                first_en: "Enabled",
                second_zh: "关闭",
                second_en: "Disabled",
                risk: RiskLevel::Safe,
                restart: RestartNeed::None,
            },
            Self::PageCombining => SysSwitchMeta {
                id: self,
                title_zh: "内存页面合并（PageCombining）",
                title_en: "Memory Page Combining (MMAgent)",
                summary_zh: "控制内核是否扫描合并相同物理内存页（关闭可减少后台扫描延迟）",
                summary_en: "Toggle MMAgent Memory Page Combining",
                first_zh: "开启",
                first_en: "Enabled",
                second_zh: "关闭",
                second_en: "Disabled",
                risk: RiskLevel::Safe,
                restart: RestartNeed::None,
            },
            Self::UcpdDriver => SysSwitchMeta {
                id: self,
                title_zh: "微软 UCPD 默认应用保护驱动",
                title_en: "Microsoft UCPD Driver",
                summary_zh: "高危：禁用 UCPD 驱动与 UCPD velocity 计划任务（解除对部分默认浏览器/PDF 注册表键的拦截，需重启）",
                summary_en: "Disable or restore UCPD driver and scheduled task (requires reboot)",
                first_zh: "系统默认（启用）",
                first_en: "Enabled",
                second_zh: "禁用 UCPD",
                second_en: "Disabled",
                risk: RiskLevel::High,
                restart: RestartNeed::Reboot,
            },
            Self::BlockSearchFirewall => SysSwitchMeta {
                id: self,
                title_zh: "防火墙阻止 Windows 搜索联网",
                title_en: "Firewall block Windows SearchHost outbound",
                summary_zh: "添加或移除 Windows 防火墙出站规则阻止 SearchHost.exe 联网请求",
                summary_en: "Add or remove outbound firewall rule blocking SearchHost.exe",
                first_zh: "允许联网（默认）",
                first_en: "Allowed",
                second_zh: "防火墙阻止",
                second_en: "Blocked",
                risk: RiskLevel::Advanced,
                restart: RestartNeed::None,
            },
        }
    }

    pub fn os_requirement(self) -> crate::OsRequirement {
        use crate::OsRequirement;
        match self {
            Self::Bbr2 => OsRequirement::Win11_22H2Plus,
            Self::ReservedStorage => OsRequirement::MinBuild {
                min: 18362,
                label_zh: "需 Win10 1903 及以上版本",
                label_en: "Requires Windows 10 1903 or later",
            },
            _ => OsRequirement::AnyWin10Plus,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SysSwitchMeta {
    pub id: SysSwitchId,
    pub title_zh: &'static str,
    pub title_en: &'static str,
    pub summary_zh: &'static str,
    pub summary_en: &'static str,
    pub first_zh: &'static str,
    pub first_en: &'static str,
    pub second_zh: &'static str,
    pub second_en: &'static str,
    pub risk: RiskLevel,
    pub restart: RestartNeed,
}

#[derive(Clone, Debug)]
pub struct SysSwitchStatus {
    pub meta: SysSwitchMeta,
    /// `Some(true)` = first option active, `Some(false)` = second option active, `None` = unknown/unavailable.
    pub is_first: Option<bool>,
    pub detail_zh: String,
    pub compat: crate::CompatOutcome,
}

#[derive(Clone, Debug, Default)]
pub struct EdgeStatus {
    pub stable: Option<String>,
    pub beta: Option<String>,
    pub dev: Option<String>,
    pub canary: Option<String>,
    pub webview2_machine: Option<String>,
    pub webview2_user: Option<String>,
    pub startup_disabled: bool,
    pub services_disabled: bool,
    pub services_summary: String,
}

#[derive(Clone, Debug)]
pub struct SysActionsSnapshot {
    pub switches: Vec<SysSwitchStatus>,
    pub sysmain_running: bool,
    pub app_launch_prefetching: Option<bool>,
    pub max_prefetch_files: Option<u32>,
    pub rdp_port: u32,
    pub edge: EdgeStatus,
}

// --- MMAgent probe (fixes upstream regex parsing bug!) ----------------------

#[derive(Default)]
struct MmAgentInfo {
    memory_compression: Option<bool>,
    app_prelaunch: Option<bool>,
    app_launch_prefetching: Option<bool>,
    page_combining: Option<bool>,
    max_operation_api_files: Option<u32>,
}

fn parse_mmagent_output(text: &str) -> MmAgentInfo {
    let mut info = MmAgentInfo::default();
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "MemoryCompression" => info.memory_compression = parse_bool(val),
            "ApplicationPreLaunch" => info.app_prelaunch = parse_bool(val),
            "ApplicationLaunchPrefetching" => info.app_launch_prefetching = parse_bool(val),
            "PageCombining" => info.page_combining = parse_bool(val),
            "MaxOperationAPIFiles" => info.max_operation_api_files = val.parse::<u32>().ok(),
            _ => {}
        }
    }
    info
}

fn probe_service_active(name: &str) -> Option<bool> {
    match wa_win::svc::query_service(name) {
        Ok(info) => Some(info.start_type != wa_win::svc::ServiceStartType::Disabled),
        Err(_) => None,
    }
}

fn probe_service_running(name: &str) -> bool {
    wa_win::svc::query_service(name)
        .map(|i| i.state == wa_win::svc::ServiceState::Running)
        .unwrap_or(false)
}

fn parse_bool(s: &str) -> Option<bool> {
    if s.eq_ignore_ascii_case("true") {
        Some(true)
    } else if s.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        None
    }
}

fn read_mmagent() -> MmAgentInfo {
    match run_ps("Get-MMAgent") {
        Ok((0, out, _)) => parse_mmagent_output(&out),
        _ => MmAgentInfo::default(),
    }
}

fn probe_vbs_disabled(bcd_out: Option<&str>) -> Option<bool> {
    let p_key = r"SOFTWARE\Policies\Microsoft\Windows\DeviceGuard";
    let s_key = r"SYSTEM\CurrentControlSet\Control\DeviceGuard";
    let v1 = wa_win::reg::try_read_value(
        RegRoot::LocalMachine,
        p_key,
        "EnableVirtualizationBasedSecurity",
        RegView::View64,
    )
    .ok()
    .flatten();
    let v2 = wa_win::reg::try_read_value(
        RegRoot::LocalMachine,
        p_key,
        "HVCIMATRequired",
        RegView::View64,
    )
    .ok()
    .flatten();
    let v3 =
        wa_win::reg::try_read_value(RegRoot::LocalMachine, p_key, "LsaCfgFlags", RegView::View64)
            .ok()
            .flatten();
    let v4 = wa_win::reg::try_read_value(
        RegRoot::LocalMachine,
        s_key,
        "EnableVirtualizationBasedSecurity",
        RegView::View64,
    )
    .ok()
    .flatten();
    let reg_off = matches!(v1, Some(RegData::Dword(0)))
        && matches!(v2, Some(RegData::Dword(0)))
        && matches!(v3, Some(RegData::Dword(0)))
        && matches!(v4, Some(RegData::Dword(0)));
    let bcd = bcd_out?;
    let bcd_off = bcd.lines().any(|l| {
        let lower = l.trim_start().to_ascii_lowercase();
        lower.contains("hypervisorlaunchtype") && lower.contains("off")
    });
    Some(reg_off && bcd_off)
}

fn probe_bbr2_enabled() -> Option<bool> {
    match run_hidden("netsh.exe", &["int", "tcp", "show", "supplemental"]) {
        Ok((0, out, _)) => Some(out.to_ascii_lowercase().contains("bbr2")),
        _ => None,
    }
}

fn probe_dep_disabled(bcd_out: Option<&str>) -> Option<bool> {
    let bcd = bcd_out?;
    let off = bcd.lines().any(|l| {
        let lower = l.trim_start().to_ascii_lowercase();
        lower.starts_with("nx") && lower.contains("alwaysoff")
    });
    Some(off)
}

/// Fast registry-first probe for Windows Reserved Storage (<1 ms instead of
/// launching slow `dism.exe /Get-ReservedStorageState`).
fn probe_reserved_storage_enabled() -> Option<bool> {
    match wa_win::reg::try_read_value(
        RegRoot::LocalMachine,
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\ReserveManager",
        "ShippedWithReserves",
        RegView::View64,
    ) {
        Ok(Some(RegData::Dword(v))) => Some(v != 0),
        _ => None,
    }
}

fn probe_hibernate_enabled() -> bool {
    let sys_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
    Path::new(&format!(r"{sys_drive}\hiberfil.sys")).exists()
}

fn probe_ucpd_disabled() -> Option<bool> {
    match wa_win::reg::try_read_value(
        RegRoot::LocalMachine,
        r"SYSTEM\CurrentControlSet\Services\UCPD",
        "Start",
        RegView::View64,
    ) {
        Ok(Some(RegData::Dword(4))) => Some(true),
        Ok(Some(RegData::Dword(_))) => Some(false),
        _ => None,
    }
}

/// Fast registry probe for the SearchHost/SearchApp outbound firewall rule
/// (<2 ms instead of spawning a second cold PowerShell process).
fn probe_search_firewall_blocked() -> Option<bool> {
    let key = RegKey::open_read(
        RegRoot::LocalMachine,
        r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules",
        RegView::View64,
    )
    .ok()?;
    let values = key.enum_values().ok()?;
    let found = values.iter().any(|v| match &v.data {
        RegData::String(s) | RegData::ExpandString(s) => s.contains("Name=阻止Windows搜索联网"),
        _ => false,
    });
    Some(found)
}

fn read_rdp_port() -> u32 {
    match wa_win::reg::try_read_value(
        RegRoot::LocalMachine,
        r"SYSTEM\CurrentControlSet\Control\Terminal Server\WinStations\RDP-Tcp",
        "PortNumber",
        RegView::View64,
    ) {
        Ok(Some(RegData::Dword(p))) if (1000..=65535).contains(&p) => p,
        _ => 3389,
    }
}

fn read_str(root: RegRoot, subkey: &str, name: &str) -> Option<String> {
    match wa_win::reg::try_read_value(root, subkey, name, RegView::View64) {
        Ok(Some(RegData::String(s))) if !s.trim().is_empty() => Some(s.trim().to_string()),
        _ => None,
    }
}

pub fn read_edge_status() -> EdgeStatus {
    let stable = read_str(RegRoot::LocalMachine, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge", "Version")
        .or_else(|| read_str(RegRoot::LocalMachine, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\{224D921D-4786-3747-81C8-3C2A7897068A}", "DisplayVersion").map(|v| format!("{v} (企业版)")))
        .or_else(|| read_str(RegRoot::LocalMachine, r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{56EB18F8-B008-4CBD-B6D2-8C97FE7E9062}", "pv"));
    let beta = read_str(
        RegRoot::LocalMachine,
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge Beta",
        "Version",
    );
    let dev = read_str(
        RegRoot::LocalMachine,
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge Dev",
        "Version",
    );
    let canary = read_str(
        RegRoot::CurrentUser,
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge SxS",
        "Version",
    );
    let webview2_machine = read_str(
        RegRoot::LocalMachine,
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft EdgeWebView",
        "Version",
    );
    let webview2_user = read_str(
        RegRoot::CurrentUser,
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft EdgeWebView",
        "Version",
    );

    let boost_off = matches!(
        wa_win::reg::try_read_value(
            RegRoot::LocalMachine,
            r"SOFTWARE\Policies\Microsoft\Edge",
            "StartupBoostEnabled",
            RegView::View64,
        ),
        Ok(Some(RegData::Dword(0)))
    );
    let bg_off = matches!(
        wa_win::reg::try_read_value(
            RegRoot::LocalMachine,
            r"SOFTWARE\Policies\Microsoft\Edge",
            "BackgroundModeEnabled",
            RegView::View64,
        ),
        Ok(Some(RegData::Dword(0)))
    );
    let prelaunch_off = matches!(
        wa_win::reg::try_read_value(
            RegRoot::LocalMachine,
            r"SOFTWARE\Policies\Microsoft\MicrosoftEdge\Main",
            "AllowPrelaunch",
            RegView::View64,
        ),
        Ok(Some(RegData::Dword(0)))
    );
    let startup_disabled = boost_off && bg_off && prelaunch_off;

    let mut found_svcs = 0usize;
    let mut disabled_svcs = 0usize;
    let mut active_names = Vec::new();
    for svc in ["edgeupdate", "edgeupdatem", "MicrosoftEdgeElevationService"] {
        if let Ok(info) = wa_win::svc::query_service(svc) {
            found_svcs += 1;
            if info.start_type == wa_win::svc::ServiceStartType::Disabled {
                disabled_svcs += 1;
            } else {
                active_names.push(svc);
            }
        }
    }
    let services_disabled = found_svcs == 0 || disabled_svcs == found_svcs;
    let services_summary = if found_svcs == 0 {
        "系统未注册 Edge 更新/提权服务".to_string()
    } else if active_names.is_empty() {
        format!("全部 {found_svcs} 项 Edge 服务已停用")
    } else {
        format!("启用中：{}", active_names.join("、"))
    };

    EdgeStatus {
        stable,
        beta,
        dev,
        canary,
        webview2_machine,
        webview2_user,
        startup_disabled,
        services_disabled,
        services_summary,
    }
}

pub fn read_sys_actions_snapshot() -> SysActionsSnapshot {
    // Run the 3 remaining subprocess probes concurrently in parallel threads
    // while fast registry/SCM queries finish in <3 ms on the caller thread.
    let (mm, bcd_out, bbr2_on) = std::thread::scope(|s| {
        let h_mm = s.spawn(read_mmagent);
        let h_bcd = s.spawn(|| {
            run_hidden("bcdedit.exe", &["/enum", "{current}"])
                .ok()
                .and_then(|(c, out, _)| (c == 0).then_some(out))
        });
        let h_bbr = s.spawn(probe_bbr2_enabled);
        (
            h_mm.join().unwrap_or_default(),
            h_bcd.join().ok().flatten(),
            h_bbr.join().ok().flatten(),
        )
    });
    let pca_on = probe_service_active("PcaSvc");
    let dps_on = probe_service_active("DPS");
    let sysmain_running = probe_service_running("SysMain");
    let sysmain_on = probe_service_active("SysMain");
    let wsearch_on = probe_service_active("WSearch");
    let vbs_off = probe_vbs_disabled(bcd_out.as_deref());
    let dep_off = probe_dep_disabled(bcd_out.as_deref());
    let rs_on = probe_reserved_storage_enabled();
    let hib_on = probe_hibernate_enabled();
    let ucpd_off = probe_ucpd_disabled();
    let fw_blocked = probe_search_firewall_blocked();

    let build = crate::current_os_build();
    let mk = |id: SysSwitchId, raw_first: Option<bool>| {
        let meta = id.meta();
        let compat = wa_compat::check_requirement(id.os_requirement(), build);
        let is_first = if compat.supported { raw_first } else { None };
        let detail_zh = if !compat.supported {
            compat
                .reason_zh
                .clone()
                .unwrap_or_else(|| "当前系统版本不支持".to_string())
        } else {
            match is_first {
                Some(true) => format!("当前：{}", meta.first_zh),
                Some(false) => format!("当前：{}", meta.second_zh),
                None => "当前系统不支持或未安装该组件".to_string(),
            }
        };
        SysSwitchStatus {
            meta,
            is_first,
            detail_zh,
            compat,
        }
    };

    let switches = vec![
        mk(SysSwitchId::PcaSvc, pca_on),
        mk(SysSwitchId::DpsSvc, dps_on),
        mk(SysSwitchId::SysMainSvc, sysmain_on),
        mk(SysSwitchId::WSearchSvc, wsearch_on),
        mk(SysSwitchId::Vbs, vbs_off.map(|off| !off)),
        mk(SysSwitchId::Bbr2, bbr2_on.map(|on| !on)),
        mk(SysSwitchId::Dep, dep_off.map(|off| !off)),
        mk(SysSwitchId::ReservedStorage, rs_on),
        mk(SysSwitchId::Hibernate, Some(hib_on)),
        mk(SysSwitchId::MemoryCompression, mm.memory_compression),
        mk(SysSwitchId::AppPreLaunch, mm.app_prelaunch),
        mk(SysSwitchId::PageCombining, mm.page_combining),
        mk(SysSwitchId::UcpdDriver, ucpd_off.map(|off| !off)),
        mk(SysSwitchId::BlockSearchFirewall, fw_blocked.map(|b| !b)),
    ];

    SysActionsSnapshot {
        switches,
        sysmain_running,
        app_launch_prefetching: mm.app_launch_prefetching,
        max_prefetch_files: mm.max_operation_api_files,
        rdp_port: read_rdp_port(),
        edge: read_edge_status(),
    }
}

fn toggle_service(name: &str, enable: bool, delayed_auto: bool) -> Result<(), String> {
    if enable {
        wa_win::svc::set_start_type(name, wa_win::svc::ServiceStartType::Auto)
            .map_err(|e| format!("设置 {name} 启动类型失败：{e}"))?;
        if delayed_auto {
            let _ = wa_win::svc::set_delayed_auto_start(name, true);
        }
        wa_win::svc::start_service(name, 8_000)
            .map_err(|e| format!("启动 {name} 服务失败：{e}"))?;
    } else {
        let _ = wa_win::svc::stop_service(name, 8_000);
        wa_win::svc::set_start_type(name, wa_win::svc::ServiceStartType::Disabled)
            .map_err(|e| format!("禁用 {name} 服务失败：{e}"))?;
    }
    Ok(())
}

/// Apply a system switch (`choose_first = true` selects option 1, `false` selects option 2).
pub fn apply_sys_switch(id: SysSwitchId, choose_first: bool) -> Result<String, String> {
    let meta = id.meta();
    let compat = wa_compat::check_requirement(id.os_requirement(), crate::current_os_build());
    if !compat.supported {
        return Err(format!(
            "当前系统不适用「{}」：{}",
            meta.title_zh,
            compat.reason_zh.as_deref().unwrap_or("版本不兼容")
        ));
    }
    let chosen = if choose_first {
        meta.first_zh
    } else {
        meta.second_zh
    };
    match id {
        SysSwitchId::PcaSvc => {
            toggle_service("PcaSvc", choose_first, false)?;
            Ok(format!("已将「{}」设为「{chosen}」", meta.title_zh))
        }
        SysSwitchId::DpsSvc => {
            toggle_service("DPS", choose_first, false)?;
            Ok(format!("已将「{}」设为「{chosen}」", meta.title_zh))
        }
        SysSwitchId::SysMainSvc => {
            toggle_service("SysMain", choose_first, false)?;
            Ok(format!("已将「{}」设为「{chosen}」", meta.title_zh))
        }
        SysSwitchId::WSearchSvc => {
            toggle_service("WSearch", choose_first, true)?;
            Ok(format!("已将「{}」设为「{chosen}」", meta.title_zh))
        }
        SysSwitchId::Vbs => {
            let p_key = r"SOFTWARE\Policies\Microsoft\Windows\DeviceGuard";
            let s_key = r"SYSTEM\CurrentControlSet\Control\DeviceGuard";
            if choose_first {
                for name in [
                    "EnableVirtualizationBasedSecurity",
                    "HVCIMATRequired",
                    "LsaCfgFlags",
                ] {
                    wa_win::reg::delete_value(RegRoot::LocalMachine, p_key, name, RegView::View64)
                        .map_err(|e| format!("清理 DeviceGuard 策略失败：{e}"))?;
                }
                wa_win::reg::delete_value(
                    RegRoot::LocalMachine,
                    s_key,
                    "EnableVirtualizationBasedSecurity",
                    RegView::View64,
                )
                .map_err(|e| format!("清理 DeviceGuard 系统键失败：{e}"))?;
                let _ = run_hidden(
                    "bcdedit.exe",
                    &["/set", "{current}", "hypervisorlaunchtype", "auto"],
                );
                let _ = run_hidden(
                    "bcdedit.exe",
                    &["/set", "{current}", "vsmlaunchtype", "auto"],
                );
            } else {
                let kp = RegKey::create(RegRoot::LocalMachine, p_key, RegView::View64)
                    .map_err(|e| e.to_string())?;
                for name in [
                    "EnableVirtualizationBasedSecurity",
                    "HVCIMATRequired",
                    "LsaCfgFlags",
                ] {
                    kp.set_value(name, &RegData::Dword(0))
                        .map_err(|e| e.to_string())?;
                }
                let ks = RegKey::create(RegRoot::LocalMachine, s_key, RegView::View64)
                    .map_err(|e| e.to_string())?;
                ks.set_value("EnableVirtualizationBasedSecurity", &RegData::Dword(0))
                    .map_err(|e| e.to_string())?;
                let (c1, _, e1) = run_hidden(
                    "bcdedit.exe",
                    &["/set", "{current}", "hypervisorlaunchtype", "off"],
                )?;
                if c1 != 0 {
                    return Err(format!(
                        "bcdedit 设置 hypervisorlaunchtype 失败：{}",
                        e1.trim()
                    ));
                }
                let _ = run_hidden(
                    "bcdedit.exe",
                    &["/set", "{current}", "vsmlaunchtype", "off"],
                );
            }
            Ok(format!(
                "已将「{}」设为「{chosen}」（重启后生效）",
                meta.title_zh
            ))
        }
        SysSwitchId::Bbr2 => {
            if choose_first {
                for (tpl, alg) in [
                    ("Internet", "cubic"),
                    ("Datacenter", "cubic"),
                    ("Compat", "NewReno"),
                    ("DatacenterCustom", "cubic"),
                    ("InternetCustom", "cubic"),
                ] {
                    let _ = run_hidden(
                        "netsh.exe",
                        &[
                            "int",
                            "tcp",
                            "set",
                            "supplemental",
                            &format!("template={tpl}"),
                            &format!("congestionprovider={alg}"),
                        ],
                    );
                }
                let _ = run_hidden(
                    "netsh.exe",
                    &["int", "ipv4", "set", "global", "loopbacklargemtu=enable"],
                );
                let _ = run_hidden(
                    "netsh.exe",
                    &["int", "ipv6", "set", "global", "loopbacklargemtu=enable"],
                );
            } else {
                for tpl in [
                    "Internet",
                    "Datacenter",
                    "Compat",
                    "DatacenterCustom",
                    "InternetCustom",
                ] {
                    let (code, out, err) = run_hidden(
                        "netsh.exe",
                        &[
                            "int",
                            "tcp",
                            "set",
                            "supplemental",
                            &format!("template={tpl}"),
                            "congestionprovider=bbr2",
                        ],
                    )?;
                    if code != 0 && !out.contains("Ok") && !out.contains("确定") {
                        return Err(format!(
                            "当前系统不支持 BBR2 或模板 {tpl} 设置失败：{} {}",
                            out.trim(),
                            err.trim()
                        ));
                    }
                }
                let _ = run_hidden(
                    "netsh.exe",
                    &["int", "ipv4", "set", "global", "loopbacklargemtu=disabled"],
                );
                let _ = run_hidden(
                    "netsh.exe",
                    &["int", "ipv6", "set", "global", "loopbacklargemtu=disabled"],
                );
            }
            Ok(format!("已将「{}」设为「{chosen}」", meta.title_zh))
        }
        SysSwitchId::Dep => {
            let val = if choose_first { "OptIn" } else { "AlwaysOff" };
            let (code, out, err) = run_hidden("bcdedit.exe", &["/set", "{current}", "nx", val])?;
            if code != 0 {
                return Err(format!(
                    "bcdedit 修改 DEP 失败（可能受 UEFI 安全启动保护）：{} {}",
                    out.trim(),
                    err.trim()
                ));
            }
            Ok(format!(
                "已将「{}」设为「{chosen}」（重启后生效）",
                meta.title_zh
            ))
        }
        SysSwitchId::ReservedStorage => {
            let state = if choose_first {
                "/State:Enabled"
            } else {
                "/State:Disabled"
            };
            let (code, out, err) = run_hidden(
                "dism.exe",
                &["/English", "/Online", "/Set-ReservedStorageState", state],
            )?;
            if code != 0 {
                return Err(format!(
                    "DISM 修改保留存储失败：{} {}",
                    out.trim(),
                    err.trim()
                ));
            }
            Ok(format!("已将「{}」设为「{chosen}」", meta.title_zh))
        }
        SysSwitchId::Hibernate => {
            let arg = if choose_first { "on" } else { "off" };
            let (code, out, err) = run_hidden("powercfg.exe", &["/h", arg])?;
            if code != 0 {
                return Err(format!(
                    "powercfg /h {arg} 失败（硬件/固件可能不支持休眠）：{} {}",
                    out.trim(),
                    err.trim()
                ));
            }
            Ok(format!("已将「{}」设为「{chosen}」", meta.title_zh))
        }
        SysSwitchId::MemoryCompression => {
            let cmd = if choose_first {
                "Enable-MMAgent -mc"
            } else {
                "Disable-MMAgent -mc"
            };
            let (code, _, err) = run_ps(cmd)?;
            if code != 0 {
                return Err(format!(
                    "修改内存压缩失败（请确认 SysMain 服务已启用）：{}",
                    err.trim()
                ));
            }
            Ok(format!("已将「{}」设为「{chosen}」", meta.title_zh))
        }
        SysSwitchId::AppPreLaunch => {
            let cmd = if choose_first {
                "Enable-MMAgent -ApplicationPreLaunch"
            } else {
                "Disable-MMAgent -ApplicationPreLaunch"
            };
            let (code, _, err) = run_ps(cmd)?;
            if code != 0 {
                return Err(format!(
                    "修改应用预启动失败（请确认 SysMain 服务已启用）：{}",
                    err.trim()
                ));
            }
            Ok(format!("已将「{}」设为「{chosen}」", meta.title_zh))
        }
        SysSwitchId::PageCombining => {
            let cmd = if choose_first {
                "Enable-MMAgent -PageCombining"
            } else {
                "Disable-MMAgent -PageCombining"
            };
            let (code, _, err) = run_ps(cmd)?;
            if code != 0 {
                return Err(format!("修改内存页面合并失败：{}", err.trim()));
            }
            Ok(format!("已将「{}」设为「{chosen}」", meta.title_zh))
        }
        SysSwitchId::UcpdDriver => {
            if choose_first {
                let _ = run_hidden("sc.exe", &["config", "UCPD", "start=", "system"]);
                let _ = run_hidden(
                    "schtasks.exe",
                    &[
                        "/change",
                        "/enable",
                        "/tn",
                        r"\Microsoft\Windows\AppxDeploymentClient\UCPD velocity",
                    ],
                );
            } else {
                let (code, out, err) =
                    run_hidden("sc.exe", &["config", "UCPD", "start=", "disabled"])?;
                if code != 0 {
                    return Err(format!("禁用 UCPD 驱动失败：{} {}", out.trim(), err.trim()));
                }
                let _ = run_hidden(
                    "schtasks.exe",
                    &[
                        "/change",
                        "/disable",
                        "/tn",
                        r"\Microsoft\Windows\AppxDeploymentClient\UCPD velocity",
                    ],
                );
            }
            Ok(format!(
                "已将「{}」设为「{chosen}」（重启后生效）",
                meta.title_zh
            ))
        }
        SysSwitchId::BlockSearchFirewall => {
            if choose_first {
                let (code, _, err) = run_ps(
                    "Remove-NetFirewallRule -DisplayName '阻止Windows搜索联网' -ErrorAction SilentlyContinue",
                )?;
                if code != 0 {
                    return Err(format!("移除防火墙规则失败：{}", err.trim()));
                }
            } else {
                let script = r#"$p = Get-ChildItem -Path "$env:SystemRoot\SystemApps" -Include "SearchHost.exe","SearchApp.exe" -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName; if (-not $p) { throw '未找到 SearchHost.exe 或 SearchApp.exe' }; Remove-NetFirewallRule -DisplayName '阻止Windows搜索联网' -ErrorAction SilentlyContinue; New-NetFirewallRule -DisplayName '阻止Windows搜索联网' -Direction Outbound -Program $p -Action Block | Out-Null"#;
                let (code, _, err) = run_ps(script)?;
                if code != 0 {
                    return Err(format!("添加防火墙阻止规则失败：{}", err.trim()));
                }
            }
            Ok(format!("已将「{}」设为「{chosen}」", meta.title_zh))
        }
    }
}

pub fn set_max_prefetch_files(count: u32) -> Result<String, String> {
    if !(1..=8192).contains(&count) {
        return Err("最大预取文件数必须在 1 到 8192 之间".to_string());
    }
    let (code, _, err) = run_ps(&format!("Set-MMAgent -MaxOperationAPIFiles {count}"))?;
    if code != 0 {
        return Err(format!("设置最大预取文件数失败：{}", err.trim()));
    }
    Ok(format!("已将最大预取文件数设为 {count}"))
}

pub fn set_rdp_port(port: u32, sync_firewall: bool) -> Result<String, String> {
    if !(1000..=65535).contains(&port) {
        return Err("远程桌面端口必须在 1000 到 65535 之间".to_string());
    }
    let key = RegKey::create(
        RegRoot::LocalMachine,
        r"SYSTEM\CurrentControlSet\Control\Terminal Server\WinStations\RDP-Tcp",
        RegView::View64,
    )
    .map_err(|e| format!("打开 RDP 端口注册表键失败：{e}"))?;
    key.set_value("PortNumber", &RegData::Dword(port))
        .map_err(|e| format!("写入 RDP 端口失败：{e}"))?;
    if sync_firewall {
        let script = format!(
            "Remove-NetFirewallRule -DisplayName 'RDPPORTLatest-TCP-In','RDPPORTLatest-UDP-In' -ErrorAction SilentlyContinue; \
             New-NetFirewallRule -DisplayName 'RDPPORTLatest-TCP-In' -Direction Inbound -Protocol TCP -LocalPort {port} -Action Allow | Out-Null; \
             New-NetFirewallRule -DisplayName 'RDPPORTLatest-UDP-In' -Direction Inbound -Protocol UDP -LocalPort {port} -Action Allow | Out-Null"
        );
        let (code, _, err) = run_ps(&script)?;
        if code != 0 {
            return Err(format!(
                "RDP 端口已改为 {port}，但同步防火墙规则失败：{}",
                err.trim()
            ));
        }
        Ok(format!(
            "已将远程桌面端口改为 {port} 并同步防火墙入站规则（重启生效）"
        ))
    } else {
        Ok(format!("已将远程桌面端口改为 {port}（重启生效）"))
    }
}

// =============================================================================
// 2. Maintenance actions & 16 Quick System Launchers
// =============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaintAction {
    EmptyRecycleBin,
    RestartExplorer,
    RefreshIconCache,
    FlushDns,
    ClearEventLogs,
}

pub fn run_maint_action(action: MaintAction) -> Result<String, String> {
    match action {
        MaintAction::EmptyRecycleBin => {
            wa_win::shell::empty_recycle_bin().map_err(|e| format!("清空回收站失败：{e}"))?;
            Ok("已清空回收站".to_string())
        }
        MaintAction::RestartExplorer => {
            wa_win::shell::restart_explorer().map_err(|e| format!("重启资源管理器失败：{e}"))?;
            Ok("已重启文件资源管理器".to_string())
        }
        MaintAction::RefreshIconCache => {
            wa_win::shell::refresh_icon_cache();
            Ok("已刷新系统图标与关联缓存".to_string())
        }
        MaintAction::FlushDns => {
            let (code, _, err) = run_hidden("ipconfig.exe", &["/flushdns"])?;
            if code != 0 {
                return Err(format!("刷新 DNS 缓存失败：{}", err.trim()));
            }
            Ok("已刷新 Windows DNS 解析缓存".to_string())
        }
        MaintAction::ClearEventLogs => {
            // Enumerate all active Windows Event Logs and clear them cleanly via `wevtutil`
            // (safer than force-killing mmc.exe and deleting winevt\Logs).
            let script = r#"$cleared = 0; foreach ($log in (wevtutil.exe el 2>$null)) { if ($log) { wevtutil.exe cl "$log" 2>$null; if ($LASTEXITCODE -eq 0) { $cleared++ } } }; Write-Output $cleared"#;
            let (code, out, err) = run_ps(script)?;
            if code != 0 {
                return Err(format!("清除系统事件日志失败：{}", err.trim()));
            }
            let n = out.trim().parse::<u32>().unwrap_or(0);
            if n == 0 {
                return Err("未能清空任何事件日志通道（请确认以管理员身份运行）".to_string());
            }
            Ok(format!("已清除系统事件日志（共清空 {n} 个通道）"))
        }
    }
}

// =============================================================================
// 3. Edge & WebView2 Management (Win11EasyConfig Form3 parity, HTTPS-only)
// =============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeChannel {
    Stable,
    Beta,
    Dev,
    Canary,
}

impl EdgeChannel {
    pub const ALL: [Self; 4] = [Self::Stable, Self::Beta, Self::Dev, Self::Canary];

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stable => "Edge 正式版 (Stable)",
            Self::Beta => "Edge 测试版 (Beta)",
            Self::Dev => "Edge 开发版 (Dev)",
            Self::Canary => "Edge 金丝雀版 (Canary)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeAction {
    SetStartupDisabled(bool),
    SetServicesDisabled(bool),
    DisableAutoUpdate,
    UninstallEdge(EdgeChannel),
    UninstallWebView2 { machine: bool },
}

pub fn run_edge_action(action: EdgeAction) -> Result<String, String> {
    match action {
        EdgeAction::SetStartupDisabled(disable) => {
            let edge_pol = r"SOFTWARE\Policies\Microsoft\Edge";
            let main_pol = r"SOFTWARE\Policies\Microsoft\MicrosoftEdge\Main";
            if disable {
                let k1 = RegKey::create(RegRoot::LocalMachine, edge_pol, RegView::View64)
                    .map_err(|e| format!("写入 Edge 策略失败：{e}"))?;
                k1.set_value("StartupBoostEnabled", &RegData::Dword(0))
                    .map_err(|e| e.to_string())?;
                k1.set_value("BackgroundModeEnabled", &RegData::Dword(0))
                    .map_err(|e| e.to_string())?;
                let k2 = RegKey::create(RegRoot::LocalMachine, main_pol, RegView::View64)
                    .map_err(|e| format!("写入 Edge 预加载策略失败：{e}"))?;
                k2.set_value("AllowPrelaunch", &RegData::Dword(0))
                    .map_err(|e| e.to_string())?;
                k2.set_value("AllowTabPreloading", &RegData::Dword(0))
                    .map_err(|e| e.to_string())?;
                if let Ok(run_key) = RegKey::open_read(
                    RegRoot::CurrentUser,
                    r"Software\Microsoft\Windows\CurrentVersion\Run",
                    RegView::Native,
                ) && let Ok(vals) = run_key.enum_values()
                {
                    for v in vals {
                        let lower = v.name.to_ascii_lowercase();
                        if lower.contains("microsoft edge")
                            || lower.starts_with("microsoftedgeautolaunch")
                        {
                            let _ = wa_win::reg::delete_value(
                                RegRoot::CurrentUser,
                                r"Software\Microsoft\Windows\CurrentVersion\Run",
                                &v.name,
                                RegView::Native,
                            );
                        }
                    }
                }
                Ok("已禁用 Edge 开机自启、启动增强、后台常驻与标签页预加载".to_string())
            } else {
                for name in ["StartupBoostEnabled", "BackgroundModeEnabled"] {
                    let _ = wa_win::reg::delete_value(
                        RegRoot::LocalMachine,
                        edge_pol,
                        name,
                        RegView::View64,
                    );
                }
                for name in ["AllowPrelaunch", "AllowTabPreloading"] {
                    let _ = wa_win::reg::delete_value(
                        RegRoot::LocalMachine,
                        main_pol,
                        name,
                        RegView::View64,
                    );
                }
                Ok("已恢复 Edge 自启与预加载默认策略".to_string())
            }
        }
        EdgeAction::SetServicesDisabled(disable) => {
            let svcs = ["edgeupdate", "edgeupdatem", "MicrosoftEdgeElevationService"];
            let mut touched = 0usize;
            if disable {
                let _ = run_hidden("taskkill.exe", &["/F", "/IM", "MicrosoftEdgeUpdate.exe"]);
                for svc in svcs {
                    if wa_win::svc::query_service(svc).is_ok() {
                        let _ = wa_win::svc::stop_service(svc, 5_000);
                        if wa_win::svc::set_start_type(svc, wa_win::svc::ServiceStartType::Disabled)
                            .is_ok()
                        {
                            touched += 1;
                        }
                    }
                }
                let _ = run_ps(
                    r#"Get-ScheduledTask -ErrorAction SilentlyContinue | Where-Object { $_.TaskName -like '*MicrosoftEdge*' } | Disable-ScheduledTask -ErrorAction SilentlyContinue | Out-Null"#,
                );
                Ok(format!(
                    "已停用 Edge 更新与提权服务（共禁用 {touched} 项服务并停用相关计划任务）"
                ))
            } else {
                for svc in svcs {
                    if wa_win::svc::query_service(svc).is_ok()
                        && wa_win::svc::set_start_type(svc, wa_win::svc::ServiceStartType::Demand)
                            .is_ok()
                    {
                        touched += 1;
                    }
                }
                let _ = run_ps(
                    r#"Get-ScheduledTask -ErrorAction SilentlyContinue | Where-Object { $_.TaskName -like '*MicrosoftEdge*' } | Enable-ScheduledTask -ErrorAction SilentlyContinue | Out-Null"#,
                );
                Ok(format!(
                    "已恢复 Edge 更新与提权服务为手动启动（共恢复 {touched} 项服务及相关计划任务）"
                ))
            }
        }
        EdgeAction::DisableAutoUpdate => {
            let _ = run_hidden("taskkill.exe", &["/F", "/IM", "MicrosoftEdgeUpdate.exe"]);
            for svc in ["MicrosoftEdgeElevationService", "edgeupdate", "edgeupdatem"] {
                let _ = wa_win::svc::stop_service(svc, 5_000);
                let _ = wa_win::svc::set_start_type(svc, wa_win::svc::ServiceStartType::Disabled);
            }
            let _ = run_ps(
                r#"Get-ScheduledTask -ErrorAction SilentlyContinue | Where-Object { $_.TaskName -like '*MicrosoftEdge*' } | Disable-ScheduledTask -ErrorAction SilentlyContinue | Out-Null"#,
            );
            let _ = wa_win::reg::delete_value(
                RegRoot::CurrentUser,
                r"Software\Microsoft\Windows\CurrentVersion\Run",
                "Microsoft Edge Update",
                RegView::Native,
            );
            Ok("已停用 Edge 与 WebView2 自动更新服务、计划任务与自启项".to_string())
        }
        EdgeAction::UninstallEdge(ch) => {
            let (root, key) = match ch {
                EdgeChannel::Stable => (
                    RegRoot::LocalMachine,
                    r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge",
                ),
                EdgeChannel::Beta => (
                    RegRoot::LocalMachine,
                    r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge Beta",
                ),
                EdgeChannel::Dev => (
                    RegRoot::LocalMachine,
                    r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge Dev",
                ),
                EdgeChannel::Canary => (
                    RegRoot::CurrentUser,
                    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge SxS",
                ),
            };
            let Some(uninst) = read_str(root, key, "UninstallString") else {
                return Err(format!("未检测到已安装的 {}", ch.label_zh()));
            };
            let _ = run_hidden("taskkill.exe", &["/F", "/IM", "msedge.exe"]);
            let full_cmd = if uninst.to_ascii_lowercase().contains("msiexec") {
                format!("{uninst} /quiet")
            } else {
                format!("{uninst} --force-uninstall")
            };
            let (code, _, err) = run_hidden("cmd.exe", &["/C", &full_cmd])?;
            if !matches!(code, 0 | 19 | 3010) {
                return Err(format!(
                    "卸载 {} 失败（退出码 {code}）：{}",
                    ch.label_zh(),
                    err.trim()
                ));
            }
            Ok(format!(
                "已执行卸载 {}（用户配置数据已保留）",
                ch.label_zh()
            ))
        }
        EdgeAction::UninstallWebView2 { machine } => {
            let (root, key, label) = if machine {
                (
                    RegRoot::LocalMachine,
                    r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft EdgeWebView",
                    "全局 WebView2",
                )
            } else {
                (
                    RegRoot::CurrentUser,
                    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft EdgeWebView",
                    "当前用户 WebView2",
                )
            };
            let Some(uninst) = read_str(root, key, "UninstallString") else {
                return Err(format!("未检测到已安装的{label}"));
            };
            for proc_name in ["msedgewebview2.exe", "Widgets.exe", "WidgetService.exe"] {
                let _ = run_hidden("taskkill.exe", &["/F", "/IM", proc_name]);
            }
            let full_cmd = format!("{uninst} --force-uninstall");
            let (code, _, err) = run_hidden("cmd.exe", &["/C", &full_cmd])?;
            if !matches!(code, 0 | 19 | 3010) {
                return Err(format!("卸载{label}失败（退出码 {code}）：{}", err.trim()));
            }
            Ok(format!("已执行卸载{label}"))
        }
    }
}

// =============================================================================
// 4. Hardware & OS Overview (re-exported from `crate::hardware`)
// =============================================================================

pub use crate::hardware::{
    AudioDetail, BoardDetail, CpuDetail, DiskDetail, GpuDetail, HardwareOverview,
    MemoryModuleDetail, MonitorDetail, NetAdapterDetail, read_hardware_overview,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuickTool {
    pub id: &'static str,
    pub label_zh: &'static str,
    pub label_en: &'static str,
    pub target: &'static str,
    pub args: &'static str,
}

pub const QUICK_TOOLS: &[QuickTool] = &[
    QuickTool {
        id: "control",
        label_zh: "控制面板",
        label_en: "Control Panel",
        target: "control.exe",
        args: "",
    },
    QuickTool {
        id: "settings",
        label_zh: "系统设置",
        label_en: "Windows Settings",
        target: "ms-settings:",
        args: "",
    },
    QuickTool {
        id: "ncpa",
        label_zh: "网络连接",
        label_en: "Network Connections",
        target: "control.exe",
        args: "ncpa.cpl",
    },
    QuickTool {
        id: "godmode",
        label_zh: "上帝模式",
        label_en: "God Mode",
        target: "explorer.exe",
        args: "shell:::{ED7BA470-8E54-465E-825C-99712043E01C}",
    },
    QuickTool {
        id: "diskmgmt",
        label_zh: "磁盘管理",
        label_en: "Disk Management",
        target: "mmc.exe",
        args: "diskmgmt.msc",
    },
    QuickTool {
        id: "devmgmt",
        label_zh: "设备管理器",
        label_en: "Device Manager",
        target: "mmc.exe",
        args: "devmgmt.msc",
    },
    QuickTool {
        id: "compmgmt",
        label_zh: "计算机管理",
        label_en: "Computer Management",
        target: "mmc.exe",
        args: "compmgmt.msc",
    },
    QuickTool {
        id: "eventvwr",
        label_zh: "事件查看器",
        label_en: "Event Viewer",
        target: "mmc.exe",
        args: "eventvwr.msc",
    },
    QuickTool {
        id: "perf",
        label_zh: "性能选项",
        label_en: "Performance Options",
        target: "SystemPropertiesPerformance.exe",
        args: "",
    },
    QuickTool {
        id: "appwiz",
        label_zh: "程序和功能",
        label_en: "Programs & Features",
        target: "control.exe",
        args: "appwiz.cpl",
    },
    QuickTool {
        id: "powercfg",
        label_zh: "经典电源选项",
        label_en: "Classic Power Options",
        target: "control.exe",
        args: "powercfg.cpl",
    },
    QuickTool {
        id: "deskicons",
        label_zh: "桌面图标设置",
        label_en: "Desktop Icon Settings",
        target: "rundll32.exe",
        args: "shell32.dll,Control_RunDLL desk.cpl,,0",
    },
    QuickTool {
        id: "firewall",
        label_zh: "防火墙状态",
        label_en: "Firewall Status",
        target: "control.exe",
        args: "firewall.cpl",
    },
    QuickTool {
        id: "wf",
        label_zh: "高级防火墙规则",
        label_en: "Advanced Firewall",
        target: "mmc.exe",
        args: "wf.msc",
    },
    QuickTool {
        id: "osk",
        label_zh: "屏幕键盘",
        label_en: "On-Screen Keyboard",
        target: "osk.exe",
        args: "",
    },
    QuickTool {
        id: "hosts",
        label_zh: "编辑 HOSTS 文件",
        label_en: "Edit HOSTS File",
        target: "notepad.exe",
        args: r"%SystemRoot%\System32\drivers\etc\hosts",
    },
];

pub fn launch_quick_tool(id: &str) -> Result<String, String> {
    let tool = QUICK_TOOLS
        .iter()
        .find(|t| t.id == id)
        .ok_or_else(|| format!("未知系统工具：{id}"))?;
    let sysroot = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    let resolved_args =
        if tool.target.eq_ignore_ascii_case("mmc.exe") && tool.args.ends_with(".msc") {
            format!(r#""{sysroot}\System32\{}""#, tool.args)
        } else if tool.args.contains("%SystemRoot%") {
            tool.args.replace("%SystemRoot%", &sysroot)
        } else {
            tool.args.to_string()
        };
    wa_win::shell::launch_shell_item(tool.target, &resolved_args).map_err(|e| {
        format!(
            "打开「{}」失败（{} {}）：{e}",
            tool.label_zh, tool.target, resolved_args
        )
    })?;
    Ok(format!("已打开「{}」", tool.label_zh))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mmagent_parser_extracts_all_fields_including_max_files() {
        let sample = "\
ApplicationLaunchPrefetching : True
ApplicationPreLaunch         : True
MaxOperationAPIFiles         : 512
MemoryCompression            : True
OperationAPI                 : True
PageCombining                : False
";
        let info = parse_mmagent_output(sample);
        assert_eq!(info.memory_compression, Some(true));
        assert_eq!(info.app_prelaunch, Some(true));
        assert_eq!(info.app_launch_prefetching, Some(true));
        assert_eq!(info.page_combining, Some(false));
        assert_eq!(info.max_operation_api_files, Some(512));
        assert_eq!(SysSwitchId::ALL.len(), 14);
    }

    #[test]
    fn quick_tools_are_unique_and_complete() {
        assert_eq!(QUICK_TOOLS.len(), 16);
        let mut ids = std::collections::HashSet::new();
        for t in QUICK_TOOLS {
            assert!(ids.insert(t.id), "duplicate quick tool id: {}", t.id);
        }
    }
}

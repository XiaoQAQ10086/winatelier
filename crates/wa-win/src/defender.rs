//! Read-only Windows Defender status probes and official security-center URI.
//!
//! Nothing in this module stops a service, terminates a protected process,
//! edits a registry value, or bypasses tamper protection. It only reads SCM,
//! the process list, and WMI `MSFT_MpComputerStatus` (through the inbox
//! CIM cmdlet in a hidden child process), plus opens Microsoft's own
//! `windowsdefender://` settings page for the user.

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows_sys::Win32::System::SystemInformation::GetTickCount64;

use crate::WinError;
use crate::svc::{ServiceStartType, ServiceState};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug)]
pub struct DefenderStatus {
    /// `WinDefend` exists as an SCM service (not guessed from registry `Start`).
    pub win_defend_exists: bool,
    pub win_defend_state: Option<ServiceState>,
    pub win_defend_start_type: Option<ServiceStartType>,
    /// Non-1060 SCM query error, if any.
    pub win_defend_error: Option<String>,
    pub engine_running: bool,
    pub engine_pid: Option<u32>,
    /// Actual WMI values. `None` means WMI could not be read; callers must
    /// never interpret that as "protection off".
    pub realtime_protection_enabled: Option<bool>,
    pub is_tamper_protected: Option<bool>,
    pub am_running_mode: Option<String>,
    pub wmi_error: Option<String>,
    pub checked_at: String,
}

#[derive(Clone, Debug, Default)]
struct WmiReading {
    realtime: Option<bool>,
    tamper: Option<bool>,
    mode: Option<String>,
    error: Option<String>,
}

fn powershell_exe() -> String {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    let path = format!(r"{root}\System32\WindowsPowerShell\v1.0\powershell.exe");
    if std::path::Path::new(&path).is_file() {
        path
    } else {
        "powershell.exe".to_string()
    }
}

fn wmi_script() -> &'static str {
    r#"$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[System.Text.Encoding]::UTF8; try { $s=$null; try { $s=Get-CimInstance -Namespace 'root/Microsoft/Windows/Defender' -ClassName 'MSFT_MpComputerStatus' -ErrorAction Stop } catch { $s=$null }; if($null -eq $s){ $s=Get-MpComputerStatus -ErrorAction Stop }; if($null -eq $s){'ERROR=Defender status returned no instance'; exit 1}; 'RTP=' + $(if($null -eq $s.RealTimeProtectionEnabled){'NULL'}else{[int][bool]$s.RealTimeProtectionEnabled}); 'TAMPER=' + $(if($null -eq $s.IsTamperProtected){'NULL'}else{[int][bool]$s.IsTamperProtected}); 'MODE=' + ([string]$s.AMRunningMode) } catch { 'ERROR=' + (($_.Exception.Message -replace '[\r\n]+',' ')); exit 1 }"#
}

fn capture_hidden(
    exe: &str,
    args: &[&str],
    timeout: Duration,
) -> Result<(i32, String, String), String> {
    let mut child = Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("无法启动只读 WMI 查询进程：{e}"))?;

    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| "无法读取 WMI 查询标准输出".to_string())?;
    let mut stderr = child
        .stderr
        .take()
        .ok_or_else(|| "无法读取 WMI 查询错误输出".to_string())?;
    let out_reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    });
    let err_reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stderr.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    });

    let deadline = Instant::now() + timeout;
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = out_reader.join();
                let _ = err_reader.join();
                return Err(format!("等待 WMI 查询失败：{e}"));
            }
        }
        if Instant::now() >= deadline {
            timed_out = true;
            let _ = child.kill();
            break child.wait().unwrap_or_default();
        }
        std::thread::sleep(Duration::from_millis(25));
    };

    let stdout = out_reader
        .join()
        .map_err(|_| "读取 WMI 输出线程异常".to_string())?;
    let stderr = err_reader
        .join()
        .map_err(|_| "读取 WMI 错误线程异常".to_string())?;
    if timed_out {
        return Err("WMI 查询超时（Defender WMI 提供程序未响应）".to_string());
    }
    Ok((status.code().unwrap_or(-1), stdout, stderr))
}

fn parse_wmi_output(stdout: &str) -> WmiReading {
    let mut reading = WmiReading::default();
    for raw in stdout.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if let Some(value) = line.strip_prefix("RTP=") {
            reading.realtime = match value.trim() {
                "1" => Some(true),
                "0" => Some(false),
                _ => None,
            };
        } else if let Some(value) = line.strip_prefix("TAMPER=") {
            reading.tamper = match value.trim() {
                "1" => Some(true),
                "0" => Some(false),
                _ => None,
            };
        } else if let Some(value) = line.strip_prefix("MODE=") {
            let value = value.trim();
            if !value.is_empty() {
                reading.mode = Some(value.to_string());
            }
        } else if let Some(value) = line.strip_prefix("ERROR=") {
            reading.error = Some(value.trim().to_string());
        }
    }
    if reading.error.is_none() && (reading.realtime.is_none() || reading.tamper.is_none()) {
        reading.error = Some("MSFT_MpComputerStatus 未返回完整字段".to_string());
    }
    reading
}

fn read_wmi() -> WmiReading {
    let exe = powershell_exe();
    let script = wmi_script();
    let result = capture_hidden(
        &exe,
        &[
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ],
        Duration::from_secs(8),
    );
    match result {
        Ok((code, stdout, stderr)) => {
            let mut reading = parse_wmi_output(&stdout);
            if code != 0 || reading.error.is_some() {
                let message = reading.error.take().unwrap_or_else(|| {
                    let err = stderr.trim();
                    if err.is_empty() {
                        format!("WMI 查询退出码 {code}")
                    } else {
                        err.lines()
                            .next()
                            .unwrap_or("WMI 查询失败")
                            .trim()
                            .to_string()
                    }
                });
                return WmiReading {
                    error: Some(message),
                    ..WmiReading::default()
                };
            }
            reading
        }
        Err(err) => WmiReading {
            error: Some(err),
            ..WmiReading::default()
        },
    }
}

/// Read-only snapshot of service, engine process, and real WMI protection
/// status. Missing WMI data is represented as `None` + `wmi_error`.
pub fn read_status() -> DefenderStatus {
    let (win_defend_exists, win_defend_state, win_defend_start_type, win_defend_error) =
        match crate::svc::query_service("WinDefend") {
            Ok(info) => (true, Some(info.state), Some(info.start_type), None),
            Err(err) if err.0 == 1060 => (false, None, None, None),
            Err(err) => (false, None, None, Some(err.to_string())),
        };
    let engine = crate::snapshot_processes()
        .into_iter()
        .find(|p| p.name.eq_ignore_ascii_case("MsMpEng.exe"));
    let wmi = read_wmi();
    DefenderStatus {
        win_defend_exists,
        win_defend_state,
        win_defend_start_type,
        win_defend_error,
        engine_running: engine.is_some(),
        engine_pid: engine.map(|p| p.pid),
        realtime_protection_enabled: wmi.realtime,
        is_tamper_protected: wmi.tamper,
        am_running_mode: wmi.mode,
        wmi_error: wmi.error,
        checked_at: crate::local_time_string(),
    }
}

/// Open the official Windows Security "Virus & threat protection settings"
/// page. WinAtelier never changes protection state through this call.
pub fn open_threat_settings() -> Result<(), WinError> {
    crate::shell::open_url("windowsdefender://Threatsettings")
}

/// Milliseconds elapsed since the last system boot (monotonic for this boot).
pub fn system_uptime_ms() -> u64 {
    // SAFETY: parameter-free kernel32 query with no pointers or handles.
    unsafe { GetTickCount64() }
}

/// Approximate wall-clock Unix time of the current boot, used only to tell
/// whether a later "continue removal" action happened after a reboot.
pub fn boot_time_epoch() -> u64 {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    now_ms.saturating_sub(system_uptime_ms()) / 1000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wmi_fields_without_guessing_on_bad_output() {
        let ok = parse_wmi_output("\u{feff}RTP=0\nTAMPER=1\nMODE=Normal\n");
        assert_eq!(ok.realtime, Some(false));
        assert_eq!(ok.tamper, Some(true));
        assert_eq!(ok.mode.as_deref(), Some("Normal"));
        assert!(ok.error.is_none());

        let partial = parse_wmi_output("RTP=1\n");
        assert_eq!(partial.realtime, Some(true));
        assert_eq!(partial.tamper, None);
        assert!(partial.error.is_some());

        let failed = parse_wmi_output("ERROR=provider unavailable\n");
        assert!(failed.error.as_deref().unwrap_or("").contains("provider"));
        assert_eq!(failed.realtime, None);
    }
}

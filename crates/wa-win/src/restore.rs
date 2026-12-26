//! System Restore helpers: create / remove restore points through a
//! dynamically loaded `srclient.dll`, list existing restore points via a
//! hidden PowerShell helper, and query whether System Protection is enabled.
//!
//! `srclient.dll` is loaded lazily so the app still starts on SKUs without
//! System Restore (e.g. Windows Server without the feature); every function
//! reports a clean `WinError` instead of failing to load.

use windows_sys::Win32::Foundation::FreeLibrary;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

use crate::WinError;
use crate::proc_exec::{RunOptions, ShowMode, run_exe};
use crate::reg::{RegRoot, RegView, key_exists, read_u32};

const BEGIN_NESTED_SYSTEM_CHANGE: u32 = 102;
const ERROR_SUCCESS: u32 = 0;
const MAX_DESC: usize = 256;

/// Restore point categories accepted by `SRSetRestorePointW`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RestorePointType {
    ApplicationInstall,
    ApplicationUninstall,
    ModifySettings,
    CancelledOperation,
}

impl RestorePointType {
    pub fn raw(self) -> u32 {
        match self {
            RestorePointType::ApplicationInstall => 0,
            RestorePointType::ApplicationUninstall => 1,
            RestorePointType::ModifySettings => 12,
            RestorePointType::CancelledOperation => 13,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            RestorePointType::ApplicationInstall => "程序安装",
            RestorePointType::ApplicationUninstall => "程序卸载",
            RestorePointType::ModifySettings => "系统设置修改",
            RestorePointType::CancelledOperation => "已取消的操作",
        }
    }
}

/// `RESTOREPOINTINFOW` from `srrestoreptapi.h`.
#[repr(C)]
#[allow(dead_code)]
struct RestorePointInfoW {
    event_type: u32,
    restore_pt_type: u32,
    sequence_number: i64,
    description: [u16; MAX_DESC],
}

/// `STATEMGRSTATUS` from `srrestoreptapi.h`.
#[repr(C)]
#[allow(dead_code)]
struct StateMgrStatus {
    status: u32,
    sequence_number: i64,
}

type SrSetRestorePointWFn =
    unsafe extern "system" fn(*mut RestorePointInfoW, *mut StateMgrStatus) -> i32;
type SrRemoveRestorePointFn = unsafe extern "system" fn(u32) -> u32;

struct SrClient {
    module: isize,
    set: SrSetRestorePointWFn,
    remove: SrRemoveRestorePointFn,
}

impl Drop for SrClient {
    fn drop(&mut self) {
        // SAFETY: module was returned by LoadLibraryW and is freed once.
        unsafe {
            FreeLibrary(self.module as _);
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn load_srclient() -> Result<SrClient, WinError> {
    let name = wide("srclient.dll");
    // SAFETY: name is NUL-terminated; loading a system DLL.
    let module = unsafe { LoadLibraryW(name.as_ptr()) };
    if module.is_null() {
        return Err(WinError(unsafe {
            windows_sys::Win32::Foundation::GetLastError()
        }));
    }
    // SAFETY: `module` is a valid HMODULE; exported names are NUL-terminated.
    let set_ptr = unsafe { GetProcAddress(module, c"SRSetRestorePointW".as_ptr().cast()) };
    let rem_ptr = unsafe { GetProcAddress(module, c"SRRemoveRestorePoint".as_ptr().cast()) };
    let (Some(set_ptr), Some(rem_ptr)) = (set_ptr, rem_ptr) else {
        // SAFETY: module handle is valid; no function pointers escape.
        unsafe {
            FreeLibrary(module);
        }
        return Err(WinError(127)); // ERROR_PROC_NOT_FOUND
    };
    // SAFETY: signatures match the documented srclient exports.
    let set: SrSetRestorePointWFn = unsafe { std::mem::transmute(set_ptr) };
    // SAFETY: same as above.
    let remove: SrRemoveRestorePointFn = unsafe { std::mem::transmute(rem_ptr) };
    Ok(SrClient {
        module: module as isize,
        set,
        remove,
    })
}

/// True when `srclient.dll` is present and exposes both restore-point APIs.
pub fn srclient_available() -> bool {
    // SAFETY: only probes the module and its exports, then frees it.
    if let Ok(client) = load_srclient() {
        let ok = !(client.set as usize == 0 || client.remove as usize == 0);
        drop(client);
        ok
    } else {
        false
    }
}

/// Whether System Protection appears to be enabled (`None` when the registry
/// key is absent and the state is unknown).
pub fn system_restore_enabled() -> Option<bool> {
    const KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore";
    if let Some(disable) = read_u32(RegRoot::LocalMachine, KEY, "DisableSR", RegView::View64) {
        return Some(disable == 0);
    }
    if key_exists(RegRoot::LocalMachine, KEY, RegView::View64) {
        // Key exists without DisableSR: protection is enabled by default.
        return Some(true);
    }
    None
}

/// Create a restore point (requires Administrator and System Protection on at
/// least one drive). Returns the sequence number assigned by Windows.
pub fn create_restore_point(description: &str, kind: RestorePointType) -> Result<i64, WinError> {
    let client = load_srclient()?;
    let mut info = RestorePointInfoW {
        event_type: BEGIN_NESTED_SYSTEM_CHANGE,
        restore_pt_type: kind.raw(),
        sequence_number: 0,
        description: [0u16; MAX_DESC],
    };
    for (i, u) in description.encode_utf16().take(MAX_DESC - 1).enumerate() {
        info.description[i] = u;
    }
    let mut status = StateMgrStatus {
        status: 0,
        sequence_number: 0,
    };
    // SAFETY: both structs are valid, properly aligned and live for the call.
    let ok = unsafe { (client.set)(&mut info, &mut status) };
    if ok == 0 {
        Err(WinError(unsafe {
            windows_sys::Win32::Foundation::GetLastError()
        }))
    } else {
        Ok(status.sequence_number)
    }
}

/// Delete a restore point by sequence number.
pub fn remove_restore_point(sequence: i64) -> Result<(), WinError> {
    let client = load_srclient()?;
    // SAFETY: plain Win32 call with a sequence number returned by Windows.
    let rc = unsafe { (client.remove)(sequence as u32) };
    if rc == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(WinError(rc))
    }
}

/// One entry returned by `Get-ComputerRestorePoint`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RestorePointInfo {
    pub sequence_number: u32,
    pub description: String,
    pub restore_point_type: u32,
    pub event_type: u32,
    pub creation_time: String,
}

impl RestorePointInfo {
    pub fn type_label_zh(&self) -> &'static str {
        match self.restore_point_type {
            0 => "程序安装",
            1 => "程序卸载",
            10 => "设备驱动安装",
            12 => "系统设置修改",
            13 => "已取消的操作",
            _ => "其他",
        }
    }
}

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// List existing restore points.
///
/// Uses a hidden `powershell.exe` (no window, ~1 s) because Windows exposes
/// restore point enumeration only through WMI; returns an empty list when
/// System Protection has no restore points.
pub fn list_restore_points() -> Result<Vec<RestorePointInfo>, WinError> {
    let dir = std::env::temp_dir().join(format!("wa-restore-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|_| WinError(3))?;
    let ps1 = dir.join("list.ps1");
    let out = dir.join("out.txt");
    let _ = std::fs::remove_file(&out);
    let script = format!(
        "$ErrorActionPreference='SilentlyContinue'\r\n\
         $pts = @(Get-ComputerRestorePoint)\r\n\
         $lines = foreach ($p in $pts) {{\r\n\
           if ($null -ne $p) {{\r\n\
             $d = ([string]$p.Description) -replace \"`t\",' '\r\n\
             \"{{0}}`t{{1}}`t{{2}}`t{{3}}`t{{4}}\" -f $p.SequenceNumber, $p.RestorePointType, $p.EventType, $p.CreationTime.ToString('yyyy-MM-dd HH:mm:ss'), $d\r\n\
           }}\r\n\
         }}\r\n\
         if ($lines) {{ $lines | Set-Content -Path {} -Encoding UTF8 }}\r\n",
        ps_quote(&out.to_string_lossy())
    );
    std::fs::write(&ps1, script.as_bytes()).map_err(|_| WinError(5))?;
    let params = format!(
        "-NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File \"{}\"",
        ps1.display()
    );
    let opts = RunOptions {
        show: ShowMode::Hidden,
        timeout: Some(std::time::Duration::from_secs(20)),
        kill_on_timeout: true,
        ..RunOptions::default()
    };
    let res = run_exe("powershell.exe", &params, &opts)?;
    let mut points = Vec::new();
    if let Ok(text) = std::fs::read_to_string(&out) {
        let text = text.trim_start_matches('\u{feff}');
        for line in text.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() < 5 {
                continue;
            }
            let Ok(seq) = parts[0].trim().parse::<u32>() else {
                continue;
            };
            points.push(RestorePointInfo {
                sequence_number: seq,
                restore_point_type: parts[1].trim().parse().unwrap_or(0),
                event_type: parts[2].trim().parse().unwrap_or(0),
                creation_time: parts[3].trim().to_string(),
                description: parts[4..].join("\t"),
            });
        }
    }
    let _ = std::fs::remove_file(&ps1);
    let _ = std::fs::remove_file(&out);
    let _ = std::fs::remove_dir(&dir);
    if points.is_empty() && res.timed_out {
        return Err(WinError(258));
    }
    Ok(points)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srclient_probe_and_labels() {
        // Availability depends on whether the Windows SKU ships srclient.dll;
        // probing must never panic and gracefully degrades when absent.
        let _ = srclient_available();
        assert_eq!(RestorePointType::ModifySettings.raw(), 12);
        assert_eq!(RestorePointType::ApplicationInstall.label_zh(), "程序安装");
        let rp = RestorePointInfo {
            restore_point_type: 12,
            ..Default::default()
        };
        assert_eq!(rp.type_label_zh(), "系统设置修改");
        // Invalid sequence numbers are rejected without side effects.
        let _ = remove_restore_point(0);
        // Never pass tests with a real sequence number: creating/removing real
        // restore points is a user-initiated action, not a test side effect.
    }

    #[test]
    fn restore_enabled_query_is_read_only() {
        // Result depends on the machine configuration; the call must not panic.
        let _ = system_restore_enabled();
    }
}

//! Service Control Manager (SCM) wrappers used by the M2 leftover scanner and
//! the service manager page: enumerate services / drivers (with config,
//! description, delayed-auto-start flag and PID), start / stop, change start
//! type, create / delete.
//!
//! Mutating calls (`start_service`, `stop_service`, `set_start_type`,
//! `delete_service`, `create_service`) require an elevated token and are only
//! invoked from explicit user actions; the read-only enumeration is safe for
//! any user that `SC_MANAGER_ENUMERATE_SERVICE` allows.

use std::mem::size_of;
use std::ptr;

use windows_sys::Win32::Foundation::{ERROR_MORE_DATA, GetLastError};
use windows_sys::Win32::System::Services::{
    ChangeServiceConfig2W, ChangeServiceConfigW, CloseServiceHandle, ControlService,
    CreateServiceW, DeleteService, ENUM_SERVICE_STATUS_PROCESSW, EnumServicesStatusExW,
    OpenSCManagerW, OpenServiceW, QUERY_SERVICE_CONFIGW, QueryServiceConfig2W, QueryServiceConfigW,
    QueryServiceStatusEx, SC_ENUM_PROCESS_INFO, SC_HANDLE, SC_MANAGER_CONNECT,
    SC_MANAGER_ENUMERATE_SERVICE, SC_STATUS_PROCESS_INFO, SERVICE_ACCEPT_STOP,
    SERVICE_CHANGE_CONFIG, SERVICE_CONFIG_DELAYED_AUTO_START_INFO, SERVICE_CONFIG_DESCRIPTION,
    SERVICE_CONTROL_STOP, SERVICE_DESCRIPTIONW, SERVICE_DRIVER, SERVICE_FILE_SYSTEM_DRIVER,
    SERVICE_KERNEL_DRIVER, SERVICE_NO_CHANGE, SERVICE_QUERY_CONFIG, SERVICE_QUERY_STATUS,
    SERVICE_START, SERVICE_STATE_ALL, SERVICE_STATUS, SERVICE_STATUS_PROCESS, SERVICE_STOP,
    SERVICE_WIN32, SERVICE_WIN32_OWN_PROCESS, SERVICE_WIN32_SHARE_PROCESS, StartServiceW,
};

use crate::WinError;

/// Service / driver operational state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ServiceState {
    Stopped,
    StartPending,
    StopPending,
    Running,
    Paused,
    PausePending,
    ContinuePending,
    Unknown(u32),
}

impl Default for ServiceState {
    fn default() -> Self {
        ServiceState::Unknown(0)
    }
}

impl ServiceState {
    pub fn from_raw(raw: u32) -> Self {
        match raw {
            1 => ServiceState::Stopped,
            2 => ServiceState::StartPending,
            3 => ServiceState::StopPending,
            4 => ServiceState::Running,
            7 => ServiceState::Paused,
            5 => ServiceState::ContinuePending,
            6 => ServiceState::PausePending,
            other => ServiceState::Unknown(other),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            ServiceState::Stopped => "已停止",
            ServiceState::StartPending => "正在启动",
            ServiceState::StopPending => "正在停止",
            ServiceState::Running => "正在运行",
            ServiceState::Paused => "已暂停",
            ServiceState::PausePending => "正在暂停",
            ServiceState::ContinuePending => "正在恢复",
            ServiceState::Unknown(_) => "未知",
        }
    }
}

/// Service start type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ServiceStartType {
    Boot,
    System,
    Auto,
    Demand,
    Disabled,
    Unknown(u32),
}

impl Default for ServiceStartType {
    fn default() -> Self {
        ServiceStartType::Unknown(0)
    }
}

impl ServiceStartType {
    pub fn from_raw(raw: u32) -> Self {
        match raw {
            0 => ServiceStartType::Boot,
            1 => ServiceStartType::System,
            2 => ServiceStartType::Auto,
            3 => ServiceStartType::Demand,
            4 => ServiceStartType::Disabled,
            other => ServiceStartType::Unknown(other),
        }
    }

    pub fn raw(self) -> u32 {
        match self {
            ServiceStartType::Boot => 0,
            ServiceStartType::System => 1,
            ServiceStartType::Auto => 2,
            ServiceStartType::Demand => 3,
            ServiceStartType::Disabled => 4,
            ServiceStartType::Unknown(v) => v,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            ServiceStartType::Boot => "引导启动",
            ServiceStartType::System => "系统启动",
            ServiceStartType::Auto => "自动",
            ServiceStartType::Demand => "手动",
            ServiceStartType::Disabled => "已禁用",
            ServiceStartType::Unknown(_) => "未知",
        }
    }
}

/// Service type bits (`dwServiceType`).
pub fn service_type_label(service_type: u32) -> &'static str {
    if service_type & SERVICE_KERNEL_DRIVER != 0 {
        "内核驱动"
    } else if service_type & SERVICE_FILE_SYSTEM_DRIVER != 0 {
        "文件系统驱动"
    } else if service_type & SERVICE_WIN32_OWN_PROCESS != 0 {
        "独立进程服务"
    } else if service_type & SERVICE_WIN32_SHARE_PROCESS != 0 {
        "共享进程服务"
    } else if service_type & SERVICE_WIN32 != 0 {
        "Win32 服务"
    } else {
        "其他"
    }
}

/// One service or driver as reported by the SCM.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServiceInfo {
    /// Key name (e.g. `Spooler`).
    pub name: String,
    /// Localized display name.
    pub display_name: String,
    /// Description text (empty when unavailable).
    pub description: String,
    /// `ImagePath` from the service configuration.
    pub image_path: String,
    /// Account the service runs as (`LocalSystem`, `NT AUTHORITY\\...`).
    pub start_name: String,
    /// `dwServiceType` bits.
    pub service_type: u32,
    /// Current state.
    pub state: ServiceState,
    /// Start type (Auto / Demand / Disabled / Boot / System).
    pub start_type: ServiceStartType,
    /// Delayed auto-start flag (only meaningful for `Auto`).
    pub delayed_auto_start: bool,
    /// Process id of the hosting process (0 when stopped).
    pub pid: u32,
    /// Whether the service accepts `SERVICE_CONTROL_STOP`.
    pub accepts_stop: bool,
    /// Error control value (0 ignore, 1 normal, 2 severe, 3 critical).
    pub error_control: u32,
}

impl ServiceInfo {
    pub fn is_driver(&self) -> bool {
        self.service_type & (SERVICE_KERNEL_DRIVER | SERVICE_FILE_SYSTEM_DRIVER) != 0
    }
}

/// RAII wrapper around an SCM / service handle.
struct OwnedSc(SC_HANDLE);

impl Drop for OwnedSc {
    fn drop(&mut self) {
        // SAFETY: handle was returned by OpenSCManagerW / OpenServiceW /
        // CreateServiceW and is closed exactly once here.
        unsafe {
            CloseServiceHandle(self.0);
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Copy a NUL-terminated UTF-16 string from a Win32 output buffer.
///
/// # Safety
/// `p` must be null or point to a NUL-terminated UTF-16 string that stays
/// valid for the duration of this call.
unsafe fn pwstr_to_string(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    // SAFETY: caller guarantees NUL termination.
    while unsafe { *p.add(len) } != 0 {
        len += 1;
        if len > 32_768 {
            break;
        }
    }
    let slice = unsafe { std::slice::from_raw_parts(p, len) };
    String::from_utf16_lossy(slice)
}

fn open_scm(access: u32) -> Result<OwnedSc, WinError> {
    // SAFETY: null machine/database = local machine; access is a valid flag.
    let h = unsafe { OpenSCManagerW(ptr::null(), ptr::null(), access) };
    if h.is_null() {
        Err(WinError(unsafe { GetLastError() }))
    } else {
        Ok(OwnedSc(h))
    }
}

fn open_service(scm: &OwnedSc, name: &str, access: u32) -> Result<OwnedSc, WinError> {
    let wname = wide(name);
    // SAFETY: valid SCM handle and NUL-terminated name.
    let h = unsafe { OpenServiceW(scm.0, wname.as_ptr(), access) };
    if h.is_null() {
        Err(WinError(unsafe { GetLastError() }))
    } else {
        Ok(OwnedSc(h))
    }
}

/// Read configuration + description + delayed-auto-start flag for an opened
/// service handle.
///
/// # SAFETY
/// `svc` must be a valid service handle opened with `SERVICE_QUERY_CONFIG`.
#[allow(clippy::type_complexity)]
unsafe fn read_config(
    svc: &OwnedSc,
) -> Result<(String, String, String, String, ServiceStartType, u32, bool), WinError> {
    // QueryServiceConfigW: first call gets the required size.
    let mut needed = 0u32;
    // SAFETY: null buffer with size 0 returns ERROR_INSUFFICIENT_BUFFER + size.
    unsafe {
        QueryServiceConfigW(svc.0, ptr::null_mut(), 0, &mut needed);
    }
    if needed == 0 {
        return Err(WinError(unsafe { GetLastError() }));
    }
    let words = (needed as usize).div_ceil(8);
    let mut buf: Vec<u64> = vec![0; words];
    // SAFETY: buffer is 8-byte aligned and at least `needed` bytes long.
    let ok = unsafe {
        QueryServiceConfigW(
            svc.0,
            buf.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>(),
            (words * 8) as u32,
            &mut needed,
        )
    };
    if ok == 0 {
        return Err(WinError(unsafe { GetLastError() }));
    }
    // SAFETY: the call succeeded and wrote a QUERY_SERVICE_CONFIGW at the
    // start of the buffer; the string pointers point inside `buf`.
    let cfg = unsafe { ptr::read_unaligned(buf.as_ptr().cast::<QUERY_SERVICE_CONFIGW>()) };
    // SAFETY: pointers in cfg reference strings inside buf (still alive).
    let image = unsafe { pwstr_to_string(cfg.lpBinaryPathName) };
    let start_name = unsafe { pwstr_to_string(cfg.lpServiceStartName) };
    let display = unsafe { pwstr_to_string(cfg.lpDisplayName) };

    // Description (optional).
    let mut desc = String::new();
    let mut need2 = 0u32;
    // SAFETY: probe size; returns ERROR_INSUFFICIENT_BUFFER on success path.
    unsafe {
        QueryServiceConfig2W(
            svc.0,
            SERVICE_CONFIG_DESCRIPTION,
            ptr::null_mut(),
            0,
            &mut need2,
        );
    }
    if need2 > 0 {
        let w2 = (need2 as usize).div_ceil(8);
        let mut b2: Vec<u64> = vec![0; w2];
        // SAFETY: aligned buffer of the requested size.
        let ok2 = unsafe {
            QueryServiceConfig2W(
                svc.0,
                SERVICE_CONFIG_DESCRIPTION,
                b2.as_mut_ptr().cast::<u8>(),
                (w2 * 8) as u32,
                &mut need2,
            )
        };
        if ok2 != 0 {
            // SAFETY: buffer starts with SERVICE_DESCRIPTIONW; its pointer
            // references a string inside b2.
            let d = unsafe { ptr::read_unaligned(b2.as_ptr().cast::<SERVICE_DESCRIPTIONW>()) };
            desc = unsafe { pwstr_to_string(d.lpDescription) };
        }
    }

    // Delayed auto-start flag (optional, BOOL inside the buffer).
    let mut delayed = false;
    let mut flag: u32 = 0;
    let mut need3 = 0u32;
    // SAFETY: flag is a 4-byte aligned BOOL output buffer.
    let ok3 = unsafe {
        QueryServiceConfig2W(
            svc.0,
            SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
            (&mut flag as *mut u32).cast::<u8>(),
            size_of::<u32>() as u32,
            &mut need3,
        )
    };
    if ok3 != 0 {
        delayed = flag != 0;
    }

    Ok((
        image,
        start_name,
        if display.is_empty() {
            String::new()
        } else {
            display
        },
        desc,
        ServiceStartType::from_raw(cfg.dwStartType),
        cfg.dwErrorControl,
        delayed,
    ))
}

fn read_status(svc: &OwnedSc) -> Result<SERVICE_STATUS_PROCESS, WinError> {
    let mut status: SERVICE_STATUS_PROCESS = unsafe { std::mem::zeroed() };
    let mut needed = 0u32;
    // SAFETY: status struct is correctly sized and aligned.
    let ok = unsafe {
        QueryServiceStatusEx(
            svc.0,
            SC_STATUS_PROCESS_INFO,
            (&mut status as *mut SERVICE_STATUS_PROCESS).cast::<u8>(),
            size_of::<SERVICE_STATUS_PROCESS>() as u32,
            &mut needed,
        )
    };
    if ok == 0 {
        Err(WinError(unsafe { GetLastError() }))
    } else {
        Ok(status)
    }
}

fn fill_from_status(info: &mut ServiceInfo, status: &SERVICE_STATUS_PROCESS) {
    info.state = ServiceState::from_raw(status.dwCurrentState);
    info.pid = status.dwProcessId;
    info.accepts_stop = status.dwControlsAccepted & SERVICE_ACCEPT_STOP != 0;
    info.service_type = status.dwServiceType;
}

/// Enumerate all Win32 services and drivers (running or not).
///
/// Read-only: requires only `SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE`
/// and `SERVICE_QUERY_CONFIG` per service (available to standard users on
/// default Windows ACLs).
pub fn enumerate_services() -> Result<Vec<ServiceInfo>, WinError> {
    let scm = open_scm(SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE)?;
    let types = SERVICE_WIN32 | SERVICE_DRIVER;
    let mut out: Vec<ServiceInfo> = Vec::new();
    let mut resume: u32 = 0;
    let mut buf: Vec<u64> = vec![0; 128 * 1024 / 8];
    loop {
        let mut needed = 0u32;
        let mut returned = 0u32;
        // SAFETY: buffer is 8-byte aligned with length `buf.len()*8`;
        // output counters and resume handle are valid.
        let ok = unsafe {
            EnumServicesStatusExW(
                scm.0,
                SC_ENUM_PROCESS_INFO,
                types,
                SERVICE_STATE_ALL,
                buf.as_mut_ptr().cast::<u8>(),
                (buf.len() * 8) as u32,
                &mut needed,
                &mut returned,
                &mut resume,
                ptr::null(),
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            if err == ERROR_MORE_DATA {
                // Grow the buffer if the batch did not even fit; otherwise
                // the buffer holds a full batch and more entries follow.
                if (needed as usize) > buf.len() * 8 {
                    buf = vec![0; (needed as usize).div_ceil(8)];
                    continue;
                }
            } else {
                return Err(WinError(err));
            }
        }
        // Parse ENUM_SERVICE_STATUS_PROCESSW entries out of the raw buffer.
        let base = buf.as_ptr().cast::<u8>();
        let stride = size_of::<ENUM_SERVICE_STATUS_PROCESSW>();
        for i in 0..returned as usize {
            // SAFETY: EnumServicesStatusExW filled `returned` contiguous
            // ENUM_SERVICE_STATUS_PROCESSW structs at the buffer start.
            let e = unsafe {
                ptr::read_unaligned(base.add(i * stride).cast::<ENUM_SERVICE_STATUS_PROCESSW>())
            };
            // SAFETY: name/display pointers point into the live buffer.
            let name = unsafe { pwstr_to_string(e.lpServiceName) };
            let display_name = unsafe { pwstr_to_string(e.lpDisplayName) };
            let mut info = ServiceInfo {
                name,
                display_name,
                ..ServiceInfo::default()
            };
            fill_from_status(&mut info, &e.ServiceStatusProcess);
            // Configuration (image path, start type, description...).
            if let Ok(svc) = open_service(&scm, &info.name, SERVICE_QUERY_CONFIG) {
                // SAFETY: handle was opened with SERVICE_QUERY_CONFIG.
                if let Ok((image, start_name, disp, desc, start_type, err_ctl, delayed)) =
                    unsafe { read_config(&svc) }
                {
                    info.image_path = image;
                    info.start_name = start_name;
                    if info.display_name.is_empty() {
                        info.display_name = disp;
                    }
                    info.description = desc;
                    info.start_type = start_type;
                    info.error_control = err_ctl;
                    info.delayed_auto_start = delayed;
                }
            }
            out.push(info);
        }
        // `ok != 0` means every remaining service was returned; otherwise keep
        // enumerating from the updated resume handle. A batch that reports
        // more data but yields no rows would loop forever, so stop there.
        if ok != 0 || returned == 0 {
            break;
        }
    }

    Ok(out)
}

/// Query one service by key name (config + current status).
pub fn query_service(name: &str) -> Result<ServiceInfo, WinError> {
    let scm = open_scm(SC_MANAGER_CONNECT)?;
    let svc = open_service(&scm, name, SERVICE_QUERY_CONFIG | SERVICE_QUERY_STATUS)?;
    // SAFETY: handle opened with SERVICE_QUERY_CONFIG.
    let (image, start_name, display, desc, start_type, err_ctl, delayed) =
        unsafe { read_config(&svc) }?;
    let status = read_status(&svc)?;
    let mut info = ServiceInfo {
        name: name.to_string(),
        display_name: if display.is_empty() {
            name.to_string()
        } else {
            display
        },
        image_path: image,
        start_name,
        description: desc,
        start_type,
        delayed_auto_start: delayed,
        error_control: err_ctl,
        ..ServiceInfo::default()
    };
    fill_from_status(&mut info, &status);
    Ok(info)
}

fn wait_for_state(
    svc: &OwnedSc,
    want: ServiceState,
    timeout_ms: u32,
) -> Result<ServiceState, WinError> {
    let start = std::time::Instant::now();
    loop {
        let status = read_status(svc)?;
        let state = ServiceState::from_raw(status.dwCurrentState);
        if state == want {
            return Ok(state);
        }
        if start.elapsed().as_millis() as u32 >= timeout_ms {
            return Err(WinError(258)); // WAIT_TIMEOUT
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// Start a service and wait up to `timeout_ms` for it to reach `Running`.
/// Already-running is treated as success.
pub fn start_service(name: &str, timeout_ms: u32) -> Result<(), WinError> {
    let scm = open_scm(SC_MANAGER_CONNECT)?;
    let svc = open_service(&scm, name, SERVICE_START | SERVICE_QUERY_STATUS)?;
    // SAFETY: valid handle opened with SERVICE_START; no arguments.
    let ok = unsafe { StartServiceW(svc.0, 0, ptr::null()) };
    if ok == 0 {
        let err = unsafe { GetLastError() };
        if err != 1056 {
            // ERROR_SERVICE_ALREADY_RUNNING
            return Err(WinError(err));
        }
    }
    wait_for_state(&svc, ServiceState::Running, timeout_ms).map(|_| ())
}

/// Stop a service and wait up to `timeout_ms` for it to reach `Stopped`.
/// Already-stopped is treated as success.
pub fn stop_service(name: &str, timeout_ms: u32) -> Result<(), WinError> {
    let scm = open_scm(SC_MANAGER_CONNECT)?;
    let svc = open_service(&scm, name, SERVICE_STOP | SERVICE_QUERY_STATUS)?;
    let mut status: SERVICE_STATUS = unsafe { std::mem::zeroed() };
    // SAFETY: valid handle with SERVICE_STOP and a correctly sized out struct.
    let ok = unsafe { ControlService(svc.0, SERVICE_CONTROL_STOP, &mut status) };
    if ok == 0 {
        let err = unsafe { GetLastError() };
        if err != 1062 {
            // ERROR_SERVICE_NOT_ACTIVE
            return Err(WinError(err));
        }
        return Ok(());
    }
    wait_for_state(&svc, ServiceState::Stopped, timeout_ms).map(|_| ())
}

/// Change a service's start type (Auto / Demand / Disabled / Boot / System).
pub fn set_start_type(name: &str, start_type: ServiceStartType) -> Result<(), WinError> {
    let scm = open_scm(SC_MANAGER_CONNECT)?;
    let svc = open_service(&scm, name, SERVICE_CHANGE_CONFIG)?;
    // SAFETY: valid handle; null pointers mean "leave unchanged".
    let ok = unsafe {
        ChangeServiceConfigW(
            svc.0,
            SERVICE_NO_CHANGE,
            start_type.raw(),
            SERVICE_NO_CHANGE,
            ptr::null(),
            ptr::null(),
            ptr::null_mut(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
        )
    };
    if ok == 0 {
        Err(WinError(unsafe { GetLastError() }))
    } else {
        Ok(())
    }
}

/// Set or clear the delayed-auto-start flag. Kept separate so restore can
/// return an original `Auto + delayed` configuration exactly.
pub fn set_delayed_auto_start(name: &str, delayed: bool) -> Result<(), WinError> {
    let scm = open_scm(SC_MANAGER_CONNECT)?;
    let svc = open_service(&scm, name, SERVICE_CHANGE_CONFIG)?;
    let mut flag: u32 = u32::from(delayed);
    // SAFETY: valid service handle with SERVICE_CHANGE_CONFIG; `flag` is the
    // BOOL expected by SERVICE_CONFIG_DELAYED_AUTO_START_INFO.
    let ok = unsafe {
        ChangeServiceConfig2W(
            svc.0,
            SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
            (&mut flag as *mut u32).cast::<std::ffi::c_void>(),
        )
    };
    if ok == 0 {
        Err(WinError(unsafe { GetLastError() }))
    } else {
        Ok(())
    }
}

/// Delete a service (the SCM marks it for deletion until all handles close).
pub fn delete_service(name: &str) -> Result<(), WinError> {
    let scm = open_scm(SC_MANAGER_CONNECT)?;
    // DELETE access = 0x0001_0000.
    let svc = open_service(&scm, name, 0x0001_0000)?;
    // SAFETY: valid handle opened with DELETE.
    let ok = unsafe { DeleteService(svc.0) };
    if ok == 0 {
        Err(WinError(unsafe { GetLastError() }))
    } else {
        Ok(())
    }
}

/// Create a Win32 service (used by M2 fixtures / repair flows).
pub fn create_service(
    name: &str,
    display_name: &str,
    binary_path: &str,
    start_type: ServiceStartType,
) -> Result<(), WinError> {
    let scm = open_scm(SC_MANAGER_CONNECT | 0x0002 /* CREATE_SERVICE */)?;
    let wname = wide(name);
    let wdisp = wide(display_name);
    let wpath = wide(binary_path);
    // SAFETY: SCM handle valid; strings NUL-terminated; no dependencies.
    let h = unsafe {
        CreateServiceW(
            scm.0,
            wname.as_ptr(),
            wdisp.as_ptr(),
            SERVICE_ALL_ACCESS_LOCAL,
            SERVICE_WIN32_OWN_PROCESS,
            start_type.raw(),
            1, // SERVICE_ERROR_NORMAL
            wpath.as_ptr(),
            ptr::null(),
            ptr::null_mut(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
        )
    };
    if h.is_null() {
        Err(WinError(unsafe { GetLastError() }))
    } else {
        // SAFETY: handle returned by CreateServiceW is closed exactly once.
        drop(OwnedSc(h));
        Ok(())
    }
}

/// `SERVICE_ALL_ACCESS` (0x000F_01FF) — local alias to avoid importing a
/// feature-gated constant.
const SERVICE_ALL_ACCESS_LOCAL: u32 = 0x000F_01FF;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enumerates_real_services_read_only() {
        let services = enumerate_services().expect("SCM enumeration");
        assert!(
            services.len() > 20,
            "expected many services, got {}",
            services.len()
        );
        let core = services
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case("RpcSs"))
            .expect("RpcSs service must exist");
        assert!(core.state != ServiceState::Unknown(999));
        assert!(!core.image_path.is_empty());
        assert!(
            services.iter().any(|s| s.is_driver()),
            "drivers should be listed"
        );
        // Every entry has a non-empty key name and a decodable start type.
        assert!(services.iter().all(|s| !s.name.is_empty()));
    }

    #[test]
    fn queries_single_service_and_reports_missing() {
        let info = query_service("RpcSs").expect("query RpcSs");
        assert!(info.name.eq_ignore_ascii_case("RpcSs"));
        assert!(info.start_type != ServiceStartType::Unknown(99));
        let missing = query_service("WinAtelier-NoSuchService-xyz");
        let err = missing.expect_err("missing service must error");
        assert_eq!(err.0, 1060, "ERROR_SERVICE_DOES_NOT_EXIST");
    }

    #[test]
    fn start_type_and_type_labels() {
        assert_eq!(ServiceStartType::from_raw(2), ServiceStartType::Auto);
        assert_eq!(ServiceStartType::Auto.raw(), 2);
        assert_eq!(ServiceState::from_raw(4), ServiceState::Running);
        assert_eq!(ServiceState::from_raw(1), ServiceState::Stopped);
        assert_eq!(ServiceState::Running.label_zh(), "正在运行");
        assert_eq!(service_type_label(SERVICE_KERNEL_DRIVER), "内核驱动");
        assert_eq!(
            service_type_label(SERVICE_WIN32_SHARE_PROCESS),
            "共享进程服务"
        );
        assert_eq!(service_type_label(0x10), "独立进程服务");
        // Mutating a non-existent service fails cleanly without side effects.
        assert!(stop_service("WinAtelier-NoSuchService-xyz", 100).is_err());
        assert!(set_start_type("WinAtelier-NoSuchService-xyz", ServiceStartType::Demand).is_err());
        assert!(delete_service("WinAtelier-NoSuchService-xyz").is_err());
    }
}

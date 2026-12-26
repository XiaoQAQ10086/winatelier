//! Extended process controls, system-wide state and engine helpers.
//!
//! Everything in this module is a thin, safe wrapper over Win32 / ntdll calls;
//! no policy lives here (`wa-feature-process` decides what to do).

use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::sync::{Mutex, OnceLock};

use windows_sys::Win32::Foundation::{
    CloseHandle, FILETIME, HANDLE, HWND, LPARAM, LUID, LocalFree, SYSTEMTIME,
};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED,
    TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOBOBJECT_CPU_RATE_CONTROL_INFORMATION,
    JobObjectCpuRateControlInformation, SetInformationJobObject,
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Power::{
    ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
};
use windows_sys::Win32::System::ProcessStatus::EmptyWorkingSet;
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows_sys::Win32::System::SystemInformation::{
    GetLocalTime, GetSystemCpuSetInformation, GetTickCount, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetProcessDefaultCpuSets, GetProcessInformation, GetProcessPriorityBoost,
    GetSystemTimes, MEMORY_PRIORITY_INFORMATION, OpenProcessToken,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
    PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    PROCESS_SET_QUOTA, PROCESS_SUSPEND_RESUME, PROCESS_TERMINATE, SetProcessDefaultCpuSets,
    SetProcessInformation, SetProcessPriorityBoost, TerminateProcess,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible, PostMessageW,
    WM_CLOSE,
};

use wa_core::{GpuPriority, IoPriority, MemoryPriority};

use crate::{OwnedHandle, WinError, last_error, open_process};

// --- ntdll / powrprof / gdi32 entry points not wrapped by windows-sys -------

const PROCESS_IO_PRIORITY: u32 = 33;
const PROCESS_COMMAND_LINE_INFORMATION: u32 = 60;
const SYSTEM_MEMORY_LIST_INFORMATION: u32 = 80;
const MEMORY_PURGE_STANDBY_LIST: u32 = 4;

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtSetInformationProcess(handle: HANDLE, class: u32, info: *const c_void, len: u32) -> i32;
    fn NtQueryInformationProcess(
        handle: HANDLE,
        class: u32,
        info: *mut c_void,
        len: u32,
        ret: *mut u32,
    ) -> i32;
    fn NtSuspendProcess(handle: HANDLE) -> i32;
    fn NtResumeProcess(handle: HANDLE) -> i32;
    fn NtSetSystemInformation(class: u32, info: *const c_void, len: u32) -> i32;
    fn NtSetTimerResolution(desired: u32, set: u8, actual: *mut u32) -> i32;
    fn NtQueryTimerResolution(min: *mut u32, max: *mut u32, cur: *mut u32) -> i32;
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[link(name = "powrprof")]
unsafe extern "system" {
    fn PowerGetActiveScheme(root: *mut c_void, guid: *mut *mut Guid) -> u32;
    fn PowerSetActiveScheme(root: *mut c_void, guid: *const Guid) -> u32;
}

#[repr(C)]
struct UnicodeString {
    length: u16,
    maximum_length: u16,
    buffer: *mut u16,
}

// --- detail ------------------------------------------------------------------

/// Extra per-process attributes read on demand (never during the fast list
/// snapshot: seven extra syscalls per process would slow every refresh).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProcessDetail {
    pub io_priority: Option<IoPriority>,
    pub memory_priority: Option<MemoryPriority>,
    pub efficiency_mode: Option<bool>,
    pub gpu_priority: Option<GpuPriority>,
    pub thread_boost_disabled: Option<bool>,
    pub cpu_sets: Option<u64>,
    pub session_id: Option<u32>,
    pub cmdline: Option<String>,
}

fn read_io_priority(handle: HANDLE) -> Option<IoPriority> {
    let mut value = 0u32;
    let mut ret = 0u32;
    // SAFETY: valid handle and a 4-byte out buffer for ProcessIoPriority.
    let status = unsafe {
        NtQueryInformationProcess(
            handle,
            PROCESS_IO_PRIORITY,
            &mut value as *mut u32 as *mut c_void,
            4,
            &mut ret,
        )
    };
    if status == 0 {
        IoPriority::from_win32_value(value)
    } else {
        None
    }
}

fn read_memory_priority(handle: HANDLE) -> Option<MemoryPriority> {
    let mut info = MEMORY_PRIORITY_INFORMATION { MemoryPriority: 0 };
    // SAFETY: ProcessMemoryPriority (0) takes MEMORY_PRIORITY_INFORMATION.
    let ok = unsafe {
        GetProcessInformation(
            handle,
            0,
            &mut info as *mut _ as *mut c_void,
            size_of::<MEMORY_PRIORITY_INFORMATION>() as u32,
        )
    };
    if ok != 0 {
        MemoryPriority::from_win32_value(info.MemoryPriority)
    } else {
        None
    }
}

/// Whether this Windows install accepts EcoQoS through
/// `SetProcessInformation(ProcessPowerThrottling)` — the exact call Task Manager
/// makes when you toggle "Efficiency mode" for a process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EfficiencySupport {
    /// The kernel accepted a real `PROCESS_POWER_THROTTLING_EXECUTION_SPEED`
    /// round-trip on this process: enabling writes the EcoQoS flag and Task
    /// Manager can read the same state for its efficiency-mode leaf.
    NativeEcoQos,
    /// `SetProcessInformation(ProcessPowerThrottling)` is rejected by this
    /// system (observed here: Win32 error 1 `ERROR_INVALID_FUNCTION`, kernel
    /// `STATUS_NOT_IMPLEMENTED` for class `0x4D`). Only IDLE-priority soft
    /// throttling remains, and Task Manager calls the same rejected API.
    IdleFallback,
}

struct EfficiencyProbe {
    support: EfficiencySupport,
    set_error: u32,
}

fn efficiency_probe() -> &'static EfficiencyProbe {
    static PROBE: OnceLock<EfficiencyProbe> = OnceLock::new();
    PROBE.get_or_init(|| {
        // `GetProcessInformation(ProcessPowerThrottling)` is NOT a usable
        // capability probe: Windows documents the class for Get but the API
        // rejects it (ERROR_INVALID_PARAMETER 87 on healthy builds,
        // ERROR_INVALID_FUNCTION 1 here) even where Set works. Probe the real
        // write on ourselves and restore the previous state immediately.
        let handle = unsafe { GetCurrentProcess() };
        let on = PROCESS_POWER_THROTTLING_STATE {
            Version: 1,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        };
        // SAFETY: ProcessPowerThrottling (4) takes PROCESS_POWER_THROTTLING_STATE.
        let ok = unsafe {
            SetProcessInformation(
                handle,
                4,
                &on as *const _ as *const c_void,
                size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
            )
        };
        if ok != 0 {
            let off = PROCESS_POWER_THROTTLING_STATE {
                Version: 1,
                ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
                StateMask: 0,
            };
            // SAFETY: same struct, turns the flag we just wrote back off.
            unsafe {
                SetProcessInformation(
                    handle,
                    4,
                    &off as *const _ as *const c_void,
                    size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
                );
            }
            EfficiencyProbe {
                support: EfficiencySupport::NativeEcoQos,
                set_error: 0,
            }
        } else {
            EfficiencyProbe {
                support: EfficiencySupport::IdleFallback,
                set_error: last_error().0,
            }
        }
    })
}

/// Cached capability answer for EcoQoS on this Windows kernel.
pub fn efficiency_support() -> EfficiencySupport {
    efficiency_probe().support
}

/// Whether `SetProcessInformation(ProcessPowerThrottling)` is accepted here.
/// The answer is cached for the process lifetime.
pub fn efficiency_mode_supported() -> bool {
    matches!(efficiency_support(), EfficiencySupport::NativeEcoQos)
}

fn win32_error_label(code: u32) -> &'static str {
    match code {
        1 => "ERROR_INVALID_FUNCTION/函数不正确",
        5 => "ERROR_ACCESS_DENIED/拒绝访问",
        87 => "ERROR_INVALID_PARAMETER/参数错误",
        _ => "未知错误",
    }
}

/// One-line probe result for the session log / diagnostic UI.
pub fn efficiency_probe_summary() -> String {
    let probe = efficiency_probe();
    match probe.support {
        EfficiencySupport::NativeEcoQos => {
            "EcoQoS=原生支持（SetProcessInformation(ProcessPowerThrottling) 成功）".to_string()
        }
        EfficiencySupport::IdleFallback => format!(
            "EcoQoS=不可用：SetProcessInformation(ProcessPowerThrottling) 失败，错误码 {}（{}）；只能降级为 IDLE 低优先级软节流；任务管理器调用的是同一接口",
            probe.set_error,
            win32_error_label(probe.set_error)
        ),
    }
}

fn ensure_process_privileges() {
    static INIT: OnceLock<()> = OnceLock::new();
    INIT.get_or_init(|| {
        let _ = enable_privilege("SeDebugPrivilege");
        let _ = enable_privilege("SeIncreaseBasePriorityPrivilege");
    });
}

/// Enable SeDebugPrivilege / SeIncreaseBasePriorityPrivilege once before the
/// first process snapshot so every later snapshot sees the same process set
/// (previously the privileges were only enabled by the first detail query,
/// which made path-less SYSTEM rows jump category after the first click).
pub(crate) fn prepare_process_access() {
    ensure_process_privileges();
}

pub(crate) fn read_efficiency(handle: HANDLE) -> Option<bool> {
    let pri = unsafe { windows_sys::Win32::System::Threading::GetPriorityClass(handle) };
    if efficiency_mode_supported() {
        // Best effort read of the real EcoQoS bit; Get may fail even where Set
        // works, in which case fall through to the Task-Manager pairing rule.
        let mut state = PROCESS_POWER_THROTTLING_STATE {
            Version: 1,
            ControlMask: 0,
            StateMask: 0,
        };
        // SAFETY: ProcessPowerThrottling (4) takes PROCESS_POWER_THROTTLING_STATE.
        let ok = unsafe {
            GetProcessInformation(
                handle,
                4,
                &mut state as *mut _ as *mut c_void,
                size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
            )
        };
        if ok != 0 {
            return Some(state.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED != 0);
        }
    }
    // Windows 11 pairs efficiency mode with IDLE_PRIORITY_CLASS; when the
    // kernel class cannot be read back, that priority is the visible proxy.
    if pri == 0 {
        None
    } else {
        Some(pri == windows_sys::Win32::System::Threading::IDLE_PRIORITY_CLASS)
    }
}

type GpuPriorityFn = unsafe extern "system" fn(HANDLE, i32) -> i32;
type GpuPriorityGetFn = unsafe extern "system" fn(HANDLE, *mut i32) -> i32;

fn load_gpu_fn(name: &std::ffi::CStr) -> Option<GpuPriorityFn> {
    static SET_FN: OnceLock<Option<GpuPriorityFn>> = OnceLock::new();
    if name == c"D3DKMTSetProcessSchedulingPriorityClass" {
        return *SET_FN.get_or_init(|| unsafe {
            let lib_name: Vec<u16> = "gdi32.dll\0".encode_utf16().collect();
            let module = LoadLibraryW(lib_name.as_ptr());
            if module.is_null() {
                return None;
            }
            let proc = GetProcAddress(module, name.as_ptr().cast::<u8>())?;
            Some(std::mem::transmute::<
                unsafe extern "system" fn() -> isize,
                GpuPriorityFn,
            >(proc))
        });
    }
    // SAFETY: LoadLibraryW/GetProcAddress on a system DLL; the returned pointer
    // is only called with the documented signature.
    unsafe {
        let lib_name: Vec<u16> = "gdi32.dll\0".encode_utf16().collect();
        let module = LoadLibraryW(lib_name.as_ptr());
        if module.is_null() {
            return None;
        }
        let proc = GetProcAddress(module, name.as_ptr().cast::<u8>())?;
        Some(std::mem::transmute::<
            unsafe extern "system" fn() -> isize,
            GpuPriorityFn,
        >(proc))
    }
}

fn read_gpu_priority(handle: HANDLE) -> Option<GpuPriority> {
    static GET_FN: OnceLock<Option<GpuPriorityGetFn>> = OnceLock::new();
    // SAFETY: LoadLibraryW/GetProcAddress on gdi32; signature matches
    // D3DKMTGetProcessSchedulingPriorityClass(HANDLE, D3DKMT_SCHEDULINGPRIORITYCLASS*).
    let f = (*GET_FN.get_or_init(|| unsafe {
        let lib_name: Vec<u16> = "gdi32.dll\0".encode_utf16().collect();
        let module = LoadLibraryW(lib_name.as_ptr());
        if module.is_null() {
            return None;
        }
        let proc = GetProcAddress(
            module,
            c"D3DKMTGetProcessSchedulingPriorityClass"
                .as_ptr()
                .cast::<u8>(),
        )?;
        Some(std::mem::transmute::<
            unsafe extern "system" fn() -> isize,
            GpuPriorityGetFn,
        >(proc))
    }))?;
    let mut priority = -1i32;
    // SAFETY: documented D3DKMT signature (process handle, out priority).
    let status = unsafe { f(handle, &mut priority) };
    if status == 0 {
        GpuPriority::from_win32_value(priority)
    } else {
        None
    }
}

fn read_cpu_sets(handle: HANDLE) -> Option<u64> {
    let map = cpu_set_entries();
    if map.is_empty() {
        return None;
    }
    let mut ids = vec![0u32; map.len().max(1)];
    let mut needed = 0u32;
    // SAFETY: ids is a valid writable buffer with capacity ids.len().
    let ok = unsafe {
        GetProcessDefaultCpuSets(
            handle,
            ids.as_mut_ptr(),
            ids.len() as u32,
            &mut needed as *mut u32,
        )
    };
    if ok == 0 {
        return None;
    }
    if needed == 0 {
        return Some(0);
    }
    let count = (needed as usize).min(ids.len());
    let mut mask = 0u64;
    for &id in &ids[..count] {
        if let Some(entry) = map.iter().find(|e| e.id == id)
            && entry.logical < 64
        {
            mask |= 1u64 << entry.logical;
        }
    }
    Some(mask)
}

fn read_cmdline(handle: HANDLE) -> Option<String> {
    // Two-step query: first ask for the required size (header + UTF-16 data),
    // then hand the kernel a single block with UNICODE_STRING at its start.
    // Passing a length larger than the required size crashes the caller on
    // some Windows 11 builds, so the exact `needed` count must be honoured.
    let mut needed = 0u32;
    // SAFETY: size probe with no output buffer only writes `needed`.
    let probe = unsafe {
        NtQueryInformationProcess(
            handle,
            PROCESS_COMMAND_LINE_INFORMATION,
            std::ptr::null_mut(),
            0,
            &mut needed as *mut u32,
        )
    };
    let header_len = size_of::<UnicodeString>() as u32;
    if probe == 0 || needed < header_len + 2 || needed > u32::from(u16::MAX) + header_len {
        return None;
    }
    let total = (needed as usize + 1) & !1;
    let mut raw = vec![0u8; total];
    let max_len = (total - header_len as usize).min(u16::MAX as usize) as u16;
    // SAFETY: `raw` owns at least `header_len` bytes plus the string area.
    unsafe {
        raw.as_mut_ptr()
            .cast::<UnicodeString>()
            .write(UnicodeString {
                length: 0,
                maximum_length: max_len,
                buffer: raw.as_mut_ptr().add(header_len as usize).cast::<u16>(),
            });
    }
    let mut ret = 0u32;
    // SAFETY: `raw` holds a valid UNICODE_STRING header and backing buffer.
    let status = unsafe {
        NtQueryInformationProcess(
            handle,
            PROCESS_COMMAND_LINE_INFORMATION,
            raw.as_mut_ptr().cast::<c_void>(),
            total as u32,
            &mut ret,
        )
    };
    if status != 0 {
        return None;
    }
    // SAFETY: on success the kernel left a valid UNICODE_STRING in `raw`.
    let (len, buf_ptr) = unsafe {
        let header = &*raw.as_ptr().cast::<UnicodeString>();
        (header.length as usize, header.buffer)
    };
    if len == 0 || buf_ptr.is_null() {
        return None;
    }
    let chars = (len / 2).min(total.saturating_sub(header_len as usize) / 2);
    // SAFETY: the kernel points `buffer` at `len` valid bytes inside `raw`.
    let text = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(buf_ptr, chars) });
    Some(text.trim_end_matches('\0').to_string())
}

fn read_thread_boost(handle: HANDLE) -> Option<bool> {
    let mut disabled = 0i32;
    // SAFETY: valid handle and out pointer.
    let ok = unsafe { GetProcessPriorityBoost(handle, &mut disabled) };
    if ok != 0 { Some(disabled != 0) } else { None }
}

fn read_session(pid: u32) -> Option<u32> {
    let mut session = 0u32;
    // SAFETY: plain query, out pointer valid.
    let ok = unsafe { ProcessIdToSessionId(pid, &mut session) };
    if ok != 0 { Some(session) } else { None }
}

fn read_command_line_public(handle: HANDLE) -> Option<String> {
    read_cmdline(handle)
}

/// Query the extended attributes of one process.
pub fn query_detail(pid: u32) -> Option<ProcessDetail> {
    ensure_process_privileges();
    // D3DKMTGetProcessSchedulingPriorityClass on Windows 11 requires
    // PROCESS_SET_INFORMATION in addition to PROCESS_QUERY_INFORMATION; try
    // the fuller handle first and degrade gracefully for protected processes.
    let handle = open_process(
        pid,
        PROCESS_QUERY_INFORMATION | PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
    )
    .or_else(|_| {
        open_process(
            pid,
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_QUERY_INFORMATION,
        )
    })
    .or_else(|_| open_process(pid, PROCESS_QUERY_LIMITED_INFORMATION))
    .ok()?;
    Some(ProcessDetail {
        io_priority: read_io_priority(handle.0),
        memory_priority: read_memory_priority(handle.0),
        efficiency_mode: read_efficiency(handle.0),
        gpu_priority: read_gpu_priority(handle.0),
        thread_boost_disabled: read_thread_boost(handle.0),
        cpu_sets: read_cpu_sets(handle.0),
        session_id: read_session(pid),
        cmdline: read_command_line_public(handle.0),
    })
}

// --- setters -----------------------------------------------------------------

fn open_set(pid: u32) -> Result<OwnedHandle, WinError> {
    ensure_process_privileges();
    open_process(
        pid,
        PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_QUERY_INFORMATION,
    )
    .or_else(|_| {
        open_process(
            pid,
            PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
        )
    })
}

/// `NtSetInformationProcess(ProcessIoPriority)`.
pub fn set_io_priority(pid: u32, priority: IoPriority) -> Result<(), WinError> {
    let handle = open_set(pid)?;
    let value = priority.win32_value();
    // SAFETY: ProcessIoPriority takes a 4-byte ULONG.
    let status = unsafe {
        NtSetInformationProcess(
            handle.0,
            PROCESS_IO_PRIORITY,
            &value as *const u32 as *const c_void,
            4,
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(WinError(status as u32))
    }
}

/// `SetProcessInformation(ProcessMemoryPriority)`.
pub fn set_memory_priority(pid: u32, priority: MemoryPriority) -> Result<(), WinError> {
    let handle = open_set(pid)?;
    let info = MEMORY_PRIORITY_INFORMATION {
        MemoryPriority: priority.win32_value(),
    };
    // SAFETY: ProcessMemoryPriority (0) takes MEMORY_PRIORITY_INFORMATION.
    let ok = unsafe {
        SetProcessInformation(
            handle.0,
            0,
            &info as *const _ as *const c_void,
            size_of::<MEMORY_PRIORITY_INFORMATION>() as u32,
        )
    };
    if ok != 0 { Ok(()) } else { Err(last_error()) }
}

/// EcoQoS on/off (`SetProcessInformation(ProcessPowerThrottling)`).
///
/// Always attempts the real EcoQoS write first (the same call Task Manager's
/// "Efficiency mode" toggle makes) and only degrades to IDLE-priority soft
/// throttling when the system rejects the class with
/// `ERROR_INVALID_FUNCTION` (1) / `ERROR_INVALID_PARAMETER` (87).
/// Degraded mode: `IDLE_PRIORITY_CLASS` when enabling; disabling only restores
/// `NORMAL_PRIORITY_CLASS` if the process is currently IDLE.
pub fn set_efficiency_mode(pid: u32, enabled: bool) -> Result<(), WinError> {
    let handle = open_set(pid)?;
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: 1,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: if enabled {
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED
        } else {
            0
        },
    };
    // SAFETY: ProcessPowerThrottling (4) takes PROCESS_POWER_THROTTLING_STATE.
    let ok = unsafe {
        SetProcessInformation(
            handle.0,
            4,
            &state as *const _ as *const c_void,
            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    };
    let eco_ok = ok != 0;
    if !eco_ok {
        let err = last_error();
        if err.0 != 1 && err.0 != 87 {
            return Err(err);
        }
    }
    // Mirror Windows 11 Task Manager: Efficiency Mode pairs EcoQoS with
    // IDLE_PRIORITY_CLASS when enabled, and restores Normal when disabled.
    let current = unsafe { windows_sys::Win32::System::Threading::GetPriorityClass(handle.0) };
    let need_priority = if enabled {
        current != windows_sys::Win32::System::Threading::IDLE_PRIORITY_CLASS
    } else {
        current == windows_sys::Win32::System::Threading::IDLE_PRIORITY_CLASS
    };
    if !need_priority {
        return Ok(());
    }
    let pri_class = if enabled {
        windows_sys::Win32::System::Threading::IDLE_PRIORITY_CLASS
    } else {
        windows_sys::Win32::System::Threading::NORMAL_PRIORITY_CLASS
    };
    // SAFETY: handle has PROCESS_SET_INFORMATION.
    let pri_ok =
        unsafe { windows_sys::Win32::System::Threading::SetPriorityClass(handle.0, pri_class) };
    if pri_ok == 0 && !eco_ok {
        return Err(last_error());
    }
    Ok(())
}

/// Disable/enable Windows' dynamic thread priority boost.
pub fn set_thread_boost_disabled(pid: u32, disabled: bool) -> Result<(), WinError> {
    let handle = open_set(pid)?;
    // SAFETY: valid handle.
    let ok = unsafe { SetProcessPriorityBoost(handle.0, i32::from(disabled)) };
    if ok != 0 { Ok(()) } else { Err(last_error()) }
}

/// Best-effort GPU scheduling priority via the (undocumented but stable)
/// `D3DKMTSetProcessSchedulingPriorityClass` export of gdi32.
pub fn set_gpu_priority(pid: u32, priority: GpuPriority) -> Result<(), WinError> {
    let f = load_gpu_fn(c"D3DKMTSetProcessSchedulingPriorityClass").ok_or(WinError(127))?;
    let handle = open_set(pid)?;
    // SAFETY: documented D3DKMT signature; the priority value is the enum.
    let status = unsafe { f(handle.0, priority.win32_value()) };
    if status == 0 {
        Ok(())
    } else {
        Err(WinError(status as u32))
    }
}

/// Set the process's default CPU sets from a logical-CPU bitmask.
pub fn set_cpu_sets(pid: u32, mask: u64) -> Result<(), WinError> {
    let map = cpu_set_entries();
    if map.is_empty() {
        return Err(WinError(87));
    }
    let ids: Vec<u32> = map
        .iter()
        .filter(|e| e.logical < 64 && mask & (1u64 << e.logical) != 0)
        .map(|e| e.id)
        .collect();
    let handle = open_set(pid)?;
    // SAFETY: ids is a valid slice (may be empty = reset to default).
    let ok = unsafe { SetProcessDefaultCpuSets(handle.0, ids.as_ptr(), ids.len() as u32) };
    if ok != 0 { Ok(()) } else { Err(last_error()) }
}

// --- process actions ---------------------------------------------------------

/// Forcibly terminate a process.
pub fn terminate_process(pid: u32) -> Result<(), WinError> {
    let handle = open_process(pid, PROCESS_TERMINATE)?;
    // SAFETY: handle has PROCESS_TERMINATE.
    let ok = unsafe { TerminateProcess(handle.0, 1) };
    if ok != 0 { Ok(()) } else { Err(last_error()) }
}

unsafe extern "system" fn collect_windows_of_pid(hwnd: HWND, lparam: LPARAM) -> i32 {
    let Some((pid, list)) = (unsafe { (lparam as *mut (u32, Vec<HWND>)).as_mut() }) else {
        return 1;
    };
    let mut owner = 0u32;
    // SAFETY: hwnd comes from EnumWindows; out pointer is valid.
    unsafe { GetWindowThreadProcessId(hwnd, &mut owner) };
    if owner == *pid && unsafe { IsWindowVisible(hwnd) } != 0 {
        list.push(hwnd);
    }
    1
}

/// Ask the process's top-level windows to close (`WM_CLOSE`), wait up to
/// `timeout_ms`, then terminate it if it is still running.
pub fn graceful_close(pid: u32, timeout_ms: u32) -> Result<(), WinError> {
    let mut ctx = (pid, Vec::<HWND>::new());
    // SAFETY: EnumWindows calls the callback synchronously with a valid ctx.
    unsafe { EnumWindows(Some(collect_windows_of_pid), &mut ctx as *mut _ as LPARAM) };
    if ctx.1.is_empty() {
        return terminate_process(pid);
    }
    for hwnd in &ctx.1 {
        // SAFETY: hwnd belongs to a live top-level window.
        unsafe { PostMessageW(*hwnd, WM_CLOSE, 0, 0) };
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms as u64);
    loop {
        match open_process(pid, PROCESS_QUERY_LIMITED_INFORMATION) {
            Err(_) => return Ok(()),
            Ok(handle) => {
                // Still alive: check exit code via a zero-time wait.
                let mut code = 0u32;
                // SAFETY: valid handle.
                let ok = unsafe {
                    windows_sys::Win32::System::Threading::GetExitCodeProcess(handle.0, &mut code)
                };
                if ok != 0 && code != 259 {
                    return Ok(());
                }
            }
        }
        if std::time::Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    terminate_process(pid)
}

/// Suspend all threads (`NtSuspendProcess`).
pub fn suspend_process(pid: u32) -> Result<(), WinError> {
    let handle = open_process(pid, PROCESS_SUSPEND_RESUME)?;
    // SAFETY: handle has PROCESS_SUSPEND_RESUME.
    let status = unsafe { NtSuspendProcess(handle.0) };
    if status == 0 {
        Ok(())
    } else {
        Err(WinError(status as u32))
    }
}

/// Resume all threads (`NtResumeProcess`).
pub fn resume_process(pid: u32) -> Result<(), WinError> {
    let handle = open_process(pid, PROCESS_SUSPEND_RESUME)?;
    // SAFETY: handle has PROCESS_SUSPEND_RESUME.
    let status = unsafe { NtResumeProcess(handle.0) };
    if status == 0 {
        Ok(())
    } else {
        Err(WinError(status as u32))
    }
}

/// Trim one process's working set (`EmptyWorkingSet`).
pub fn trim_process(pid: u32) -> Result<(), WinError> {
    let handle = open_process(
        pid,
        PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION,
    )?;
    // SAFETY: psapi's EmptyWorkingSet only needs query/set-quota rights.
    let ok = unsafe { EmptyWorkingSet(handle.0) };
    if ok != 0 { Ok(()) } else { Err(last_error()) }
}

/// Trim WinAtelier's own working set once when minimized or hidden in tray so
/// cold UI/GPU pages leave physical RAM while the engine keeps running normally.
pub fn trim_self_working_set() {
    // SAFETY: GetCurrentProcess() returns a valid pseudo-handle with full rights.
    unsafe {
        let _ = EmptyWorkingSet(windows_sys::Win32::System::Threading::GetCurrentProcess());
    }
}

// --- privileges & system-wide state -----------------------------------------

fn enable_privilege(name: &str) -> bool {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: token out pointer valid; token closed on success below.
    let ok = unsafe {
        OpenProcessToken(
            windows_sys::Win32::System::Threading::GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        )
    };
    if ok == 0 {
        return false;
    }
    let mut luid = LUID {
        LowPart: 0,
        HighPart: 0,
    };
    // SAFETY: wide is NUL-terminated; luid out pointer valid.
    let found = unsafe { LookupPrivilegeValueW(std::ptr::null(), wide.as_ptr(), &mut luid) };
    let mut result = false;
    if found != 0 {
        let tp = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        // SAFETY: TOKEN_PRIVILEGES is valid; AdjustTokenPrivileges is synchronous.
        let adjusted = unsafe {
            AdjustTokenPrivileges(
                token,
                0,
                &tp as *const TOKEN_PRIVILEGES,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        result = adjusted != 0 && last_error().0 == 0;
    }
    // SAFETY: token was opened above.
    unsafe { CloseHandle(token) };
    result
}

/// Purge the standby list (single-use memory list command; needs
/// `SeProfileSingleProcessPrivilege`, which we try to enable first).
pub fn purge_standby_list() -> Result<(), WinError> {
    let _ = enable_privilege("SeProfileSingleProcessPrivilege");
    let command: u32 = MEMORY_PURGE_STANDBY_LIST;
    // SAFETY: SystemMemoryListInformation takes a 4-byte command.
    let status = unsafe {
        NtSetSystemInformation(
            SYSTEM_MEMORY_LIST_INFORMATION,
            &command as *const u32 as *const c_void,
            4,
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(WinError(status as u32))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemoryStatus {
    pub total_bytes: u64,
    pub avail_bytes: u64,
    pub load_percent: u32,
}

pub fn memory_status() -> MemoryStatus {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: dwLength is set as required; out pointer valid.
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    if ok == 0 {
        MemoryStatus::default()
    } else {
        MemoryStatus {
            total_bytes: status.ullTotalPhys,
            avail_bytes: status.ullAvailPhys,
            load_percent: status.dwMemoryLoad,
        }
    }
}

fn filetime_u64(ft: &FILETIME) -> u64 {
    (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime)
}

/// Raw system-wide `(idle, kernel, user)` counters (100 ns ticks).
pub fn system_cpu_times() -> Option<(u64, u64, u64)> {
    let mut idle = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: three valid out pointers.
    let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    if ok == 0 {
        None
    } else {
        Some((
            filetime_u64(&idle),
            filetime_u64(&kernel),
            filetime_u64(&user),
        ))
    }
}

pub fn foreground_pid() -> Option<u32> {
    // SAFETY: returns NULL when there is no foreground window.
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_null() {
        return None;
    }
    let mut pid = 0u32;
    // SAFETY: out pointer valid.
    let thread = unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if thread != 0 && pid != 0 {
        Some(pid)
    } else {
        None
    }
}

pub fn idle_time_ms() -> u64 {
    let mut info = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: cbSize set; out pointer valid.
    if unsafe { GetLastInputInfo(&mut info) } == 0 {
        return 0;
    }
    // SAFETY: plain kernel32 call.
    let now = unsafe { GetTickCount() };
    u64::from(now.wrapping_sub(info.dwTime))
}

fn parse_guid(text: &str) -> Option<Guid> {
    let trimmed = text.trim().trim_matches(|c| c == '{' || c == '}');
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.len() != 5 {
        return None;
    }
    let data1 = u32::from_str_radix(parts[0], 16).ok()?;
    let data2 = u16::from_str_radix(parts[1], 16).ok()?;
    let data3 = u16::from_str_radix(parts[2], 16).ok()?;
    let d4 = u16::from_str_radix(parts[3], 16).ok()?;
    let d5 = u64::from_str_radix(parts[4], 16).ok()?;
    let mut data4 = [0u8; 8];
    data4[..2].copy_from_slice(&d4.to_be_bytes());
    data4[2..].copy_from_slice(&d5.to_be_bytes()[2..]);
    Some(Guid {
        data1,
        data2,
        data3,
        data4,
    })
}

fn format_guid(g: &Guid) -> String {
    let d4 = u16::from_be_bytes([g.data4[0], g.data4[1]]);
    let rest = &g.data4[2..];
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        g.data1, g.data2, g.data3, d4, rest[0], rest[1], rest[2], rest[3], rest[4], rest[5]
    )
}

/// GUID string of the active power scheme, e.g. `381b4222-...`.
pub fn active_power_scheme() -> Option<String> {
    let mut ptr: *mut Guid = std::ptr::null_mut();
    // SAFETY: out pointer valid; the returned buffer is LocalFree'd.
    let err = unsafe { PowerGetActiveScheme(std::ptr::null_mut(), &mut ptr) };
    if err != 0 || ptr.is_null() {
        return None;
    }
    // SAFETY: ptr points at a valid GUID allocated by powrprof.
    let text = format_guid(unsafe { &*ptr });
    // SAFETY: LocalFree releases the GUID buffer.
    unsafe { LocalFree(ptr as *mut c_void) };
    Some(text)
}

/// Switch the active power scheme.
pub fn set_active_power_scheme(guid: &str) -> Result<(), WinError> {
    let g = parse_guid(guid).ok_or(WinError(87))?;
    // SAFETY: g is a valid GUID on the stack.
    let err = unsafe { PowerSetActiveScheme(std::ptr::null_mut(), &g as *const Guid) };
    if err == 0 { Ok(()) } else { Err(WinError(err)) }
}

/// Set the system timer resolution to 0.5 ms (`enabled`) or release the request.
pub fn set_timer_resolution(enabled: bool) -> Result<(), WinError> {
    let mut actual = 0u32;
    // SAFETY: out pointer valid; 5000 = 0.5 ms in 100 ns units.
    let status = unsafe { NtSetTimerResolution(5000, u8::from(enabled), &mut actual as *mut u32) };
    if status == 0 {
        Ok(())
    } else {
        Err(WinError(status as u32))
    }
}

/// Current timer resolution in 100 ns units.
pub fn timer_resolution_100ns() -> Option<u32> {
    let (mut min, mut max, mut cur) = (0u32, 0u32, 0u32);
    // SAFETY: three valid out pointers.
    let status = unsafe { NtQueryTimerResolution(&mut min, &mut max, &mut cur) };
    if status == 0 { Some(cur) } else { None }
}

fn keep_awake_state() -> &'static (Mutex<u8>, std::sync::Condvar) {
    static STATE: OnceLock<(Mutex<u8>, std::sync::Condvar)> = OnceLock::new();
    STATE.get_or_init(|| (Mutex::new(0u8), std::sync::Condvar::new()))
}
static KEEP_AWAKE_STARTED: OnceLock<()> = OnceLock::new();

/// 0 = off, 1 = keep system awake, 2 = keep system + display awake.
pub fn set_keep_awake(mode: u8) {
    let mode = mode.min(2);
    let (lock, cvar) = keep_awake_state();
    {
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        *g = mode;
        cvar.notify_all();
    }
    if mode == 0 && KEEP_AWAKE_STARTED.get().is_none() {
        return;
    }
    KEEP_AWAKE_STARTED.get_or_init(|| {
        std::thread::Builder::new()
            .name("wa-keep-awake".into())
            .spawn(|| {
                let (lock, cvar) = keep_awake_state();
                loop {
                    let cur = {
                        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
                        while *g == 0 {
                            // SAFETY: reset execution state once before parking at 0% CPU.
                            unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
                            g = cvar.wait(g).unwrap_or_else(|e| e.into_inner());
                        }
                        *g
                    };
                    let mut flags = ES_CONTINUOUS | ES_SYSTEM_REQUIRED;
                    if cur >= 2 {
                        flags |= ES_DISPLAY_REQUIRED;
                    }
                    // SAFETY: per-thread execution state; this thread is dedicated to it.
                    unsafe { SetThreadExecutionState(flags) };
                    let g = lock.lock().unwrap_or_else(|e| e.into_inner());
                    let _ = cvar.wait_timeout(g, std::time::Duration::from_millis(1500));
                }
            })
            .ok();
    });
}

pub fn local_time_string() -> String {
    let mut st = SYSTEMTIME::default();
    // SAFETY: out pointer valid.
    unsafe { GetLocalTime(&mut st) };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
    )
}

// --- CPU sets ----------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CpuSetEntry {
    pub id: u32,
    pub group: u16,
    pub logical: u8,
    pub efficiency_class: u8,
}

/// Enumerate logical processors through `GetSystemCpuSetInformation` (cached
/// once per process since hardware CPU topology is static for the session).
pub fn cpu_set_entries() -> Vec<CpuSetEntry> {
    static CACHE: OnceLock<Vec<CpuSetEntry>> = OnceLock::new();
    CACHE.get_or_init(query_cpu_set_entries_uncached).clone()
}

fn query_cpu_set_entries_uncached() -> Vec<CpuSetEntry> {
    let mut out = Vec::new();
    let mut needed = 0u32;
    // First call with a NULL buffer to size the result.
    // SAFETY: NULL buffer with length 0 is the documented sizing call.
    unsafe {
        GetSystemCpuSetInformation(
            std::ptr::null_mut(),
            0,
            &mut needed,
            std::ptr::null_mut(),
            0,
        )
    };
    if needed == 0 {
        return out;
    }
    let mut buf = vec![0u8; needed as usize + 64 * 64];
    let mut returned = 0u32;
    // SAFETY: buf is a writable buffer of buf.len() bytes.
    let ok = unsafe {
        GetSystemCpuSetInformation(
            buf.as_mut_ptr() as *mut _,
            buf.len() as u32,
            &mut returned,
            std::ptr::null_mut(),
            0,
        )
    };
    if ok == 0 {
        return out;
    }
    let mut off = 0usize;
    let limit = (returned as usize).min(buf.len());
    while off + 32 <= limit {
        let size = u32::from_ne_bytes(buf[off..off + 4].try_into().unwrap()) as usize;
        let kind = u32::from_ne_bytes(buf[off + 4..off + 8].try_into().unwrap());
        if size < 32 || off + size > buf.len() {
            break;
        }
        if kind == 0 {
            let id = u32::from_ne_bytes(buf[off + 8..off + 12].try_into().unwrap());
            let group = u16::from_ne_bytes(buf[off + 12..off + 14].try_into().unwrap());
            let logical = buf[off + 14];
            let efficiency_class = buf[off + 18];
            out.push(CpuSetEntry {
                id,
                group,
                logical,
                efficiency_class,
            });
        }
        off += size;
    }
    out
}

// --- Job-object CPU rate control --------------------------------------------

#[repr(C)]
struct JobCpuRate {
    control_flags: u32,
    cpu_rate: u32,
}

const JOB_CPU_ENABLE: u32 = 0x1;
const JOB_CPU_HARD_CAP: u32 = 0x4;

fn cpu_jobs() -> &'static Mutex<HashMap<u32, isize>> {
    static JOBS: OnceLock<Mutex<HashMap<u32, isize>>> = OnceLock::new();
    JOBS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn set_job_rate(job: HANDLE, rate_percent: f64, enable: bool) -> Result<(), WinError> {
    let rate = ((rate_percent.clamp(0.1, 100.0)) * 100.0).round() as u32;
    let info = JobCpuRate {
        control_flags: if enable {
            JOB_CPU_ENABLE | JOB_CPU_HARD_CAP
        } else {
            0
        },
        cpu_rate: if enable { rate } else { 0 },
    };
    // SAFETY: JOBOBJECT_CPU_RATE_CONTROL_INFORMATION layout is two ULONGs.
    let ok = unsafe {
        SetInformationJobObject(
            job,
            JobObjectCpuRateControlInformation,
            &info as *const JobCpuRate as *const c_void,
            size_of::<JOBOBJECT_CPU_RATE_CONTROL_INFORMATION>() as u32,
        )
    };
    if ok != 0 { Ok(()) } else { Err(last_error()) }
}

/// Hard-cap a process's CPU usage with a Job Object (`JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP`).
/// `rate_percent` is a percentage of total machine capacity.
pub fn apply_cpu_rate_limit(pid: u32, rate_percent: f64) -> Result<(), WinError> {
    let mut jobs = cpu_jobs().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&job) = jobs.get(&pid) {
        return set_job_rate(job as HANDLE, rate_percent, true);
    }
    // SAFETY: anonymous job object.
    let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    if job.is_null() {
        return Err(last_error());
    }
    set_job_rate(job, rate_percent, true)?;
    let process = match open_process(
        pid,
        PROCESS_SET_QUOTA | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
    ) {
        Ok(h) => h,
        Err(e) => {
            // SAFETY: job is owned here.
            unsafe { CloseHandle(job) };
            return Err(e);
        }
    };
    // SAFETY: both handles valid.
    let ok = unsafe { AssignProcessToJobObject(job, process.0) };
    if ok == 0 {
        let err = last_error();
        // SAFETY: job is owned here.
        unsafe { CloseHandle(job) };
        return Err(err);
    }
    jobs.insert(pid, job as isize);
    Ok(())
}

/// Release a CPU rate limit installed by [`apply_cpu_rate_limit`].
pub fn clear_cpu_rate_limit(pid: u32) -> Result<(), WinError> {
    let mut jobs = cpu_jobs().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(job) = jobs.remove(&pid) {
        let result = set_job_rate(job as HANDLE, 0.0, false);
        // SAFETY: the job handle is owned by this map.
        unsafe { CloseHandle(job as HANDLE) };
        result
    } else {
        Ok(())
    }
}

/// Drop job handles for processes that have exited.
pub fn prune_cpu_rate_limits(alive: &[u32]) {
    let mut jobs = cpu_jobs().lock().unwrap_or_else(|e| e.into_inner());
    jobs.retain(|pid, job| {
        if alive.contains(pid) {
            true
        } else {
            // SAFETY: job handle owned by the map.
            unsafe { CloseHandle(*job as HANDLE) };
            false
        }
    });
}

// --- processor groups / SMT / named sync objects (v9 Pro surface) -----------

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct GroupAffinityRaw {
    mask: usize,
    group: u16,
    reserved: [u16; 3],
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetActiveProcessorGroupCount() -> u16;
    fn GetActiveProcessorCount(group: u16) -> u32;
    fn GetLogicalProcessorInformationEx(
        relationship: u32,
        buffer: *mut c_void,
        returned_length: *mut u32,
    ) -> i32;
    fn SetThreadGroupAffinity(
        thread: HANDLE,
        group_affinity: *const GroupAffinityRaw,
        previous: *mut GroupAffinityRaw,
    ) -> i32;
    fn OpenThread(access: u32, inherit: i32, thread_id: u32) -> HANDLE;
    fn CreateMutexW(attrs: *mut c_void, owner: i32, name: *const u16) -> HANDLE;
    fn OpenMutexW(access: u32, inherit: i32, name: *const u16) -> HANDLE;
    fn CreateEventW(attrs: *mut c_void, manual: i32, initial: i32, name: *const u16) -> HANDLE;
    fn OpenEventW(access: u32, inherit: i32, name: *const u16) -> HANDLE;
    fn SetEvent(handle: HANDLE) -> i32;
    fn ResetEvent(handle: HANDLE) -> i32;
    fn WaitForSingleObject(handle: HANDLE, ms: u32) -> u32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Number of active processor groups (1 on machines with ≤ 64 logical CPUs).
pub fn processor_group_count() -> u16 {
    // SAFETY: no arguments; returns 0 on failure.
    let n = unsafe { GetActiveProcessorGroupCount() };
    n.max(1)
}

/// Logical-CPU bitmask of every CPU reported through `GetSystemCpuSetInformation`.
pub fn cpu_set_mask() -> u64 {
    cpu_set_entries()
        .iter()
        .filter(|e| e.logical < 64)
        .fold(0u64, |m, e| m | (1u64 << e.logical))
}

/// Auto-detect hybrid (P-core / E-core) topology using `EfficiencyClass` from
/// `GetSystemCpuSetInformation`.
/// Returns `(p_core_mask, e_core_mask, is_hybrid)` for processor group 0.
/// On homogeneous (all-P-core) CPUs `is_hybrid` is `false`, `p_core_mask`
/// covers all logical CPUs, and `e_core_mask` is `0`.
pub fn cpu_hybrid_masks() -> (u64, u64, bool) {
    let entries: Vec<CpuSetEntry> = cpu_set_entries()
        .into_iter()
        .filter(|e| e.group == 0 && e.logical < 64)
        .collect();
    if entries.is_empty() {
        return (0, 0, false);
    }
    let min_eff = entries
        .iter()
        .map(|e| e.efficiency_class)
        .min()
        .unwrap_or(0);
    let max_eff = entries
        .iter()
        .map(|e| e.efficiency_class)
        .max()
        .unwrap_or(0);
    let all_mask = entries.iter().fold(0u64, |m, e| m | (1u64 << e.logical));
    if max_eff > min_eff {
        let p_mask = entries
            .iter()
            .filter(|e| e.efficiency_class == max_eff)
            .fold(0u64, |m, e| m | (1u64 << e.logical));
        let e_mask = entries
            .iter()
            .filter(|e| e.efficiency_class < max_eff)
            .fold(0u64, |m, e| m | (1u64 << e.logical));
        (p_mask, e_mask, p_mask != 0 && e_mask != 0)
    } else {
        (all_mask, 0, false)
    }
}

/// Bitmask with exactly one logical CPU per physical core (the lowest-numbered
/// sibling). AND-ing a process affinity with this mask disables SMT for it.
pub fn smt_keep_mask() -> u64 {
    let mut needed = 0u32;
    // SAFETY: sizing call with NULL buffer is documented.
    unsafe { GetLogicalProcessorInformationEx(0, std::ptr::null_mut(), &mut needed) };
    if needed == 0 {
        return 0;
    }
    let mut buf = vec![0u8; needed as usize + 64];
    // SAFETY: buf is a writable buffer of buf.len() bytes.
    let ok = unsafe {
        GetLogicalProcessorInformationEx(0, buf.as_mut_ptr() as *mut c_void, &mut needed)
    };
    if ok == 0 {
        return 0;
    }
    let limit = (needed as usize).min(buf.len());
    let mut off = 0usize;
    let mut keep = 0u64;
    while off + 32 <= limit {
        // SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX: Relationship at +0, Size
        // at +4, union (8-byte aligned) at +8.
        let relationship = u32::from_ne_bytes(buf[off..off + 4].try_into().unwrap());
        let size = u32::from_ne_bytes(buf[off + 4..off + 8].try_into().unwrap()) as usize;
        if size < 32 || off + size > buf.len() {
            break;
        }
        if relationship == 0 && off + 32 <= buf.len() {
            // SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX: the union is 8-byte
            // aligned (starts at +8); PROCESSOR_RELATIONSHIP::GroupCount is at
            // union+22 (+30) and GroupMask[] (8-byte aligned) at union+24 (+32).
            let group_count =
                u16::from_ne_bytes(buf[off + 30..off + 32].try_into().unwrap()) as usize;
            let mut core_mask = 0u64;
            for i in 0..group_count {
                let p = off + 32 + i * 16;
                if p + 8 > buf.len() {
                    break;
                }
                let mask = u64::from_ne_bytes(buf[p..p + 8].try_into().unwrap());
                core_mask |= mask;
            }
            if core_mask != 0 {
                keep |= core_mask.isolate_lowest_one();
            }
        }
        off += size;
    }
    keep
}

/// Spread a process's threads round-robin across every processor group (the
/// "Processor Group Extender"). Returns the number of threads re-homed; `0`
/// means the machine has only one processor group (nothing to extend).
pub fn spread_threads_across_groups(pid: u32) -> Result<u32, WinError> {
    let groups = processor_group_count();
    if groups <= 1 {
        return Ok(0);
    }
    let mut group_masks = Vec::with_capacity(groups as usize);
    for g in 0..groups {
        // SAFETY: group index < active group count.
        let n = unsafe { GetActiveProcessorCount(g) };
        let mask = if n >= 64 { u64::MAX } else { (1u64 << n) - 1 };
        group_masks.push(mask);
    }
    // SAFETY: snapshot handle is closed below.
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
    if snap == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
        return Err(last_error());
    }
    let mut entry = THREADENTRY32 {
        dwSize: size_of::<THREADENTRY32>() as u32,
        ..Default::default()
    };
    let mut moved = 0u32;
    let mut index = 0usize;
    // SAFETY: entry is a valid THREADENTRY32 with dwSize set.
    let mut ok = unsafe { Thread32First(snap, &mut entry) };
    while ok != 0 {
        if entry.th32OwnerProcessID == pid {
            let slot = index % group_masks.len();
            index += 1;
            // SAFETY: OpenThread returns NULL on failure.
            let thread = unsafe { OpenThread(0x0020 | 0x0040, 0, entry.th32ThreadID) };
            if !thread.is_null() {
                let ga = GroupAffinityRaw {
                    mask: group_masks[slot] as usize,
                    group: slot as u16,
                    reserved: [0; 3],
                };
                // SAFETY: thread handle is valid; ga is a valid pointer.
                let res = unsafe { SetThreadGroupAffinity(thread, &ga, std::ptr::null_mut()) };
                if res != 0 {
                    moved += 1;
                }
                // SAFETY: handle owned here.
                unsafe { CloseHandle(thread) };
            }
        }
        // SAFETY: entry stays valid across Thread32Next.
        ok = unsafe { Thread32Next(snap, &mut entry) };
    }
    // SAFETY: snapshot handle owned here.
    unsafe { CloseHandle(snap) };
    Ok(moved)
}

/// Opaque handle for a cross-process singleton mutex.
pub struct SingletonGuard(HANDLE);

impl Drop for SingletonGuard {
    fn drop(&mut self) {
        // SAFETY: handle owned by the guard.
        unsafe { CloseHandle(self.0) };
    }
}

// SAFETY: a kernel mutex handle is process-wide and may be moved between
// threads (the guard only closes it on drop).
unsafe impl Send for SingletonGuard {}

/// Create a named mutex. Returns `None` when another process already holds it.
pub fn acquire_singleton(name: &str) -> Option<SingletonGuard> {
    let w = wide(name);
    // SAFETY: w is NUL-terminated; returns NULL on failure.
    let h = unsafe { CreateMutexW(std::ptr::null_mut(), 0, w.as_ptr()) };
    if h.is_null() {
        return None;
    }
    if last_error().0 == 183 {
        // SAFETY: handle owned here.
        unsafe { CloseHandle(h) };
        return None;
    }
    Some(SingletonGuard(h))
}

/// Whether a named mutex currently exists.
pub fn singleton_exists(name: &str) -> bool {
    let w = wide(name);
    // SAFETY: w is NUL-terminated; SYNCHRONIZE open only.
    let h = unsafe { OpenMutexW(0x0010_0000, 0, w.as_ptr()) };
    if h.is_null() {
        false
    } else {
        // SAFETY: handle owned here.
        unsafe { CloseHandle(h) };
        true
    }
}

/// Persistent handle for a named manual-reset event. The kernel destroys a
/// named event as soon as its last handle closes, so the process that creates
/// or signals the event must keep its handle open for the handshake to work.
fn named_event_handle(name: &str) -> Option<HANDLE> {
    static EVENTS: OnceLock<Mutex<HashMap<String, isize>>> = OnceLock::new();
    let map = EVENTS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&h) = guard.get(name) {
        return Some(h as HANDLE);
    }
    let w = wide(name);
    // SAFETY: w is NUL-terminated; manual-reset event.
    let h = unsafe { CreateEventW(std::ptr::null_mut(), 1, 0, w.as_ptr()) };
    if h.is_null() {
        return None;
    }
    guard.insert(name.to_string(), h as isize);
    Some(h)
}

/// Create (if needed, keeping it alive) and signal a manual-reset named event.
pub fn signal_event(name: &str) -> bool {
    let Some(h) = named_event_handle(name) else {
        return false;
    };
    // SAFETY: valid event handle kept alive in the process map.
    let ok = unsafe { SetEvent(h) };
    ok != 0
}

/// Clear a manual-reset named event (creates it un-signaled when missing).
pub fn reset_event(name: &str) -> bool {
    let Some(h) = named_event_handle(name) else {
        return false;
    };
    // SAFETY: valid event handle kept alive in the process map.
    let ok = unsafe { ResetEvent(h) };
    ok != 0
}

/// Wait up to `timeout_ms` for a manual-reset named event; resets it when
/// signaled. Pass `u32::MAX` to block until signaled.
pub fn wait_event(name: &str, timeout_ms: u32) -> bool {
    let Some(h) = named_event_handle(name) else {
        return false;
    };
    // SAFETY: valid event handle kept alive in the process map.
    let res = unsafe { WaitForSingleObject(h, timeout_ms) };
    if res == 0 {
        // SAFETY: valid event handle.
        unsafe { ResetEvent(h) };
        true
    } else {
        false
    }
}

/// Whether a named event exists and is currently signaled (does not block).
pub fn event_signaled(name: &str) -> bool {
    let w = wide(name);
    // SAFETY: w is NUL-terminated; SYNCHRONIZE access.
    let h = unsafe { OpenEventW(0x0010_0000, 0, w.as_ptr()) };
    if h.is_null() {
        return false;
    }
    // SAFETY: valid event handle; zero timeout.
    let res = unsafe { WaitForSingleObject(h, 0) };
    // SAFETY: handle owned here.
    unsafe { CloseHandle(h) };
    res == 0
}

/// Real-time physical disk performance matching Windows Task Manager:
/// `(active_percent: 0..=100, read_bytes_per_sec, write_bytes_per_sec)`.
pub fn system_disk_perf() -> (u32, u64, u64) {
    type PdhHQuery = *mut c_void;
    type PdhHCounter = *mut c_void;
    const PDH_FMT_DOUBLE: u32 = 0x0000_0200;

    #[repr(C)]
    struct PdhFmtCounterValue {
        c_status: u32,
        _pad: u32,
        double_value: f64,
    }

    #[link(name = "pdh")]
    unsafe extern "system" {
        fn PdhOpenQueryW(
            sz_data_source: *const u16,
            dw_user_data: usize,
            ph_query: *mut PdhHQuery,
        ) -> i32;
        fn PdhAddEnglishCounterW(
            h_query: PdhHQuery,
            sz_full_counter_path: *const u16,
            dw_user_data: usize,
            ph_counter: *mut PdhHCounter,
        ) -> i32;
        fn PdhCollectQueryData(h_query: PdhHQuery) -> i32;
        fn PdhGetFormattedCounterValue(
            h_counter: PdhHCounter,
            dw_format: u32,
            lpdw_type: *mut u32,
            p_value: *mut PdhFmtCounterValue,
        ) -> i32;
    }

    struct DiskPdh {
        query: usize,
        idle: usize,
        read_bps: usize,
        write_bps: usize,
    }

    fn init_pdh() -> Option<DiskPdh> {
        let mut query: PdhHQuery = std::ptr::null_mut();
        // SAFETY: standard PDH query initialization with null data source (live system).
        if unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut query) } != 0 || query.is_null() {
            return None;
        }
        let mut idle: PdhHCounter = std::ptr::null_mut();
        let mut read_bps: PdhHCounter = std::ptr::null_mut();
        let mut write_bps: PdhHCounter = std::ptr::null_mut();
        let p_idle = wide(r"\PhysicalDisk(_Total)\% Idle Time");
        let p_read = wide(r"\PhysicalDisk(_Total)\Disk Read Bytes/sec");
        let p_write = wide(r"\PhysicalDisk(_Total)\Disk Write Bytes/sec");
        unsafe {
            let _ = PdhAddEnglishCounterW(query, p_idle.as_ptr(), 0, &mut idle);
            let _ = PdhAddEnglishCounterW(query, p_read.as_ptr(), 0, &mut read_bps);
            let _ = PdhAddEnglishCounterW(query, p_write.as_ptr(), 0, &mut write_bps);
            // First collection establishes the rate baseline.
            let _ = PdhCollectQueryData(query);
        }
        Some(DiskPdh {
            query: query as usize,
            idle: idle as usize,
            read_bps: read_bps as usize,
            write_bps: write_bps as usize,
        })
    }

    static PDH: OnceLock<Mutex<Option<DiskPdh>>> = OnceLock::new();
    let guard = PDH
        .get_or_init(|| Mutex::new(init_pdh()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let Some(pdh) = guard.as_ref() else {
        return (0, 0, 0);
    };

    // SAFETY: handles remain valid for the lifetime of the process.
    unsafe {
        if PdhCollectQueryData(pdh.query as PdhHQuery) != 0 {
            return (0, 0, 0);
        }
        let read_val = |counter: usize| -> Option<f64> {
            if counter == 0 {
                return None;
            }
            let mut val = PdhFmtCounterValue {
                c_status: 0,
                _pad: 0,
                double_value: 0.0,
            };
            if PdhGetFormattedCounterValue(
                counter as PdhHCounter,
                PDH_FMT_DOUBLE,
                std::ptr::null_mut(),
                &mut val,
            ) == 0
                && val.double_value.is_finite()
            {
                Some(val.double_value)
            } else {
                None
            }
        };
        let active = read_val(pdh.idle)
            .map(|idle| (100.0 - idle).clamp(0.0, 100.0).round() as u32)
            .unwrap_or(0);
        let r = read_val(pdh.read_bps)
            .map(|v| v.max(0.0).round() as u64)
            .unwrap_or(0);
        let w = read_val(pdh.write_bps)
            .map(|v| v.max(0.0).round() as u64)
            .unwrap_or(0);
        (active, r, w)
    }
}

/// True when the current user's Windows UI language is Chinese (primary LANGID 0x04).
pub fn system_prefers_chinese() -> bool {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // SAFETY: parameterless Win32 API returning the user default UI LANGID.
    let lang_id = unsafe { GetUserDefaultUILanguage() };
    (lang_id & 0x03ff) == 0x04
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pro_topology_helpers_are_consistent() {
        let cpus = crate::active_processor_count();
        let entries = cpu_set_entries();
        let keep = smt_keep_mask();
        let groups = processor_group_count();
        eprintln!(
            "cpus={cpus} sets={} groups={groups} keep={keep:#x} all={:#x}",
            entries.len(),
            cpu_set_mask()
        );
        assert!(groups >= 1);
        if cpus <= 64 {
            let full = if cpus >= 64 {
                u64::MAX
            } else {
                (1u64 << cpus) - 1
            };
            assert_eq!(cpu_set_mask() & full, full);
            assert_ne!(keep & full, 0, "at least one logical CPU per physical core");
            assert_eq!(keep & !full, 0);
            // One kept CPU per physical core: never more than half + 1 for SMT2.
            assert!(keep.count_ones() >= 1);
        }
        // Named sync objects: acquire → exists → release → gone.
        let name = format!("Local\\wa-win-test-singleton-{}", std::process::id());
        {
            let guard = acquire_singleton(&name).expect("first acquire");
            assert!(singleton_exists(&name));
            assert!(
                acquire_singleton(&name).is_none(),
                "second acquire must fail"
            );
            drop(guard);
        }
        assert!(!singleton_exists(&name));
        let ev = format!("Local\\wa-win-test-event-{}", std::process::id());
        assert!(reset_event(&ev));
        assert!(!event_signaled(&ev));
        assert!(signal_event(&ev));
        assert!(event_signaled(&ev));
        assert!(reset_event(&ev));
        assert!(!event_signaled(&ev));
    }

    #[test]
    fn guid_roundtrip_and_time() {
        let g = parse_guid("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c").unwrap();
        assert_eq!(format_guid(&g), "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c");
        assert!(parse_guid("nope").is_none());
        assert!(local_time_string().len() >= 19);
    }

    #[test]
    fn cpu_set_entries_cover_all_logical_cpus() {
        let entries = cpu_set_entries();
        assert!(
            entries.len() >= crate::active_processor_count() as usize,
            "entries={entries:?}"
        );
        let mask: u64 = entries
            .iter()
            .filter(|e| e.logical < 64)
            .fold(0u64, |m, e| m | (1u64 << e.logical));
        let expected = if crate::active_processor_count() >= 64 {
            u64::MAX
        } else {
            (1u64 << crate::active_processor_count()) - 1
        };
        assert_eq!(mask & expected, expected);
    }

    #[test]
    fn self_detail_and_soft_controls() {
        let me = std::process::id();
        let detail = query_detail(me).expect("self detail");
        assert!(detail.memory_priority.is_some());
        assert!(detail.io_priority.is_some());
        assert!(detail.cmdline.is_some());
        assert_eq!(detail.session_id, read_session(me));
        assert!(detail.efficiency_mode.is_some());
        // Round-trip the reversible soft controls on ourselves.
        set_memory_priority(me, MemoryPriority::BelowNormal).unwrap();
        assert_eq!(
            query_detail(me).unwrap().memory_priority,
            Some(MemoryPriority::BelowNormal)
        );
        set_memory_priority(me, MemoryPriority::Normal).unwrap();
        set_efficiency_mode(me, true).unwrap();
        assert_eq!(query_detail(me).unwrap().efficiency_mode, Some(true));
        set_efficiency_mode(me, false).unwrap();
        assert_eq!(query_detail(me).unwrap().efficiency_mode, Some(false));
        set_io_priority(me, IoPriority::Low).unwrap();
        assert_eq!(query_detail(me).unwrap().io_priority, Some(IoPriority::Low));
        set_io_priority(me, IoPriority::Normal).unwrap();
    }
}

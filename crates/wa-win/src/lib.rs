//! wa-win — the ONLY crate allowed to contain `unsafe` Win32 calls.
//!
//! M1: process enumeration, per-process priority class and processor affinity
//! read/write, and the times/memory counters the sampler needs.
//! Everything here is a thin, safe wrapper: no policy decisions live here.

use std::collections::HashMap;
use std::fmt;
use std::mem::size_of;
use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use windows_sys::Win32::Foundation::{
    CloseHandle, FILETIME, GetLastError, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, LRESULT, RECT,
    WPARAM,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows_sys::Win32::System::Threading::{
    ALL_PROCESSOR_GROUPS, GetActiveProcessorCount, GetPriorityClass, GetProcessAffinityMask,
    GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SET_INFORMATION, QueryFullProcessImageNameW, SetPriorityClass, SetProcessAffinityMask,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, DefWindowProcW, EnumWindows, GW_HWNDPREV, GWL_EXSTYLE, GWL_STYLE,
    GWLP_WNDPROC, GetClassNameW, GetSystemMetrics, GetWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, IMAGE_ICON, IsIconic, IsWindow, IsWindowVisible, IsZoomed,
    LoadImageW, SM_CXICON, SM_CXSMICON, SM_CYICON, SM_CYSMICON, SendMessageW, SetWindowLongPtrW,
    WM_CLOSE, WNDPROC, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_VISIBLE,
};
use windows_sys::core::BOOL;

use wa_core::{PriorityClass, ProcessKey};

/// Opt out of RivaTuner Statistics Server (RTSS / MSI Afterburner) OSD hooking.
///
/// RTSS inspects the main executable's PE export table for the data symbol
/// `RTSSHooksCompatibility`; when exported with value `0`, RTSS skips
/// automatic DirectX/Vulkan overlay injection into this process.
#[unsafe(no_mangle)]
#[used]
pub static RTSSHooksCompatibility: u32 = 0;

mod sys;
pub use sys::{
    CpuSetEntry, EfficiencySupport, MemoryStatus, ProcessDetail, SingletonGuard, acquire_singleton,
    active_power_scheme, apply_cpu_rate_limit, clear_cpu_rate_limit, cpu_hybrid_masks,
    cpu_set_entries, cpu_set_mask, efficiency_mode_supported, efficiency_probe_summary,
    efficiency_support, event_signaled, foreground_pid, graceful_close, idle_time_ms,
    local_time_string, memory_status, processor_group_count, prune_cpu_rate_limits,
    purge_standby_list, query_detail, reset_event, resume_process, set_active_power_scheme,
    set_cpu_sets, set_efficiency_mode, set_gpu_priority, set_io_priority, set_keep_awake,
    set_memory_priority, set_thread_boost_disabled, set_timer_resolution, signal_event,
    singleton_exists, smt_keep_mask, spread_threads_across_groups, suspend_process,
    system_cpu_times, system_disk_perf, system_prefers_chinese, terminate_process,
    timer_resolution_100ns, trim_process, trim_self_working_set, wait_event,
};

mod tray;
pub use tray::{
    TrayEvent, capture_blurred_backdrop, cursor_pos_in_main_window, hide_main_window, present_main,
    remove_tray_icon, set_close_to_tray, show_main_window, start_tray, take_tray_receiver,
    tray_running,
};

mod icons;
pub use icons::{extract_file_icon_rgba, extract_process_icon_rgba, visible_window_pids};

pub mod appx;
pub mod crypto;
pub mod defender;
pub mod filemon;
pub mod fs;
pub mod hardware_native;
pub mod http;
pub mod memreduct;
pub mod net;
pub mod power;
pub mod proc_exec;
pub mod reg;
pub mod restore;
pub mod shell;
pub mod svc;
pub mod tasks;

/// A Win32 error code returned by `GetLastError`, with a readable message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WinError(pub u32);

impl fmt::Display for WinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self.0 {
            2 => "找不到指定的文件或注册表项",
            3 => "找不到指定的路径",
            5 => "拒绝访问（需要管理员权限，或这是受保护的系统进程）",
            32 => "文件正被另一个程序占用",
            87 => "参数无效",
            258 => "等待超时",
            1056 => "服务已经在运行",
            1060 => "找不到指定的服务",
            1062 => "服务当前未运行",
            1072 => "服务已被标记为删除（关闭所有管理器窗口后生效）",
            1168 => "找不到进程（它可能已退出）",
            1223 => "操作已取消（例如拒绝了管理员授权提示）",
            _ => "Win32 调用失败",
        };
        write!(f, "{}（错误码 {}）", text, self.0)
    }
}

impl std::error::Error for WinError {}

fn last_error() -> WinError {
    WinError(unsafe { GetLastError() })
}

/// A tiny RAII wrapper so `CloseHandle` is always paired with an `OpenProcess`.
struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

fn open_process(pid: u32, access: u32) -> Result<OwnedHandle, WinError> {
    // SAFETY: plain Win32 call; the returned handle is owned by OwnedHandle.
    let handle = unsafe { OpenProcess(access, 0, pid) };
    if handle.is_null() {
        Err(last_error())
    } else {
        Ok(OwnedHandle(handle))
    }
}

fn filetime_to_u64(ft: &FILETIME) -> u64 {
    (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime)
}

fn wide_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// One raw process record plus the fields we could read for it.
///
/// Fields are `Option`/0 when the process is protected and cannot be queried;
/// the process is still listed (its name comes from the Toolhelp snapshot).
#[derive(Clone, Debug, Default)]
pub struct WinProcess {
    pub pid: u32,
    pub parent_pid: u32,
    pub name: String,
    pub path: Option<String>,
    /// Creation time as a Windows FILETIME (0 = unknown).
    pub created: u64,
    pub threads: u32,
    pub priority_raw: Option<u32>,
    pub affinity_mask: Option<u64>,
    pub working_set_bytes: u64,
    pub private_bytes: u64,
    /// Kernel + user time in 100 ns ticks (0 = unknown).
    pub cpu_time_100ns: u64,
    /// Cumulative read + write transfer bytes from GetProcessIoCounters (0 = unknown).
    pub io_bytes: u64,
    /// Effective efficiency state: EcoQoS execution-speed bit when readable,
    /// otherwise whether the process runs at `IDLE_PRIORITY_CLASS` (the
    /// priority class Windows 11 pairs with efficiency mode). Check
    /// [`efficiency_support`] to tell native EcoQoS from soft throttle in the UI.
    pub efficiency_mode: Option<bool>,
}

impl WinProcess {
    pub fn key(&self) -> ProcessKey {
        ProcessKey {
            pid: self.pid,
            created: self.created,
        }
    }
}

fn read_path(handle: HANDLE) -> Option<String> {
    let mut buf = vec![0u16; 32768];
    let mut len = buf.len() as u32;
    // SAFETY: `buf` is a valid writable buffer and `len` its length in u16 units.
    let ok = unsafe {
        QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len)
    };
    if ok == 0 {
        None
    } else {
        Some(wide_to_string(&buf[..len as usize]))
    }
}

fn read_times(handle: HANDLE) -> Option<(u64, u64)> {
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: four valid out-pointers.
    let ok = unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) };
    if ok == 0 {
        None
    } else {
        Some((
            filetime_to_u64(&creation),
            filetime_to_u64(&kernel).saturating_add(filetime_to_u64(&user)),
        ))
    }
}

fn read_memory(handle: HANDLE) -> (u64, u64) {
    let mut counters = PROCESS_MEMORY_COUNTERS_EX {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    // SAFETY: the documented pattern: pass a PROCESS_MEMORY_COUNTERS_EX through
    // a PROCESS_MEMORY_COUNTERS pointer with cb set to the larger struct size.
    let ok = unsafe {
        GetProcessMemoryInfo(
            handle,
            &mut counters as *mut PROCESS_MEMORY_COUNTERS_EX as *mut PROCESS_MEMORY_COUNTERS,
            counters.cb,
        )
    };
    if ok == 0 {
        (0, 0)
    } else {
        (counters.WorkingSetSize as u64, counters.PrivateUsage as u64)
    }
}

fn read_io_bytes(handle: HANDLE) -> u64 {
    #[repr(C)]
    #[derive(Default)]
    struct IoCounters {
        read_operation_count: u64,
        write_operation_count: u64,
        other_operation_count: u64,
        read_transfer_count: u64,
        write_transfer_count: u64,
        other_transfer_count: u64,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetProcessIoCounters(hprocess: HANDLE, lp_io_counters: *mut IoCounters) -> BOOL;
    }
    let mut io = IoCounters::default();
    // SAFETY: valid out-pointer matching Win32 IO_COUNTERS layout.
    let ok = unsafe { GetProcessIoCounters(handle, &mut io) };
    if ok == 0 {
        0
    } else {
        io.read_transfer_count
            .saturating_add(io.write_transfer_count)
    }
}

/// Fill the queryable fields of a `WinProcess` from a live process handle.
/// When `cached_path` is provided (`Some(p)`), skips `QueryFullProcessImageNameW`.
fn enrich(p: &mut WinProcess, handle: HANDLE, cached_path: Option<Option<String>>) {
    if let Some((created, cpu_time)) = read_times(handle) {
        p.created = created;
        p.cpu_time_100ns = cpu_time;
    }
    p.path = match cached_path {
        Some(path) => path,
        None => read_path(handle),
    };
    // SAFETY: `handle` is a valid process handle with query rights.
    let priority = unsafe { GetPriorityClass(handle) };
    if priority != 0 {
        p.priority_raw = Some(priority);
    }
    let mut process_mask: usize = 0;
    let mut system_mask: usize = 0;
    // SAFETY: both out-pointers are valid.
    let ok = unsafe { GetProcessAffinityMask(handle, &mut process_mask, &mut system_mask) };
    if ok != 0 {
        p.affinity_mask = Some(process_mask as u64);
    }
    let (working_set, private) = read_memory(handle);
    p.working_set_bytes = working_set;
    p.private_bytes = private;
    p.io_bytes = read_io_bytes(handle);
    p.efficiency_mode = sys::read_efficiency(handle);
}

/// Enumerate every process in the system (Toolhelp snapshot + per-process detail).
/// Caches `(pid, created_filetime) -> exe_path` across snapshots so
/// `QueryFullProcessImageNameW` is only invoked once per newly-spawned process.
pub fn snapshot_processes() -> Vec<WinProcess> {
    type PathCacheMap = HashMap<(u32, u64), Option<String>>;
    static PATH_CACHE: OnceLock<Mutex<PathCacheMap>> = OnceLock::new();
    let cache = PATH_CACHE.get_or_init(|| Mutex::new(HashMap::new()));

    // Enable SeDebugPrivilege / SeIncreaseBasePriorityPrivilege BEFORE the very
    // first snapshot so all later snapshots see the same process set.
    sys::prepare_process_access();
    let mut out = Vec::new();
    // SAFETY: standard Toolhelp snapshot; INVALID_HANDLE_VALUE is checked.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
        return out;
    }
    let _snapshot_guard = OwnedHandle(snapshot);

    let prev_map = cache.lock().map(|g| g.clone()).unwrap_or_default();
    let mut next_map = HashMap::with_capacity(prev_map.len().max(128));

    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: entry is a valid PROCESSENTRY32W with dwSize set.
    let mut ok = unsafe { Process32FirstW(snapshot, &mut entry) };
    while ok != 0 {
        let mut p = WinProcess {
            pid: entry.th32ProcessID,
            parent_pid: entry.th32ParentProcessID,
            name: wide_to_string(&entry.szExeFile),
            threads: entry.cntThreads,
            ..Default::default()
        };
        if let Ok(handle) = open_process(p.pid, PROCESS_QUERY_LIMITED_INFORMATION) {
            if let Some((created, cpu_time)) = read_times(handle.0) {
                p.created = created;
                p.cpu_time_100ns = cpu_time;
            }
            let cached = (p.created != 0)
                .then(|| prev_map.get(&(p.pid, p.created)).cloned())
                .flatten();
            enrich(&mut p, handle.0, cached);
            if p.created != 0 {
                next_map.insert((p.pid, p.created), p.path.clone());
            }
        }
        out.push(p);
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        // SAFETY: entry is a valid PROCESSENTRY32W.
        ok = unsafe { Process32NextW(snapshot, &mut entry) };
    }
    if let Ok(mut g) = cache.lock() {
        *g = next_map;
    }
    out
}

/// Query one process by PID (used for read-back after a change and for self metrics).
pub fn query_process(pid: u32) -> Option<WinProcess> {
    let handle = open_process(pid, PROCESS_QUERY_LIMITED_INFORMATION).ok()?;
    let path = read_path(handle.0);
    let name = path
        .as_deref()
        .and_then(|p| std::path::Path::new(p).file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut p = WinProcess {
        pid,
        name,
        ..Default::default()
    };
    enrich(&mut p, handle.0, Some(path));
    Some(p)
}

/// Read the current priority class as its raw Win32 value.
pub fn get_priority_class(pid: u32) -> Result<u32, WinError> {
    let handle = open_process(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
    // SAFETY: valid handle.
    let value = unsafe { GetPriorityClass(handle.0) };
    if value == 0 {
        Err(last_error())
    } else {
        Ok(value)
    }
}

/// Read the current processor affinity mask.
pub fn get_process_affinity(pid: u32) -> Result<u64, WinError> {
    let handle = open_process(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
    let mut process_mask: usize = 0;
    let mut system_mask: usize = 0;
    // SAFETY: both out-pointers are valid.
    let ok = unsafe { GetProcessAffinityMask(handle.0, &mut process_mask, &mut system_mask) };
    if ok == 0 {
        Err(last_error())
    } else {
        Ok(process_mask as u64)
    }
}

/// Change a process's priority class. Caller is responsible for recording a
/// rollback entry and comparing the process creation time before calling.
pub fn set_priority_class(pid: u32, class: PriorityClass) -> Result<(), WinError> {
    let handle = open_process(
        pid,
        PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
    )?;
    // SAFETY: valid handle with PROCESS_SET_INFORMATION.
    let ok = unsafe { SetPriorityClass(handle.0, class.win32_value()) };
    if ok == 0 { Err(last_error()) } else { Ok(()) }
}

/// Change a process's processor affinity mask.
pub fn set_process_affinity(pid: u32, mask: u64) -> Result<(), WinError> {
    if mask == 0 {
        return Err(WinError(87));
    }
    let handle = open_process(
        pid,
        PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
    )?;
    // SAFETY: valid handle with PROCESS_SET_INFORMATION.
    let ok = unsafe { SetProcessAffinityMask(handle.0, mask as usize) };
    if ok == 0 { Err(last_error()) } else { Ok(()) }
}

/// Number of logical processors on this machine (all processor groups).
pub fn active_processor_count() -> u32 {
    // SAFETY: no arguments, returns 0 on failure.
    let count = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) };
    if count == 0 {
        std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(1)
    } else {
        count
    }
}

/// Previous window proc per HWND (the two winit windows have different ones).
fn previous_window_procs() -> &'static Mutex<HashMap<isize, isize>> {
    static PROCS: OnceLock<Mutex<HashMap<isize, isize>>> = OnceLock::new();
    PROCS.get_or_init(|| Mutex::new(HashMap::new()))
}
/// HWND whose window proc we subclassed (0 = not found yet).
static GUARD_HWND: AtomicIsize = AtomicIsize::new(0);

/// Our tiny subclass window proc: on `WM_CLOSE` we exit the process immediately.
/// This is a belt-and-braces guard on top of iced's own close handling: a
/// user closing the window must always terminate (0 residue), even if the
/// framework's close event is missed while the app is idle.
fn close_guard_log(msg: &str) {
    if let Ok(path) = std::env::var("WINATELIER_CLOSE_GUARD_LOG")
        && let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
    {
        use std::io::Write as _;
        let _ = writeln!(f, "{msg}");
    }
}

/// Optional hook run right before the close guard force-exits the process
/// (used to hand the engine over to `--daemon` before the GUI disappears).
static EXIT_HOOK: AtomicUsize = AtomicUsize::new(0);

/// Register a process-exit hook invoked before a guard-triggered exit.
pub fn set_exit_hook(hook: fn()) {
    EXIT_HOOK.store(hook as usize, Ordering::SeqCst);
}

fn run_exit_hook() {
    let raw = EXIT_HOOK.load(Ordering::SeqCst);
    if raw != 0 {
        // SAFETY: only function pointers stored by `set_exit_hook` are called.
        let hook: fn() = unsafe { std::mem::transmute::<usize, fn()>(raw) };
        hook();
    }
}

unsafe extern "system" fn close_guard_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    const WM_NCCALCSIZE: u32 = 0x0083;
    const WM_NCHITTEST: u32 = 0x0084;
    const HTLEFT: LRESULT = 10;
    const HTRIGHT: LRESULT = 11;
    const HTTOP: LRESULT = 12;
    const HTTOPLEFT: LRESULT = 13;
    const HTTOPRIGHT: LRESULT = 14;
    const HTBOTTOM: LRESULT = 15;
    const HTBOTTOMLEFT: LRESULT = 16;
    const HTBOTTOMRIGHT: LRESULT = 17;
    if msg == WM_CLOSE {
        close_guard_log("WM_CLOSE in guard proc");
        if tray::close_should_exit() {
            // Terminate immediately: all state that matters (rollback journal) is
            // already flushed synchronously. ExitProcess cannot deadlock inside
            // the window-proc call (unlike std::process::exit's runtime cleanup).
            run_exit_hook();
            tray::remove_tray_icon();
            unsafe { windows_sys::Win32::System::Threading::ExitProcess(0) };
        }
        // Default close behaviour: hide into the tray, keep running. The tray
        // menu's "退出" (or WINATELIER_EXIT_ON_CLOSE) is the real exit path.
        close_guard_log("WM_CLOSE -> hide to tray");
        tray::hide_main_window();
        return 0;
    }

    // Keep the frameless window 100% client area even with WS_THICKFRAME
    // enabled so Windows never paints a default titlebar/white top border.
    if msg == WM_NCCALCSIZE && wparam != 0 && hwnd as isize == GUARD_HWND.load(Ordering::Relaxed) {
        if unsafe { IsZoomed(hwnd) } != 0 {
            #[repr(C)]
            struct MonitorInfo {
                cb_size: u32,
                rc_monitor: RECT,
                rc_work: RECT,
                dw_flags: u32,
            }
            #[link(name = "user32")]
            unsafe extern "system" {
                fn MonitorFromWindow(hwnd: HWND, dw_flags: u32) -> isize;
                fn GetMonitorInfoW(hmonitor: isize, lpmi: *mut MonitorInfo) -> BOOL;
            }
            const MONITOR_DEFAULTTONEAREST: u32 = 2;
            let mon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
            let mut mi = MonitorInfo {
                cb_size: size_of::<MonitorInfo>() as u32,
                rc_monitor: RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                },
                rc_work: RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                },
                dw_flags: 0,
            };
            if mon != 0 && unsafe { GetMonitorInfoW(mon, &mut mi) } != 0 {
                // SAFETY: for WM_NCCALCSIZE with wparam != 0, lparam points to
                // NCCALCSIZE_PARAMS whose first field is rgrc[0]: RECT.
                unsafe {
                    *(lparam as *mut RECT) = mi.rc_work;
                }
            }
        }
        return 0;
    }

    // Intercept 4-edge + 4-corner hit-testing before winit's WNDPROC so
    // native resizing works reliably on every border of the frameless window.
    if msg == WM_NCHITTEST
        && hwnd as isize == GUARD_HWND.load(Ordering::Relaxed)
        && unsafe { IsZoomed(hwnd) } == 0
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetDpiForWindow(hwnd: HWND) -> u32;
        }
        // WM_NCHITTEST uses physical pixels; keep an 8px logical grip at every
        // DPI (10px at 125%, 12px at 150%).
        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        let border_px = ((8u32 * dpi + 48) / 96).max(8) as i32;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if unsafe { GetWindowRect(hwnd, &mut rect) } != 0 {
            let x = (lparam & 0xffff) as u16 as i16 as i32;
            let y = ((lparam >> 16) & 0xffff) as u16 as i16 as i32;
            let left = x < rect.left + border_px;
            let right = x >= rect.right - border_px;
            let top = y < rect.top + border_px;
            let bottom = y >= rect.bottom - border_px;
            if top && left {
                return HTTOPLEFT;
            }
            if top && right {
                return HTTOPRIGHT;
            }
            if bottom && left {
                return HTBOTTOMLEFT;
            }
            if bottom && right {
                return HTBOTTOMRIGHT;
            }
            if left {
                return HTLEFT;
            }
            if right {
                return HTRIGHT;
            }
            if top {
                return HTTOP;
            }
            if bottom {
                return HTBOTTOM;
            }
        }
    }

    let prev = previous_window_procs()
        .lock()
        .ok()
        .and_then(|map| map.get(&(hwnd as isize)).copied())
        .unwrap_or(0);
    if prev != 0 {
        // SAFETY: `prev` is the original WNDPROC returned by SetWindowLongPtrW.
        let previous: WNDPROC = unsafe { std::mem::transmute(prev) };
        unsafe { CallWindowProcW(previous, hwnd, msg, wparam, lparam) }
    } else {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

unsafe extern "system" fn collect_visible_windows(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if pid == std::process::id() && unsafe { IsWindowVisible(hwnd) } != 0 {
        unsafe { (*(lparam as *mut Vec<HWND>)).push(hwnd) };
    }
    1
}

/// Collect every top-level window owned by this process, visible or hidden.
unsafe extern "system" fn collect_process_windows(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if pid == std::process::id() {
        unsafe { (*(lparam as *mut Vec<HWND>)).push(hwnd) };
    }
    1
}

fn choose_main_window(windows: &[HWND]) -> Option<HWND> {
    let mut best: Option<(HWND, i64)> = None;
    for &hwnd in windows {
        // Never call GetWindowTextW here: from the guard thread it can block
        // on the winit UI thread. The class name is cached by the window
        // manager and winit's real top-level window uses "Window Class";
        // helpers use NVOpenGLPbuffer/wgpu Device/Winit Thread Event Target/
        // WinAtelierTrayHost and must not win.
        let mut class = [0u16; 128];
        let len = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) };
        if len <= 0 {
            continue;
        }
        let class = String::from_utf16_lossy(&class[..len as usize]);
        if !matches!(
            class.as_str(),
            "GpuiFast::Window" | "Zed::Window" | "Window Class"
        ) {
            continue;
        }
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
            continue;
        }
        let area =
            i64::from((rect.right - rect.left).max(0)) * i64::from((rect.bottom - rect.top).max(0));
        if area > best.map(|(_, a)| a).unwrap_or(0) {
            best = Some((hwnd, area));
        }
    }
    best.map(|(h, _)| h)
}

/// Make sure the WM_CLOSE guard is installed on **every** visible top-level
/// window of this process and still in place.
///
/// winit creates a second visible top-level window (`Winit Thread Event
/// Target`) besides the real one. `Process.MainWindowHandle` can pick either
/// one after a long idle, so guarding only the titled window was not enough.
/// Call this from a small retry loop: once the HWNDs are known it is just a
/// cheap GetWindowLongPtrW check per window.
/// True when the main window (the largest top-level window of this process)
/// is visible, i.e. not hidden into the tray.
pub fn main_window_visible() -> bool {
    if tray::main_window_hidden() {
        return false;
    }
    match tray::main_window() {
        // SAFETY: hwnd is our process's own top-level window.
        Some(hwnd) => unsafe { IsWindowVisible(hwnd) != 0 },
        None => true,
    }
}

/// True when the main window is currently minimized (iconic). Used together
/// with visibility to pause the 1 s UI refresh while the window is out of sight.
pub fn main_window_minimized() -> bool {
    match tray::main_window() {
        // SAFETY: hwnd is our process's own top-level window.
        Some(hwnd) => unsafe { IsIconic(hwnd) != 0 },
        None => false,
    }
}

/// True when the main window is on an inactive Virtual Desktop (`DWMWA_CLOAKED`)
/// or completely covered by an opaque top-level window above it in Z-order
/// (e.g. a full-screen game or maximized browser). Lets the UI hibernate
/// polling & trim RAM automatically even when not minimized to tray.
pub fn main_window_occluded() -> bool {
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmGetWindowAttribute(
            hwnd: HWND,
            dw_attribute: u32,
            pv_attribute: *mut std::ffi::c_void,
            cb_attribute: u32,
        ) -> i32;
    }
    const DWMWA_CLOAKED: u32 = 14;
    const DWMWA_EXTENDED_FRAME_BOUNDS: u32 = 9;

    let Some(hwnd) = tray::main_window() else {
        return false;
    };
    unsafe {
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return true;
        }
        let mut cloaked: u32 = 0;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&mut cloaked as *mut u32).cast::<std::ffi::c_void>(),
            size_of::<u32>() as u32,
        ) == 0
            && cloaked != 0
        {
            return true;
        }
        let mut self_rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut self_rect as *mut RECT).cast::<std::ffi::c_void>(),
            size_of::<RECT>() as u32,
        ) != 0
            && GetWindowRect(hwnd, &mut self_rect) == 0
        {
            return false;
        }
        if self_rect.right <= self_rect.left || self_rect.bottom <= self_rect.top {
            return true;
        }

        // Walk Z-order strictly above our HWND (typically 1..20 top-level windows).
        let mut cur = GetWindow(hwnd, GW_HWNDPREV);
        let mut steps = 0usize;
        while !cur.is_null() && steps < 64 {
            steps += 1;
            let style = GetWindowLongPtrW(cur, GWL_STYLE) as u32;
            let ex = GetWindowLongPtrW(cur, GWL_EXSTYLE) as u32;
            let is_vis =
                (style & WS_VISIBLE) != 0 && IsWindowVisible(cur) != 0 && IsIconic(cur) == 0;
            let is_opaque = (ex & (WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOOLWINDOW)) == 0;
            if is_vis && is_opaque {
                let mut c_cloak: u32 = 0;
                let not_cloaked = DwmGetWindowAttribute(
                    cur,
                    DWMWA_CLOAKED,
                    (&mut c_cloak as *mut u32).cast::<std::ffi::c_void>(),
                    size_of::<u32>() as u32,
                ) != 0
                    || c_cloak == 0;
                if not_cloaked {
                    let mut r = RECT {
                        left: 0,
                        top: 0,
                        right: 0,
                        bottom: 0,
                    };
                    let got = DwmGetWindowAttribute(
                        cur,
                        DWMWA_EXTENDED_FRAME_BOUNDS,
                        (&mut r as *mut RECT).cast::<std::ffi::c_void>(),
                        size_of::<RECT>() as u32,
                    ) == 0
                        || GetWindowRect(cur, &mut r) != 0;
                    if got
                        && r.left <= self_rect.left
                        && r.top <= self_rect.top
                        && r.right >= self_rect.right
                        && r.bottom >= self_rect.bottom
                    {
                        return true;
                    }
                }
            }
            cur = GetWindow(cur, GW_HWNDPREV);
        }
    }
    false
}

pub fn ensure_close_guard() -> bool {
    let saved = GUARD_HWND.load(Ordering::Relaxed);
    if saved != 0 {
        let hwnd = saved as HWND;
        // Fallback: if the window is already gone but the runtime did not exit,
        // terminate here as well (covers a close that bypassed our WNDPROC).
        if unsafe { IsWindow(hwnd) } == 0 {
            close_guard_log("window gone -> exit");
            run_exit_hook();
            unsafe { windows_sys::Win32::System::Threading::ExitProcess(0) };
        }
    }

    let mut windows: Vec<HWND> = Vec::new();
    // SAFETY: EnumWindows only invokes our callback during this call.
    unsafe {
        EnumWindows(
            Some(collect_visible_windows),
            &mut windows as *mut _ as LPARAM,
        )
    };
    let mut all_windows: Vec<HWND> = Vec::new();
    // SAFETY: EnumWindows only invokes our callback during this call.
    unsafe {
        EnumWindows(
            Some(collect_process_windows),
            &mut all_windows as *mut _ as LPARAM,
        )
    };
    if windows.is_empty() {
        return false;
    }
    close_guard_log(&format!(
        "ensure: saved={saved:#x} visible={} all={}",
        windows.len(),
        all_windows.len()
    ));
    // Always re-resolve the real main window among *all* process windows.
    // Previously this was only done once and fell back to whichever visible
    // helper came first (often the 14x14 Winit event target), so the real
    // window's WM_NCHITTEST never received resize edges.
    let main_found = choose_main_window(&all_windows);
    if let Some(main) = main_found
        && saved != main as isize
    {
        GUARD_HWND.store(main as isize, Ordering::Relaxed);
    }
    if saved == 0 {
        close_guard_log(&format!("found {} visible windows", windows.len()));
    }
    // Always apply the native PE icon resource 1 once per titled main window
    // (some winit builds show a blank or corrupted icon until both WM_SETICON
    // and the window-class icons GCLP_HICON / GCLP_HICONSM are set).
    static ICON_APPLIED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !ICON_APPLIED.load(Ordering::Relaxed)
        && let Some(main) = main_found
        && set_native_window_icon(main)
    {
        ICON_APPLIED.store(true, Ordering::Relaxed);
    }

    let new_proc = close_guard_proc as *const () as usize as isize;
    let mut guarded = false;
    for &hwnd in &windows {
        // SAFETY: hwnd is a live top-level window of our own process.
        let current = unsafe { GetWindowLongPtrW(hwnd, GWLP_WNDPROC) };
        if current == new_proc {
            guarded = true;
            continue;
        }
        if current == 0 {
            continue;
        }
        close_guard_log(&format!(
            "about to subclass hwnd={hwnd:?} current={current:#x} new={new_proc:#x}"
        ));
        let prev = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, new_proc) };
        close_guard_log(&format!("installed prev={prev:#x} hwnd={hwnd:?}"));
        if prev != 0 {
            previous_window_procs()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(hwnd as isize, prev);
            guarded = true;
        }
    }
    // Ensure WS_THICKFRAME is set on the main window AFTER subclassing (so
    // WM_NCCALCSIZE returns 0 and keeps the window borderless while enabling
    // native Windows 4-edge + 4-corner resizing and Aero Snap).
    let main_raw = GUARD_HWND.load(Ordering::Relaxed);
    if main_raw != 0 {
        enable_frameless_resize_style(main_raw as HWND);
    }
    guarded
}

fn enable_frameless_resize_style(hwnd: HWND) {
    const GWL_STYLE: i32 = -16;
    const WS_THICKFRAME: isize = 0x0004_0000;
    const WS_MAXIMIZEBOX: isize = 0x0001_0000;
    const WS_MINIMIZEBOX: isize = 0x0002_0000;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetWindowPos(
            hwnd: HWND,
            insert_after: HWND,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> BOOL;
    }
    // SAFETY: hwnd is our own subclassed main window.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let desired = style | WS_THICKFRAME | WS_MAXIMIZEBOX | WS_MINIMIZEBOX;
        if desired != style {
            SetWindowLongPtrW(hwnd, GWL_STYLE, desired);
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }
}

fn set_native_window_icon(hwnd: HWND) -> bool {
    const WM_SETICON: u32 = 0x0080;
    const ICON_SMALL: usize = 0;
    const ICON_BIG: usize = 1;
    const GCLP_HICON: i32 = -14;
    const GCLP_HICONSM: i32 = -34;
    const LR_DEFAULTCOLOR: u32 = 0x0000;
    const LR_SHARED: u32 = 0x8000;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetClassLongPtrW(hwnd: HWND, nindex: i32, dwnewlong: isize) -> isize;
    }
    // SAFETY: reads embedded icon resource 1 from our own module and applies it
    // to both the HWND (WM_SETICON) and window class (GCLP_HICON/HICONSM) so
    // Windows Task Manager / Alt-Tab / taskbar all show the crisp native .ico.
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        let sm_w = GetSystemMetrics(SM_CXSMICON).max(16);
        let sm_h = GetSystemMetrics(SM_CYSMICON).max(16);
        let lg_w = GetSystemMetrics(SM_CXICON).max(32);
        let lg_h = GetSystemMetrics(SM_CYICON).max(32);
        let hsmall = LoadImageW(
            hinst,
            std::ptr::without_provenance::<u16>(1),
            IMAGE_ICON,
            sm_w,
            sm_h,
            LR_DEFAULTCOLOR | LR_SHARED,
        );
        let hbig = LoadImageW(
            hinst,
            std::ptr::without_provenance::<u16>(1),
            IMAGE_ICON,
            lg_w,
            lg_h,
            LR_DEFAULTCOLOR | LR_SHARED,
        );
        if !hsmall.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL, hsmall as LPARAM);
            SetClassLongPtrW(hwnd, GCLP_HICONSM, hsmall as isize);
        }
        if !hbig.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG, hbig as LPARAM);
            SetClassLongPtrW(hwnd, GCLP_HICON, hbig as isize);
        }
        !hsmall.is_null() || !hbig.is_null()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};
    use std::time::Duration;

    fn spawn_sleeper() -> std::process::Child {
        Command::new("cmd.exe")
            .args(["/C", "ping -n 30 127.0.0.1 > nul"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn cmd.exe test child")
    }

    #[test]
    fn snapshot_contains_self() {
        let me = std::process::id();
        let rows = snapshot_processes();
        assert!(rows.iter().any(|p| p.pid == me), "self pid {me} missing");
        assert!(rows.len() > 10);
    }

    #[test]
    fn priority_and_affinity_round_trip_on_child() {
        let mut child = spawn_sleeper();
        let pid = child.id();
        // Give the child a moment to be fully initialized.
        std::thread::sleep(Duration::from_millis(200));

        let fetched = query_process(pid).expect("query child");
        assert!(fetched.created != 0);

        let original_priority = get_priority_class(pid).expect("get priority");
        assert_eq!(
            PriorityClass::from_win32_value(original_priority),
            Some(PriorityClass::Normal)
        );
        set_priority_class(pid, PriorityClass::BelowNormal).expect("set priority");
        assert_eq!(
            get_priority_class(pid).expect("read back priority"),
            PriorityClass::BelowNormal.win32_value()
        );
        set_priority_class(pid, PriorityClass::Normal).expect("restore priority");

        let original_affinity = get_process_affinity(pid).expect("get affinity");
        assert!(original_affinity != 0);
        set_process_affinity(pid, 0x3).expect("set affinity 0x3");
        assert_eq!(get_process_affinity(pid).expect("read back affinity"), 0x3);
        set_process_affinity(pid, original_affinity).expect("restore affinity");

        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn efficiency_mode_round_trip_on_child() {
        let mut child = spawn_sleeper();
        let pid = child.id();
        std::thread::sleep(Duration::from_millis(200));
        // The launcher may start children at IDLE priority (sandboxes do);
        // normalise first so the "before" state is deterministic.
        set_priority_class(pid, PriorityClass::Normal).expect("normalize priority");
        let before = query_detail(pid).expect("detail before");
        assert_eq!(before.efficiency_mode, Some(false));
        set_efficiency_mode(pid, true).expect("enable efficiency mode");
        let after = query_detail(pid).expect("detail after");
        assert_eq!(after.efficiency_mode, Some(true));
        match efficiency_support() {
            EfficiencySupport::NativeEcoQos => {
                // Real EcoQoS: SetProcessInformation accepted the write and the
                // paired IDLE priority is read back as efficiency on.
                assert!(efficiency_mode_supported());
            }
            EfficiencySupport::IdleFallback => {
                // Degraded mode: only IDLE priority changes; the system rejects
                // the EcoQoS class for every caller, Task Manager included.
                assert_eq!(
                    get_priority_class(pid).unwrap(),
                    PriorityClass::Idle.win32_value()
                );
            }
        }
        set_efficiency_mode(pid, false).expect("disable efficiency mode");
        assert_eq!(
            query_detail(pid).expect("detail restored").efficiency_mode,
            Some(false)
        );
        assert_eq!(
            get_priority_class(pid).unwrap(),
            PriorityClass::Normal.win32_value()
        );
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn efficiency_probe_summary_is_actionable() {
        let summary = efficiency_probe_summary();
        assert!(summary.contains("EcoQoS="), "{summary}");
        match efficiency_support() {
            EfficiencySupport::NativeEcoQos => assert!(efficiency_mode_supported()),
            EfficiencySupport::IdleFallback => {
                assert!(!efficiency_mode_supported());
                assert!(summary.contains("任务管理器"), "{summary}");
            }
        }
    }
}

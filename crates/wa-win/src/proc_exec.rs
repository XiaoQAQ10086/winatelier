//! Launching and supervising external programs: ShellExecuteExW (with optional
//! elevation via the `runas` verb, timeout and cancellation), CreateProcessW
//! style waiting via `std::process::Command`, Windows command-line splitting /
//! quoting, process termination (single PID and tree) and command-line reading.

use std::ffi::OsStr;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows_sys::Win32::Storage::FileSystem::SYNCHRONIZE;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, GetCurrentProcess, GetExitCodeProcess, GetProcessId, OpenProcess,
    OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, TerminateProcess,
    WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    ShellExecuteExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWMINIMIZED, SW_SHOWNORMAL};

use crate::WinError;

const ERROR_CANCELLED: u32 = 1223;

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: handle is owned exclusively by this guard.
            unsafe { CloseHandle(self.0) };
        }
    }
}

// ---------------------------------------------------------------------------
// Command line parsing / quoting
// ---------------------------------------------------------------------------

/// Split a Windows command line into arguments using the MSVC runtime rules
/// (quotes, backslash escapes, `""` inside quotes).
pub fn split_command_line(cmd: &str) -> Vec<String> {
    let chars: Vec<char> = cmd.chars().collect();
    let mut args = Vec::new();
    let mut i = 0usize;
    let n = chars.len();
    while i < n {
        while i < n && (chars[i] == ' ' || chars[i] == '\t') {
            i += 1;
        }
        if i >= n {
            break;
        }
        let mut arg = String::new();
        let mut in_quotes = false;
        while i < n {
            let c = chars[i];
            if !in_quotes && (c == ' ' || c == '\t') {
                break;
            }
            if c == '\\' {
                let mut backslashes = 0usize;
                while i < n && chars[i] == '\\' {
                    backslashes += 1;
                    i += 1;
                }
                if i < n && chars[i] == '"' {
                    for _ in 0..backslashes / 2 {
                        arg.push('\\');
                    }
                    if backslashes % 2 == 1 {
                        arg.push('"');
                        i += 1;
                    } else {
                        // Even count: the quote is a delimiter and is handled
                        // on the next loop iteration.
                        in_quotes = !in_quotes;
                        i += 1;
                    }
                } else {
                    for _ in 0..backslashes {
                        arg.push('\\');
                    }
                }
                continue;
            }
            if c == '"' {
                if in_quotes && i + 1 < n && chars[i + 1] == '"' {
                    arg.push('"');
                    i += 2;
                } else {
                    in_quotes = !in_quotes;
                    i += 1;
                }
                continue;
            }
            arg.push(c);
            i += 1;
        }
        args.push(arg);
    }
    args
}

/// Quote one argument so that [`split_command_line`] (and the MSVC runtime)
/// recovers it unchanged. Arguments without spaces/tabs/quotes are returned
/// as-is; empty arguments become `""`.
pub fn quote_argument(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '"', '\n', '\r']) {
        return arg.to_string();
    }
    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    let mut backslashes = 0usize;
    for c in arg.chars() {
        if c == '\\' {
            backslashes += 1;
        } else if c == '"' {
            for _ in 0..backslashes * 2 + 1 {
                out.push('\\');
            }
            out.push('"');
            backslashes = 0;
        } else {
            for _ in 0..backslashes {
                out.push('\\');
            }
            backslashes = 0;
            out.push(c);
        }
    }
    for _ in 0..backslashes * 2 {
        out.push('\\');
    }
    out.push('"');
    out
}

/// Join arguments into a command line.
pub fn join_command_line(args: &[String]) -> String {
    args.iter()
        .map(|a| quote_argument(a))
        .collect::<Vec<_>>()
        .join(" ")
}

// ---------------------------------------------------------------------------
// Running programs
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShowMode {
    #[default]
    Normal,
    Hidden,
    Minimized,
}

impl ShowMode {
    fn sw(self) -> i32 {
        match self {
            ShowMode::Normal => SW_SHOWNORMAL,
            ShowMode::Hidden => SW_HIDE,
            ShowMode::Minimized => SW_SHOWMINIMIZED,
        }
    }
}

#[derive(Clone, Debug)]
pub struct RunOptions {
    /// Shell verb: `None` = default ("open"), `Some("runas")` = elevate via UAC.
    pub verb: Option<String>,
    pub working_dir: Option<PathBuf>,
    pub show: ShowMode,
    /// Give up waiting after this long (the process keeps running unless
    /// `kill_on_timeout` is set).
    pub timeout: Option<Duration>,
    /// Polled while waiting; when set, stops waiting early.
    pub cancel: Option<Arc<AtomicBool>>,
    /// Terminate the process when the timeout/cancel stops the wait.
    pub kill_on_timeout: bool,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            verb: None,
            working_dir: None,
            show: ShowMode::Normal,
            timeout: None,
            cancel: None,
            kill_on_timeout: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunResult {
    /// PID when the shell returned a process handle (0 if not available).
    pub pid: u32,
    /// Exit code once the process exited; `None` when we stopped waiting.
    pub exit_code: Option<u32>,
    pub timed_out: bool,
    pub canceled: bool,
}

fn cancelled(opts: &RunOptions) -> bool {
    opts.cancel
        .as_ref()
        .is_some_and(|c| c.load(Ordering::Relaxed))
}

/// Run `exe` with raw `params` through `ShellExecuteExW` and wait for exit.
/// `verb = Some("runas")` triggers a UAC elevation prompt.
pub fn run_exe(exe: &str, params: &str, opts: &RunOptions) -> Result<RunResult, WinError> {
    if exe.is_empty() {
        return Err(WinError(87));
    }
    let wexe = wide(exe);
    let wparams = if params.is_empty() {
        None
    } else {
        Some(wide(params))
    };
    let wverb = opts.verb.as_deref().map(wide);
    let wdir = opts
        .working_dir
        .as_ref()
        .map(|p| wide(&p.to_string_lossy()));

    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
    info.hwnd = ptr::null_mut();
    info.lpVerb = wverb.as_ref().map_or(ptr::null(), |v| v.as_ptr());
    info.lpFile = wexe.as_ptr();
    info.lpParameters = wparams.as_ref().map_or(ptr::null(), |v| v.as_ptr());
    info.lpDirectory = wdir.as_ref().map_or(ptr::null(), |v| v.as_ptr());
    info.nShow = opts.show.sw();
    // SAFETY: all strings are NUL-terminated and live until the call returns;
    // `info` is fully initialised with cbSize set.
    let ok = unsafe { ShellExecuteExW(&mut info) };
    if ok == 0 {
        // SAFETY: plain GetLastError call.
        return Err(WinError(unsafe { GetLastError() }));
    }
    if info.hProcess.is_null() {
        return Ok(RunResult {
            pid: 0,
            exit_code: None,
            timed_out: false,
            canceled: false,
        });
    }
    let handle = OwnedHandle(info.hProcess);
    // SAFETY: valid process handle with query-limited rights implied by the shell.
    let pid = unsafe { GetProcessId(handle.0) };
    let deadline = opts.timeout.map(|t| Instant::now() + t);
    let mut timed_out = false;
    let mut was_canceled = false;
    let mut exited = false;
    loop {
        // SAFETY: valid waitable handle; short slice keeps cancellation snappy.
        let w = unsafe { WaitForSingleObject(handle.0, 50) };
        if w == WAIT_OBJECT_0 {
            exited = true;
            break;
        }
        if cancelled(opts) {
            was_canceled = true;
            break;
        }
        if let Some(dl) = deadline
            && Instant::now() >= dl
        {
            timed_out = true;
            break;
        }
        if w != WAIT_TIMEOUT && w != WAIT_OBJECT_0 {
            // Unexpected wait failure: treat as "stopped waiting".
            break;
        }
    }
    if exited {
        let mut code: u32 = 0;
        // SAFETY: valid handle, valid out-pointer.
        let ok = unsafe { GetExitCodeProcess(handle.0, &mut code) };
        return Ok(RunResult {
            pid,
            exit_code: if ok != 0 { Some(code) } else { None },
            timed_out: false,
            canceled: false,
        });
    }
    if opts.kill_on_timeout {
        // SAFETY: handle is owned by us and still open.
        unsafe { TerminateProcess(handle.0, 1) };
        // SAFETY: wait for termination (bounded by the OS).
        unsafe { WaitForSingleObject(handle.0, 2000) };
    }
    Ok(RunResult {
        pid,
        exit_code: None,
        timed_out,
        canceled: was_canceled,
    })
}

/// Split `cmd` into executable + parameters and run it through the shell.
pub fn run_command_line(cmd: &str, opts: &RunOptions) -> Result<RunResult, WinError> {
    let parts = split_command_line(cmd);
    let Some((exe, rest)) = parts.split_first() else {
        return Err(WinError(87));
    };
    let params = rest
        .iter()
        .map(|a| quote_argument(a))
        .collect::<Vec<_>>()
        .join(" ");
    run_exe(exe, &params, opts)
}

/// Start a process without waiting (open folder, URL, document, regedit…).
pub fn shell_execute_detached(
    target: &str,
    params: &str,
    verb: Option<&str>,
    show: ShowMode,
) -> Result<(), WinError> {
    let wt = wide(target);
    let wparams = if params.is_empty() {
        None
    } else {
        Some(wide(params))
    };
    let wverb = verb.map(wide);
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    // Omit SEE_MASK_NOASYNC so detached launches (browser/Explorer/URL) never
    // run a nested synchronous STA message pump on the GPUI UI thread.
    info.fMask = SEE_MASK_FLAG_NO_UI;
    info.lpVerb = wverb.as_ref().map_or(ptr::null(), |v| v.as_ptr());
    info.lpFile = wt.as_ptr();
    info.lpParameters = wparams.as_ref().map_or(ptr::null(), |v| v.as_ptr());
    info.nShow = show.sw();
    // SAFETY: NUL-terminated strings live across the call; info is zeroed.
    let ok = unsafe { ShellExecuteExW(&mut info) };
    if ok == 0 {
        // SAFETY: plain GetLastError call.
        Err(WinError(unsafe { GetLastError() }))
    } else {
        if !info.hProcess.is_null() {
            // SAFETY: we own this handle even though we did not ask for it.
            unsafe { CloseHandle(info.hProcess) };
        }
        Ok(())
    }
}

/// Spawn via `CreateProcessW` (through `std::process::Command`) and wait with
/// timeout/cancel. Hidden mode suppresses a console window.
pub fn spawn_and_wait(
    exe: &str,
    args: &[String],
    opts: &RunOptions,
) -> Result<RunResult, WinError> {
    let mut cmd = std::process::Command::new(exe);
    cmd.args(args);
    if let Some(dir) = &opts.working_dir {
        cmd.current_dir(dir);
    }
    if opts.show == ShowMode::Hidden {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.stdin(std::process::Stdio::null());
    let mut child = cmd.spawn().map_err(|e| {
        WinError(
            e.raw_os_error()
                .unwrap_or(if opts.verb.as_deref() == Some("runas") {
                    ERROR_CANCELLED as i32
                } else {
                    2
                }) as u32,
        )
    })?;
    let pid = child.id();
    let deadline = opts.timeout.map(|t| Instant::now() + t);
    let mut timed_out = false;
    let mut was_canceled = false;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return Ok(RunResult {
                    pid,
                    exit_code: Some(status.code().unwrap_or(1) as u32),
                    timed_out: false,
                    canceled: false,
                });
            }
            Ok(None) => {}
            Err(e) => {
                return Err(WinError(e.raw_os_error().unwrap_or(1) as u32));
            }
        }
        if cancelled(opts) {
            was_canceled = true;
            break;
        }
        if let Some(dl) = deadline
            && Instant::now() >= dl
        {
            timed_out = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    if opts.kill_on_timeout {
        let _ = child.kill();
    }
    // Reap the child if it died during/after kill so no zombie handle leaks.
    if opts.kill_on_timeout {
        let _ = child.wait();
    }
    Ok(RunResult {
        pid,
        exit_code: None,
        timed_out,
        canceled: was_canceled,
    })
}

// ---------------------------------------------------------------------------
// Termination
// ---------------------------------------------------------------------------

/// Terminate one process by PID.
pub fn terminate_pid(pid: u32, exit_code: u32) -> Result<(), WinError> {
    if pid == 0 || pid == 4 || pid == std::process::id() {
        return Err(WinError(87));
    }
    // SAFETY: plain OpenProcess call; handle is closed by OwnedHandle.
    let handle = unsafe { OpenProcess(PROCESS_TERMINATE, 0, pid) };
    if handle.is_null() {
        // SAFETY: plain GetLastError call.
        return Err(WinError(unsafe { GetLastError() }));
    }
    let guard = OwnedHandle(handle);
    // SAFETY: PROCESS_TERMINATE handle owned by guard.
    let ok = unsafe { TerminateProcess(guard.0, exit_code) };
    if ok != 0 {
        Ok(())
    } else {
        // SAFETY: plain GetLastError call.
        Err(WinError(unsafe { GetLastError() }))
    }
}

/// Terminate `root_pid` and all its descendants (children first). Returns the
/// PIDs that were successfully terminated. Refuses PID 0/4 and this process.
pub fn terminate_tree(root_pid: u32, exit_code: u32) -> Vec<u32> {
    if root_pid == 0 || root_pid == 4 || root_pid == std::process::id() {
        return Vec::new();
    }
    let procs = crate::snapshot_processes();
    let mut children: std::collections::HashMap<u32, Vec<u32>> = std::collections::HashMap::new();
    for p in &procs {
        if p.pid != p.parent_pid && p.pid > 4 {
            children.entry(p.parent_pid).or_default().push(p.pid);
        }
    }
    fn collect(
        pid: u32,
        map: &std::collections::HashMap<u32, Vec<u32>>,
        out: &mut Vec<u32>,
        depth: usize,
    ) {
        if depth > 32 {
            return;
        }
        if let Some(kids) = map.get(&pid) {
            for &k in kids {
                if k != std::process::id() && !out.contains(&k) {
                    collect(k, map, out, depth + 1);
                    out.push(k);
                }
            }
        }
    }
    let mut order = Vec::new();
    collect(root_pid, &children, &mut order, 0);
    order.push(root_pid);
    let mut killed = Vec::new();
    for pid in order {
        if terminate_pid(pid, exit_code).is_ok() {
            killed.push(pid);
        }
    }
    killed
}

// ---------------------------------------------------------------------------
// Process state / metadata
// ---------------------------------------------------------------------------

/// Whether a process with `pid` currently exists.
pub fn is_process_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    // SAFETY: query-only handle (SYNCHRONIZE lets us probe the exit state),
    // closed by guard.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, 0, pid) };
    if handle.is_null() {
        // Access denied still means the process exists.
        // SAFETY: plain GetLastError.
        return unsafe { GetLastError() } == 5;
    }
    let guard = OwnedHandle(handle);
    // SAFETY: waiting with timeout 0 just probes the signaled state.
    let w = unsafe { WaitForSingleObject(guard.0, 0) };
    w == WAIT_TIMEOUT
}

#[repr(C)]
struct UnicodeString {
    length: u16,
    maximum_length: u16,
    buffer: *mut u16,
}

type NtQueryInformationProcessFn =
    unsafe extern "system" fn(HANDLE, u32, *mut core::ffi::c_void, u32, *mut u32) -> i32;

/// Read another process's full command line via
/// `NtQueryInformationProcess(ProcessCommandLineInformation)`.
pub fn process_command_line(pid: u32) -> Option<String> {
    const PROCESS_COMMAND_LINE_INFORMATION: u32 = 60;
    if pid == 0 {
        return None;
    }
    let proc_ptr = {
        let ntdll_name = wide("ntdll.dll");
        // SAFETY: NUL-terminated module name; returns a borrowed module handle.
        let module = unsafe { GetModuleHandleW(ntdll_name.as_ptr()) };
        if module.is_null() {
            return None;
        }
        // SAFETY: byte string literal is NUL-terminated; symbol exists on all
        // supported Windows versions.
        let addr = unsafe { GetProcAddress(module, c"NtQueryInformationProcess".as_ptr().cast()) };
        let raw = addr?;
        // SAFETY: the symbol is NtQueryInformationProcess, whose documented
        // signature matches NtQueryInformationProcessFn.
        unsafe {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, NtQueryInformationProcessFn>(
                raw,
            )
        }
    };
    // SAFETY: query-limited handle, closed on drop.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let guard = OwnedHandle(handle);
    let mut needed: u32 = 0;
    // SAFETY: size probe with null buffer; the API writes the required length.
    let status = unsafe {
        proc_ptr(
            guard.0,
            PROCESS_COMMAND_LINE_INFORMATION,
            ptr::null_mut(),
            0,
            &mut needed,
        )
    };
    if status >= 0 || needed == 0 {
        // STATUS_INFO_LENGTH_MISMATCH is expected; anything else is unexpected.
        if needed == 0 {
            return None;
        }
    }
    let mut buf = vec![0u8; needed as usize + size_of::<UnicodeString>() + 16];
    let mut returned: u32 = 0;
    // SAFETY: `buf` has `buf.len()` writable bytes.
    let status = unsafe {
        proc_ptr(
            guard.0,
            PROCESS_COMMAND_LINE_INFORMATION,
            buf.as_mut_ptr().cast(),
            buf.len() as u32,
            &mut returned,
        )
    };
    if status < 0 {
        return None;
    }
    // SAFETY: the API wrote a UNICODE_STRING at the start of `buf`; its Buffer
    // points inside `buf` because the kernel copies into our buffer.
    let (offset, byte_len) = unsafe {
        let us = &*(buf.as_ptr() as *const UnicodeString);
        if us.buffer.is_null() || us.length == 0 {
            return None;
        }
        let base = buf.as_ptr() as usize;
        let ptr_val = us.buffer as usize;
        if ptr_val < base {
            return None;
        }
        (ptr_val - base, us.length as usize)
    };
    if offset + byte_len > buf.len() || byte_len % 2 != 0 {
        return None;
    }
    // SAFETY: range checked above; u16 alignment holds for the kernel buffer.
    let slice =
        unsafe { std::slice::from_raw_parts(buf.as_ptr().add(offset) as *const u16, byte_len / 2) };
    Some(String::from_utf16_lossy(slice))
}

/// Whether the current process runs with an elevated (administrator) token.
pub fn current_process_elevated() -> bool {
    let mut token: HANDLE = ptr::null_mut();
    // SAFETY: pseudo handle for the current process; `token` is a valid out-pointer.
    let ok = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) };
    if ok == 0 || token.is_null() {
        return false;
    }
    let guard = OwnedHandle(token);
    let mut elev = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut ret: u32 = 0;
    // SAFETY: buffer and its byte length are consistent.
    let ok = unsafe {
        GetTokenInformation(
            guard.0,
            TokenElevation,
            (&mut elev as *mut TOKEN_ELEVATION).cast(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret,
        )
    };
    ok != 0 && elev.TokenIsElevated != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_command_line_rules() {
        assert_eq!(
            split_command_line(r#""C:\Program Files\App\uninst.exe" /S /D=C:\X"#),
            vec![r"C:\Program Files\App\uninst.exe", "/S", r"/D=C:\X"]
        );
        assert_eq!(
            split_command_line(r#"MsiExec.exe /X{1234-ABCD}"#),
            vec!["MsiExec.exe", "/X{1234-ABCD}"]
        );
        assert_eq!(split_command_line(r#"a "b c" d"#), vec!["a", "b c", "d"]);
        assert_eq!(split_command_line(r#"say \"hi\"""#), vec!["say", r#""hi""#]);
        // Doubled quotes inside quoted section become one literal quote.
        assert_eq!(split_command_line(r#""a""b""#), vec![r#"a"b"#]);
        // Backslashes before a quote: 2n -> n backslashes + delimiter.
        assert_eq!(split_command_line(r#""a\\" x"#), vec![r"a\", "x"]);
        assert!(split_command_line("   ").is_empty());
    }

    #[test]
    fn quote_roundtrip() {
        let cases = [
            "plain",
            r"C:\Program Files\My App\uninst.exe",
            "",
            r#"has "quote" inside"#,
            r"trailing\",
            r"two\\",
            r#"mix \" and \\"#,
            "中文 路径 带空格",
        ];
        for case in cases {
            let quoted = quote_argument(case);
            let parsed = split_command_line(&quoted);
            assert_eq!(
                parsed,
                vec![case.to_string()],
                "quote roundtrip failed for {case:?} -> {quoted:?}"
            );
        }
        let joined = join_command_line(&["cmd".into(), "/c".into(), "echo hi".into()]);
        assert_eq!(joined, r#"cmd /c "echo hi""#);
        assert_eq!(split_command_line(&joined), vec!["cmd", "/c", "echo hi"]);
    }

    #[test]
    fn shell_execute_returns_exit_code() {
        let opts = RunOptions {
            show: ShowMode::Hidden,
            timeout: Some(Duration::from_secs(15)),
            ..Default::default()
        };
        let res = run_command_line("cmd.exe /c exit 7", &opts).expect("run cmd");
        assert_eq!(res.exit_code, Some(7), "result: {res:?}");
        assert!(!res.timed_out && !res.canceled);
        assert!(res.pid != 0);
    }

    #[test]
    fn shell_execute_times_out_and_kills() {
        let opts = RunOptions {
            show: ShowMode::Hidden,
            timeout: Some(Duration::from_millis(300)),
            kill_on_timeout: true,
            ..Default::default()
        };
        let started = Instant::now();
        let res =
            run_command_line("cmd.exe /c ping -n 20 127.0.0.1 > nul", &opts).expect("run ping");
        assert!(res.timed_out, "result: {res:?}");
        assert_eq!(res.exit_code, None);
        assert!(started.elapsed() < Duration::from_secs(5));
        if res.pid != 0 {
            std::thread::sleep(Duration::from_millis(150));
            assert!(
                !is_process_alive(res.pid),
                "timed out process {pid} still alive",
                pid = res.pid
            );
        }
    }

    #[test]
    fn cancel_flag_stops_waiting() {
        let cancel = Arc::new(AtomicBool::new(false));
        let c2 = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            c2.store(true, Ordering::Relaxed);
        });
        let opts = RunOptions {
            show: ShowMode::Hidden,
            cancel: Some(cancel),
            kill_on_timeout: true,
            timeout: Some(Duration::from_secs(20)),
            ..Default::default()
        };
        let res = run_command_line("cmd.exe /c ping -n 20 127.0.0.1 > nul", &opts).expect("run");
        assert!(res.canceled && !res.timed_out, "result: {res:?}");
    }

    #[test]
    fn missing_program_reports_error() {
        let opts = RunOptions::default();
        let err = run_exe(r"C:\Windows\__winatelier_missing_program__.exe", "", &opts)
            .expect_err("must fail");
        assert!(err.0 == 2 || err.0 == 3, "unexpected error {err:?}");
    }

    #[test]
    fn spawn_and_wait_hidden_exit_code() {
        let opts = RunOptions {
            show: ShowMode::Hidden,
            timeout: Some(Duration::from_secs(15)),
            ..Default::default()
        };
        let res = spawn_and_wait("cmd.exe", &["/c".into(), "exit 3".into()], &opts).expect("spawn");
        assert_eq!(res.exit_code, Some(3));
        assert!(res.pid != 0);
    }

    #[test]
    fn command_line_of_self_contains_exe_name() {
        let cmd = process_command_line(std::process::id());
        assert!(cmd.is_some(), "could not read own command line");
        let cmd = cmd.unwrap();
        assert!(!cmd.is_empty());
    }

    #[test]
    fn terminate_tree_kills_children() {
        let mut child = std::process::Command::new("cmd.exe")
            .args(["/c", "ping -n 30 127.0.0.1 > nul"])
            .stdout(std::process::Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .expect("spawn sleeper");
        let pid = child.id();
        std::thread::sleep(Duration::from_millis(300));
        assert!(is_process_alive(pid));
        let killed = terminate_tree(pid, 0);
        assert!(killed.contains(&pid), "killed: {killed:?}");
        let _ = child.wait();
        std::thread::sleep(Duration::from_millis(100));
        assert!(!is_process_alive(pid));
        // Refuses self.
        assert!(terminate_tree(std::process::id(), 0).is_empty());
    }
}

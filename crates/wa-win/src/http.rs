//! Lightweight pure-Win32 HTTPS GET client built on Windows inbox `winhttp.dll`.
//! Zero external crates, zero child processes, automatic system/VPN proxy support.

use std::ffi::c_void;
use std::ptr;

use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

type HInternet = *mut c_void;

type WinHttpOpenFn =
    unsafe extern "system" fn(*const u16, u32, *const u16, *const u16, u32) -> HInternet;
type WinHttpSetTimeoutsFn = unsafe extern "system" fn(HInternet, i32, i32, i32, i32) -> i32;
type WinHttpConnectFn = unsafe extern "system" fn(HInternet, *const u16, u16, u32) -> HInternet;
type WinHttpOpenRequestFn = unsafe extern "system" fn(
    HInternet,
    *const u16,
    *const u16,
    *const u16,
    *const u16,
    *const *const u16,
    u32,
) -> HInternet;
type WinHttpAddRequestHeadersFn = unsafe extern "system" fn(HInternet, *const u16, u32, u32) -> i32;
type WinHttpSendRequestFn =
    unsafe extern "system" fn(HInternet, *const u16, u32, *mut c_void, u32, u32, usize) -> i32;
type WinHttpReceiveResponseFn = unsafe extern "system" fn(HInternet, *mut c_void) -> i32;
type WinHttpQueryHeadersFn =
    unsafe extern "system" fn(HInternet, u32, *const u16, *mut c_void, *mut u32, *mut u32) -> i32;
type WinHttpQueryDataAvailableFn = unsafe extern "system" fn(HInternet, *mut u32) -> i32;
type WinHttpReadDataFn = unsafe extern "system" fn(HInternet, *mut c_void, u32, *mut u32) -> i32;
type WinHttpCloseHandleFn = unsafe extern "system" fn(HInternet) -> i32;

struct WinHttpApi {
    open: WinHttpOpenFn,
    set_timeouts: WinHttpSetTimeoutsFn,
    connect: WinHttpConnectFn,
    open_request: WinHttpOpenRequestFn,
    add_headers: WinHttpAddRequestHeadersFn,
    send_request: WinHttpSendRequestFn,
    receive_response: WinHttpReceiveResponseFn,
    query_headers: WinHttpQueryHeadersFn,
    query_data_available: WinHttpQueryDataAvailableFn,
    read_data: WinHttpReadDataFn,
    close_handle: WinHttpCloseHandleFn,
}

impl WinHttpApi {
    fn load() -> Result<Self, String> {
        let dll: Vec<u16> = "winhttp.dll\0".encode_utf16().collect();
        // SAFETY: `winhttp.dll` is a standard Windows inbox DLL kept loaded for process lifetime.
        let hmod = unsafe { LoadLibraryW(dll.as_ptr()) };
        if hmod.is_null() {
            return Err("无法加载系统组件 winhttp.dll".into());
        }
        unsafe {
            type FarProc = unsafe extern "system" fn() -> isize;
            let sym = |name: &std::ffi::CStr| -> Result<FarProc, String> {
                GetProcAddress(hmod, name.as_ptr().cast::<u8>())
                    .ok_or_else(|| format!("winhttp.dll 缺少导出函数 {:?}", name))
            };
            Ok(Self {
                open: std::mem::transmute::<FarProc, WinHttpOpenFn>(sym(c"WinHttpOpen")?),
                set_timeouts: std::mem::transmute::<FarProc, WinHttpSetTimeoutsFn>(sym(
                    c"WinHttpSetTimeouts",
                )?),
                connect: std::mem::transmute::<FarProc, WinHttpConnectFn>(sym(c"WinHttpConnect")?),
                open_request: std::mem::transmute::<FarProc, WinHttpOpenRequestFn>(sym(
                    c"WinHttpOpenRequest",
                )?),
                add_headers: std::mem::transmute::<FarProc, WinHttpAddRequestHeadersFn>(sym(
                    c"WinHttpAddRequestHeaders",
                )?),
                send_request: std::mem::transmute::<FarProc, WinHttpSendRequestFn>(sym(
                    c"WinHttpSendRequest",
                )?),
                receive_response: std::mem::transmute::<FarProc, WinHttpReceiveResponseFn>(sym(
                    c"WinHttpReceiveResponse",
                )?),
                query_headers: std::mem::transmute::<FarProc, WinHttpQueryHeadersFn>(sym(
                    c"WinHttpQueryHeaders",
                )?),
                query_data_available: std::mem::transmute::<FarProc, WinHttpQueryDataAvailableFn>(
                    sym(c"WinHttpQueryDataAvailable")?,
                ),
                read_data: std::mem::transmute::<FarProc, WinHttpReadDataFn>(sym(
                    c"WinHttpReadData",
                )?),
                close_handle: std::mem::transmute::<FarProc, WinHttpCloseHandleFn>(sym(
                    c"WinHttpCloseHandle",
                )?),
            })
        }
    }
}

struct HandleGuard {
    handle: HInternet,
    close: WinHttpCloseHandleFn,
}

impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            // SAFETY: valid WinHTTP handle owned by this guard.
            unsafe {
                (self.close)(self.handle);
            }
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Perform an HTTPS GET request against `host:443` and return the UTF-8 body
/// (capped at 2 MiB to prevent unbounded allocations).
pub fn https_get_utf8(
    host: &str,
    path: &str,
    user_agent: &str,
    extra_headers: &str,
    timeout_ms: i32,
) -> Result<String, String> {
    const WINHTTP_ACCESS_TYPE_DEFAULT_PROXY: u32 = 0;
    const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
    const INTERNET_DEFAULT_HTTPS_PORT: u16 = 443;
    const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
    const WINHTTP_ADDREQ_FLAG_ADD: u32 = 0x2000_0000;
    const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
    const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
    const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;

    let api = WinHttpApi::load()?;
    let ua_w = wide(user_agent);
    let host_w = wide(host);
    let path_w = wide(path);
    let verb_w = wide("GET");

    // Try automatic system/VPN proxy first, then fall back to default proxy.
    let session = unsafe {
        let h = (api.open)(
            ua_w.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            ptr::null(),
            ptr::null(),
            0,
        );
        if h.is_null() {
            (api.open)(
                ua_w.as_ptr(),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                ptr::null(),
                ptr::null(),
                0,
            )
        } else {
            h
        }
    };
    if session.is_null() {
        return Err(format!("WinHttpOpen 失败（错误码 {}）", unsafe {
            GetLastError()
        }));
    }
    let _sess_guard = HandleGuard {
        handle: session,
        close: api.close_handle,
    };

    unsafe {
        (api.set_timeouts)(session, timeout_ms, timeout_ms, timeout_ms, timeout_ms);
    }

    let conn = unsafe { (api.connect)(session, host_w.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0) };
    if conn.is_null() {
        return Err(format!("连接 {host} 失败（错误码 {}）", unsafe {
            GetLastError()
        }));
    }
    let _conn_guard = HandleGuard {
        handle: conn,
        close: api.close_handle,
    };

    let req = unsafe {
        (api.open_request)(
            conn,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    };
    if req.is_null() {
        return Err(format!("创建 HTTPS 请求失败（错误码 {}）", unsafe {
            GetLastError()
        }));
    }
    let _req_guard = HandleGuard {
        handle: req,
        close: api.close_handle,
    };

    if !extra_headers.is_empty() {
        let hdr_w = wide(extra_headers);
        unsafe {
            let _ = (api.add_headers)(req, hdr_w.as_ptr(), u32::MAX, WINHTTP_ADDREQ_FLAG_ADD);
        }
    }

    let sent = unsafe { (api.send_request)(req, ptr::null(), 0, ptr::null_mut(), 0, 0, 0) };
    if sent == 0 {
        return Err(format!(
            "无法连接到更新服务器（错误码 {}）",
            unsafe { GetLastError() }
        ));
    }

    let recv = unsafe { (api.receive_response)(req, ptr::null_mut()) };
    if recv == 0 {
        return Err(format!(
            "等待更新服务器响应超时或失败（错误码 {}）",
            unsafe { GetLastError() }
        ));
    }

    let mut status_code: u32 = 0;
    let mut status_len: u32 = std::mem::size_of::<u32>() as u32;
    let ok_status = unsafe {
        (api.query_headers)(
            req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            ptr::null(),
            (&mut status_code as *mut u32).cast::<c_void>(),
            &mut status_len,
            ptr::null_mut(),
        )
    };
    if ok_status != 0 && !(200..300).contains(&status_code) {
        return Err(format!("更新服务器返回 HTTP {status_code}"));
    }

    let mut body: Vec<u8> = Vec::with_capacity(8192);
    loop {
        let mut avail: u32 = 0;
        let ok = unsafe { (api.query_data_available)(req, &mut avail) };
        if ok == 0 {
            return Err(format!("读取响应失败（错误码 {}）", unsafe {
                GetLastError()
            }));
        }
        if avail == 0 {
            break;
        }
        let to_read = (avail as usize).min(MAX_BODY_BYTES.saturating_sub(body.len()));
        if to_read == 0 {
            break;
        }
        let mut chunk = vec![0u8; to_read];
        let mut read_n: u32 = 0;
        let ok_r = unsafe {
            (api.read_data)(
                req,
                chunk.as_mut_ptr().cast::<c_void>(),
                to_read as u32,
                &mut read_n,
            )
        };
        if ok_r == 0 {
            return Err(format!("读取响应数据失败（错误码 {}）", unsafe {
                GetLastError()
            }));
        }
        if read_n == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read_n as usize]);
    }

    String::from_utf8(body).map_err(|e| format!("响应内容不是有效的 UTF-8：{e}"))
}

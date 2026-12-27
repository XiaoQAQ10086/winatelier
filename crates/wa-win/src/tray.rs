//! System-tray icon, hide-to-tray and show/exit callbacks.
//!
//! A dedicated thread owns a hidden top-level host window and pumps its
//! message loop. The tray menu / double-click talk back to the UI through an
//! `mpsc` channel (`TrayEvent`); the UI turns those into iced messages.

use std::mem::size_of;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use windows_sys::Win32::Foundation::{GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    EnumWindows, GetCursorPos, GetMessageW, GetSystemMetrics, GetWindowRect,
    GetWindowThreadProcessId, IDI_APPLICATION, IMAGE_ICON, IsIconic, IsWindowVisible,
    LR_DEFAULTCOLOR, LoadIconW, LoadImageW, MF_SEPARATOR, MF_STRING, MSG, PostMessageW,
    PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SM_CXSMICON, SM_CYSMICON, SW_HIDE,
    SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_APP, WM_COMMAND, WM_CONTEXTMENU,
    WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSW,
};
use windows_sys::core::BOOL;

/// Events the tray sends back to the UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    /// User asked to bring the main window back (also sent after we show it).
    Show,
    /// Trigger an immediate working-set memory trim from the tray menu.
    TrimMemoryNow,
    /// User switched the active Windows power plan from the tray submenu.
    PowerPlanSwitched,
    /// User picked "退出" — the UI should remove the icon and exit iced.
    Quit,
}

const TRAY_ICON_ID: u32 = 1;
const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
const MENU_OPEN: u32 = 1;
const MENU_TRIM: u32 = 2;
const MENU_QUIT: u32 = 3;
const MENU_POWER_BASE: u32 = 1000;

static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
static TRAY_STARTED: AtomicBool = AtomicBool::new(false);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
/// Settings-controlled close behaviour: true = closing hides to the tray.
static CLOSE_TO_TRAY: AtomicBool = AtomicBool::new(true);
/// True while the main window was explicitly hidden into the tray.
static MAIN_HIDDEN: AtomicBool = AtomicBool::new(false);

/// Capture the current main window client area, downscale, apply a 3-pass
/// separable Gaussian-approximation box blur (~24px effective Apple frosted
/// blur radius), and tint for light/dark glass. Returns RGBA8 `(w, h, pixels)`.
pub fn capture_blurred_backdrop(dark: bool) -> Option<(u32, u32, Vec<u8>)> {
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC,
        CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HALFTONE, ReleaseDC,
        SRCCOPY, SelectObject, SetStretchBltMode, StretchBlt,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn PrintWindow(hwnd: HWND, hdc_blt: *mut core::ffi::c_void, n_flags: u32) -> BOOL;
    }

    let hwnd = main_window()?;
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    unsafe {
        if GetClientRect(hwnd, &mut rc) == 0 {
            return None;
        }
    }
    let w = (rc.right - rc.left).max(0);
    let h = (rc.bottom - rc.top).max(0);
    if w < 64 || h < 64 {
        return None;
    }

    let dw = 480i32;
    let dh = ((h as f32 * dw as f32 / w as f32).round() as i32).clamp(200, 420);

    let bgra = unsafe {
        let wnd_dc = GetDC(hwnd);
        if wnd_dc.is_null() {
            return None;
        }
        let full_dc = CreateCompatibleDC(wnd_dc);
        let full_bmp = CreateCompatibleBitmap(wnd_dc, w, h);
        if full_dc.is_null() || full_bmp.is_null() {
            if !full_bmp.is_null() {
                DeleteObject(full_bmp);
            }
            if !full_dc.is_null() {
                DeleteDC(full_dc);
            }
            ReleaseDC(hwnd, wnd_dc);
            return None;
        }
        let old_full = SelectObject(full_dc, full_bmp);
        // PW_CLIENTONLY (1) | PW_RENDERFULLCONTENT (2) captures D3D11/DirectComposition accurately.
        let ok = PrintWindow(hwnd, full_dc, 0x0000_0003) != 0
            || BitBlt(full_dc, 0, 0, w, h, wnd_dc, 0, 0, SRCCOPY) != 0;

        let mut out_buf: Option<Vec<u8>> = None;
        if ok {
            let small_dc = CreateCompatibleDC(wnd_dc);
            if !small_dc.is_null() {
                let mut bmi: BITMAPINFO = std::mem::zeroed();
                bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
                bmi.bmiHeader.biWidth = dw;
                bmi.bmiHeader.biHeight = -dh; // top-down DIB
                bmi.bmiHeader.biPlanes = 1;
                bmi.bmiHeader.biBitCount = 32;
                bmi.bmiHeader.biCompression = BI_RGB;
                let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
                let dib = CreateDIBSection(
                    small_dc,
                    &bmi,
                    DIB_RGB_COLORS,
                    &mut bits,
                    std::ptr::null_mut(),
                    0,
                );
                if !dib.is_null() && !bits.is_null() {
                    let old_small = SelectObject(small_dc, dib);
                    SetStretchBltMode(small_dc, HALFTONE);
                    if StretchBlt(small_dc, 0, 0, dw, dh, full_dc, 0, 0, w, h, SRCCOPY) != 0 {
                        let byte_len = (dw as usize) * (dh as usize) * 4;
                        let slice = std::slice::from_raw_parts(bits as *const u8, byte_len);
                        out_buf = Some(slice.to_vec());
                    }
                    SelectObject(small_dc, old_small);
                    DeleteObject(dib);
                }
                DeleteDC(small_dc);
            }
        }

        SelectObject(full_dc, old_full);
        DeleteObject(full_bmp);
        DeleteDC(full_dc);
        ReleaseDC(hwnd, wnd_dc);
        out_buf
    }?;

    let uw = dw as usize;
    let uh = dh as usize;
    // Reject blank/all-black capture if DWM composition wasn't readable.
    let mut min_l = 255u8;
    let mut max_l = 0u8;
    for chunk in bgra.as_chunks::<4>().0.iter().step_by(17) {
        let l = ((chunk[2] as u16 + chunk[1] as u16 + chunk[0] as u16) / 3) as u8;
        min_l = min_l.min(l);
        max_l = max_l.max(l);
    }
    if max_l < 6 || (max_l - min_l) < 2 {
        return None;
    }

    // Convert BGRA -> RGB working buffer, run gentle 2-pass separable box blur (r = 3)
    // so underlying cards/text stay dimly & softly discernible through frosted glass.
    let mut cur: Vec<[u8; 3]> = bgra
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| [c[2], c[1], c[0]])
        .collect();
    let mut tmp = vec![[0u8; 3]; uw * uh];
    let radius = 3usize;
    let win = (radius * 2 + 1) as u32;

    for _ in 0..2 {
        // Horizontal pass
        for y in 0..uh {
            let row = y * uw;
            let mut sr = 0u32;
            let mut sg = 0u32;
            let mut sb = 0u32;
            for dx in -(radius as isize)..=(radius as isize) {
                let sx = dx.clamp(0, (uw - 1) as isize) as usize;
                let p = cur[row + sx];
                sr += p[0] as u32;
                sg += p[1] as u32;
                sb += p[2] as u32;
            }
            for x in 0..uw {
                tmp[row + x] = [(sr / win) as u8, (sg / win) as u8, (sb / win) as u8];
                let old_x = x.saturating_sub(radius);
                let new_x = (x + radius + 1).min(uw - 1);
                let po = cur[row + old_x];
                let pn = cur[row + new_x];
                sr = sr + pn[0] as u32 - po[0] as u32;
                sg = sg + pn[1] as u32 - po[1] as u32;
                sb = sb + pn[2] as u32 - po[2] as u32;
            }
        }
        // Vertical pass
        for x in 0..uw {
            let mut sr = 0u32;
            let mut sg = 0u32;
            let mut sb = 0u32;
            for dy in -(radius as isize)..=(radius as isize) {
                let sy = dy.clamp(0, (uh - 1) as isize) as usize;
                let p = tmp[sy * uw + x];
                sr += p[0] as u32;
                sg += p[1] as u32;
                sb += p[2] as u32;
            }
            for y in 0..uh {
                cur[y * uw + x] = [(sr / win) as u8, (sg / win) as u8, (sb / win) as u8];
                let old_y = y.saturating_sub(radius);
                let new_y = (y + radius + 1).min(uh - 1);
                let po = tmp[old_y * uw + x];
                let pn = tmp[new_y * uw + x];
                sr = sr + pn[0] as u32 - po[0] as u32;
                sg = sg + pn[1] as u32 - po[1] as u32;
                sb = sb + pn[2] as u32 - po[2] as u32;
            }
        }
    }

    // Subtle Apple frosted glass tint blend (keeps blurred UI faintly visible)
    let (tr, tg, tb, alpha_tint) = if dark {
        (12.0_f32, 14.0_f32, 20.0_f32, 0.20_f32)
    } else {
        (242.0_f32, 246.0_f32, 252.0_f32, 0.14_f32)
    };
    let inv = 1.0 - alpha_tint;
    let mut rgba = Vec::with_capacity(uw * uh * 4);
    for p in cur {
        rgba.push(
            (p[0] as f32 * inv + tr * alpha_tint)
                .round()
                .clamp(0.0, 255.0) as u8,
        );
        rgba.push(
            (p[1] as f32 * inv + tg * alpha_tint)
                .round()
                .clamp(0.0, 255.0) as u8,
        );
        rgba.push(
            (p[2] as f32 * inv + tb * alpha_tint)
                .round()
                .clamp(0.0, 255.0) as u8,
        );
        rgba.push(255);
    }
    Some((dw as u32, dh as u32, rgba))
}

/// Logical client-area `(x, y)` of the mouse cursor inside the main window.
/// Called on-demand on right-click (0% idle or mouse-move overhead).
pub fn cursor_pos_in_main_window() -> Option<(f32, f32)> {
    let hwnd = main_window()?;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn ScreenToClient(hwnd: HWND, lp_point: *mut POINT) -> BOOL;
        fn GetDpiForWindow(hwnd: HWND) -> u32;
    }
    let mut pt = POINT { x: 0, y: 0 };
    // SAFETY: valid POINT out-pointer and live top-level HWND.
    unsafe {
        if GetCursorPos(&mut pt) == 0 || ScreenToClient(hwnd, &mut pt) == 0 {
            return None;
        }
        let dpi = GetDpiForWindow(hwnd);
        let scale = if dpi >= 96 { dpi as f32 / 96.0 } else { 1.0 };
        Some((pt.x as f32 / scale, pt.y as f32 / scale))
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn sender_slot() -> &'static Mutex<Option<Sender<TrayEvent>>> {
    static SLOT: OnceLock<Mutex<Option<Sender<TrayEvent>>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn receiver_slot() -> &'static Mutex<Option<Receiver<TrayEvent>>> {
    static SLOT: OnceLock<Mutex<Option<Receiver<TrayEvent>>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn send_event(event: TrayEvent) {
    if let Ok(guard) = sender_slot().lock()
        && let Some(tx) = guard.as_ref()
    {
        let _ = tx.send(event);
    }
}

/// Take the single receiver of tray events (used once by the UI subscription).
pub fn take_tray_receiver() -> Option<Receiver<TrayEvent>> {
    receiver_slot()
        .lock()
        .ok()
        .and_then(|mut guard| guard.take())
}

/// True once the tray host window + icon are live.
pub fn tray_running() -> bool {
    TRAY_HWND.load(Ordering::SeqCst) != 0
}

/// Create the tray icon and start its message-loop thread. Waits briefly for
/// the host window + icon so callers can rely on the result.
pub fn start_tray() -> bool {
    if TRAY_STARTED.swap(true, Ordering::SeqCst) {
        return tray_running();
    }
    let (tx, rx) = mpsc::channel();
    *receiver_slot().lock().unwrap_or_else(|e| e.into_inner()) = Some(rx);
    *sender_slot().lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);

    let (ready_tx, ready_rx) = mpsc::channel::<bool>();
    let spawned = std::thread::Builder::new()
        .name("wa-tray".into())
        .spawn(move || tray_thread(ready_tx));
    if spawned.is_err() {
        return false;
    }
    matches!(ready_rx.recv_timeout(Duration::from_millis(1500)), Ok(true))
}

fn tray_thread(ready_tx: Sender<bool>) {
    // SAFETY: the whole routine owns its thread; Win32 calls use valid
    // arguments and the window/icon are torn down on WM_DESTROY / loop exit.
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        let class = wide("WinAtelierTrayHost");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(tray_proc);
        wc.hInstance = hinst;
        wc.lpszClassName = class.as_ptr();
        if RegisterClassW(&wc) == 0 {
            let err = GetLastError();
            // 1410 = ERROR_CLASS_ALREADY_EXISTS (second launch in-process).
            if err != 1410 {
                let _ = ready_tx.send(false);
                return;
            }
        }
        let title = wide("WinAtelier Tray");
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            let _ = ready_tx.send(false);
            return;
        }
        TRAY_HWND.store(hwnd as isize, Ordering::SeqCst);
        let taskbar = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        TASKBAR_CREATED.store(taskbar, Ordering::SeqCst);

        let ok = add_icon(hwnd);
        let _ = ready_tx.send(ok);
        if ok {
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        delete_icon(hwnd);
        TRAY_HWND.store(0, Ordering::SeqCst);
    }
}

unsafe fn make_nid(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ICON_ID;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY_CALLBACK;
    // Embedded WinAtelier icon (resource id 1, see wa-ui/build.rs); fall
    // back to the stock application icon when the resource is absent.
    let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
    let cx = unsafe { GetSystemMetrics(SM_CXSMICON) };
    let cy = unsafe { GetSystemMetrics(SM_CYSMICON) };
    // SAFETY: MAKEINTRESOURCE(1) is a small integer passed as a pointer, as
    // Win32 requires; LoadImageW handles both resource ids and string names.
    let icon = unsafe {
        let loaded = LoadImageW(
            hinst,
            1usize as windows_sys::core::PCWSTR,
            IMAGE_ICON,
            cx.max(16),
            cy.max(16),
            LR_DEFAULTCOLOR,
        );
        if loaded.is_null() {
            LoadIconW(std::ptr::null_mut(), IDI_APPLICATION)
        } else {
            loaded
        }
    };
    nid.hIcon = icon;
    let tip = wide("WinAtelier");
    for (i, unit) in tip.iter().take(127).enumerate() {
        nid.szTip[i] = *unit;
    }
    nid
}

unsafe fn add_icon(hwnd: HWND) -> bool {
    let nid = unsafe { make_nid(hwnd) };
    unsafe { Shell_NotifyIconW(NIM_ADD, &nid) != 0 }
}

unsafe fn delete_icon(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ICON_ID;
    unsafe {
        Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

/// Remove the tray icon explicitly (call before exiting the process).
pub fn remove_tray_icon() {
    let raw = TRAY_HWND.load(Ordering::SeqCst);
    if raw != 0 {
        // SAFETY: hwnd was created by our tray thread and stays valid while
        // the tray thread lives; NIM_DELETE only needs hWnd/uID.
        unsafe { delete_icon(raw as HWND) };
    }
}

fn collect_process_windows() -> Vec<(HWND, i32, i32)> {
    unsafe extern "system" fn callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid == std::process::id() {
            let mut rect: RECT = unsafe { std::mem::zeroed() };
            let ok = unsafe { GetWindowRect(hwnd, &mut rect) };
            if ok != 0 {
                let w = rect.right - rect.left;
                let h = rect.bottom - rect.top;
                if w > 200 && h > 200 {
                    unsafe { (*(lparam as *mut Vec<(HWND, i32, i32)>)).push((hwnd, w, h)) };
                }
            }
        }
        1
    }
    let mut out: Vec<(HWND, i32, i32)> = Vec::new();
    // SAFETY: callback only touches `out` for the duration of this call.
    unsafe {
        EnumWindows(Some(callback), &mut out as *mut _ as LPARAM);
    }
    out
}

/// The real main window of this process (largest top-level window; ignores
/// winit's 18×18 helper window and our 0×0 tray host).
pub(crate) fn main_window() -> Option<HWND> {
    let windows = collect_process_windows();
    // Prefer a really visible top-level window. At smaller window sizes an
    // invisible large helper/swapchain window can have a bigger area than the
    // real ~980 px UI; picking it made `main_window_visible()` return false
    // and the existing Tick then skipped polling background UI events.
    let visible: Vec<(HWND, i32, i32)> = windows
        .iter()
        .copied()
        .filter(|(hwnd, _, _)| {
            // SAFETY: hwnd was returned by EnumWindows for this process.
            unsafe { IsWindowVisible(*hwnd) != 0 }
        })
        .collect();
    let candidates = if visible.is_empty() { windows } else { visible };
    candidates
        .into_iter()
        .max_by_key(|(_, w, h)| (*w as i64) * (*h as i64))
        .map(|(hwnd, _, _)| hwnd)
}

/// Hide the main window into the tray (process keeps running).
pub fn hide_main_window() -> bool {
    MAIN_HIDDEN.store(true, Ordering::SeqCst);
    let Some(hwnd) = main_window() else {
        return false;
    };
    // SAFETY: hwnd is a live top-level window of this process.
    unsafe { ShowWindow(hwnd, SW_HIDE) != 0 }
}

/// Whether the main window was explicitly hidden into the tray.
pub fn main_window_hidden() -> bool {
    MAIN_HIDDEN.load(Ordering::SeqCst)
}

/// Bring the hidden/minimized main window back to the foreground.
pub fn show_main_window() -> bool {
    MAIN_HIDDEN.store(false, Ordering::SeqCst);
    let Some(hwnd) = main_window() else {
        return false;
    };
    // SAFETY: hwnd is a live top-level window of this process.
    unsafe {
        let cmd = if IsIconic(hwnd) != 0 {
            SW_RESTORE
        } else {
            SW_SHOW
        };
        ShowWindow(hwnd, cmd);
        SetForegroundWindow(hwnd);
    }
    true
}

/// Show the main window and notify the UI (safe to call from any thread,
/// used by the single-instance wake listener).
pub fn present_main() -> bool {
    if show_main_window() {
        send_event(TrayEvent::Show);
        true
    } else {
        false
    }
}

unsafe fn handle_menu_command(cmd: usize, power_guids: &[crate::power::PowerGuid]) {
    let id = cmd as u32;
    if id >= MENU_POWER_BASE {
        let idx = (id - MENU_POWER_BASE) as usize;
        if let Some(guid) = power_guids.get(idx)
            && crate::power::set_active_scheme(guid).is_ok()
        {
            send_event(TrayEvent::PowerPlanSwitched);
        }
        return;
    }
    match id {
        MENU_OPEN => {
            if show_main_window() {
                send_event(TrayEvent::Show);
            }
        }
        MENU_TRIM => send_event(TrayEvent::TrimMemoryNow),
        MENU_QUIT => send_event(TrayEvent::Quit),
        _ => {}
    }
}

unsafe fn show_menu(hwnd: HWND) {
    const MF_CHECKED: u32 = 0x0000_0008;
    const MF_POPUP: u32 = 0x0000_0010;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetMenuDefaultItem(
            hmenu: windows_sys::Win32::UI::WindowsAndMessaging::HMENU,
            u_item: u32,
            f_by_pos: u32,
        ) -> BOOL;
    }
    unsafe {
        let hmenu = CreatePopupMenu();
        if hmenu.is_null() {
            return;
        }
        let open = wide("打开 WinAtelier");
        let trim = wide("清理内存");
        let power_title = wide("电源计划");
        let quit = wide("退出 WinAtelier");

        AppendMenuW(hmenu, MF_STRING, MENU_OPEN as usize, open.as_ptr());
        SetMenuDefaultItem(hmenu, MENU_OPEN, 0);
        AppendMenuW(hmenu, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(hmenu, MF_STRING, MENU_TRIM as usize, trim.as_ptr());

        // Dynamic power plans submenu: Balanced, High Performance, Power Saver,
        // then custom schemes, with the active plan checked.
        let active_scheme = crate::power::get_active_scheme().ok();
        let mut power_guids = crate::power::enumerate_schemes();
        power_guids.sort_by_key(|g| {
            if *g == crate::power::balanced_guid() {
                0u8
            } else if *g == crate::power::high_performance_guid() {
                1u8
            } else if *g == crate::power::power_saver_guid() {
                2u8
            } else {
                3u8
            }
        });
        let hpower = CreatePopupMenu();
        if !hpower.is_null() && !power_guids.is_empty() {
            for (i, guid) in power_guids.iter().enumerate() {
                let name = crate::power::read_friendly_name(Some(guid), None, None)
                    .ok()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| guid.to_string());
                let wname = wide(&name);
                let flags = if active_scheme.as_ref() == Some(guid) {
                    MF_STRING | MF_CHECKED
                } else {
                    MF_STRING
                };
                AppendMenuW(
                    hpower,
                    flags,
                    (MENU_POWER_BASE + i as u32) as usize,
                    wname.as_ptr(),
                );
            }
            AppendMenuW(hmenu, MF_POPUP, hpower as usize, power_title.as_ptr());
        } else if !hpower.is_null() {
            DestroyMenu(hpower);
        }

        AppendMenuW(hmenu, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(hmenu, MF_STRING, MENU_QUIT as usize, quit.as_ptr());
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        // Required so the menu closes when clicking elsewhere.
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            hmenu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            pt.x,
            pt.y,
            0,
            hwnd,
            std::ptr::null(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(hmenu);
        handle_menu_command(cmd as usize, &power_guids);
    }
}

unsafe extern "system" fn tray_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let taskbar = TASKBAR_CREATED.load(Ordering::Relaxed);
    if taskbar != 0 && msg == taskbar {
        // Explorer restarted: put the icon back.
        unsafe {
            add_icon(hwnd);
        }
        return 0;
    }
    if msg == WM_TRAY_CALLBACK {
        let event = (lparam as usize & 0xffff) as u32;
        match event {
            WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                if show_main_window() {
                    send_event(TrayEvent::Show);
                }
            }
            WM_RBUTTONUP | WM_CONTEXTMENU => unsafe { show_menu(hwnd) },
            _ => {}
        }
        return 0;
    }
    if msg == WM_COMMAND {
        unsafe { handle_menu_command(wparam & 0xffff, &[]) };
        return 0;
    }
    if msg == WM_DESTROY {
        unsafe {
            delete_icon(hwnd);
            PostQuitMessage(0);
        }
        return 0;
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Called from the close guard: should a WM_CLOSE exit the process instead of
/// hiding to the tray? True when the tray isn't available (so the user isn't
/// left with an invisible process) or the measurement env override is set.
pub(crate) fn close_should_exit() -> bool {
    std::env::var_os("WINATELIER_EXIT_ON_CLOSE").is_some()
        || !tray_running()
        || !CLOSE_TO_TRAY.load(Ordering::SeqCst)
}

/// Settings toggle: whether closing the main window hides to the tray.
/// The close guard (subclassed WNDPROC) reads this flag on every WM_CLOSE.
pub fn set_close_to_tray(enabled: bool) {
    CLOSE_TO_TRAY.store(enabled, Ordering::SeqCst);
}

//! Extract real 16×16 process icons (RGBA) and list PIDs that own visible
//! top-level application windows (so the process list can classify Apps vs
//! Background vs Windows System processes like Task Manager).

use std::collections::HashSet;
use std::ffi::OsStr;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
    DeleteDC, DeleteObject, SelectObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DI_NORMAL, DestroyIcon, DrawIconEx, EnumWindows, GW_OWNER, GWL_EXSTYLE, GetWindow,
    GetWindowLongW, GetWindowRect, GetWindowTextLengthW, GetWindowThreadProcessId, HICON,
    IMAGE_ICON, IsIconic, IsWindowVisible, LR_LOADFROMFILE, LoadImageW, PrivateExtractIconsW,
    WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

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

const SHGFI_ICON: u32 = 0x0000_0100;
const SHGFI_SMALLICON: u32 = 0x0000_0001;
const SHGFI_LARGEICON: u32 = 0x0000_0000;

#[repr(C)]
struct ShFileInfoW {
    h_icon: HICON,
    i_icon: i32,
    dw_attributes: u32,
    sz_display_name: [u16; 260],
    sz_type_name: [u16; 80],
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn SHGetFileInfoW(
        psz_path: *const u16,
        dw_file_attributes: u32,
        psfi: *mut ShFileInfoW,
        cb_file_info: u32,
        u_flags: u32,
    ) -> usize;
}

fn wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

/// Collect PIDs that currently own at least one visible, titled, non-tool
/// top-level window (Task Manager's definition of an "App").
pub fn visible_window_pids() -> HashSet<u32> {
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> i32 {
        // SAFETY: lparam points to a live HashSet<u32> owned by the caller.
        let set = unsafe { &mut *(lparam as *mut HashSet<u32>) };
        unsafe {
            if IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            if !GetWindow(hwnd, GW_OWNER).is_null() {
                return 1;
            }
            let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            if (ex & WS_EX_TOOLWINDOW) != 0 {
                return 1;
            }
            if (ex & WS_EX_NOACTIVATE) != 0 && (ex & WS_EX_APPWINDOW) == 0 {
                return 1;
            }
            if GetWindowTextLengthW(hwnd) <= 0 {
                return 1;
            }
            // Exclude DWM-cloaked UWP / Shell host windows (e.g. TextInputHost.exe,
            // StartMenuExperienceHost, SearchHost, suspended UWP frames) just like
            // Windows Task Manager does.
            let mut cloaked: u32 = 0;
            let hr = DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                (&mut cloaked as *mut u32).cast(),
                size_of::<u32>() as u32,
            );
            if hr == 0 && cloaked != 0 {
                return 1;
            }
            // Exclude zero/1px hidden helper windows unless minimized (real minimized
            // apps still belong under Apps).
            if IsIconic(hwnd) == 0 {
                let mut rc = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                if GetWindowRect(hwnd, &mut rc) != 0
                    && ((rc.right - rc.left) <= 1 || (rc.bottom - rc.top) <= 1)
                {
                    return 1;
                }
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid > 4 {
                set.insert(pid);
            }
        }
        1
    }
    let mut pids = HashSet::new();
    let ptr = (&mut pids as *mut HashSet<u32>) as LPARAM;
    // SAFETY: callback runs synchronously on this thread.
    unsafe {
        EnumWindows(Some(cb), ptr);
    }
    pids
}

/// Extract a crisp 32×32 RGBA icon for an executable path (scales cleanly on
/// 100%/125%/150% DPI displays for both 16px list rows and 24px detail headers).
/// Returns `None` if the file does not exist or has no extractable icon.
pub fn extract_process_icon_rgba(exe_path: &str) -> Option<(u32, u32, Vec<u8>)> {
    extract_file_icon_rgba(exe_path, 0, 32)
}

/// Extract an RGBA icon of `size`×`size` pixels from an exe/dll/ico at `index`.
/// Falls back to the shell's file icon when the resource index is missing.
pub fn extract_file_icon_rgba(path: &str, index: i32, size: u32) -> Option<(u32, u32, Vec<u8>)> {
    if path.is_empty() || !Path::new(path).exists() {
        return None;
    }
    let size = size.clamp(16, 256);
    // PrivateExtractIconsW honours both the resource index and the exact size.
    let mut name = [0u16; 260];
    for (i, u) in OsStr::new(path).encode_wide().take(259).enumerate() {
        name[i] = u;
    }
    let mut icons: [HICON; 1] = [std::ptr::null_mut()];
    // SAFETY: `name` is NUL-terminated (zero-initialised tail); `icons` is a
    // valid 1-element output slice.
    let n = unsafe {
        PrivateExtractIconsW(
            name.as_ptr(),
            index,
            size as i32,
            size as i32,
            icons.as_mut_ptr(),
            std::ptr::null_mut(),
            1,
            0,
        )
    };
    if n > 0 && !icons[0].is_null() {
        let rgba = hicon_to_rgba(icons[0], size, size);
        // SAFETY: handle returned by PrivateExtractIconsW is owned by us.
        unsafe {
            DestroyIcon(icons[0]);
        }
        if rgba.is_some() {
            return rgba;
        }
    }
    // Fallback 1: load standalone/extensionless .ico files directly (e.g. MSI ProductIcon).
    let wpath = wide_null(path);
    // SAFETY: wpath is NUL-terminated; returns an owned HICON when successful.
    let loaded = unsafe {
        LoadImageW(
            std::ptr::null_mut(),
            wpath.as_ptr(),
            IMAGE_ICON,
            size as i32,
            size as i32,
            LR_LOADFROMFILE,
        )
    };
    if !loaded.is_null() {
        let hicon = loaded as HICON;
        let rgba = hicon_to_rgba(hicon, size, size);
        unsafe {
            DestroyIcon(hicon);
        }
        if rgba.is_some() {
            return rgba;
        }
    }
    // Fallback 2: shell file icon (e.g. .ico with a single image at another size).
    let mut info: ShFileInfoW = unsafe { std::mem::zeroed() };
    // SAFETY: wpath NUL-terminated, info sized accurately.
    let res = unsafe {
        SHGetFileInfoW(
            wpath.as_ptr(),
            0,
            &mut info,
            size_of::<ShFileInfoW>() as u32,
            SHGFI_ICON
                | if size > 16 {
                    SHGFI_LARGEICON
                } else {
                    SHGFI_SMALLICON
                },
        )
    };
    if res == 0 || info.h_icon.is_null() {
        return None;
    }
    let rgba = hicon_to_rgba(info.h_icon, size, size);
    // SAFETY: SHGetFileInfoW returns an icon handle we own.
    unsafe {
        DestroyIcon(info.h_icon);
    }
    rgba
}

/// Render an `HICON` onto a `w`×`h` 32-bit DIB section using `DrawIconEx` so
/// Windows GDI properly scales any source icon size (16/20/24/32/48/256) and
/// composites legacy 24-bit + mask icons without cropping or black backgrounds.
fn render_hicon_on_bg(hicon: HICON, w: u32, h: u32, fill_byte: u8) -> Option<Vec<u8>> {
    let hdc = unsafe { CreateCompatibleDC(std::ptr::null_mut()) };
    if hdc.is_null() {
        return None;
    }
    let bi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32), // top-down DIB
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [unsafe { std::mem::zeroed() }],
    };
    let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
    // SAFETY: valid DC and BITMAPINFO; returns a DIB section we own and free.
    let hbm =
        unsafe { CreateDIBSection(hdc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0) };
    if hbm.is_null() || bits.is_null() {
        unsafe {
            DeleteDC(hdc);
        }
        return None;
    }
    let byte_len = (w as usize) * (h as usize) * 4;
    // SAFETY: `bits` points to `byte_len` writable bytes owned by `hbm`.
    unsafe {
        std::ptr::write_bytes(bits.cast::<u8>(), fill_byte, byte_len);
        let prev = SelectObject(hdc, hbm);
        let ok = DrawIconEx(
            hdc,
            0,
            0,
            hicon,
            w as i32,
            h as i32,
            0,
            std::ptr::null_mut(),
            DI_NORMAL,
        );
        SelectObject(hdc, prev);
        let out = if ok != 0 {
            Some(std::slice::from_raw_parts(bits.cast::<u8>(), byte_len).to_vec())
        } else {
            None
        };
        DeleteObject(hbm);
        DeleteDC(hdc);
        out
    }
}

fn hicon_to_rgba(hicon: HICON, w: u32, h: u32) -> Option<(u32, u32, Vec<u8>)> {
    let mut on_black = render_hicon_on_bg(hicon, w, h, 0x00)?;
    // If DrawIconEx preserved a real 32-bit alpha channel, swap BGRA -> RGBA
    // and un-premultiply RGB for clean edges in iced/tiny-skia.
    let has_alpha = on_black.as_chunks::<4>().0.iter().any(|px| px[3] != 0);
    if has_alpha {
        let premul = on_black
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[3] > 0 && px[3] < 255)
            .all(|px| px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3]);
        for px in on_black.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
            let a = px[3];
            if a == 0 {
                // Suppress stray RGB noise on fully transparent pixels.
                px[0] = 0;
                px[1] = 0;
                px[2] = 0;
            } else if premul && a < 255 {
                if a < 16 {
                    // Avoid magnifying 1-bit quantization noise into neon edge
                    // speckles when un-premultiplying very low alpha pixels.
                    px[0] = 0;
                    px[1] = 0;
                    px[2] = 0;
                    px[3] = 0;
                } else {
                    let af = a as u16;
                    let half = af / 2;
                    px[0] = ((px[0] as u16 * 255 + half) / af).min(255) as u8;
                    px[1] = ((px[1] as u16 * 255 + half) / af).min(255) as u8;
                    px[2] = ((px[2] as u16 * 255 + half) / af).min(255) as u8;
                }
            }
        }
        return Some((w, h, on_black));
    }

    // Legacy 24-bit + mask icons leave alpha == 0 when drawn onto a DIB.
    // Re-render onto white and recover exact alpha per pixel via dual-backdrop
    // matting: alpha = 255 - (white - black).
    let on_white = render_hicon_on_bg(hicon, w, h, 0xFF)?;
    let mut out = vec![0u8; on_black.len()];
    let mut any_opaque = false;
    for ((b_px, w_px), dst) in on_black
        .as_chunks::<4>()
        .0
        .iter()
        .zip(on_white.as_chunks::<4>().0.iter())
        .zip(out.as_chunks_mut::<4>().0.iter_mut())
    {
        let a_b = 255u16.saturating_sub(w_px[0].saturating_sub(b_px[0]) as u16);
        let a_g = 255u16.saturating_sub(w_px[1].saturating_sub(b_px[1]) as u16);
        let a_r = 255u16.saturating_sub(w_px[2].saturating_sub(b_px[2]) as u16);
        let a = ((a_r + a_g + a_b + 1) / 3).min(255) as u8;
        if a < 16 {
            *dst = [0, 0, 0, 0];
        } else {
            any_opaque = true;
            let af = a as u16;
            let half = af / 2;
            // BGRA -> RGBA and un-premultiply against black backdrop.
            dst[0] = ((b_px[2] as u16 * 255 + half) / af).min(255) as u8;
            dst[1] = ((b_px[1] as u16 * 255 + half) / af).min(255) as u8;
            dst[2] = ((b_px[0] as u16 * 255 + half) / af).min(255) as u8;
            dst[3] = a;
        }
    }
    if !any_opaque {
        return None;
    }
    Some((w, h, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_icon_from_explorer_or_cmd() {
        let cmd =
            std::env::var("COMSPEC").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into());
        let icon = extract_process_icon_rgba(&cmd);
        assert!(icon.is_some(), "expected icon for {cmd}");
        let (w, h, bytes) = icon.unwrap();
        assert_eq!((w, h, bytes.len()), (32, 32, 32 * 32 * 4));
    }

    #[test]
    fn extracts_file_icon_at_requested_size() {
        let cmd =
            std::env::var("COMSPEC").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into());
        let icon = extract_file_icon_rgba(&cmd, 0, 32).expect("32px icon for cmd.exe");
        assert_eq!((icon.0, icon.1, icon.2.len()), (32, 32, 32 * 32 * 4));
        let small = extract_file_icon_rgba(&cmd, 0, 16).expect("16px icon");
        assert_eq!((small.0, small.1, small.2.len()), (16, 16, 16 * 16 * 4));
        assert!(extract_file_icon_rgba(r"C:\__missing__\x.exe", 0, 32).is_none());
    }

    #[test]
    fn visible_window_pids_does_not_panic() {
        let _ = visible_window_pids();
    }
}

//! WinAtelier native Win32 UI layer prototype (Stage 0 look).
//!
//! Hand-drawn with GDI + DWM, zero UI framework dependency. It exists to answer
//! "what would a pure-native Rust UI layer look like and does it meet our bar?"
//!
//! This is a prototype: all layout is manual (no layout engine, no widgets).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::ffi::c_void;
use std::mem::size_of;

use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::UpdateWindow;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreatePen, CreateSolidBrush,
    DEFAULT_CHARSET, DEFAULT_PITCH, DT_LEFT, DT_SINGLELINE, DT_TOP, DeleteObject, DrawTextW,
    EndPaint, FF_DONTCARE, FW_BOLD, FW_NORMAL, FillRect, OUT_DEFAULT_PRECIS, PS_SOLID, RoundRect,
    SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW, MSG,
    PostQuitMessage, RegisterClassExW, SW_SHOW, ShowWindow, TranslateMessage, WM_DESTROY,
    WM_ERASEBKGND, WM_PAINT, WNDCLASSEXW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const BG: (u8, u8, u8) = (0x0b, 0x12, 0x20);
const PANEL: (u8, u8, u8) = (0x11, 0x1c, 0x2e);
const BORDER: (u8, u8, u8) = (0x22, 0x33, 0x4d);
const MUTED: (u8, u8, u8) = (0x8b, 0x9b, 0xb4);
const FG: (u8, u8, u8) = (0xe6, 0xed, 0xf3);
const BODY: (u8, u8, u8) = (0xc9, 0xd1, 0xd9);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn fill_solid(hdc: windows_sys::Win32::Graphics::Gdi::HDC, rc: &RECT, color: COLORREF) {
    let brush = unsafe { CreateSolidBrush(color) };
    unsafe {
        FillRect(hdc, rc, brush);
        DeleteObject(brush);
    }
}

fn draw_text(
    hdc: windows_sys::Win32::Graphics::Gdi::HDC,
    s: &str,
    x: i32,
    y: i32,
    size: i32,
    bold: bool,
    color: COLORREF,
) {
    let text = wide(s);
    let face = wide("Microsoft YaHei UI");
    let font = unsafe {
        CreateFontW(
            -size,
            0,
            0,
            0,
            if bold { FW_BOLD } else { FW_NORMAL } as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH | FF_DONTCARE) as u32,
            face.as_ptr(),
        )
    };
    unsafe {
        let old = SelectObject(hdc, font);
        SetTextColor(hdc, color);
        SetBkMode(hdc, TRANSPARENT as i32);
        let mut rc = RECT {
            left: x,
            top: y,
            right: x + 900,
            bottom: y + size + 16,
        };
        DrawTextW(
            hdc,
            text.as_ptr(),
            -1,
            &mut rc,
            DT_LEFT | DT_TOP | DT_SINGLELINE,
        );
        SelectObject(hdc, old);
        DeleteObject(font);
    }
}

fn draw_card(
    hdc: windows_sys::Win32::Graphics::Gdi::HDC,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    label: &str,
    value: &str,
) {
    let brush = unsafe { CreateSolidBrush(rgb(PANEL.0, PANEL.1, PANEL.2)) };
    let pen = unsafe { CreatePen(PS_SOLID, 1, rgb(BORDER.0, BORDER.1, BORDER.2)) };
    unsafe {
        let old_brush = SelectObject(hdc, brush);
        let old_pen = SelectObject(hdc, pen);
        RoundRect(hdc, x, y, x + w, y + h, 18, 18);
        SelectObject(hdc, old_brush);
        SelectObject(hdc, old_pen);
        DeleteObject(brush);
        DeleteObject(pen);
    }
    draw_text(
        hdc,
        label,
        x + 16,
        y + 12,
        15,
        false,
        rgb(MUTED.0, MUTED.1, MUTED.2),
    );
    draw_text(hdc, value, x + 16, y + 40, 25, true, rgb(FG.0, FG.1, FG.2));
}

unsafe fn paint(hwnd: HWND) {
    unsafe {
        let mut ps = std::mem::zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);

        let mut rc = RECT::default();
        GetClientRect(hwnd, &mut rc);
        let cw = rc.right - rc.left;
        let ch = rc.bottom - rc.top;

        fill_solid(hdc, &rc, rgb(BG.0, BG.1, BG.2));

        draw_text(hdc, "WinAtelier", 24, 18, 30, true, rgb(FG.0, FG.1, FG.2));
        draw_text(
            hdc,
            "Windows 工坊 · Stage 0 · 原生 Win32 自绘",
            24,
            56,
            14,
            false,
            rgb(MUTED.0, MUTED.1, MUTED.2),
        );
        draw_text(
            hdc,
            "低开销 · 现代 UI · 解耦",
            cw - 220,
            32,
            14,
            false,
            rgb(MUTED.0, MUTED.1, MUTED.2),
        );

        let line = RECT {
            left: 0,
            top: 88,
            right: cw,
            bottom: 89,
        };
        fill_solid(hdc, &line, rgb(BORDER.0, BORDER.1, BORDER.2));

        draw_text(
            hdc,
            "原生 Win32 基础验证窗口",
            24,
            116,
            30,
            true,
            rgb(FG.0, FG.1, FG.2),
        );
        draw_text(
            hdc,
            "如果这行中文显示正常，中文渲染基线通过。",
            24,
            166,
            19,
            false,
            rgb(BODY.0, BODY.1, BODY.2),
        );

        let gap = 10;
        let card_w = (cw - 48 - gap * 3) / 4;
        let card_h = 96;
        let card_y = 214;
        for (i, (label, value)) in [
            ("空闲 CPU", "< 0.1%"),
            ("工作集", "≤ 50 MB"),
            ("冷启动", "≤ 1 秒"),
            ("退出残留", "0"),
        ]
        .iter()
        .enumerate()
        {
            let x = 24 + i as i32 * (card_w + gap);
            draw_card(hdc, x, card_y, card_w, card_h, label, value);
        }

        draw_text(
            hdc,
            "Stage 0 原生 UI 原型 —— 不是最终界面。",
            24,
            350,
            15,
            false,
            rgb(MUTED.0, MUTED.1, MUTED.2),
        );
        let _ = ch;
        EndPaint(hwnd, &ps);
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            unsafe { paint(hwnd) };
            0
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn main() {
    let class_name = wide("WinAtelierNativeUILayer");
    let title = wide("WinAtelier · Stage 0 · 原生 Win32 UI");
    let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };

    let mut wc: WNDCLASSEXW = unsafe { std::mem::zeroed() };
    wc.cbSize = size_of::<WNDCLASSEXW>() as u32;
    wc.lpfnWndProc = Some(wnd_proc);
    wc.hInstance = hinstance;
    wc.lpszClassName = class_name.as_ptr();
    unsafe { RegisterClassExW(&wc) };

    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            100,
            100,
            994,
            638,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinstance,
            std::ptr::null(),
        )
    };
    if hwnd.is_null() {
        std::process::exit(1);
    }

    // Dark title bar (Win10 1809+) + rounded corner preference (Win11).
    let dark: i32 = 1;
    unsafe { DwmSetWindowAttribute(hwnd, 20, &dark as *const i32 as *const c_void, 4) };
    let round: i32 = 2;
    unsafe { DwmSetWindowAttribute(hwnd, 33, &round as *const i32 as *const c_void, 4) };

    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
    }

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        let result = unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) };
        if result <= 0 {
            break;
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

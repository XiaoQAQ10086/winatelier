//! Prism icons, embedded liquid-glass brand mark, RGBA->BGRA native icon cache,
//! and GPU spring/canvas animations (nav rail, capsule switch, sliding tabs,
//! sliding segmented control, smooth meter, scan radar).
//!
//! Every animation stops scheduling frames immediately upon settling (0% idle CPU).

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use gpui_kit::component::StyledExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use smallvec::smallvec;

use crate::theme::{hex, mix, pal, with_alpha};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Glyph {
    Minimize,
    Maximize,
    Restore,
    Close,
    Search,
    Refresh,
    Undo,
    Process,
    Uninstall,
    Startup,
    Sliders,
    Brand,
    Folder,
    Rules,
    Log,
    Check,
    Tweak,
    Power,
    Browser,
    Hardware,
    Cpu,
    Motherboard,
    Memory,
    Gpu,
    Monitor,
    Disk,
    Network,
    Audio,
    Trash,
}

impl Glyph {
    pub fn code(self) -> &'static str {
        match self {
            Glyph::Minimize => "\u{E921}",
            Glyph::Maximize => "\u{E922}",
            Glyph::Restore => "\u{E923}",
            Glyph::Close => "\u{E8BB}",
            Glyph::Search => "\u{E721}",
            Glyph::Refresh => "\u{E72C}",
            Glyph::Undo => "\u{E7A7}",
            Glyph::Process => "\u{E8FD}",
            Glyph::Uninstall => "\u{E74D}",
            Glyph::Startup => "\u{E768}",
            Glyph::Sliders => "\u{E713}",
            Glyph::Brand => "\u{E783}",
            Glyph::Folder => "\u{E8B7}",
            Glyph::Rules => "\u{E8A5}",
            Glyph::Log => "\u{E81C}",
            Glyph::Check => "\u{E73E}",
            Glyph::Tweak => "\u{E90F}",
            Glyph::Power => "\u{E7E8}",
            Glyph::Browser => "\u{E774}",
            Glyph::Hardware => "\u{E950}",
            Glyph::Cpu
            | Glyph::Motherboard
            | Glyph::Memory
            | Glyph::Gpu
            | Glyph::Monitor
            | Glyph::Disk
            | Glyph::Network
            | Glyph::Audio
            | Glyph::Trash => "",
        }
    }
}

pub fn icon_family() -> &'static str {
    static FAMILY: OnceLock<&'static str> = OnceLock::new();
    FAMILY.get_or_init(|| {
        let windir = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
        let fluent = std::path::PathBuf::from(&windir)
            .join("Fonts")
            .join("SegoeIcons.ttf");
        if fluent.exists() {
            "Segoe Fluent Icons"
        } else {
            "Segoe MDL2 Assets"
        }
    })
}

/// Automatically adapt monochrome white/black icons so system glyphs remain
/// clearly legible in both Light and Dark themes without altering colored icons.
pub fn adapt_icon_rgba_for_theme(rgba: &mut [u8], dark: bool) {
    let mut visible = 0u32;
    let mut near_white = 0u32;
    let mut near_black = 0u32;

    for px in rgba.as_chunks::<4>().0 {
        if px[3] < 48 {
            continue;
        }
        visible += 1;
        let r = px[0] as f32 / 255.0;
        let g = px[1] as f32 / 255.0;
        let b = px[2] as f32 / 255.0;
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let chroma = max_c - min_c;
        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        if chroma < 0.18 {
            if luma > 0.78 {
                near_white += 1;
            } else if luma < 0.22 {
                near_black += 1;
            }
        }
    }

    if visible < 16 {
        return;
    }

    if !dark && (near_white as f32 / visible as f32) >= 0.78 {
        // Pure-white monochrome system glyph on Light Theme -> crisp dark slate (#1E293B).
        for px in rgba.as_chunks_mut::<4>().0 {
            if px[3] == 0 {
                continue;
            }
            let r = px[0] as f32 / 255.0;
            let g = px[1] as f32 / 255.0;
            let b = px[2] as f32 / 255.0;
            let luma = (0.2126 * r + 0.7152 * g + 0.0722 * b).clamp(0.0, 1.0);
            let shade = (1.0 - luma * 0.86).clamp(0.12, 0.34);
            px[0] = (shade * 210.0).round().clamp(24.0, 72.0) as u8;
            px[1] = (shade * 265.0).round().clamp(34.0, 92.0) as u8;
            px[2] = (shade * 335.0).round().clamp(48.0, 118.0) as u8;
        }
    } else if dark && (near_black as f32 / visible as f32) >= 0.78 {
        // Pure-black monochrome system glyph on Dark Theme -> crisp light silver (#E2E8F0).
        for px in rgba.as_chunks_mut::<4>().0 {
            if px[3] == 0 {
                continue;
            }
            px[0] = 226;
            px[1] = 232;
            px[2] = 240;
        }
    }
}

/// Convert raw RGBA8 icon pixels into a crisp square HiDPI `RenderImage`
/// (aspect-preserving downscale centered on a transparent square canvas +
/// automatic Light/Dark monochrome legibility adaptation).
pub fn rgba_to_themed_icon_image(
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    target_px: u32,
    dark: bool,
) -> Option<Arc<RenderImage>> {
    if width == 0 || height == 0 || rgba.len() != (width * height * 4) as usize {
        return None;
    }
    let target = target_px.max(16);
    let (final_w, final_h, mut final_rgba) = if width != height || width > target || height > target
    {
        let src = image::RgbaImage::from_raw(width, height, rgba)?;
        let scale = (target as f32 / width.max(height) as f32).min(1.0);
        let new_w = ((width as f32 * scale).round() as u32).clamp(1, target);
        let new_h = ((height as f32 * scale).round() as u32).clamp(1, target);
        let resized = if new_w != width || new_h != height {
            image::imageops::resize(&src, new_w, new_h, image::imageops::FilterType::Lanczos3)
        } else {
            src
        };
        let canvas_dim = target.min(width.max(height)).max(new_w.max(new_h));
        let mut canvas = image::RgbaImage::from_pixel(canvas_dim, canvas_dim, image::Rgba([0; 4]));
        let ox = ((canvas_dim - new_w) / 2) as i64;
        let oy = ((canvas_dim - new_h) / 2) as i64;
        image::imageops::overlay(&mut canvas, &resized, ox, oy);
        (canvas_dim, canvas_dim, canvas.into_raw())
    } else {
        (width, height, rgba)
    };
    adapt_icon_rgba_for_theme(&mut final_rgba, dark);
    rgba_to_render_image(final_w, final_h, final_rgba)
}

/// Convert raw RGBA8 pixels (`wa_app` icon extraction output) into a GPUI
/// `RenderImage` (swapping R<->B to match D3D11 `DXGI_FORMAT_B8G8R8A8_UNORM`).
pub fn rgba_to_render_image(
    width: u32,
    height: u32,
    mut rgba: Vec<u8>,
) -> Option<Arc<RenderImage>> {
    if width == 0 || height == 0 || rgba.len() != (width * height * 4) as usize {
        return None;
    }
    for px in rgba.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    let buf = image::RgbaImage::from_raw(width, height, rgba)?;
    Some(Arc::new(RenderImage::new(smallvec![image::Frame::new(
        buf
    )])))
}

/// Embedded 256px liquid-glass WinAtelier logo, decoded once and cached.
pub fn brand_render_image() -> Option<Arc<RenderImage>> {
    static BRAND: OnceLock<Option<Arc<RenderImage>>> = OnceLock::new();
    BRAND
        .get_or_init(|| {
            let bytes = include_bytes!("../assets/winatelier-256.png");
            let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
                .ok()?
                .to_rgba8();
            let (w, h) = img.dimensions();
            rgba_to_render_image(w, h, img.into_raw())
        })
        .clone()
}

pub fn brand_mark(size_px: f32) -> AnyElement {
    if let Some(ri) = brand_render_image() {
        img(ri)
            .w(px(size_px))
            .h(px(size_px))
            .rounded(px((size_px * 0.22).round()))
            .into_any_element()
    } else {
        let p = pal();
        div()
            .w(px(size_px))
            .h(px(size_px))
            .rounded(px(6.))
            .bg(p.accent)
            .flex()
            .items_center()
            .justify_center()
            .text_color(p.on_accent)
            .text_xs()
            .font_semibold()
            .child("W")
            .into_any_element()
    }
}

/// Pure code-drawn geometric vector icons for hardware categories (zero font
/// dependency, crisp at every DPI, Apple SF-Symbols inspired).
fn draw_hw_vector_icon(glyph: Glyph, s: f32, c: Hsla) -> AnyElement {
    let soft = with_alpha(c, 0.22);
    match glyph {
        Glyph::Cpu => {
            let core = (s * 0.58).round();
            let inner = (s * 0.26).round();
            let pin = (s * 0.14).max(2.0).round();
            div()
                .relative()
                .w(px(s))
                .h(px(s))
                .flex()
                .items_center()
                .justify_center()
                // Top & bottom pins
                .child(
                    div()
                        .absolute()
                        .top(px(0.5))
                        .w(px(core * 0.7))
                        .h(px(pin))
                        .flex()
                        .flex_row()
                        .justify_between()
                        .child(div().w(px(1.5)).h_full().bg(c).rounded(px(0.8)))
                        .child(div().w(px(1.5)).h_full().bg(c).rounded(px(0.8)))
                        .child(div().w(px(1.5)).h_full().bg(c).rounded(px(0.8))),
                )
                .child(
                    div()
                        .absolute()
                        .bottom(px(0.5))
                        .w(px(core * 0.7))
                        .h(px(pin))
                        .flex()
                        .flex_row()
                        .justify_between()
                        .child(div().w(px(1.5)).h_full().bg(c).rounded(px(0.8)))
                        .child(div().w(px(1.5)).h_full().bg(c).rounded(px(0.8)))
                        .child(div().w(px(1.5)).h_full().bg(c).rounded(px(0.8))),
                )
                // Left & right pins
                .child(
                    div()
                        .absolute()
                        .left(px(0.5))
                        .h(px(core * 0.7))
                        .w(px(pin))
                        .flex()
                        .flex_col()
                        .justify_between()
                        .child(div().h(px(1.5)).w_full().bg(c).rounded(px(0.8)))
                        .child(div().h(px(1.5)).w_full().bg(c).rounded(px(0.8))),
                )
                .child(
                    div()
                        .absolute()
                        .right(px(0.5))
                        .h(px(core * 0.7))
                        .w(px(pin))
                        .flex()
                        .flex_col()
                        .justify_between()
                        .child(div().h(px(1.5)).w_full().bg(c).rounded(px(0.8)))
                        .child(div().h(px(1.5)).w_full().bg(c).rounded(px(0.8))),
                )
                // Chip body
                .child(
                    div()
                        .w(px(core))
                        .h(px(core))
                        .rounded(px(2.5))
                        .bg(soft)
                        .border_1()
                        .border_color(c)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().w(px(inner)).h(px(inner)).rounded(px(1.2)).bg(c)),
                )
                .into_any_element()
        }
        Glyph::Motherboard => {
            div()
                .relative()
                .w(px(s))
                .h(px(s))
                .p(px(1.5))
                .child(
                    div()
                        .relative()
                        .size_full()
                        .rounded(px(2.8))
                        .bg(soft)
                        .border_1()
                        .border_color(c)
                        // CPU socket square (top-left)
                        .child(
                            div()
                                .absolute()
                                .top(px(2.0))
                                .left(px(2.0))
                                .w(px((s * 0.30).max(4.0)))
                                .h(px((s * 0.30).max(4.0)))
                                .rounded(px(1.0))
                                .border_1()
                                .border_color(c),
                        )
                        // RAM slot bars (top-right)
                        .child(
                            div()
                                .absolute()
                                .top(px(2.0))
                                .right(px(2.0))
                                .flex()
                                .flex_row()
                                .gap(px(1.5))
                                .child(
                                    div()
                                        .w(px(1.5))
                                        .h(px((s * 0.30).max(4.0)))
                                        .bg(c)
                                        .rounded(px(0.6)),
                                )
                                .child(
                                    div()
                                        .w(px(1.5))
                                        .h(px((s * 0.30).max(4.0)))
                                        .bg(c)
                                        .rounded(px(0.6)),
                                ),
                        )
                        // PCIe slot bars (bottom)
                        .child(
                            div()
                                .absolute()
                                .bottom(px(2.0))
                                .left(px(2.0))
                                .right(px(2.0))
                                .flex()
                                .flex_col()
                                .gap(px(1.5))
                                .child(div().w_full().h(px(1.5)).bg(c).rounded(px(0.6)))
                                .child(div().w(relative(0.65)).h(px(1.5)).bg(c).rounded(px(0.6))),
                        ),
                )
                .into_any_element()
        }
        Glyph::Gpu => {
            let fan = (s * 0.32).max(5.0).round();
            let hub = (fan * 0.36).max(2.0).round();
            div()
                .relative()
                .w(px(s))
                .h(px(s))
                .flex()
                .items_center()
                .justify_center()
                // PCIe bracket on left
                .child(
                    div()
                        .w(px(2.0))
                        .h(px((s * 0.72).round()))
                        .bg(c)
                        .rounded(px(1.0))
                        .mr(px(1.0)),
                )
                // Shroud with dual fans
                .child(
                    div()
                        .flex_1()
                        .h(px((s * 0.56).round()))
                        .px(px(1.5))
                        .rounded(px(2.5))
                        .bg(soft)
                        .border_1()
                        .border_color(c)
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_around()
                        .child(
                            div()
                                .w(px(fan))
                                .h(px(fan))
                                .rounded_full()
                                .border_1()
                                .border_color(c)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(div().w(px(hub)).h(px(hub)).rounded_full().bg(c)),
                        )
                        .child(
                            div()
                                .w(px(fan))
                                .h(px(fan))
                                .rounded_full()
                                .border_1()
                                .border_color(c)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(div().w(px(hub)).h(px(hub)).rounded_full().bg(c)),
                        ),
                )
                .into_any_element()
        }
        Glyph::Monitor => {
            div()
                .w(px(s))
                .h(px(s))
                .py(px(1.0))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                // Screen bezel
                .child(
                    div()
                        .w(px((s * 0.90).round()))
                        .h(px((s * 0.62).round()))
                        .rounded(px(2.5))
                        .bg(soft)
                        .border_1()
                        .border_color(c),
                )
                // Stand neck
                .child(div().w(px(2.0)).h(px((s * 0.14).max(2.0))).bg(c))
                // Stand foot
                .child(
                    div()
                        .w(px((s * 0.48).round()))
                        .h(px(1.8))
                        .rounded(px(1.0))
                        .bg(c),
                )
                .into_any_element()
        }
        Glyph::Memory => {
            div()
                .w(px(s))
                .h(px(s))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                // DIMM stick body with 3 DRAM chips
                .child(
                    div()
                        .w(px((s * 0.92).round()))
                        .h(px((s * 0.44).round()))
                        .px(px(2.0))
                        .rounded(px(2.0))
                        .bg(soft)
                        .border_1()
                        .border_color(c)
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_around()
                        .child(
                            div()
                                .w(px((s * 0.16).max(2.0)))
                                .h(px((s * 0.22).max(3.0)))
                                .bg(c)
                                .rounded(px(0.6)),
                        )
                        .child(
                            div()
                                .w(px((s * 0.16).max(2.0)))
                                .h(px((s * 0.22).max(3.0)))
                                .bg(c)
                                .rounded(px(0.6)),
                        )
                        .child(
                            div()
                                .w(px((s * 0.16).max(2.0)))
                                .h(px((s * 0.22).max(3.0)))
                                .bg(c)
                                .rounded(px(0.6)),
                        ),
                )
                // Gold contact pins
                .child(
                    div()
                        .w(px((s * 0.78).round()))
                        .h(px(2.5))
                        .pt(px(0.5))
                        .flex()
                        .flex_row()
                        .justify_between()
                        .child(div().w(px(1.5)).h_full().bg(c))
                        .child(div().w(px(1.5)).h_full().bg(c))
                        .child(div().w(px(1.5)).h_full().bg(c))
                        .child(div().w(px(1.5)).h_full().bg(c)),
                )
                .into_any_element()
        }
        Glyph::Disk => div()
            .w(px(s))
            .h(px(s))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px((s * 0.88).round()))
                    .h(px((s * 0.64).round()))
                    .px(px(2.5))
                    .py(px(2.0))
                    .rounded(px(2.8))
                    .bg(soft)
                    .border_1()
                    .border_color(c)
                    .flex()
                    .flex_col()
                    .justify_between()
                    .child(
                        div()
                            .w_full()
                            .h(px(1.5))
                            .bg(with_alpha(c, 0.55))
                            .rounded(px(0.8)),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(div().w(relative(0.55)).h(px(1.5)).bg(c).rounded(px(0.8)))
                            .child(div().w(px(2.5)).h(px(2.5)).rounded_full().bg(c)),
                    ),
            )
            .into_any_element(),
        Glyph::Network => div()
            .w(px(s))
            .h(px(s))
            .px(px(1.5))
            .py(px(2.0))
            .flex()
            .flex_row()
            .items_end()
            .justify_between()
            .child(
                div()
                    .w(px(2.4))
                    .h(px((s * 0.28).max(3.5)))
                    .rounded(px(1.2))
                    .bg(c),
            )
            .child(
                div()
                    .w(px(2.4))
                    .h(px((s * 0.48).max(5.5)))
                    .rounded(px(1.2))
                    .bg(c),
            )
            .child(
                div()
                    .w(px(2.4))
                    .h(px((s * 0.68).max(7.5)))
                    .rounded(px(1.2))
                    .bg(c),
            )
            .child(
                div()
                    .w(px(2.4))
                    .h(px((s * 0.86).max(9.5)))
                    .rounded(px(1.2))
                    .bg(c),
            )
            .into_any_element(),
        Glyph::Audio => {
            div()
                .w(px(s))
                .h(px(s))
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .gap(px(1.5))
                // Speaker body + cone
                .child(
                    div()
                        .w(px((s * 0.24).max(3.0)))
                        .h(px((s * 0.38).max(5.0)))
                        .rounded(px(1.0))
                        .bg(c),
                )
                .child(
                    div()
                        .w(px((s * 0.22).max(3.0)))
                        .h(px((s * 0.62).max(8.0)))
                        .rounded(px(1.2))
                        .bg(soft)
                        .border_1()
                        .border_color(c),
                )
                // Sound waves
                .child(
                    div()
                        .w(px(1.6))
                        .h(px((s * 0.36).max(5.0)))
                        .rounded_full()
                        .bg(c),
                )
                .child(
                    div()
                        .w(px(1.6))
                        .h(px((s * 0.62).max(8.0)))
                        .rounded_full()
                        .bg(with_alpha(c, 0.72)),
                )
                .into_any_element()
        }
        Glyph::Trash => {
            // Crisp Apple SF-Symbols geometric Trash Can (handle + lid + bin + 2 vertical ribs)
            let w_lid = (s * 0.78).round().max(11.0);
            let w_handle = (s * 0.34).round().max(5.0);
            let w_bin = (s * 0.64).round().max(9.0);
            let h_bin = (s * 0.60).round().max(8.0);
            let h_rib = (h_bin * 0.56).round().max(4.0);
            div()
                .w(px(s))
                .h(px(s))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(0.5))
                .child(
                    div()
                        .w(px(w_handle))
                        .h(px(2.4))
                        .rounded_t(px(1.5))
                        .border_t_1()
                        .border_l_1()
                        .border_r_1()
                        .border_color(c),
                )
                .child(div().w(px(w_lid)).h(px(1.8)).rounded_full().bg(c))
                .child(
                    div()
                        .mt(px(0.5))
                        .w(px(w_bin))
                        .h(px(h_bin))
                        .rounded_b(px(2.2))
                        .bg(soft)
                        .border_1()
                        .border_color(c)
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .gap(px((w_bin * 0.22).max(2.0)))
                        .child(
                            div()
                                .w(px(1.2))
                                .h(px(h_rib))
                                .rounded_full()
                                .bg(with_alpha(c, 0.85)),
                        )
                        .child(
                            div()
                                .w(px(1.2))
                                .h(px(h_rib))
                                .rounded_full()
                                .bg(with_alpha(c, 0.85)),
                        ),
                )
                .into_any_element()
        }
        _ => div().w(px(s)).h(px(s)).into_any_element(),
    }
}

pub fn icon(glyph: Glyph, size_px: f32, color: Hsla) -> AnyElement {
    if glyph == Glyph::Brand {
        return brand_mark(size_px * 1.7);
    }
    if matches!(
        glyph,
        Glyph::Cpu
            | Glyph::Motherboard
            | Glyph::Memory
            | Glyph::Gpu
            | Glyph::Monitor
            | Glyph::Disk
            | Glyph::Network
            | Glyph::Audio
            | Glyph::Trash
    ) {
        return draw_hw_vector_icon(glyph, size_px, color);
    }
    div()
        .w(px(size_px))
        .h(px(size_px))
        .flex()
        .items_center()
        .justify_center()
        .font_family(icon_family())
        .text_size(px(size_px))
        .line_height(px(size_px))
        .text_color(color)
        .child(glyph.code())
        .into_any_element()
}

/// Snappy direct-touch Apple spring (damping ratio ~0.80, response ~0.22s):
/// immediate departure with subtle crisp physical settle, 100% interruptible.
#[inline]
pub fn spring_tactile() -> SpringConfig {
    SpringConfig::new(620.0, 40.0, 1.0)
}

/// Critically-damped snappy spring for trigger-anchored popovers, dropdowns,
/// context menus, and status notices (damping ratio ~0.97).
#[inline]
pub fn spring_popover() -> SpringConfig {
    SpringConfig::new(560.0, 46.0, 1.0)
}

/// Ultra-crisp critically-damped spring for high-frequency keyboard Spotlight
/// (`Ctrl+K`) so it feels instantaneous yet materialized.
#[inline]
pub fn spring_spotlight() -> SpringConfig {
    SpringConfig::new(720.0, 54.0, 1.0)
}

/// Calm critically-damped spring (damping ratio 1.0, response ~0.28s) for
/// large surfaces: directional page transitions and centered modal dialogs.
#[inline]
pub fn spring_sheet() -> SpringConfig {
    SpringConfig::new(420.0, 41.0, 1.0)
}

/// Smooth liquid critically-damped spring for telemetry progress meters.
#[inline]
pub fn spring_meter() -> SpringConfig {
    SpringConfig::new(240.0, 31.0, 1.0)
}

/// Sidebar animated vertical accent indicator pill (3x18px, spring-glides to target_y).
pub fn nav_rail(indicator_y: f32, accent: Hsla) -> AnyElement {
    if indicator_y < 0.0 {
        return div().w(px(0.)).h(px(0.)).into_any_element();
    }
    let pill_h = 18.0_f32;
    let target_top = indicator_y + (36.0 - pill_h) * 0.5;
    div()
        .absolute()
        .left(px(1.5))
        .w(px(3.0))
        .h(px(pill_h))
        .rounded(px(1.5))
        .bg(accent)
        .with_spring(
            "wa-nav-rail-pill",
            SpringAnimation::new(spring_tactile())
                .to(px(target_top))
                .with_epsilon(0.1),
            |el, top| el.top(top),
        )
        .into_any_element()
}

/// GPU spring-animated capsule toggle switch (44x24px, zero rectangular hover box)
/// with phase-locked track color crossfade and subtle mid-flight iOS thumb stretch.
pub fn switch_toggle(
    id: impl Into<ElementId>,
    on: bool,
    accent: Hsla,
    track_off: Hsla,
    on_toggle: Option<impl Fn(&mut Window, &mut App) + 'static>,
) -> AnyElement {
    let w = 44.0_f32;
    let h = 24.0_f32;
    let pad = 3.0_f32;
    let d = h - pad * 2.0;
    let travel = w - pad * 2.0 - d;
    let enabled = on_toggle.is_some();
    let track_bg = if !enabled {
        with_alpha(if on { accent } else { track_off }, 0.45)
    } else if on {
        accent
    } else {
        track_off
    };
    let hover_bg = mix(track_bg, hex(0xffffff), if on { 0.10 } else { 0.07 });
    let press_bg = mix(track_bg, hex(0x000000), if on { 0.14 } else { 0.10 });
    let elem_id: ElementId = id.into();
    let spring_id = ElementId::Name(format!("{elem_id:?}-spring").into());

    let mut track = div()
        .id(elem_id)
        .relative()
        .w(px(w))
        .h(px(h))
        .rounded(px(h * 0.5))
        .flex_shrink_0()
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .active(move |s| s.bg(press_bg))
        });

    if let Some(cb) = on_toggle {
        track = track.on_click(move |_, window, cx| {
            cb(window, cx);
        });
    }

    track
        .with_spring(
            spring_id,
            SpringAnimation::new(spring_tactile())
                .to(on)
                .with_epsilon(0.002),
            move |el, phase| {
                let t = phase.0;
                let live_bg = if !enabled {
                    track_bg
                } else {
                    phase.interpolate_clamped(track_off, accent)
                };
                let cx = pad + d * 0.5 + travel * t.clamp(-0.04, 1.04);
                let extra = (t.clamp(0.0, 1.0) * std::f32::consts::PI).sin() * 3.2;
                let knob_w = d + extra;
                let knob_left = (cx - knob_w * 0.5).clamp(2.0, w - 2.0 - knob_w);
                el.bg(live_bg).child(
                    div()
                        .absolute()
                        .top(px(pad))
                        .left(px(knob_left))
                        .w(px(knob_w))
                        .h(px(d))
                        .rounded(px(d * 0.5))
                        .bg(hex(0xffffff))
                        .shadow_md(),
                )
            },
        )
        .into_any_element()
}

fn tab_text_w(s: &str, size: f32) -> f32 {
    s.chars()
        .map(|c| {
            if c.is_ascii() {
                size * 0.56
            } else {
                size * 1.02
            }
        })
        .sum()
}

/// GPU-animated segmented tab bar with a spring-gliding active accent pill.
pub fn sliding_tabs<F>(
    id: impl Into<ElementId>,
    items: Vec<String>,
    active_idx: usize,
    height: f32,
    on_select: F,
) -> AnyElement
where
    F: Fn(&usize, &mut Window, &mut App) + 'static,
{
    let p = pal();
    let pad_outer = 3.0_f32;
    let gap = 3.0_f32;
    let font_size = if height >= 32.0 { 13.5 } else { 13.0 };
    let widths: Vec<f32> = items
        .iter()
        .map(|lbl| (tab_text_w(lbl, font_size) + 24.0).ceil().max(52.0))
        .collect();
    let total_w: f32 =
        widths.iter().sum::<f32>() + pad_outer * 2.0 + gap * widths.len().saturating_sub(1) as f32;
    let total_h = height + pad_outer * 2.0;

    let safe_idx = active_idx.min(widths.len().saturating_sub(1));
    let mut target_x = pad_outer;
    for &w in widths.iter().take(safe_idx) {
        target_x += w + gap;
    }
    let target_w = widths.get(safe_idx).copied().unwrap_or(60.0);

    let elem_id: ElementId = id.into();
    let pill_x_id = ElementId::Name(format!("{elem_id:?}-px").into());
    let pill_w_id = ElementId::Name(format!("{elem_id:?}-pw").into());
    let cb = Arc::new(on_select);
    let hover_bg = if p.dark {
        with_alpha(hex(0xffffff), 0.07)
    } else {
        with_alpha(p.fg, 0.05)
    };
    let press_bg = if p.dark {
        with_alpha(hex(0xffffff), 0.13)
    } else {
        with_alpha(p.fg, 0.10)
    };
    let track_bg = if p.dark {
        p.surface_2
    } else {
        with_alpha(p.fg, 0.06)
    };

    let mut row = div()
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .w(px(total_w))
        .h(px(total_h))
        .p(px(pad_outer))
        .gap(px(gap))
        .rounded(px(10.))
        .bg(track_bg)
        .border_1()
        .border_color(crate::theme::hairline_border(p));

    if !items.is_empty() {
        row = row.child(
            div()
                .absolute()
                .top(px(pad_outer))
                .h(px(height))
                .child(
                    div()
                        .h_full()
                        .rounded(px(7.5))
                        .bg(p.accent)
                        .shadow_sm()
                        .with_spring(
                            pill_w_id,
                            SpringAnimation::new(spring_tactile())
                                .to(px(target_w))
                                .with_epsilon(0.1),
                            |el, w| el.w(w),
                        ),
                )
                .with_spring(
                    pill_x_id,
                    SpringAnimation::new(spring_tactile())
                        .to(px(target_x))
                        .with_epsilon(0.1),
                    |el, left| el.left(left),
                ),
        );
    }

    for (i, label) in items.into_iter().enumerate() {
        let is_act = i == active_idx;
        let w = widths[i];
        let cb_i = cb.clone();
        let tab_id = ElementId::Name(format!("{elem_id:?}-tab-{i}").into());
        row = row.child(
            div()
                .id(tab_id)
                .relative()
                .w(px(w))
                .h(px(height))
                .rounded(px(7.5))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_size(px(font_size))
                .font_semibold()
                .text_color(if is_act { p.on_accent } else { p.fg })
                .when(!is_act, |el| {
                    el.hover(move |s| s.bg(hover_bg))
                        .active(move |s| s.bg(press_bg).top(px(0.5)))
                })
                .when(is_act, |el| el.active(|s| s.opacity(0.92).top(px(0.5))))
                .on_click(move |_, window, cx| cb_i(&i, window, cx))
                .child(label),
        );
    }

    row.into_any_element()
}

/// Fill-width equal-slot segmented control with a GPU spring-gliding active
/// accent/danger pill (0% idle CPU once settled).
pub fn sliding_segmented_toned<F>(
    id: impl Into<ElementId>,
    items: Vec<(String, bool)>, // (label, enabled)
    active_idx: Option<usize>,
    danger_idx: Option<usize>,
    height: f32,
    on_select: F,
) -> AnyElement
where
    F: Fn(&usize, &mut Window, &mut App) + 'static,
{
    let p = pal();
    let n = items.len().max(1);
    let pad = if n >= 5 { 3.0_f32 } else { 4.0_f32 };
    let slot_px = if n >= 5 { 2.0_f32 } else { 4.0_f32 };
    let font_sz = if n >= 5 { 11.5_f32 } else { 12.5_f32 };
    let elem_id: ElementId = id.into();
    let pill_id = ElementId::Name(format!("{elem_id:?}-pill").into());
    let cb = Arc::new(on_select);
    let hover_bg = if p.dark {
        with_alpha(hex(0xffffff), 0.07)
    } else {
        with_alpha(p.fg, 0.05)
    };
    let press_bg = if p.dark {
        with_alpha(hex(0xffffff), 0.12)
    } else {
        with_alpha(p.fg, 0.09)
    };
    let track_bg = if p.dark {
        p.surface_2
    } else {
        with_alpha(p.fg, 0.06)
    };

    let mut inner = div()
        .relative()
        .w_full()
        .h(px(height))
        .flex()
        .flex_row()
        .items_center();

    if let Some(aidx) = active_idx
        && aidx < n
    {
        let pill_bg = if danger_idx == Some(aidx) {
            p.danger
        } else {
            p.accent
        };
        let target_frac = aidx as f32 / n as f32;
        inner = inner.child(
            div()
                .absolute()
                .top_0()
                .h(px(height))
                .w(relative(1.0 / n as f32))
                .px(px(2.))
                .with_spring(
                    pill_id,
                    SpringAnimation::new(spring_tactile())
                        .to(target_frac)
                        .with_epsilon(0.001),
                    |el, frac| el.left(relative(frac)),
                )
                .child(div().size_full().rounded(px(7.5)).bg(pill_bg).shadow_sm()),
        );
    }

    for (i, (label, enabled)) in items.into_iter().enumerate() {
        let is_act = active_idx == Some(i);
        let is_danger = danger_idx == Some(i);
        let fg = if is_act {
            if is_danger { p.on_danger } else { p.on_accent }
        } else if is_danger {
            p.danger
        } else if enabled {
            p.fg
        } else {
            p.muted
        };
        let slot_id = ElementId::Name(format!("{elem_id:?}-seg-{i}").into());
        let cb_i = cb.clone();
        inner = inner.child(
            div()
                .id(slot_id)
                .relative()
                .flex_1()
                .min_w_0()
                .h(px(height))
                .px(px(slot_px))
                .rounded(px(7.5))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(font_sz))
                .font_semibold()
                .text_color(fg)
                .when(enabled && !is_act, |el| {
                    el.cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .active(move |s| s.bg(press_bg).top(px(0.5)))
                })
                .when(enabled && is_act, |el| {
                    el.active(|s| s.opacity(0.92).top(px(0.5)))
                })
                .when(enabled, |el| {
                    el.cursor_pointer()
                        .on_click(move |_, window, cx| cb_i(&i, window, cx))
                })
                .child(div().truncate().child(label)),
        );
    }

    div()
        .id(elem_id)
        .w_full()
        .h(px(height + pad * 2.0))
        .p(px(pad))
        .rounded(px(10.))
        .bg(track_bg)
        .border_1()
        .border_color(crate::theme::hairline_border(p))
        .child(inner)
        .into_any_element()
}

/// Thin rounded GPU-interpolated progress meter (`meter`).
pub fn meter(
    id: impl Into<ElementId>,
    ratio: f32,
    height: f32,
    track: Hsla,
    fill: Hsla,
) -> AnyElement {
    let pct = ratio.clamp(0.0, 1.0);
    div()
        .w_full()
        .h(px(height))
        .rounded(px(height * 0.5))
        .bg(track)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .rounded(px(height * 0.5))
                .bg(fill)
                .with_spring(id, SpringAnimation::new(spring_meter()).to(pct), |el, v| {
                    el.w(relative(v.clamp(0.0, 1.0)))
                }),
        )
        .into_any_element()
}

/// GPU-animated scanning radar pulse shown during M2 junk/registry scan & clean.
/// Automatically stops scheduling frames as soon as unmounted.
pub fn scan_radar(accent: Hsla, track: Hsla, cleaning: bool) -> AnyElement {
    let period = if cleaning { 1200 } else { 1800 };
    div()
        .relative()
        .w(px(116.))
        .h(px(116.))
        .rounded_full()
        .bg(with_alpha(track, 0.55))
        .border_1()
        .border_color(with_alpha(accent, 0.25))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .absolute()
                .rounded_full()
                .border_2()
                .border_color(accent)
                .with_animation(
                    "wa-scan-ripple-1",
                    Animation::new(Duration::from_millis(period)).repeat(),
                    |el, t| {
                        let d = 24.0 + 90.0 * t;
                        let a = (1.0 - t) * (1.0 - t) * 0.65;
                        el.w(px(d)).h(px(d)).opacity(a)
                    },
                ),
        )
        .child(
            div()
                .absolute()
                .rounded_full()
                .border_2()
                .border_color(accent)
                .with_animation(
                    "wa-scan-ripple-2",
                    Animation::new(Duration::from_millis(period)).repeat(),
                    |el, t| {
                        let p2 = (t + 0.5).fract();
                        let d = 24.0 + 90.0 * p2;
                        let a = (1.0 - p2) * (1.0 - p2) * 0.65;
                        el.w(px(d)).h(px(d)).opacity(a)
                    },
                ),
        )
        .child(
            div()
                .w(px(30.))
                .h(px(30.))
                .rounded_full()
                .bg(accent)
                .flex()
                .items_center()
                .justify_center()
                .child(div().w(px(11.)).h(px(11.)).rounded_full().bg(hex(0xffffff))),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::adapt_icon_rgba_for_theme;

    #[core::prelude::v1::test]
    fn adapt_icon_darkens_white_monochrome_in_light_theme_only() {
        let mut white_light = vec![255u8; 24 * 4];
        adapt_icon_rgba_for_theme(&mut white_light, false);
        assert!(white_light[0] < 90 && white_light[3] == 255);

        let mut white_dark = vec![255u8; 24 * 4];
        adapt_icon_rgba_for_theme(&mut white_dark, true);
        assert_eq!(white_dark[0], 255);

        let mut colorful = Vec::with_capacity(24 * 4);
        for _ in 0..24 {
            colorful.extend_from_slice(&[240, 60, 40, 255]);
        }
        adapt_icon_rgba_for_theme(&mut colorful, false);
        assert_eq!(&colorful[0..4], &[240, 60, 40, 255]);
    }
}

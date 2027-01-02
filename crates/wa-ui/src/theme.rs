//! Exact "Prism" design tokens for WinAtelier GPUI.
//!
//! Preserves 100% visual identity with the established Prism light/dark
//! palettes while synchronizing `gpui-component`'s native `Theme` so inputs,
//! scrollbars, focus rings, and DirectWrite `Microsoft YaHei UI` match seamlessly.

use gpui_kit::component::{Theme, ThemeMode as GpuiThemeMode};
use gpui_kit::{App, BoxShadow, Hsla, Rgba, Window, point, px, rgb};

pub const UI_FONT_FAMILY: &str = "Microsoft YaHei UI";

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub bg: Hsla,
    pub surface: Hsla,
    pub surface_2: Hsla,
    pub surface_3: Hsla,
    pub border: Hsla,
    pub separator: Hsla,
    pub fg: Hsla,
    pub body: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_pressed: Hsla,
    pub on_accent: Hsla,
    pub accent_tint: Hsla,
    pub ok: Hsla,
    pub warn: Hsla,
    pub danger: Hsla,
    pub on_danger: Hsla,
}

#[inline]
pub fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

pub fn palette_dark() -> Palette {
    Palette {
        dark: true,
        bg: hex(0x141416),
        surface: hex(0x1e1e22),
        surface_2: hex(0x28282e),
        surface_3: hex(0x33333b),
        border: hex(0x33333b),
        separator: hex(0x27272e),
        fg: hex(0xf5f5f7),
        body: hex(0xd1d1d6),
        muted: hex(0x98989f),
        accent: hex(0x0a84ff),
        accent_hover: hex(0x409cff),
        accent_pressed: hex(0x0070e0),
        on_accent: hex(0xffffff),
        accent_tint: with_alpha(hex(0x0a84ff), 0.18),
        ok: hex(0x30d158),
        warn: hex(0xff9f0a),
        danger: hex(0xff453a),
        on_danger: hex(0xffffff),
    }
}

pub fn palette_light() -> Palette {
    Palette {
        dark: false,
        bg: hex(0xf2f2f7),
        surface: hex(0xffffff),
        surface_2: hex(0xe9e9ef),
        surface_3: hex(0xdcdce4),
        border: hex(0xd2d2da),
        separator: hex(0xe5e5ec),
        fg: hex(0x1d1d1f),
        body: hex(0x3a3a3c),
        muted: hex(0x636366),
        accent: hex(0x007aff),
        accent_hover: hex(0x1a88ff),
        accent_pressed: hex(0x0062cc),
        on_accent: hex(0xffffff),
        accent_tint: with_alpha(hex(0x007aff), 0.11),
        ok: hex(0x248a3d),
        warn: hex(0xc95d00),
        danger: hex(0xd70015),
        on_danger: hex(0xffffff),
    }
}

/// Crisp Apple hairline border tuned for light/dark material contrast.
#[inline]
pub fn hairline_border(p: Palette) -> Hsla {
    if p.dark {
        with_alpha(hex(0xffffff), 0.10)
    } else {
        with_alpha(hex(0x000000), 0.085)
    }
}

/// Subtle elevated glass tint for floating menus, tooltips, and dialogs.
#[inline]
pub fn floating_surface(p: Palette) -> Hsla {
    if p.dark {
        with_alpha(hex(0x232328), 0.96)
    } else {
        with_alpha(hex(0xffffff), 0.96)
    }
}

/// Structural navigation chrome material subtly deeper than primary cards so
/// content surfaces visually elevate forward above the sidebar.
#[inline]
pub fn sidebar_surface(p: Palette) -> Hsla {
    if p.dark { hex(0x18181c) } else { hex(0xf6f6fa) }
}

/// Soft 2-layer Apple elevation shadow for Tier 1 workspace cards.
pub fn card_shadows(p: Palette) -> Vec<BoxShadow> {
    if p.dark {
        vec![BoxShadow {
            color: with_alpha(hex(0x000000), 0.28),
            offset: point(px(0.), px(2.)),
            blur_radius: px(8.),
            spread_radius: px(-1.),
            inset: false,
        }]
    } else {
        vec![
            BoxShadow {
                color: with_alpha(hex(0x000000), 0.045),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
                inset: false,
            },
            BoxShadow {
                color: with_alpha(hex(0x000000), 0.05),
                offset: point(px(0.), px(4.)),
                blur_radius: px(14.),
                spread_radius: px(-2.),
                inset: false,
            },
        ]
    }
}

/// Crisp floating elevation shadow for dropdowns, context menus, and tooltips.
pub fn popover_shadows(p: Palette) -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: with_alpha(hex(0x000000), if p.dark { 0.44 } else { 0.16 }),
            offset: point(px(0.), px(12.)),
            blur_radius: px(32.),
            spread_radius: px(-4.),
            inset: false,
        },
        BoxShadow {
            color: with_alpha(hex(0x000000), if p.dark { 0.28 } else { 0.08 }),
            offset: point(px(0.), px(2.)),
            blur_radius: px(8.),
            spread_radius: px(0.),
            inset: false,
        },
    ]
}

/// Authoritative layered elevation shadow for centered modal sheets & dialogs.
pub fn modal_shadows(p: Palette) -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: with_alpha(hex(0x000000), if p.dark { 0.52 } else { 0.20 }),
            offset: point(px(0.), px(22.)),
            blur_radius: px(56.),
            spread_radius: px(-6.),
            inset: false,
        },
        BoxShadow {
            color: with_alpha(hex(0x000000), if p.dark { 0.32 } else { 0.10 }),
            offset: point(px(0.), px(6.)),
            blur_radius: px(18.),
            spread_radius: px(0.),
            inset: false,
        },
    ]
}

/// Unified high-contrast OFF track color for capsule switches (visibly distinct
/// even when nested inside `inset_card()` in Dark Theme).
#[inline]
pub fn switch_track_off(p: Palette) -> Hsla {
    if p.dark { hex(0x3a3a44) } else { hex(0xd1d1d6) }
}

/// Unified accent-tinted row hover highlight across all lists & tables.
#[inline]
pub fn row_hover_bg(p: Palette) -> Hsla {
    with_alpha(p.accent, if p.dark { 0.14 } else { 0.08 })
}

/// Immediate pointer-down press tint for list rows & selectable tiles.
#[inline]
pub fn row_press_bg(p: Palette) -> Hsla {
    with_alpha(p.accent, if p.dark { 0.22 } else { 0.14 })
}

/// Subtle neutral hover surface for icon buttons, nav items, and group headers.
#[inline]
pub fn subtle_hover_bg(p: Palette) -> Hsla {
    if p.dark {
        with_alpha(hex(0xffffff), 0.07)
    } else {
        with_alpha(hex(0x000000), 0.048)
    }
}

/// Immediate neutral press surface for icon buttons, nav items, and group headers.
#[inline]
pub fn subtle_press_bg(p: Palette) -> Hsla {
    if p.dark {
        with_alpha(hex(0xffffff), 0.12)
    } else {
        with_alpha(hex(0x000000), 0.09)
    }
}

/// Consistent dimming scrim behind centered modal dialogs.
#[inline]
pub fn modal_scrim(p: Palette) -> Hsla {
    with_alpha(hex(0x000000), if p.dark { 0.52 } else { 0.28 })
}

thread_local! {
    static CURRENT_PALETTE: std::cell::Cell<Palette> = std::cell::Cell::new(palette_light());
}

pub fn pal() -> Palette {
    CURRENT_PALETTE.with(std::cell::Cell::get)
}

pub fn set_palette(p: Palette) {
    CURRENT_PALETTE.with(|c| c.set(p));
}

#[inline]
pub fn with_alpha(mut c: Hsla, a: f32) -> Hsla {
    c.a = a.clamp(0.0, 1.0);
    c
}

#[inline]
pub fn mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let t = t.clamp(0.0, 1.0);
    let ra: Rgba = a.into();
    let rb: Rgba = b.into();
    Rgba {
        r: ra.r + (rb.r - ra.r) * t,
        g: ra.g + (rb.g - ra.g) * t,
        b: ra.b + (rb.b - ra.b) * t,
        a: ra.a + (rb.a - ra.a) * t,
    }
    .into()
}

/// Synchronize both our Prism thread-local palette and `gpui-component`'s
/// global `Theme` (so native inputs, scrollbars, and DirectWrite font family
/// align identically with Prism).
pub fn apply_theme(dark: bool, window: Option<&mut Window>, cx: &mut App) {
    let p = if dark {
        palette_dark()
    } else {
        palette_light()
    };
    set_palette(p);
    let mode = if dark {
        GpuiThemeMode::Dark
    } else {
        GpuiThemeMode::Light
    };
    Theme::change(mode, window, cx);
    Theme::update(cx, |theme| {
        theme.font_family = UI_FONT_FAMILY.into();
        theme.colors.background = p.bg;
        theme.colors.foreground = p.fg;
        theme.colors.muted = p.surface_2;
        theme.colors.muted_foreground = p.muted;
        theme.colors.secondary = p.surface;
        theme.colors.secondary_foreground = p.fg;
        theme.colors.border = p.border;
        theme.colors.input = p.border;
        theme.colors.primary = p.accent;
        theme.colors.primary_hover = p.accent_hover;
        theme.colors.primary_active = p.accent_pressed;
        theme.colors.primary_foreground = p.on_accent;
        theme.colors.accent = p.accent_tint;
        theme.colors.accent_foreground = p.accent;
        theme.colors.danger = p.danger;
        theme.colors.danger_foreground = p.on_danger;
        theme.colors.success = p.ok;
        theme.colors.warning = p.warn;
        theme.colors.list = p.surface;
        theme.colors.list_hover = p.surface_2;
        theme.colors.list_active = p.accent_tint;
        theme.colors.sidebar = p.surface;
        theme.colors.sidebar_border = p.border;
    });
}

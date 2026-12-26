//! Unified WinAtelier Prism Design-System Component Kit for GPUI.
//!
//! Mirrors `crates/wa-ui/src/widgets.rs` geometry, typography, spacing, and
//! light/dark contrast while leveraging GPUI's native DirectWrite text and
//! spring animations.

use gpui_kit::component::StyledExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::icons::{Glyph, icon, meter, switch_toggle};
use crate::theme::{floating_surface, hairline_border, hex, mix, pal, with_alpha};

pub const CTRL_H: f32 = 36.0;

pub fn card() -> Div {
    let p = pal();
    div()
        .bg(p.surface)
        .border_1()
        .border_color(hairline_border(p))
        .rounded(px(14.))
        .shadow_xs()
}

pub fn inset_card() -> Div {
    let p = pal();
    div()
        .bg(if p.dark {
            p.surface_2
        } else {
            with_alpha(p.fg, 0.035)
        })
        .border_1()
        .border_color(hairline_border(p))
        .rounded(px(10.))
}

pub fn divider() -> Div {
    div().w_full().h(px(1.)).bg(pal().separator)
}

pub fn section_title(title: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(12.))
        .font_semibold()
        .text_color(pal().muted)
        .child(title.into())
}

pub fn pill(label: impl Into<SharedString>, fg: Hsla, bg: Hsla) -> Div {
    div()
        .px(px(9.))
        .py(px(2.5))
        .rounded_full()
        .bg(bg)
        .flex_shrink_0()
        .text_size(px(12.))
        .font_semibold()
        .text_color(fg)
        .child(label.into())
}

pub fn action_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    glyph: Option<Glyph>,
    primary: bool,
    on_click: Option<impl Fn(&mut Window, &mut App) + 'static>,
) -> AnyElement {
    let p = pal();
    let enabled = on_click.is_some();
    let (bg, border, fg, hover_bg, active_bg) = if !enabled {
        (
            if p.dark { p.surface_2 } else { hex(0xe8e8ee) },
            hairline_border(p),
            p.muted,
            if p.dark { p.surface_2 } else { hex(0xe8e8ee) },
            if p.dark { p.surface_2 } else { hex(0xe8e8ee) },
        )
    } else if primary {
        (
            p.accent,
            p.accent,
            p.on_accent,
            p.accent_hover,
            p.accent_pressed,
        )
    } else {
        (
            p.surface,
            hairline_border(p),
            p.fg,
            if p.dark { p.surface_3 } else { hex(0xf5f5f8) },
            if p.dark { p.surface_2 } else { hex(0xe8e8ef) },
        )
    };

    let mut btn = div()
        .id(id)
        .h(px(32.))
        .px(px(14.))
        .rounded(px(9.))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .flex_shrink_0()
        .when(enabled, |el| {
            el.shadow_xs()
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .active(move |s| s.bg(active_bg).opacity(0.92))
        })
        .when(!enabled, |el| el.opacity(0.62));

    if let Some(g) = glyph {
        btn = btn.child(icon(g, 13.0, fg));
    }
    btn = btn.child(
        div()
            .text_size(px(13.))
            .font_semibold()
            .text_color(fg)
            .child(label.into()),
    );
    if let Some(cb) = on_click {
        btn = btn.on_click(move |_, w, cx| cb(w, cx));
    }
    btn.into_any_element()
}

pub fn danger_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    glyph: Option<Glyph>,
    on_click: Option<impl Fn(&mut Window, &mut App) + 'static>,
) -> AnyElement {
    let p = pal();
    let enabled = on_click.is_some();
    let (bg, border, fg, hover_bg, active_bg) = if !enabled {
        (
            p.surface_2,
            hairline_border(p),
            p.muted,
            p.surface_2,
            p.surface_2,
        )
    } else {
        (
            p.danger,
            p.danger,
            p.on_danger,
            mix(p.danger, hex(0xffffff), 0.10),
            mix(p.danger, hex(0x000000), 0.14),
        )
    };
    let mut btn = div()
        .id(id)
        .h(px(32.))
        .px(px(14.))
        .rounded(px(9.))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .flex_shrink_0()
        .when(enabled, |el| {
            el.shadow_xs()
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .active(move |s| s.bg(active_bg).opacity(0.92))
        })
        .when(!enabled, |el| el.opacity(0.62));
    if let Some(g) = glyph {
        btn = btn.child(icon(g, 13.0, fg));
    }
    btn = btn.child(
        div()
            .text_size(px(13.))
            .font_semibold()
            .text_color(fg)
            .child(label.into()),
    );
    if let Some(cb) = on_click {
        btn = btn.on_click(move |_, w, cx| cb(w, cx));
    }
    btn.into_any_element()
}

pub fn small_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    width: f32,
    on_click: Option<impl Fn(&mut Window, &mut App) + 'static>,
) -> AnyElement {
    let p = pal();
    let enabled = on_click.is_some();
    let bg = if enabled {
        p.surface
    } else if p.dark {
        p.surface_2
    } else {
        hex(0xe8e8ee)
    };
    let border = hairline_border(p);
    let hover_bg = if p.dark { p.surface_3 } else { hex(0xf5f5f8) };
    let active_bg = if p.dark { p.surface_2 } else { hex(0xe8e8ef) };
    let fg = if enabled { p.fg } else { p.muted };

    let mut btn = div()
        .id(id)
        .w(px(width))
        .h(px(32.))
        .rounded(px(9.))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .text_size(px(12.5))
        .font_semibold()
        .text_color(fg)
        .when(enabled, |el| {
            el.shadow_xs()
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .active(move |s| s.bg(active_bg).opacity(0.92))
        })
        .when(!enabled, |el| el.opacity(0.62))
        .child(label.into());
    if let Some(cb) = on_click {
        btn = btn.on_click(move |_, w, cx| cb(w, cx));
    }
    btn.into_any_element()
}

pub fn toolbar_button(
    id: impl Into<ElementId>,
    glyph: Glyph,
    label: impl Into<SharedString>,
    width: f32,
    on_click: Option<impl Fn(&mut Window, &mut App) + 'static>,
) -> AnyElement {
    let p = pal();
    let enabled = on_click.is_some();
    let bg = if enabled {
        p.surface
    } else if p.dark {
        p.surface_2
    } else {
        hex(0xe8e8ee)
    };
    let border = hairline_border(p);
    let hover_bg = if p.dark { p.surface_3 } else { hex(0xf5f5f8) };
    let active_bg = if p.dark { p.surface_2 } else { hex(0xe8e8ef) };
    let fg = if enabled { p.fg } else { p.muted };

    let mut btn = div()
        .id(id)
        .w(px(width))
        .h(px(CTRL_H))
        .rounded(px(9.))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .flex_shrink_0()
        .when(enabled, |el| {
            el.shadow_xs()
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .active(move |s| s.bg(active_bg).opacity(0.92))
        })
        .when(!enabled, |el| el.opacity(0.62))
        .child(icon(glyph, 14.5, fg))
        .child(
            div()
                .text_size(px(13.))
                .font_semibold()
                .text_color(fg)
                .child(label.into()),
        );
    if let Some(cb) = on_click {
        btn = btn.on_click(move |_, w, cx| cb(w, cx));
    }
    btn.into_any_element()
}

/// Crisp capsule switch paired with an explicit state label pill (System Tuning).
pub fn switch_control_with_state(
    id: impl Into<ElementId>,
    on: bool,
    state_label: impl Into<SharedString>,
    danger_when_on: bool,
    on_toggle: Option<impl Fn(&mut Window, &mut App) + 'static>,
) -> AnyElement {
    let p = pal();
    let on_color = if danger_when_on { p.danger } else { p.accent };
    let (pill_fg, pill_bg) = if on {
        (on_color, with_alpha(on_color, 0.14))
    } else {
        (p.muted, p.surface_2)
    };
    let track_off = if p.dark { p.surface_3 } else { hex(0xd1d1d6) };

    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.))
        .flex_shrink_0()
        .child(pill(state_label, pill_fg, pill_bg))
        .child(switch_toggle(id, on, on_color, track_off, on_toggle))
        .into_any_element()
}

pub fn stat_card(
    id: &'static str,
    label: &'static str,
    value: String,
    unit: &'static str,
    sub: Option<String>,
    meter_ratio: Option<f32>,
    accent: Hsla,
) -> Div {
    let p = pal();
    let mut top = div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(6.))
        .child(
            div()
                .text_size(px(12.))
                .font_semibold()
                .text_color(p.muted)
                .child(label),
        );
    if let Some(sub_text) = sub {
        top = top.child(div().text_size(px(12.)).text_color(p.muted).child(sub_text));
    }

    let mut body = card()
        .flex_1()
        .h(px(88.))
        .px(px(16.))
        .pt(px(11.))
        .pb(px(12.))
        .flex()
        .flex_col()
        .gap(px(3.))
        .child(top)
        .child(
            div()
                .flex()
                .flex_row()
                .items_end()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(26.))
                        .font_semibold()
                        .line_height(px(29.))
                        .text_color(p.fg)
                        .child(value),
                )
                .child(
                    div()
                        .pb(px(2.))
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .child(unit),
                ),
        );

    if let Some(ratio) = meter_ratio {
        body = body.child(div().pt(px(4.)).w_full().child(meter(
            id,
            ratio,
            5.0,
            p.surface_3,
            accent,
        )));
    }
    body
}

pub fn settings_card(title: &'static str, body: impl IntoElement) -> Div {
    card()
        .w_full()
        .p(px(16.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(section_title(title))
        .child(body)
}

pub fn settings_row(
    label: &'static str,
    description: &'static str,
    control: impl IntoElement,
) -> Div {
    let p = pal();
    div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_semibold()
                        .text_color(p.fg)
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(p.body)
                        .child(description),
                ),
        )
        .child(control)
}

/// Build a crisp wrapped tooltip view for hover explanations on badges,
/// disabled controls, or CPU core topology tiles.
pub fn tooltip_view(
    title: impl Into<SharedString>,
    body: impl Into<SharedString>,
    cx: &mut App,
) -> AnyView {
    let title = title.into();
    let body = body.into();
    cx.new(move |_| HelpTooltipView { title, body }).into()
}

/// Interactive `?` help badge that displays a floating tooltip card on hover
/// (uses GPUI's native tooltip layer — never jumps scroll or clips under buttons).
pub fn help_badge(id: impl Into<ElementId>, title: &'static str, body: &'static str) -> AnyElement {
    let p = pal();
    div()
        .id(id)
        .w(px(18.))
        .h(px(18.))
        .rounded_full()
        .bg(p.surface_2)
        .border_1()
        .border_color(p.border)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_size(px(11.5))
        .font_semibold()
        .text_color(p.muted)
        .hover(move |s| s.bg(p.accent_tint).text_color(p.accent))
        .tooltip(move |_window, cx| tooltip_view(title, body, cx))
        .child("?")
        .into_any_element()
}

struct HelpTooltipView {
    title: SharedString,
    body: SharedString,
}

impl Render for HelpTooltipView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = pal();
        div()
            .w(px(300.))
            .p(px(12.))
            .rounded(px(12.))
            .bg(floating_surface(p))
            .border_1()
            .border_color(hairline_border(p))
            .shadow_lg()
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(
                div()
                    .w_full()
                    .whitespace_normal()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .font_semibold()
                    .text_color(p.fg)
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .w_full()
                    .whitespace_normal()
                    .text_size(px(12.5))
                    .line_height(px(19.))
                    .text_color(p.body)
                    .child(self.body.clone()),
            )
    }
}

//! WinAtelier Stage 0 — official GPUI 0.3 window.
//!
//! This is a measurement spike, not the final UI. It exists to check the
//! performance red lines and Chinese text rendering on the baseline machine.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::time::Instant;

use gpui::{
    App, Bounds, Context, SharedString, TitlebarOptions, Window, WindowBounds, WindowOptions, div,
    prelude::*, px, rgb, size,
};
use gpui_platform::application;

struct WinAtelierStageZero {
    started: Instant,
    ready_file_written: bool,
}

impl Render for WinAtelierStageZero {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        if !self.ready_file_written {
            self.ready_file_written = true;
            if let Ok(path) = std::env::var("WINATELIER_STAGE0_READY_FILE") {
                let ms = self.started.elapsed().as_secs_f64() * 1000.0;
                let _ = std::fs::write(path, format!("{ms:.1}\n"));
            }
        }

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(0x0b1220))
            .text_color(rgb(0xe6edf3))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(rgb(0x1f2a3a))
                    .px_6()
                    .py_3()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xl()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child("WinAtelier"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(0x8b9bb4))
                                    .child("Windows 工坊 · Stage 0 · 官方 GPUI 0.3"),
                            ),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(0x8b9bb4))
                            .child("低开销 · 现代 UI · 解耦"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_6()
                    .px_6()
                    .py_4()
                    .flex_1()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child("GPUI 0.3 基础验证窗口"),
                    )
                    .child(
                        div()
                            .text_lg()
                            .text_color(rgb(0xc9d1d9))
                            .child("如果这行中文显示正常，中文渲染基线通过。"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(card("空闲 CPU", "< 0.1%"))
                            .child(card("工作集", "≤ 50 MB"))
                            .child(card("冷启动", "≤ 1 秒"))
                            .child(card("退出残留", "0")),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(0x8b9bb4))
                            .child("Stage 0 空窗口 —— 不是最终界面。"),
                    ),
            )
    }
}

fn card(label: &'static str, value: &'static str) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .w(px(165.))
        .p_4()
        .rounded_lg()
        .bg(rgb(0x111c2e))
        .border_1()
        .border_color(rgb(0x22334d))
        .child(
            div()
                .text_sm()
                .text_color(rgb(0x8b9bb4))
                .child(label),
        )
        .child(div().text_xl().font_weight(gpui::FontWeight::BOLD).child(value))
}

fn main() {
    let started = Instant::now();

    application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(980.), px(600.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some(SharedString::from("WinAtelier · Stage 0")),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |_window, cx| {
                cx.new(|_| WinAtelierStageZero {
                    started,
                    ready_file_written: false,
                })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

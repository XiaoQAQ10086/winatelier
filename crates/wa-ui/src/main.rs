//! WinAtelier Stage 0 — iced 0.14 (tiny-skia lean renderer) window.
//!
//! This is a measurement spike, not the final UI. It exists to check the
//! performance red lines and Chinese text rendering on the baseline machine.
//! UI stack switched from GPUI to iced by owner decision (2026-12-17).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use iced::widget::{column, container, row, rule, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Theme};

#[derive(Default)]
struct WinAtelierStageZero;

#[derive(Debug, Clone)]
enum Message {}

const BG: Color = Color::from_rgb(0.043, 0.071, 0.125); // #0b1220
const PANEL: Color = Color::from_rgb(0.067, 0.110, 0.180); // #111c2e
const BORDER: Color = Color::from_rgb(0.133, 0.200, 0.302); // #22334d
const MUTED: Color = Color::from_rgb(0.545, 0.608, 0.706); // #8b9bb4
const FG: Color = Color::from_rgb(0.902, 0.929, 0.953); // #e6edf3

fn card_style() -> container::Style {
    container::Style {
        background: Some(Background::Color(PANEL)),
        border: Border {
            color: BORDER,
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

fn card(label: &'static str, value: &'static str) -> Element<'static, Message> {
    container(
        column![
            text(label).size(14).color(MUTED),
            text(value).size(24).color(FG),
        ]
        .spacing(6),
    )
    .padding(Padding::from(16))
    .width(Length::Fixed(170.0))
    .style(|_| card_style())
    .into()
}

impl WinAtelierStageZero {
    fn update(&mut self, _message: Message) {}

    fn view(&self) -> Element<'_, Message> {
        let top = row![
            column![
                text("WinAtelier").size(30).color(FG),
                text("Windows 工坊 · Stage 0 · 官方 iced 0.14")
                    .size(13)
                    .color(MUTED),
            ]
            .spacing(2)
            .width(Length::Fill),
            text("低开销 · 现代 UI · 解耦").size(13).color(MUTED),
        ]
        .align_y(Alignment::Center);

        let header = container(top)
            .padding(Padding::from([18, 24]))
            .width(Length::Fill);

        let body = column![
            text("iced 0.14 基础验证窗口").size(30).color(FG),
            text("如果这行中文显示正常，中文渲染基线通过。")
                .size(18)
                .color(Color::from_rgb(0.788, 0.820, 0.851)),
            row![
                card("空闲 CPU", "< 0.1%"),
                card("工作集", "≤ 50 MB"),
                card("冷启动", "≤ 1 秒"),
                card("退出残留", "0"),
            ]
            .width(Length::Fill)
            .spacing(10),
            text("Stage 0 空窗口 —— 不是最终界面。")
                .size(12)
                .color(MUTED),
        ]
        .spacing(20)
        .padding(24)
        .width(Length::Fill);

        container(
            column![
                header,
                rule::horizontal(1),
                container(body).height(Length::Fill),
            ]
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(BG)),
            ..Default::default()
        })
        .into()
    }
}

fn main() -> iced::Result {
    iced::application(
        WinAtelierStageZero::default,
        WinAtelierStageZero::update,
        WinAtelierStageZero::view,
    )
    .title("WinAtelier · Stage 0")
    .theme(Theme::Dark)
    .window_size((980.0, 600.0))
    .exit_on_close_request(true)
    .run()
}

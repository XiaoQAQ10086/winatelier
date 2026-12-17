#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use iced::widget::text;
use iced::{Element, Theme};

#[derive(Default)]
struct Baseline;

#[derive(Debug, Clone)]
enum Message {}

impl Baseline {
    fn update(&mut self, _message: Message) {}

    fn view(&self) -> Element<'_, Message> {
        text("WinAtelier iced baseline 中文测试").into()
    }
}

fn main() -> iced::Result {
    iced::application(Baseline::default, Baseline::update, Baseline::view)
        .title("WinAtelier iced baseline")
        .theme(Theme::Dark)
        .window_size((980.0, 600.0))
        .run()
}

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

slint::slint! {
    #[edition = "1.19"]
    export component AppWindow inherits Window {
        width: 980px;
        height: 600px;
        background: #101820;
        Text {
            text: "WinAtelier slint baseline 中文测试";
            color: white;
            font-size: 20px;
            x: 24px;
            y: 24px;
        }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let app = AppWindow::new()?;
    app.run()
}

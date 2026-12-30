//! Every material, and what floats inside the window and on the desktop:
//! `cargo run --release --example floating`
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "app.rs"]
mod app;

use synex_ui::prelude::*;

fn main() -> Result<(), synex_ui::Error> {
    let mut demo = app::Demo::default();
    App::new("材质与悬浮")
        .size(1080.0, 700.0)
        .min_size(900.0, 620.0)
        .frameless()
        .background(app::wallpaper())
        .setup(|ui| ui.set_locale(Locale::CHINESE))
        .run(move |ui| demo.show(ui))
}

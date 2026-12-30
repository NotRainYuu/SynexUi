//! A menu with Anti NSFW and Anti Nuke: `cargo run --release --example guard`
//! The rules are real, the server they protect here is a simulated one.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "app.rs"]
mod app;

use synex_ui::prelude::*;

fn main() -> Result<(), synex_ui::Error> {
    let mut menu = app::Menu::default();
    App::new("守卫")
        .icon(app::badge(true))
        .size(1120.0, 800.0)
        .min_size(860.0, 600.0)
        .frameless()
        .background(app::wallpaper())
        .setup(|ui| ui.set_locale(Locale::CHINESE))
        .run(move |ui| menu.show(ui))
}

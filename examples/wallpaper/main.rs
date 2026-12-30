//! Wallpapers that move: videos, animated GIFs, pictures the program paints itself and shaders.
//! `cargo run --release --example wallpaper`, or with a file of yours at the end.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "app.rs"]
mod app;

use synex_ui::prelude::*;

fn main() -> Result<(), synex_ui::Error> {
    let mut demo = app::Demo::new(std::env::args_os().nth(1).map(Into::into));
    App::new("动态背景")
        .size(1180.0, 780.0)
        .min_size(760.0, 560.0)
        .frameless()
        .background(demo.wall.clone())
        .setup(|ui| ui.set_locale(Locale::CHINESE))
        .run(move |ui| demo.show(ui))
}

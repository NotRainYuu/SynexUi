//! A music player whose wallpaper follows the song: `cargo run --release --example music`
//! It shows the interface only, there is no sound.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "app.rs"]
mod app;

use synex_ui::prelude::*;

fn main() -> Result<(), synex_ui::Error> {
    let mut player = app::Player::default();
    App::new("听见")
        .size(1200.0, 800.0)
        .min_size(860.0, 720.0)
        .frameless()
        .background(app::SONGS[0].wallpaper())
        .setup(|ui| {
            ui.set_locale(Locale::CHINESE);
            // The accent colour comes from the wallpaper, so it changes with every song.
            ui.set_accent(None);
        })
        .run(move |ui| player.show(ui))
}

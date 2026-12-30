//! All endings and particles of the opening, to combine and replay: `cargo run --release --example intro`
//!
//! `cargo run --release --example intro -- 2 3` starts with the second ending and the third particles.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "app.rs"]
mod app;

use synex_ui::prelude::*;

fn main() -> Result<(), synex_ui::Error> {
    let mut studio = app::Studio::default();
    let mut numbers = std::env::args().skip(1).filter_map(|a| a.parse::<usize>().ok());
    if let Some(n) = numbers.next() {
        studio.ending = Some(n.saturating_sub(1).min(app::endings().len() - 1));
    }
    if let Some(n) = numbers.next() {
        studio.particles = Some(n.saturating_sub(1).min(app::particles().len() - 1));
    }
    App::new("启动动画")
        .size(1120.0, 780.0)
        .min_size(900.0, 620.0)
        .frameless()
        .background(app::wallpaper())
        .setup(|ui| ui.set_locale(Locale::CHINESE))
        // An app without choices writes `.intro("Claude")` and is done.
        .intro(studio.intro())
        .run(move |ui| studio.show(ui))
}

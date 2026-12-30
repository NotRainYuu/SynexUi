//! Everything the library can do, in one window: `cargo run --release --example gallery`
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "app.rs"]
mod app;

use synex_ui::prelude::*;

fn main() -> Result<(), synex_ui::Error> {
    let mut gallery = app::Gallery::default();
    App::new("SynexUI 液态玻璃")
        .size(1280.0, 840.0)
        .min_size(520.0, 420.0)
        .frameless()
        .background(gallery.wall.clone())
        .run(move |ui| gallery.show(ui))
}

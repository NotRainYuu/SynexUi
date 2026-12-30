//! The smallest useful app: `cargo run --example hello`
use synex_ui::prelude::*;

fn main() -> Result<(), synex_ui::Error> {
    let mut count = 0;
    App::new("Hello, glass")
        .size(720.0, 480.0)
        .background(Background::file("assets/wallpapers/dusk-lake.jpg").parallax(10.0))
        .run(move |ui| {
            ui.centered(|ui| {
                Panel::new().width(340.0).appear(0.1).show(ui, |ui| {
                    ui.heading("液态玻璃 Liquid glass");
                    ui.secondary("Move the pointer around: the light follows it.");
                    ui.label(format!("Clicked {count} times"));
                    if ui.primary_button("Click me").clicked() {
                        count += 1;
                    }
                });
            });
        })
}

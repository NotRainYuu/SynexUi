//! Time per frame of a busy, fully animated screen, without a window.
//! Run it with `cargo run --release --example bench`.
use std::time::Instant;
use synex_ui::{prelude::*, testing::Harness};

fn main() {
    let (w, h) = (1920.0, 1080.0);
    let mut t = Harness::new(w, h);
    t.background(Background::scene(Scene::Mesh));
    let mut ui = |ui: &mut Ui| {
        Container::new(Style::row().fill().padding(40.0).gap(24.0).align(Align::Stretch)).show(ui, |ui| {
            for c in 0..3 {
                ui.push_id(c, |ui| {
                    Panel::new().grow(1.0).show(ui, |ui| {
                        ui.heading(format!("Column {c}"));
                        for i in 0..9 {
                            ui.push_id(i, |ui| {
                                Panel::card().horizontal().show(ui, |ui| {
                                    ui.label(format!("Card {i}"));
                                    ui.spacer();
                                    ui.button("Cancel");
                                    ui.primary_button("OK");
                                })
                            });
                        }
                    })
                });
            }
        });
    };
    t.settle(&mut ui);
    t.snapshot();
    let n = 240;
    let start = Instant::now();
    for _ in 0..n {
        t.step(1.0 / 60.0, &mut ui);
    }
    let cpu = start.elapsed().as_secs_f64() * 1000.0 / n as f64;
    let start = Instant::now();
    for _ in 0..60 {
        t.step(1.0 / 60.0, &mut ui);
        t.draw();
    }
    let all = start.elapsed().as_secs_f64() * 1000.0 / 60.0;
    println!("{w}x{h}, 84 glass surfaces in 3 layers");
    println!("build + layout + paint: {cpu:.2} ms");
    println!("whole frame including the GPU: {all:.2} ms");
}

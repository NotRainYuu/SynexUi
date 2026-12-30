//! Surfaces of other materials than liquid glass.

use synex_ui::{prelude::*, testing::Harness};

const DT: f32 = 1.0 / 60.0;

fn harness(m: Option<Material>) -> Harness {
    let mut t = Harness::new(520.0, 640.0);
    t.background(Background::file(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/wallpapers/petals.jpg")));
    if let Some(m) = m {
        t.ui.set_material(m);
    }
    t
}

fn all() -> Vec<(&'static str, Material)> {
    vec![
        ("liquid", Material::LIQUID),
        ("frosted", Material::FROSTED),
        ("clear", Material::CLEAR),
        ("clean", Material::CLEAN),
        ("black", Material::BLACK),
        ("white", Material::WHITE),
        ("tinted", Material::tinted(Color::hex(0x7C3AED))),
        ("solid dark", Color::hex(0x16181D).into()),
        ("solid light", Color::hex(0xF3F4F6).into()),
        ("solid bright", Color::hex(0xF59E0B).into()),
        ("translucent", Color::hex(0x10131A).with_alpha(0.6).into()),
        ("gradient", Material::gradient(Color::hex(0x312E81), Color::hex(0x831843), 1.0)),
        ("own glass", Glass::CLEAR.tint(Color::black(0.4)).blur(6.0).into()),
    ]
}

#[derive(Default)]
struct State {
    on: bool,
    text: String,
    at: usize,
    v: f32,
    dialog: bool,
}

fn page(ui: &mut Ui, s: &mut State) {
    ui.panel(|ui| {
        ui.title("Title");
        ui.secondary("Quiet words");
        ui.row(|ui| {
            s.dialog |= ui.button("Open").clicked();
            ui.primary_button("Main");
            ui.switch("On", &mut s.on);
            ui.checkbox("Check", &mut s.on);
        });
        ui.slider("Value", &mut s.v, 0.0..=1.0);
        ui.text_field("Name", &mut s.text);
        Segmented::new(["One", "Two"]).show(ui, &mut s.at);
        ui.tabs(["One", "Two"], &mut s.at);
        ui.card(|ui| ui.label("A card"));
    });
    ui.button("Alone");
}

fn differ(a: &Image, b: &Image, r: Rect) -> usize {
    let (w, h) = (a.width() as usize, a.height() as usize);
    assert_eq!((w, h), (b.width() as usize, b.height() as usize));
    let at = |i: &Image, x: usize, y: usize| <[u8; 4]>::try_from(&i.pixels()[(y * w + x) * 4..][..4]).unwrap();
    let xs = r.x.max(0.0) as usize..(r.right() as usize).min(w);
    (r.y.max(0.0) as usize..(r.bottom() as usize).min(h)).flat_map(|y| xs.clone().map(move |x| (x, y))).filter(|(x, y)| at(a, *x, *y) != at(b, *x, *y)).count()
}
fn window() -> Rect {
    rect(0.0, 0.0, 520.0, 640.0)
}

#[test]
fn liquid_glass_is_what_there_was_before() {
    let shot = |m| {
        let (mut t, mut s) = (harness(m), State { v: 0.4, ..Default::default() });
        t.run(40.0 * DT, &mut |ui| page(ui, &mut s));
        t.snapshot()
    };
    assert_eq!(differ(&shot(None), &shot(Some(Material::LIQUID)), window()), 0);
}

#[test]
fn every_material_looks_different_and_can_be_read() {
    let shots: Vec<_> = all()
        .into_iter()
        .map(|(name, m)| {
            let (mut t, mut s) = (harness(Some(m)), State { v: 0.4, ..Default::default() });
            t.run(30.0 * DT, &mut |ui| page(ui, &mut s));
            (name, t.snapshot(), t.find("Alone"), t.ui.theme().clone())
        })
        .collect();
    for (i, (a, x, r, theme)) in shots.iter().enumerate() {
        for (b, y, ..) in &shots[i + 1..] {
            assert!(differ(x, y, window()) > 20_000, "{a} looks like {b}");
        }
        // The brightest and the darkest pixel of a button that stands alone on the wallpaper:
        // its words and what is around them.
        let light = |(x, y): (usize, usize), i: &Image| {
            let p = &i.pixels()[(y * i.width() as usize + x) * 4..][..3];
            rgb(p[0], p[1], p[2])
        };
        let ink = theme.text;
        let inner = r.expand2(-14.0, -8.0);
        let (mut best, mut worst) = (0.0f32, 21.0f32);
        for y in inner.y as usize..inner.bottom() as usize {
            for q in inner.x as usize..inner.right() as usize {
                let c = ink.contrast(light((q, y), x));
                (best, worst) = (best.max(c), worst.min(c));
            }
        }
        assert!(worst < 1.6, "{a}: the words are not there");
        assert!(best > 3.5, "{a}: {best}");
    }
}

#[test]
fn one_widget_can_be_of_another_material() {
    let shot = |m: Option<Material>| {
        let mut t = harness(None);
        t.run(30.0 * DT, &mut |ui| {
            ui.row(|ui| {
                ui.button("Left");
                let b = Button::new("Middle");
                if let Some(m) = m { b.material(m) } else { b }.show(ui);
                ui.button("Right");
            });
        });
        (t.snapshot(), ["Left", "Middle", "Right"].map(|n| t.find(n)))
    };
    let (plain, at) = shot(None);
    for (name, m) in all().into_iter().skip(1) {
        let (other, same) = shot(Some(m));
        assert_eq!(at, same, "{name}: the size does not depend on the material");
        assert!(differ(&plain, &other, at[1]) > 500, "{name}");
        // Not even through its shadow, a little away from it.
        for r in [at[0].expand2(-12.0, 0.0), at[2].expand2(-12.0, 0.0)] {
            assert_eq!(differ(&plain, &other, r.expand2(-12.0, -2.0)), 0, "{name}");
        }
    }
}

#[test]
fn a_solid_button_has_its_colour_wherever_it_is() {
    let c = Color::hex(0x2A2E37);
    for panel in [false, true] {
        let mut t = harness(None);
        t.run(30.0 * DT, &mut |ui| {
            let b = |ui: &mut Ui| Button::new("Plain").material(c).show(ui);
            if panel { ui.panel(b) } else { b(ui) };
        });
        let r = t.find("Plain");
        let i = t.snapshot();
        let at = (r.y as usize + 6) * i.width() as usize + r.center().x as usize;
        let p = &i.pixels()[at * 4..][..3];
        let got = rgb(p[0], p[1], p[2]);
        assert!([got.r - c.r, got.g - c.g, got.b - c.b].iter().all(|d| d.abs() < 0.03), "{got:?}");
    }
}

#[test]
fn what_opens_inside_is_of_the_same_material() {
    let mut t = harness(None);
    let mut open = true;
    let mut seen = Vec::new();
    t.run(40.0 * DT, &mut |ui| {
        Panel::new().material(Material::BLACK).show(ui, |ui| {
            seen.push(ui.material());
            Dialog::new("Sure?").show(ui, &mut open, |ui| {
                assert!(ui.theme().is_dark());
                ui.with_material(Material::WHITE, |ui| {
                    assert!(!ui.theme().is_dark());
                    ui.button("Yes")
                });
                assert_eq!(ui.material(), Material::BLACK);
            });
        });
        seen.push(ui.material());
    });
    assert_eq!(seen[..2], [Material::BLACK, Material::LIQUID]);
}

#[test]
fn a_change_fades_and_ends_where_it_should() {
    let (mut t, mut s) = (harness(None), State { v: 0.4, ..Default::default() });
    t.ui.set_scheme(Scheme::Dark);
    t.run(40.0 * DT, &mut |ui| page(ui, &mut s));
    let before = t.snapshot();
    t.ui.set_material(Color::hex(0x16181D));
    t.step(DT, &mut |ui| page(ui, &mut s));
    t.step(DT, &mut |ui| page(ui, &mut s));
    let first = t.snapshot();
    t.settle(&mut |ui| page(ui, &mut s));
    let after = t.snapshot();
    let far = |a: &Image, b: &Image| a.pixels().iter().zip(b.pixels()).map(|(a, b)| a.abs_diff(*b) as u64).sum::<u64>();
    assert!(far(&before, &first) * 3 < far(&before, &after), "not all at once");

    let (mut u, mut s) = (harness(Some(Color::hex(0x16181D).into())), State { v: 0.4, ..Default::default() });
    u.ui.set_scheme(Scheme::Dark);
    u.run(40.0 * DT, &mut |ui| page(ui, &mut s));
    assert_eq!(differ(&u.snapshot(), &after, window()), 0);
}

#[test]
fn colours_decide_between_light_and_dark_text() {
    let mut t = harness(None);
    t.ui.set_scheme(Scheme::Light);
    let mut dark = |m: Material| {
        t.ui.set_material(m);
        t.run(60.0 * DT, &mut |ui| {
            ui.button("A");
        });
        t.ui.theme().is_dark()
    };
    assert!(!dark(Material::FROSTED));
    assert!(dark(Material::BLACK));
    assert!(!dark(Material::LIQUID), "and back to what it was");
    assert!(dark(Color::hex(0x101418).into()));
    assert!(!dark(Color::hex(0xFFE08A).into()));
}

#[test]
fn a_changed_theme_stays_inside() {
    let mut t = harness(None);
    t.run(3.0 * DT, &mut |ui| {
        let (height, accent) = (ui.theme().control_height, ui.theme().accent);
        ui.with_theme(
            |t| t.control_height = 50.0,
            |ui| {
                assert_eq!(ui.theme().control_height, 50.0);
                // It also holds for other materials in there.
                ui.with_material(Material::BLACK, |ui| assert_eq!(ui.theme().control_height, 50.0));
                ui.with_accent(Color::hex(0xFF0000), |ui| {
                    assert_eq!((ui.theme().accent, ui.theme().control_height), (Color::hex(0xFF0000), 50.0));
                    ui.button("Tall");
                });
                assert_eq!(ui.theme().accent, accent);
            },
        );
        assert_eq!((ui.theme().control_height, ui.theme().accent), (height, accent));
        ui.button("Normal");
    });
    assert_eq!(t.find("Tall").h, 50.0);
    assert_eq!(t.find("Normal").h, 36.0);
}

#[test]
fn a_theme_can_be_scaled() {
    let mut t = harness(None);
    t.run(3.0 * DT, &mut |ui| {
        ui.with_theme(|t| *t = t.clone().scaled(0.75), |ui| ui.button("Small"));
        ui.button("Normal");
    });
    let (a, b) = (t.find("Small"), t.find("Normal"));
    assert_eq!((a.h, b.h), (27.0, 36.0));
    let odd = Theme::dark(Theme::DEFAULT_ACCENT).scaled(f32::NAN);
    assert_eq!(odd, Theme::dark(Theme::DEFAULT_ACCENT));
}
fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::hex((r as u32) << 16 | (g as u32) << 8 | b as u32)
}

#[test]
fn icons_stay_above_glass_that_is_drawn_flat() {
    let shot = |q: Quality, icon: Icon| {
        let mut t = harness(None);
        let mut on = true;
        let mut ui = |ui: &mut Ui| {
            ui.set_quality(q);
            // Two levels of glass, so that the lit toggle is the third.
            ui.card(|ui| ToggleGroup::new().show(ui, |bar| _ = bar.toggle(icon, "Lit", &mut on)));
        };
        t.settle(&mut ui);
        (t.find("Lit"), t.snapshot())
    };
    for q in [Quality::High, Quality::Balanced] {
        let ((r, a), (_, b)) = (shot(q, icons::STAR), shot(q, icons::MIC));
        let n = differ(&a, &b, r);
        assert!(n > 60, "{q:?}: only {n} pixels of the icon can be seen");
    }
}

/// How well the darkest and the brightest pixel in a rectangle can be told apart, 1..=21.
fn contrast(i: &Image, r: Rect) -> f32 {
    let w = i.width() as usize;
    let light = |x: usize, y: usize| {
        let p = &i.pixels()[(y * w + x) * 4..][..3];
        rgb(p[0], p[1], p[2]).luminance()
    };
    let all = (r.y as usize..r.bottom() as usize).flat_map(|y| (r.x as usize..r.right() as usize).map(move |x| light(x, y)));
    let (lo, hi) = all.fold((1.0f32, 0.0f32), |(a, b), v| (a.min(v), b.max(v)));
    (hi + 0.05) / (lo + 0.05)
}

#[test]
fn the_title_can_be_read_on_any_material() {
    for (wall, scheme) in [(0xFFFFFF, Scheme::Dark), (0x000000, Scheme::Light)] {
        for (name, m) in all() {
            let mut t = Harness::new(520.0, 200.0);
            t.background(Background::color(Color::hex(wall)));
            t.window.frameless = true;
            t.ui.set_scheme(scheme);
            t.ui.set_material(m);
            t.run(60.0 * DT, &mut |ui: &mut Ui| _ = TitleBar::new("Name of the program").show(ui));
            let c = contrast(&t.snapshot(), t.find("Name of the program"));
            assert!(c > 4.0, "{name} on {wall:06x}: {c}");
        }
    }
}

#[test]
fn menus_of_an_own_glass_have_its_colour() {
    let of = |g: Glass| {
        let mut t = harness(Some(g.into()));
        t.run(2.0 * DT, &mut |ui| _ = ui.button("A"));
        t.ui.theme().glass_overlay
    };
    let red = Color::hex(0xAA2030);
    let solid = of(Glass::solid(red.with_alpha(0.4)));
    assert_eq!(solid.tint.a, 0.0);
    assert_eq!(solid.body, Body::Fill(red.with_alpha(0.93).into()), "it hides what is below");
    let plain = harness(None);
    let usual = plain.ui.theme().glass_overlay.tint;
    let clear = of(Glass::CLEAR).tint;
    assert!((clear.a - usual.a).abs() < 0.12, "a clear one is as thick as others: {clear:?} {usual:?}");
    assert_eq!(of(Glass::CLEAR.tint(red.with_alpha(0.7))).tint, red.with_alpha(0.7));
}

/// A button of clear glass on a white panel has white behind it, not the dark wallpaper.
#[test]
fn materials_on_other_materials_can_be_read() {
    let on = [Material::BLACK, Material::WHITE, Material::solid(Color::WHITE), Material::solid(Color::BLACK)];
    let mut worst = (99.0, String::new());
    for (name, m) in all() {
        for below in on {
            let mut t = harness(Some(below));
            let mut ui = |ui: &mut Ui| {
                ui.centered(|ui| Panel::new().width(260.0).show(ui, |ui| Button::new("Open the door").material(m).show(ui)));
            };
            t.run(1.0, &mut ui);
            let c = contrast(&t.snapshot(), t.find("Open the door"));
            if c < worst.0 {
                worst = (c, format!("{name} on {below:?}"));
            }
        }
    }
    assert!(worst.0 > 3.0, "{worst:?}");
}

#[test]
fn a_material_chosen_at_the_start_is_there_at_once() {
    let mut t = harness(Some(Material::BLACK));
    let accent = Color::hex(0xF97316);
    t.ui.set_accent(Some(accent));
    let mut looks = Vec::new();
    t.run(20.0 * DT, &mut |ui| {
        ui.button("A");
        looks.push((ui.theme().accent, ui.theme().glass_panel));
    });
    assert!(looks.iter().all(|l| *l == looks[0] && (l.0.r - accent.r).abs() < 0.2), "{looks:?}");
}

#[test]
fn a_choice_from_inside_of_another_material_counts() {
    let mut t = harness(None);
    let chosen = Material::solid(Color::hex(0x204060));
    let show = |t: &mut Harness, pick: Option<Material>| {
        t.step(DT, &mut |ui: &mut Ui| {
            ui.with_material(Material::BLACK, |ui| {
                ui.with_material(Material::CLEAN, |ui| {
                    if let Some(m) = pick {
                        ui.set_material(m);
                    }
                    assert_eq!(ui.material(), Material::CLEAN);
                    ui.button("A");
                });
                assert_eq!(ui.material(), Material::BLACK);
            });
        });
        t.ui.material()
    };
    assert_eq!(show(&mut t, None), Material::LIQUID);
    assert_eq!(show(&mut t, Some(chosen)), chosen);
    assert_eq!(show(&mut t, Some(Material::BLACK)), Material::BLACK, "also the one it was called in");
    assert_eq!(show(&mut t, None), Material::BLACK);
}

#[test]
fn an_own_accent_is_stronger_than_the_theme_around_it() {
    let mut t = harness(None);
    let (red, green, blue) = (Color::hex(0xFF0000), Color::hex(0x00AA00), Color::hex(0x0000FF));
    t.ui.customize_theme(move |t| t.accent = green);
    t.run(3.0 * DT, &mut |ui| {
        assert_eq!(ui.theme().accent, green);
        ui.with_accent(red, |ui| assert_eq!(ui.theme().accent, red));
        ui.with_theme(
            move |t| (t.accent, t.radius_lg) = (blue, 3.0),
            |ui| {
                assert_eq!(ui.theme().accent, blue);
                ui.with_accent(red, |ui| {
                    assert_eq!((ui.theme().accent, ui.theme().radius_lg), (red, 3.0));
                    // Also in another material, and until something further inside changes it.
                    ui.with_material(Material::BLACK, |ui| assert_eq!(ui.theme().radius_lg, 3.0));
                    ui.with_theme(move |t| t.accent = green, |ui| assert_eq!(ui.theme().accent, green));
                });
                assert_eq!(ui.theme().accent, blue);
            },
        );
    });
}

#[test]
fn materials_change_without_a_jump() {
    // Cards and controls right on the wallpaper, and another choice in the middle of the way.
    let ways: [&[Material]; 5] = [
        &[Material::LIQUID, Material::BLACK],
        &[Material::BLACK, Material::LIQUID],
        &[Material::LIQUID, Material::solid(Color::hex(0xF3F4F6)), Material::BLACK],
        &[Material::WHITE, Material::FROSTED, Material::solid(Color::hex(0x16181D))],
        &[Material::LIQUID, Material::BLACK, Material::LIQUID],
    ];
    for (n, way) in ways.iter().enumerate() {
        let mut t = harness(Some(way[0]));
        let mut ui = |ui: &mut Ui| {
            ui.button("Alone");
            ui.card(|ui| ui.space(60.0));
        };
        t.run(60.0 * DT, &mut ui);
        let r = t.find("Alone");
        let mean = |i: &Image| {
            let w = i.width() as usize;
            let at = |x: usize, y: usize| i.pixels()[(y * w + x) * 4..][..3].iter().map(|v| *v as f32).sum::<f32>() / 3.0;
            // Beside of the words, and a card.
            let of = |x: f32, y: f32| (0..36).map(|k| at(x as usize + k % 6, y as usize + k / 6)).sum::<f32>() / 36.0;
            [of(r.x + 7.0, r.center().y), of(260.0, r.bottom() + 45.0)]
        };
        let mut last = mean(&t.snapshot());
        let mut step = |t: &mut Harness, name: &str| {
            t.step(DT, &mut ui);
            let now = mean(&t.snapshot());
            for k in 0..2 {
                assert!((now[k] - last[k]).abs() < 26.0, "{n} {name} {k}: from {} to {}", last[k], now[k]);
            }
            last = now;
        };
        for (i, m) in way.iter().enumerate().skip(1) {
            t.ui.set_material(*m);
            let frames = if i + 1 < way.len() { 9 } else { 60 };
            (0..frames).for_each(|f| step(&mut t, &format!("material {i} frame {f}")));
        }
    }
}

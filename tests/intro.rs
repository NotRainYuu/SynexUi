//! The opening: it keeps the input to itself, can be skipped, and leaves nothing behind.

use synex_ui::prelude::*;
use synex_ui::testing::Harness;

const DT: f32 = 1.0 / 60.0;

struct App {
    clicks: usize,
    hovered: bool,
    text: String,
}

fn app() -> (Harness, App) {
    let mut t = Harness::new(640.0, 420.0);
    t.background(Background::color(Color::hex(0x35506B)));
    (t, App { clicks: 0, hovered: false, text: String::new() })
}

impl App {
    fn ui(&mut self, ui: &mut Ui) {
        ui.centered(|ui| {
            Panel::new().width(300.0).show(ui, |ui| {
                let r = ui.button("Count");
                self.clicks += r.clicked() as usize;
                self.hovered = r.hovered();
                TextField::new().label("Name").show(ui, &mut self.text);
            });
        });
    }
}

/// Like `Harness::click`, which would wait until the opening is over.
fn tap(t: &mut Harness, label: &str, build: &mut dyn FnMut(&mut Ui)) {
    t.move_to(t.find(label).center());
    t.step(DT, build);
    t.press();
    t.step(DT, build);
    t.release();
    t.step(DT, build);
}

/// Seconds until the opening is over.
fn play_out(t: &mut Harness, a: &mut App) -> f32 {
    let mut secs = 0.0;
    while t.ui.intro_playing() {
        t.step(DT, &mut |ui| a.ui(ui));
        secs += DT;
        assert!(secs < 30.0, "it never ends");
    }
    secs
}

#[test]
fn it_plays_once_and_then_nothing_is_left() {
    let (mut t, mut a) = app();
    t.settle(&mut |ui| a.ui(ui));
    assert!(!t.ui.intro_playing());
    let before = t.snapshot();
    for (ending, particles) in [(Ending::Snowflake, Particles::Snow), (Ending::Ripple, Particles::Rain)] {
        let intro = Intro::new("Notes").ending(ending).particles(particles);
        let (usable, end) = intro.duration(5);
        assert!(usable < end);
        t.ui.play_intro(intro);
        t.run(2.5, &mut |ui| a.ui(ui));
        assert!(t.ui.intro_playing());
        assert_ne!(t.snapshot().pixels(), before.pixels());
        let secs = 2.5 + play_out(&mut t, &mut a);
        assert!((secs - end).abs() < 0.1, "{secs} instead of {end}");
        t.settle(&mut |ui| a.ui(ui));
        assert_eq!(t.snapshot().pixels(), before.pixels(), "exactly the interface again");
    }
}

#[test]
fn a_click_skips_it_and_hits_nothing() {
    let (mut t, mut a) = app();
    t.settle(&mut |ui| a.ui(ui));
    let button = t.find("Count").center();
    t.ui.play_intro("Notes");
    t.run(1.0, &mut |ui| a.ui(ui));
    t.move_to(button);
    t.step(DT, &mut |ui| a.ui(ui));
    assert!(!a.hovered, "the interface does not notice the pointer");
    // Twice in a hurry, as people do.
    for _ in 0..2 {
        t.press();
        t.step(DT, &mut |ui| a.ui(ui));
        t.release();
        t.step(DT, &mut |ui| a.ui(ui));
    }
    assert!(t.ui.intro_playing(), "it fades out");
    let secs = play_out(&mut t, &mut a);
    assert!(secs < 0.35, "{secs}");
    assert_eq!(a.clicks, 0);
    // The pointer has not moved, and still the button knows about it.
    t.run(0.1, &mut |ui| a.ui(ui));
    assert!(a.hovered);
    t.click("Count", &mut |ui| a.ui(ui));
    assert_eq!(a.clicks, 1);
}

#[test]
fn escape_and_a_touch_skip_it_and_other_keys_are_not_typed() {
    let (mut t, mut a) = app();
    t.settle(&mut |ui| a.ui(ui));
    t.click("Name", &mut |ui| a.ui(ui));
    t.ui.play_intro("Notes");
    t.run(0.5, &mut |ui| a.ui(ui));
    t.type_text("abc", &mut |ui| a.ui(ui));
    assert_eq!(a.text, "");
    assert!(t.ui.intro_playing());
    t.key(Modifiers::NONE, Key::Escape, &mut |ui| a.ui(ui));
    assert!(play_out(&mut t, &mut a) < 0.35);
    t.type_text("abc", &mut |ui| a.ui(ui));
    assert_eq!(a.text, "abc", "the field has kept the focus");

    use synex_ui::input::TouchPhase;
    let button = t.find("Count").center();
    t.ui.play_intro("Notes");
    t.run(0.5, &mut |ui| a.ui(ui));
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        t.event(Event::Touch { phase, at: button });
        t.step(DT, &mut |ui| a.ui(ui));
    }
    assert!(play_out(&mut t, &mut a) < 0.35);
    assert_eq!(a.clicks, 0);
}

#[test]
fn the_interface_can_be_used_as_soon_as_it_appears() {
    let (mut t, mut a) = app();
    let intro = Intro::new("Notes").speed(2.0);
    let (usable, _) = intro.duration(5);
    t.ui.play_intro(intro);
    t.run(usable + 0.1, &mut |ui| a.ui(ui));
    assert!(t.ui.intro_playing());
    tap(&mut t, "Count", &mut |ui| a.ui(ui));
    t.step(DT, &mut |ui| a.ui(ui));
    assert_eq!(a.clicks, 1);
    assert!(t.ui.intro_playing(), "and that does not end it");
}

#[test]
fn with_less_motion_the_name_only_fades() {
    let (mut t, mut a) = app();
    t.ui.set_reduced_motion(true);
    t.settle(&mut |ui| a.ui(ui));
    t.ui.play_intro(Intro::new("Notes").ending(Ending::Nova).particles(Particles::Embers));
    t.run(1.0, &mut |ui| a.ui(ui));
    let one = t.snapshot();
    t.run(0.5, &mut |ui| a.ui(ui));
    assert_eq!(one.pixels(), t.snapshot().pixels(), "nothing moves");
    let secs = 1.5 + play_out(&mut t, &mut a);
    assert!((2.3..2.5).contains(&secs), "{secs}");
}

#[test]
fn whatever_goes_wrong_the_interface_is_there() {
    let (mut t, mut a) = app();
    t.settle(&mut |ui| a.ui(ui));
    let before = t.snapshot();
    let nothing = Image::from_rgba(8, 8, vec![0; 256]).unwrap();
    let broken = [
        Intro::new(""),
        Intro::new("   "),
        Intro::new("Notes").ending(Ending::shader("fn shape(p: vec2f, grow: f32, time: f32) -> f32 { return oops; }")),
        Intro::new("Notes").ending(Ending::shader("fn other() {}")),
        Intro::new("Notes").ending(Ending::shader("not a shader at all {{{")),
        Intro::new("Notes").ending(Ending::icon(Icon::fill(""))),
        Intro::new("Notes").ending(Ending::image(nothing)),
        Intro::new("Notes").particles(Particles::custom(|p, _| if p.x > 0.5 { panic!("on purpose") } else { Particle::at(p.x, p.y) })),
    ];
    for (i, intro) in broken.into_iter().enumerate() {
        t.ui.play_intro(intro);
        // The particles begin after a moment.
        for _ in 0..30 {
            t.step(DT, &mut |ui| a.ui(ui));
            t.draw();
        }
        assert!(!t.ui.intro_playing(), "number {i}");
        t.settle(&mut |ui| a.ui(ui));
        assert_eq!(t.snapshot().pixels(), before.pixels(), "number {i}");
        t.click("Count", &mut |ui| a.ui(ui));
        assert_eq!(a.clicks, i + 1);
        t.event(Event::PointerLeft);
        t.settle(&mut |ui| a.ui(ui));
    }
}

#[test]
fn strange_numbers_do_no_harm() {
    let (mut t, mut a) = app();
    let zero = IntroTiming { dim: 0.0, first_delay: -1.0, first_in: 0.0, gather: 0.0, form: 0.0, show: f32::NAN, out: 0.0, ..Default::default() };
    for intro in [
        Intro::new("A").timing(zero),
        Intro::new("A name with more than twenty-four letters").size(4000.0).weight(1000).arms(0),
        Intro::new("Notes").speed(f32::INFINITY).particle_amount(-3.0),
        Intro::new("Notes").speed(20.0).particle_amount(1000.0).fit(9.0).dim(7.0),
        Intro::new("😀 名").speed(20.0).font("No such font"),
        Intro::new("Notes").speed(20.0).font_data([1, 2, 3]),
        Intro::new("Notes").speed(20.0).particles(Particles::custom(|_, _| Particle::at(f32::NAN, 0.5).size(-4.0).stretch(1e9))),
    ] {
        t.ui.play_intro(intro);
        while t.ui.intro_playing() {
            t.step(DT, &mut |ui| a.ui(ui));
            t.draw();
        }
    }
    t.click("Count", &mut |ui| a.ui(ui));
    assert_eq!(a.clicks, 1);
}

/// What the middle of the window shows when the shape is there.
fn middle(intro: Intro) -> [u8; 4] {
    let (mut t, mut a) = app();
    let (usable, _) = intro.duration(5);
    t.ui.play_intro(intro);
    t.run(usable - 0.05, &mut |ui| a.ui(ui));
    let img = t.snapshot();
    let i = ((img.height() / 2 * img.width() + img.width() / 2) * 4) as usize;
    img.pixels()[i..i + 4].try_into().unwrap()
}

#[test]
fn apps_bring_their_own_shapes() {
    let red = Image::from_rgba(40, 40, [220, 30, 20, 255].repeat(1600)).unwrap();
    let [r, g, b, _] = middle(Intro::new("Notes").particles(Particles::None).ending(Ending::image(red)));
    assert!(r > 200 && g < 50 && b < 50, "{r} {g} {b}");
    let square = Icon::fill("M4 4h16v16H4z");
    let [r, g, b, _] = middle(Intro::new("Notes").particles(Particles::None).ending(Ending::icon(square)).shape_color(Color::hex(0x00FF00)));
    assert!(g > 240 && r < 200 && b < 200, "{r} {g} {b}");
    let shader = "fn shape(p: vec2f, grow: f32, time: f32) -> f32 { return length(p) - 0.4 * grow; }
        fn color(p: vec2f, d: f32, grow: f32, time: f32) -> vec4f { return vec4f(0.0, 0.0, 1.0, 1.0); }";
    let [r, g, b, _] = middle(Intro::new("Notes").particles(Particles::None).ending(Ending::shader(shader)));
    assert!(b > 240 && r < 30 && g < 30, "{r} {g} {b}");
    // One large particle, where the app wants it.
    let dot = Particles::custom(|_, _| Particle::at(0.5, 0.5).size(200.0).color(Color::hex(0xFF00FF)));
    let [r, g, b, _] = middle(Intro::new("Notes").ending(Ending::Plain).particles(dot).particle_amount(0.01));
    assert!(r > 200 && b > 200 && g < 120, "{r} {g} {b}");
}

#[path = "../examples/intro/app.rs"]
#[allow(dead_code)]
mod studio;

#[test]
fn the_example_offers_everything_and_plays_it() {
    let has = |e: &Ending| studio::endings().iter().any(|c| c.3 == *e);
    assert!(Ending::ALL.iter().all(has));
    assert!(Particles::ALL.iter().all(|p| studio::particles().iter().any(|c| c.3 == *p)));

    let mut s = studio::Studio::default();
    assert_eq!(s.code(), ".intro(\"Claude\")");
    let mut t = Harness::new(1120.0, 780.0);
    t.background(studio::wallpaper());
    t.settle(&mut |ui| s.show(ui));
    t.click("水墨", &mut |ui| s.show(ui));
    t.click("自定义运动", &mut |ui| s.show(ui));
    tap(&mut t, "播放", &mut |ui| s.show(ui));
    assert!(t.ui.intro_playing());
    assert_eq!(s.code(), ".intro(Intro::new(\"Claude\").ending(Ending::Ink).particles(Particles::custom(bubble)))");
    // Every choice can be drawn until its shape stands.
    for i in 0..studio::endings().len() {
        (s.ending, s.particles) = (Some(i), Some(i % studio::particles().len()));
        let intro = s.intro();
        let (usable, _) = intro.duration(6);
        t.ui.play_intro(intro);
        for secs in [1.0, usable - 1.1] {
            t.run(secs, &mut |ui| s.show(ui));
            t.draw();
            assert!(t.ui.intro_playing(), "{}", studio::endings()[i].1);
        }
    }
    t.key(Modifiers::NONE, Key::Escape, &mut |ui| s.show(ui));
    t.settle(&mut |ui| s.show(ui));
    if let Some(dir) = std::env::var_os("SHOTS") {
        t.save_png(std::path::Path::new(&dir).join("studio.png"));
        t.click("自己的颜色", &mut |ui| s.show(ui));
        t.settle(&mut |ui| s.show(ui));
        t.save_png(std::path::Path::new(&dir).join("studio2.png"));
    }
    // The tour goes through all of them by itself.
    tap(&mut t, "依次播放全部", &mut |ui| s.show(ui));
    for i in 0..studio::endings().len() {
        assert_eq!(s.ending, Some(i));
        t.run(0.5, &mut |ui| s.show(ui));
        assert!(t.ui.intro_playing());
        t.key(Modifiers::NONE, Key::Escape, &mut |ui| s.show(ui));
        t.run(0.4, &mut |ui| s.show(ui));
    }
    assert!(!t.ui.intro_playing());
}

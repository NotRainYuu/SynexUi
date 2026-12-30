//! Switches, sliders, progress, status and the buttons with menus in a scaled theme.

use std::cell::RefCell;
use std::path::PathBuf;
use synex_ui::{prelude::*, testing::Harness};

const FRAME: f32 = 1.0 / 60.0;
type Build<'a> = &'a mut dyn FnMut(&mut Ui);

/// A window in which everything has the scale `k`.
fn window(w: f32, h: f32, k: f32) -> Harness {
    let mut t = Harness::new(w, h);
    t.ui.set_scheme(Scheme::Dark);
    t.ui.customize_theme(move |t| *t = t.clone().scaled(k));
    t
}
fn column(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    ui.column(f)
}

// --- Everything, in a large theme and on a dense screen --------------------------------

struct State {
    on: [bool; 8],
    pick: usize,
    mode: usize,
    value: [f32; 5],
    range: (f32, f32),
    guests: i32,
    stars: f32,
    wheels: [usize; 2],
}
impl State {
    fn new() -> Self {
        State { on: [true, false, true, false, true, true, false, true], pick: 1, mode: 1, value: [0.4, 0.7, 0.3, 0.6, 0.8], range: (0.2, 0.7), guests: 3, stars: 3.5, wheels: [2, 3] }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Page {
    Choices,
    Bars,
    Values,
    Progress,
    Status,
    People,
    Menus,
}
const PAGES: [Page; 7] = [Page::Choices, Page::Bars, Page::Values, Page::Progress, Page::Status, Page::People, Page::Menus];

/// Lengths that a program gives are multiplied by `k` here.
fn page(ui: &mut Ui, which: Page, k: f32, s: &mut State) {
    let page = Container::new(Style::column().fill().padding(24.0 * k).gap(14.0 * k).align(Align::Start));
    page.show(ui, |ui| match which {
        Page::Choices => {
            Switch::new("Wi-Fi 无线").description("Known networks 已知网络").width(300.0 * k).show(ui, &mut s.on[0]);
            Switch::new("Behind").label_end().show(ui, &mut s.on[1]);
            Checkbox::new("Files 文件").description("All of them").show(ui, &mut s.on[2]);
            Checkbox::new("Some").mixed(true).show(ui, &mut s.on[3]);
            RadioGroup::new(["One", "Two 二"]).descriptions(["First", "Second"]).label("Upright").show(ui, &mut s.pick);
            RadioGroup::new(["Left", "Right 右"]).horizontal().label("Flat").show(ui, &mut s.pick);
        }
        Page::Bars => {
            Segmented::new(["Day 日", "Week", "Month"]).label("Range").show(ui, &mut s.mode);
            Segmented::new(["List", "Grid"]).icons([icons::LIST, icons::GRID]).fit().tinted().label("Look").show(ui, &mut s.mode);
            ui.row(|ui| {
                ToggleButton::new("Bold 粗体").icon(icons::STAR).show(ui, &mut s.on[4]);
                ToggleButton::new("Small").small().show(ui, &mut s.on[1]);
                ToggleButton::icon_only(icons::STAR, "Star").large().show(ui, &mut s.on[2]);
            });
            ToggleGroup::new().label("Marks").show(ui, |g| {
                g.toggle(icons::LIST, "First", &mut s.on[4]);
                g.toggle(icons::GRID, "Second", &mut s.on[5]);
                g.separator();
                g.toggle(icons::STAR, "Third", &mut s.on[6]);
            });
        }
        Page::Values => {
            ui.row(|ui| {
                Container::new(Style::column().width(300.0 * k).gap(14.0 * k)).show(ui, |ui| {
                    Slider::new(0.0..=1.0).label("Volume 音量").icons(icons::MINUS, icons::PLUS).show(ui, &mut s.value[0]);
                    Slider::new(0.0..=1.0).label("Steps").step(0.1).ticks().show(ui, &mut s.value[1]);
                    RangeSlider::new(0.0..=1.0).label("Price 价格").step(0.1).ticks().show(ui, &mut s.range);
                    Stepper::new(0..=12).label("Guests").description("Up to twelve 最多十二位").show(ui, &mut s.guests);
                    ThickSlider::new(0.0..=1.0).horizontal().label("Light").icon(icons::SUN).show(ui, &mut s.value[2]);
                    Rating::new(5).label("Stars").show(ui, &mut s.stars);
                });
                Slider::new(0.0..=1.0).label("Upright").vertical().show(ui, &mut s.value[3]);
                ThickSlider::new(0.0..=1.0).label("Bright").icon(icons::SUN).show(ui, &mut s.value[2]);
                Knob::new(0.0..=1.0).label("Gain 增益").show(ui, &mut s.value[4]);
            });
        }
        Page::Progress => {
            ProgressBar::new(0.6).label("Upload 上传").percent().width(280.0 * k).show(ui);
            ui.row(|ui| {
                ProgressRing::new(0.72).label("Disk").show(ui);
                LiquidGauge::new(0.5).label("Battery").show(ui);
                ui.spinner();
            });
            Container::new(Style::row().width(500.0 * k).gap(20.0 * k).align(Align::Start)).show(ui, |ui| {
                Skeleton::card().width(200.0 * k).show(ui);
                LoadingOverlay::new(s.on[0]).label("Syncing 同步").width(220.0 * k).height(170.0 * k).show(ui, |ui| {
                    column(ui, |ui| {
                        ui.label("One");
                        ui.label("Two");
                    })
                });
            });
        }
        Page::Status => {
            Banner::warning("You are offline 离线").text("Changes are kept on this device.").action("Again").width(520.0 * k).show(ui, &mut s.on[0]);
            Banner::info("Narrow").text("The button is below.").action("Look").width(260.0 * k).show(ui, &mut s.on[2]);
            ui.row(|ui| {
                Stat::new("Sales 销售", 1234.0).icon(icons::STAR).delta(4.2).note("vs. last month").show_with(ui, |ui| ui.label("Below"));
                EmptyState::new(icons::IMAGE, "No photos yet").text("Drop pictures here or choose some of your own to begin. 拖到这里").action("Choose").show(ui);
            });
            Container::new(Style::column().width(300.0 * k)).show(ui, |ui| {
                ui.key_value("Version 版本", "1.4.2");
                KeyValue::new("Checksum", "9f86d0").icon(icons::STAR).mono().copyable().show(ui);
            });
            ui.kbd("Ctrl+Shift+K");
        }
        Page::People => {
            ui.row(|ui| {
                ui.chip("Mine 我的", &mut s.on[0]);
                Chip::new("Tag").icon(icons::STAR).removable().show(ui);
                let r = ui.button("Mail");
                Badge::count(12).on(ui, &r);
                Badge::text("New").show(ui);
            });
            AvatarGroup::new(["Ada Byron", "Lin Wei", "王小明", "Sam Fox", "Kim Lee"]).max(4).show(ui);
            ui.row(|ui| {
                Avatar::new("Ada Byron").status(AvatarStatus::Online).ring(Color::hex(0x30A0F0)).show(ui);
                ui.avatar("王小明");
            });
        }
        Page::Menus => {
            MenuBar::new().show(ui, |bar| {
                bar.menu("File 文件", |m| _ = m.item("Open"));
                bar.menu("Edit", |m| _ = m.item("Undo"));
            });
            ui.row(|ui| {
                MenuButton::new("Actions 操作").icon(icons::STAR).show(ui, |m| _ = m.item("Copy"));
                SplitButton::new("Send").show(ui, |m| _ = m.item("Later"));
            });
            Select::new(&["Red 红", "Green"]).label("Colour").width(300.0 * k).show(ui, &mut s.pick);
            WheelPickerGroup::new().show(ui, |ui| {
                WheelPicker::from_fn(24, |i| format!("{i:02}")).label("Hour").show(ui, &mut s.wheels[0]);
                WheelPicker::from_fn(60, |i| format!("{i:02}")).label("Minute").unit("min").show(ui, &mut s.wheels[1]);
            });
        }
    });
}
/// What is done before each picture after the first. `~` points at something, `!` holds it.
fn deeds(which: Page) -> &'static [&'static str] {
    match which {
        Page::Choices => &["~Wi-Fi 无线", "Some"],
        Page::Bars => &["Month", "!Second"],
        Page::Values => &["!Volume 音量", "!Guests", "~Stars"],
        Page::Progress => &[],
        Page::Status => &["~Checksum"],
        Page::People => &["~5"],
        Page::Menus => &["~Actions 操作"],
    }
}
fn act(t: &mut Harness, deed: &str, ui: Build) {
    t.release();
    if let Some(name) = deed.strip_prefix('~') {
        t.move_to(t.find(name).center());
    } else if let Some(name) = deed.strip_prefix('!') {
        t.move_to(t.find(name).center());
        t.press();
    } else if !deed.is_empty() {
        t.click(deed, ui);
        t.move_to(vec2(-50.0, -50.0));
    }
    t.run(2.0, ui);
}

/// How much of two pictures is not the same, from 0 to 1. A pixel is compared with those around
/// it, for an edge may lie half a pixel further.
fn unlike(a: &Image, b: &Image) -> f32 {
    let (w, h) = (a.width() as i32, a.height() as i32);
    assert_eq!((w, h), (b.width() as i32, b.height() as i32));
    let px = |i: &Image, x: i32, y: i32| {
        let n = ((y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) * 4) as usize;
        [i.pixels()[n] as i32, i.pixels()[n + 1] as i32, i.pixels()[n + 2] as i32]
    };
    let far = |a: [i32; 3], b: [i32; 3]| (0..3).map(|c| (a[c] - b[c]).abs()).max().unwrap();
    let odd = |x: i32, y: i32| (-1..=1).all(|v| (-1..=1).all(|u| far(px(a, x, y), px(b, x + u, y + v)) > 40));
    (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|(x, y)| odd(*x, *y)).count() as f32 / (w * h) as f32
}

/// The same page with the theme at 1 on a screen with `k` pixels per point, and with the theme
/// at `k` on a plain screen. Whatever does not follow the theme is of another size in the second.
fn like_a_dense_screen(which: Page) {
    let size = vec2(720.0, 640.0);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("scale_controls");
    std::fs::create_dir_all(&dir).unwrap();
    for (scheme, k) in [(Scheme::Dark, 1.5f32), (Scheme::Light, 0.75)] {
        let see = |mut t: Harness, theme: f32, name: &str| {
            t.ui.set_scheme(scheme);
            t.ui.set_material(if scheme == Scheme::Dark { Color::hex(0x24262C) } else { Color::hex(0xE4E6EC) });
            t.ui.customize_theme(move |t| *t = t.clone().scaled(theme));
            t.background(Background::color(Color::hex(0x808488)));
            // The light that runs over placeholders depends on the size of the window.
            t.ui.set_reduced_motion(which == Page::Progress);
            let s = RefCell::new(State::new());
            let mut ui = |ui: &mut Ui| page(ui, which, theme, &mut s.borrow_mut());
            t.run(2.0, &mut ui);
            let mut seen = Vec::new();
            for deed in std::iter::once("").chain(deeds(which).iter().copied()) {
                act(&mut t, deed, &mut ui);
                let place = |s: &Semantics| t.ui.rect_of(t.id_of(&s.label)?).map(|r| Rect::from_min_size(r.min() * (k / theme), r.size() * (k / theme)));
                let all: Vec<_> = t.semantics().iter().map(|s| (s.label.to_string(), place(s))).collect();
                t.save_png(dir.join(format!("{which:?}-{k}-{name}-{}.png", seen.len())));
                seen.push((all, t.snapshot()));
            }
            seen
        };
        let dense = see(Harness::with_scale(size.x, size.y, k), 1.0, "dense");
        let large = see(Harness::new(size.x * k, size.y * k), k, "large");
        for (n, ((a, before), (b, after))) in dense.iter().zip(&large).enumerate() {
            assert_eq!(a.len(), b.len(), "{which:?} {k} {n}");
            for ((name, a), (other, b)) in a.iter().zip(b) {
                assert_eq!(name, other, "{which:?} {k} {n}");
                let (Some(a), Some(b)) = (a, b) else { continue };
                let (at, d) = (a.min() - b.min(), a.size() - b.size());
                assert!([at.x, at.y, d.x, d.y].iter().all(|d| d.abs() < 2.6), "{which:?} {k} {n} {name:?}: {a:?} and {b:?}");
            }
            let u = unlike(before, after);
            assert!(u < 0.004, "{which:?} {k} {n} looks different: {u}");
        }
    }
}
macro_rules! pages {
    ($($name:ident $page:ident;)*) => { $(#[test] fn $name() { like_a_dense_screen(Page::$page); })* };
}
pages! {
    choices_follow_the_theme Choices;
    bars_of_choices_follow_the_theme Bars;
    values_follow_the_theme Values;
    progress_follows_the_theme Progress;
    status_follows_the_theme Status;
    people_and_tags_follow_the_theme People;
    buttons_with_menus_follow_the_theme Menus;
}

/// A page of its own for small things, which would not count for much in a large picture.
fn detail(mut t: Harness, theme: f32, ui: impl Fn(&mut Ui, f32)) -> Image {
    t.ui.set_scheme(Scheme::Dark);
    t.ui.set_material(Color::hex(0x24262C));
    t.ui.set_reduced_motion(true);
    t.ui.customize_theme(move |t| *t = t.clone().scaled(theme));
    t.background(Background::color(Color::hex(0x808488)));
    t.run(2.0, &mut |u: &mut Ui| ui(u, theme));
    t.snapshot()
}

#[test]
fn small_things_follow_very_small_and_very_large_themes() {
    let all: [(&str, fn(&mut Ui, f32)); 5] = [
        ("avatars", |ui, _| {
            ui.row(|ui| {
                Avatar::new("Ada Lovelace").status(AvatarStatus::Offline).ring(Color::hex(0x30A0F0)).show(ui);
                Avatar::new("王小明").status(AvatarStatus::Busy).show(ui);
                AvatarGroup::avatars([Avatar::new("Lin Wei").status(AvatarStatus::Online), Avatar::new("Zed").ring(Color::hex(0x30A0F0)), Avatar::new("Bo"), Avatar::new("Al")]).max(2).show(ui);
            });
        }),
        ("progress of what loads", |ui, k| LoadingOverlay::new(true).progress(0.4).width(120.0 * k).height(90.0 * k).show(ui, |ui| ui.label("Below"))),
        ("split button", |ui, _| _ = SplitButton::new("Send").icon(icons::SEND).show(ui, |m| _ = m.item("Later"))),
        ("narrow wheel", |ui, k| _ = WheelPicker::new(&["January", "February", "March"]).width(60.0 * k).grow(0.0).rows(3).show(ui, &mut 1)),
        ("gauge", |ui, _| _ = LiquidGauge::new(0.5).value_text(" ").show(ui)),
    ];
    for (name, f) in all {
        for k in [0.5, 3.0] {
            let page = |ui: &mut Ui, k: f32| Container::new(Style::column().padding(10.0 * k).align(Align::Start)).show(ui, |ui| f(ui, k));
            let dense = detail(Harness::with_scale(240.0, 140.0, k), 1.0, page);
            let large = detail(Harness::new(240.0 * k, 140.0 * k), k, page);
            let u = unlike(&dense, &large);
            assert!(u < 0.001, "{name} at {k} looks different: {u}");
        }
    }
}

#[test]
fn a_given_size_looks_the_same_in_every_theme() {
    let all: [(&str, fn(&mut Ui)); 4] = [
        ("avatar", |ui| _ = Avatar::new("王小明").size(28.0).status(AvatarStatus::Away).show(ui)),
        ("large avatar", |ui| _ = Avatar::new("Ada Lovelace").size(90.0).status(AvatarStatus::Away).ring(Color::WHITE).show(ui)),
        ("avatars", |ui| _ = AvatarGroup::new(["Ada", "Bo", "Cid", "Di"]).max(2).avatar_size(24.0).show(ui)),
        ("ring", |ui| _ = ProgressRing::new(0.6).size(32.0).show(ui)),
    ];
    for (name, f) in all {
        let page = |ui: &mut Ui, _: f32| Container::new(Style::column().padding(10.0).align(Align::Start)).show(ui, f);
        let usual = detail(Harness::new(140.0, 120.0), 1.0, page);
        for k in [0.5, 3.0] {
            assert!(usual.pixels() == detail(Harness::new(140.0, 120.0), k, page).pixels(), "{name} at {k}");
        }
    }
}

#[test]
fn the_edge_of_a_sidebar_stays_under_the_hand() {
    for k in [0.75, 1.0, 3.0] {
        let mut t = window(900.0, 700.0, k);
        let mut place = 0;
        let mut ui = |ui: &mut Ui| _ = Sidebar::new().id(Id::new("side")).resizable(100.0, 800.0).show(ui, &mut place, |l| _ = l.item(icons::STAR, "Here"));
        t.settle(&mut ui);
        let width = |t: &Harness| t.ui.rect_of(Id::new("side")).map_or(0.0, |r| r.w);
        let (before, at) = (width(&t), t.find("Sidebar width").center());
        t.move_to(at);
        t.press();
        t.step(FRAME, &mut ui);
        t.move_to(at + vec2(20.0, 0.0));
        t.settle(&mut ui);
        assert!((width(&t) - before - 20.0).abs() < 0.6, "{k}: {before} became {}", width(&t));
    }
}

#[test]
fn a_broken_scale_does_no_harm() {
    for scale in [0.0, f32::NAN, f32::INFINITY, -2.0] {
        let mut t = Harness::new(600.0, 400.0);
        t.ui.customize_theme(move |t| t.scale = scale);
        let mut ui = |ui: &mut Ui| {
            WheelPicker::new(&["One", "Two"]).label("Wheel").grow(0.0).show(ui, &mut 1);
            Slider::new(0.0..=1.0).label("Slider").show(ui, &mut 0.5);
        };
        t.settle(&mut ui);
        for name in ["Wheel", "Slider"] {
            let r = t.find(name);
            assert!(r.w > 0.0 && (r.x + r.y + r.w + r.h).is_finite(), "{name} at {scale}: {r:?}");
        }
        assert_eq!(t.idle(10.0, &mut ui), 0, "{scale}");
    }
}

#[test]
fn what_the_program_gives_stays() {
    let size = |k: f32, name: &str, f: &mut dyn FnMut(&mut Ui)| {
        let mut t = window(900.0, 900.0, k);
        let mut ui = |ui: &mut Ui| Container::new(Style::column().padding(20.0).align(Align::Start)).show(ui, |ui| f(ui));
        t.settle(&mut ui);
        t.find(name).size()
    };
    for k in [0.75, 1.0, 1.5, 2.0] {
        let own = size(k, "Row", &mut |ui| _ = Switch::new("Row").gap(12.0).min_height(32.0).show(ui, &mut false));
        assert_eq!(own.y, (28.0 * k).max(32.0), "{k}");
        let plain = size(k, "Row", &mut |ui| _ = Switch::new("Row").show(ui, &mut false));
        assert_eq!(plain.y, 32.0 * k, "{k}");
        let dial = size(k, "Dial", &mut |ui| _ = Knob::new(0.0..=1.0).label("Dial").diameter(60.0).show(ui, &mut 0.5));
        assert_eq!(dial, vec2(60.0, 60.0), "{k}");
        let bar = size(k, "Bar", &mut |ui| _ = ThickSlider::new(0.0..=1.0).label("Bar").thickness(40.0).height(100.0).show(ui, &mut 0.5));
        assert_eq!(bar, vec2(40.0, 100.0), "{k}");
        let wheel = size(k, "Wheel", &mut |ui| _ = WheelPicker::from_fn(9, |i| i.to_string()).label("Wheel").min_width(200.0).grow(0.0).show(ui, &mut 1));
        assert_eq!(wheel.x, 200.0, "{k}");
        // The numbers of the design, given by the program, are not multiplied either.
        let caps = |own: bool| {
            let mut t = window(900.0, 900.0, k);
            let mut ui = |ui: &mut Ui| {
                ui.row(|ui| {
                    if own { Kbd::new("A+B").gap(4.0).show(ui) } else { ui.kbd("A+B") }
                    ui.button("End");
                })
            };
            t.settle(&mut ui);
            t.find("End").x
        };
        assert!((caps(false) - caps(true) - 4.0 * (k - 1.0)).abs() < 1.01, "{k}");
    }
}

#[test]
fn the_pointer_hits_what_is_drawn() {
    for k in [0.75, 1.0, 1.5] {
        let mut t = window(900.0, 700.0, k);
        let s = RefCell::new(State::new());
        // The three parts of a bar of choices, near their edges.
        let mut ui = |ui: &mut Ui| page(ui, Page::Bars, k, &mut s.borrow_mut());
        t.settle(&mut ui);
        for (i, name) in ["Day 日", "Week", "Month"].into_iter().enumerate() {
            let r = t.find(name);
            for x in [r.x + 2.0, r.right() - 2.0] {
                t.click_at(vec2(x, r.center().y), &mut ui);
                assert_eq!(s.borrow().mode, i, "{name} at {k}");
            }
        }
        // A slider follows the hand to its ends.
        let mut ui = |ui: &mut Ui| page(ui, Page::Values, k, &mut s.borrow_mut());
        t.settle(&mut ui);
        let r = t.find("Steps");
        for (x, want) in [(r.x + 14.0 * k, 0.0), (r.center().x, 0.5), (r.right() - 14.0 * k, 1.0)] {
            t.move_to(vec2(x, r.center().y));
            t.press();
            t.step(FRAME, &mut ui);
            t.release();
            t.settle(&mut ui);
            assert!((s.borrow().value[1] - want).abs() < 0.01, "{want} at {k}: {}", s.borrow().value[1]);
        }
        // Half a star is the left half of it.
        let r = t.find("Stars");
        t.click_at(vec2(r.x + r.w * 0.3, r.center().y), &mut ui);
        assert_eq!(s.borrow().stars, 2.0, "{k}");
    }
}

#[test]
fn the_scale_may_change_at_any_time() {
    for which in PAGES {
        let scale = std::cell::Cell::new(1.0f32);
        let s = RefCell::new(State::new());
        let mut ui = |ui: &mut Ui| {
            let k = scale.get();
            ui.with_theme(move |t| *t = t.clone().scaled(k), |ui| page(ui, which, if k.is_finite() { k.clamp(0.4, 4.0) } else { 1.0 }, &mut s.borrow_mut()));
        };
        let mut t = Harness::new(720.0, 640.0);
        t.ui.set_scheme(Scheme::Dark);
        t.run(2.0, &mut ui);
        deeds(which).iter().for_each(|d| act(&mut t, d, &mut ui));
        t.release();
        t.move_to(vec2(-50.0, -50.0));
        t.run(2.0, &mut ui);
        let before = sizes(&t);
        for k in [1.5, 0.0, f32::NAN, f32::INFINITY, -3.0, 1.0e9, 0.75, 1.0] {
            scale.set(k);
            t.run(0.1, &mut ui);
            t.save_png(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("scale_change.png"));
        }
        t.run(3.0, &mut ui);
        assert_eq!(sizes(&t), before, "{which:?}");
    }
    fn sizes(t: &Harness) -> Vec<Option<(f32, f32)>> {
        t.semantics().iter().map(|s| t.ui.rect_of(t.id_of(&s.label)?).map(|r| (r.w.round(), r.h.round()))).collect()
    }
}

//! Small promises of many widgets: that nothing the user does is lost, and that every option does
//! what its name says.

use std::cell::{Cell, RefCell};
use synex_ui::input::{Event, TouchPhase};
use synex_ui::{prelude::*, testing::Harness};

const DT: f32 = 1.0 / 60.0;

fn harness() -> Harness {
    let mut t = Harness::new(420.0, 360.0);
    t.ui.set_scheme(Scheme::Dark);
    t
}

// --- What the user does is reported -------------------------------------------

/// The last way of the pointer and letting go arrive in one frame, as after a quick flick.
#[test]
fn a_quick_drag_goes_all_the_way() {
    let mut t = harness();
    let (one, two) = (Cell::new(0.5f32), Cell::new((0.2f32, 0.6f32)));
    let mut ui = |ui: &mut Ui| {
        ui.column(|ui| {
            let mut v = one.get();
            Slider::new(0.0..=1.0).label("One").width(300.0).show(ui, &mut v);
            one.set(v);
            let mut v = two.get();
            RangeSlider::new(0.0..=1.0).label("Two").width(300.0).show(ui, &mut v);
            two.set(v);
        })
    };
    t.settle(&mut ui);
    let knob = |r: Rect, at: f32| vec2(r.x + 10.0 + (r.w - 20.0) * at, r.center().y);
    for (name, at) in [("One", 0.5), ("Two max", 0.6)] {
        let r = t.find(name);
        // The label of a slider is above its rail.
        let r = if name == "One" { r } else { t.find("Two") };
        let from = knob(r, at);
        t.move_to(from);
        t.press();
        t.step(DT, &mut ui);
        t.move_to(from + vec2(20.0, 0.0));
        t.step(DT, &mut ui);
        t.move_to(from + vec2(300.0, 0.0));
        t.release();
        t.step(DT, &mut ui);
        t.settle(&mut ui);
    }
    assert_eq!((one.get(), two.get().1), (1.0, 1.0));
    // A finger that is gone has no place.
    let from = knob(t.find("One"), 1.0);
    for (phase, x) in [(TouchPhase::Started, 0.0), (TouchPhase::Moved, -30.0), (TouchPhase::Moved, -60.0), (TouchPhase::Ended, -60.0)] {
        t.event(Event::Touch { phase, at: from + vec2(x, 0.0) });
        t.step(DT, &mut ui);
    }
    let v = one.get();
    assert!((0.7..0.9).contains(&v), "{v}");
}

/// Where the pointer goes afterwards, or while the widget is off, is none of its business.
#[test]
fn a_drag_ends_where_it_is_let_go() {
    let mut t = harness();
    let (one, two, off) = (Cell::new(0.2f32), Cell::new((0.2f32, 0.8f32)), Cell::new(false));
    let mut ui = |ui: &mut Ui| {
        ui.column(|ui| {
            let mut v = one.get();
            Slider::new(0.0..=1.0).hidden_label("One").width(300.0).enabled(!off.get()).show(ui, &mut v);
            one.set(v);
            let mut v = two.get();
            RangeSlider::new(0.0..=1.0).hidden_label("Two").width(300.0).enabled(!off.get()).show(ui, &mut v);
            two.set(v);
        })
    };
    t.settle(&mut ui);
    for name in ["One", "Two"] {
        let get = || if name == "One" { one.get() } else { two.get().0 };
        let r = t.find(name);
        let at = |v: f32| vec2(r.x + 10.0 + (r.w - 20.0) * v, r.center().y);
        t.move_to(at(0.2));
        t.press();
        t.step(DT, &mut ui);
        t.move_to(at(0.3));
        t.step(DT, &mut ui);
        t.move_to(at(0.5));
        t.release();
        t.move_to(at(0.7));
        t.step(DT, &mut ui);
        t.settle(&mut ui);
        assert!((get() - 0.5).abs() < 0.02, "{name}: {}", get());
        t.move_to(at(0.5));
        t.press();
        t.step(DT, &mut ui);
        t.move_to(at(0.4));
        t.step(DT, &mut ui);
        off.set(true);
        t.step(DT, &mut ui);
        let held = get();
        t.move_to(at(0.7));
        t.step(DT, &mut ui);
        t.release();
        t.step(DT, &mut ui);
        t.settle(&mut ui);
        assert_eq!(get(), held, "{name}: it is off");
        off.set(false);
        t.settle(&mut ui);
        // A finger that the system takes away at once.
        for phase in [TouchPhase::Started, TouchPhase::Cancelled] {
            t.event(Event::Touch { phase, at: at(0.05) });
        }
        t.step(DT, &mut ui);
        t.settle(&mut ui);
        assert_eq!(get(), held, "{name}: it was taken back");
    }
}

#[test]
fn both_parts_of_a_switch_report_the_drag() {
    let mut t = harness();
    let (on, seen) = (Cell::new(false), Cell::new((0, 0, 0.0f32)));
    let mut ui = |ui: &mut Ui| {
        let mut v = on.get();
        let r = Switch::new("Wi-Fi").show(ui, &mut v);
        on.set(v);
        let (a, b, d) = seen.get();
        seen.set((a + r.drag_started as i32, b + r.drag_stopped as i32, d + r.drag_delta.x));
    };
    t.settle(&mut ui);
    let r = t.find("Wi-Fi");
    let knob = vec2(r.right() - 34.0, r.center().y);
    t.drag(knob, knob + vec2(24.0, 0.0), &mut ui);
    t.settle(&mut ui);
    let (a, b, d) = seen.get();
    assert!(on.get() && (a, b) == (1, 1) && d > 15.0, "{a} {b} {d}");
}

/// The way to save only once, when a change is over: note that it changed, and wait until it is
/// let go.
#[test]
fn a_number_knows_when_it_is_let_go() {
    let mut t = harness();
    let (number, count, dirty, saved) = (Cell::new(5.0f64), Cell::new(5), Cell::new(false), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        ui.column(|ui| {
            let (mut n, mut c) = (number.get(), count.get());
            let a = NumberField::new().label("Width").range(0.0..=1000.0).show(ui, &mut n);
            let b = Stepper::new(0..=100).label("Guests").show(ui, &mut c);
            (number.set(n), count.set(c));
            dirty.set(dirty.get() || a.changed || b.changed);
            if dirty.get() && !a.pressed && !b.pressed {
                (dirty.set(false), saved.set(saved.get() + 1));
            }
        })
    };
    t.settle(&mut ui);
    let label = t.find("Width");
    let from = vec2(label.x + 12.0, label.y - 12.0);
    t.drag(from, from + vec2(120.0, 0.0), &mut ui);
    t.settle(&mut ui);
    assert!(number.get() > 20.0, "{}", number.get());
    assert_eq!(saved.get(), 1, "once, however far it went");
    // Held, the buttons repeat.
    t.move_to(t.ui.visible_rect(t.id_of("Guests").unwrap().with("more")).unwrap().center());
    t.press();
    for _ in 0..90 {
        t.step(DT, &mut ui);
    }
    assert!(count.get() > 8 && saved.get() == 1, "{} {}", count.get(), saved.get());
    t.release();
    t.settle(&mut ui);
    assert_eq!(saved.get(), 2);
}

/// Everything that saves on `changed` depends on it.
#[test]
fn pasting_with_the_menu_counts_as_a_change() {
    let mut t = harness();
    let (text, city, changes) = (RefCell::new(String::from("ab")), RefCell::new(String::new()), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        ui.column(|ui| {
            let r = TextField::new().label("Name").show(ui, &mut text.borrow_mut());
            changes.set(changes.get() + r.changed as i32);
            ComboBox::new(&["Paris", "Rome"]).label("City").free_text().show(ui, &mut city.borrow_mut());
            ui.button("Away");
        })
    };
    t.settle(&mut ui);
    t.ui.copy_text("xy");
    let paste = |t: &mut Harness, field: &str, ui: &mut dyn FnMut(&mut Ui)| {
        t.right_click_at(t.find(field).center(), ui);
        t.settle(ui);
        t.click("Paste", ui);
        t.settle(ui);
    };
    paste(&mut t, "Name", &mut ui);
    assert!(text.borrow().contains("xy"));
    assert_eq!(changes.get(), 1);
    // Copying changes nothing.
    t.right_click_at(t.find("Name").center(), &mut ui);
    t.settle(&mut ui);
    t.click("Select all", &mut ui);
    t.settle(&mut ui);
    assert_eq!(changes.get(), 1);
    paste(&mut t, "City", &mut ui);
    t.click("Away", &mut ui);
    t.settle(&mut ui);
    assert_eq!(*city.borrow(), "xy", "it is still there after leaving the field");
}

// --- Options do what they say ---------------------------------------------------

#[test]
fn a_chip_that_is_off_does_not_switch() {
    let mut t = harness();
    let (on, enabled) = (Cell::new(false), Cell::new(false));
    let mut ui = |ui: &mut Ui| {
        let mut v = on.get();
        Chip::new("Unread").enabled(enabled.get()).toggle(ui, &mut v);
        on.set(v);
    };
    t.settle(&mut ui);
    assert!(!t.get("Unread").unwrap().enabled);
    let faint = t.snapshot();
    t.click("Unread", &mut ui);
    assert!(!on.get());
    enabled.set(true);
    t.settle(&mut ui);
    assert!(t.snapshot().pixels() != faint.pixels(), "it does not look the same");
    t.click("Unread", &mut ui);
    assert!(on.get());
}

#[test]
fn all_fields_come_in_three_sizes() {
    let heights = |size: ControlSize| {
        let mut t = harness();
        let mut ui = |ui: &mut Ui| {
            ui.column(|ui| {
                TextField::new().placeholder("Text").control_size(size).show(ui, &mut String::new());
                TokenField::new().label("Tokens").control_size(size).show(ui, &mut vec!["one".into(), "two".into()]);
                ShortcutField::new().placeholder("Keys").control_size(size).show(ui, &mut None);
            })
        };
        t.settle(&mut ui);
        (["Text", "Tokens", "Keys"].map(|n| t.find(n).h), t.find("one").h)
    };
    let all = [ControlSize::Small, ControlSize::Medium, ControlSize::Large].map(heights);
    for (h, chip) in all {
        assert!(h.iter().all(|x| (x - h[0]).abs() < 0.6), "as high as each other: {h:?}");
        assert!(chip < h[0] - 3.0, "{chip} in {h:?}");
    }
    assert!(all[0].0[1] < all[1].0[1] && all[1].0[1] < all[2].0[1] && all[0].1 < all[1].1 && all[1].1 < all[2].1, "{all:?}");
    assert_eq!(all[1].1, 26.0);
}

#[test]
fn a_shortcut_field_has_the_corners_it_is_told() {
    let look = |radius: Option<f32>| {
        let mut t = harness();
        t.settle(&mut |ui| {
            let f = ShortcutField::new().placeholder("Keys").width(200.0);
            if let Some(r) = radius { f.radius(r) } else { f }.show(ui, &mut None);
        });
        t.snapshot()
    };
    assert!(look(None).pixels() != look(Some(0.0)).pixels());
}

/// What comes before counts as well.
#[test]
fn turning_a_widget_around_keeps_what_was_set() {
    let size = |build: &dyn Fn(&mut Ui)| {
        let mut t = harness();
        t.settle(&mut |ui| ui.row(|ui| ui.add(Node::new(Id::new("box"), Style::column().align(Align::Start)), |ui| build(ui))));
        t.ui.rect_of(Id::new("box")).unwrap().size()
    };
    // In both orders it is the same, and without a size it is the one of the widget.
    let slider = |s: fn(Slider) -> Slider| size(&move |ui| _ = s(Slider::new(0.0..=1.0)).show(ui, &mut 0.5)).y;
    assert_eq!([slider(|s| s.height(240.0).vertical()), slider(|s| s.vertical().height(240.0)), slider(|s| s.vertical())], [240.0, 240.0, 160.0]);
    let bar = |s: fn(ThickSlider) -> ThickSlider| size(&move |ui| _ = s(ThickSlider::new(0.0..=1.0)).show(ui, &mut 0.5));
    assert_eq!([bar(|s| s.width(222.0).horizontal()), bar(|s| s.horizontal().width(222.0))].map(|b| b.x), [222.0; 2]);
    assert!(bar(|s| s.horizontal()).y < 100.0);
    let group = |g: fn(RadioGroup) -> RadioGroup| size(&move |ui| _ = g(RadioGroup::new(["One", "Two"])).show(ui, &mut 0));
    let (one, other) = (group(|g| g.width(222.0).horizontal()), group(|g| g.horizontal().width(222.0)));
    assert!(one == other && one.x == 222.0, "{one:?} {other:?}");
    let id = || Id::new("it");
    // A card that shares the room of a row, pushed down a little.
    let mut t = harness();
    t.settle(&mut |ui| {
        ui.row(|ui| {
            Panel::card().grow(1.0).margin((0.0, 7.0, 0.0, 0.0)).material(Material::CLEAR).horizontal().id(id()).show(ui, |ui| {
                ui.label("Left");
                ui.label("Right");
            });
        })
    });
    let (card, a, b) = (t.ui.rect_of(id()).unwrap(), t.find("Left"), t.find("Right"));
    assert!(card.w > 400.0 && (card.y - 7.0).abs() < 0.6, "{card:?}");
    assert!(a.y == b.y && b.x > a.right(), "{a:?} {b:?}");
    // What runs backwards does so in both directions.
    let turned = |p: fn(Panel) -> Panel| {
        let mut t = harness();
        t.settle(&mut |ui| {
            p(Panel::card()).show(ui, |ui| {
                ui.label("Left");
                ui.label("Right");
            });
        });
        (t.find("Left"), t.find("Right"))
    };
    let (a, b) = (turned(|p| p.styled(|s| s.reverse()).horizontal()), turned(|p| p.horizontal().styled(|s| s.reverse())));
    assert!(a == b && a.0.x > a.1.x, "{a:?} {b:?}");
}

/// Dialogs of a Chinese window have no English left in them.
#[test]
fn selects_speak_the_language_of_the_window() {
    let mut t = harness();
    t.ui.set_locale(Locale::CHINESE);
    let days = ["一", "二", "三", "四"];
    t.settle(&mut |ui| {
        ui.column(|ui| {
            Select::new(&days).show(ui, &mut None);
            MultiSelect::new(&days).label("Days").show(ui, &mut vec![0, 1, 2]);
            Select::new(&days).placeholder("哪一天").show(ui, &mut None);
        })
    });
    assert!(t.get("请选择").is_some() && t.get("哪一天").is_some(), "{:?}", t.semantics());
    assert_eq!(t.get("Days").unwrap().value.as_deref(), Some("已选 3 项"));
}

// --- Time, theme and scale ---------------------------------------------------------

/// Nobody has read it then.
#[test]
fn a_toast_waits_while_the_window_is_hidden() {
    for calm in [false, true] {
        let mut t = harness();
        t.ui.set_reduced_motion(calm);
        let say = Cell::new(true);
        let mut ui = |ui: &mut Ui| {
            if say.replace(false) {
                ui.show_toast(Toast::new("Saved").duration(2.0));
            }
            // This program looks for news every second.
            ui.request_repaint_after(1.0);
        };
        t.step(DT, &mut ui);
        t.step(DT, &mut ui);
        t.window.hidden = true;
        for _ in 0..30 {
            t.step(1.0, &mut ui);
        }
        t.window.hidden = false;
        // As long as it was hidden is what the clock says now.
        t.step(if calm { 60.0 } else { DT }, &mut ui);
        t.run(1.0, &mut ui);
        assert!(t.get("Saved").is_some(), "it is still there, calm {calm}");
        t.run(2.5, &mut ui);
        t.step(2.0, &mut ui);
        t.settle(&mut ui);
        assert!(t.get("Saved").is_none(), "and goes when its time is over, calm {calm}");
    }
}

/// It has no end by itself, and nobody can see it turn.
#[test]
fn a_loading_toast_lets_a_hidden_window_sleep() {
    let mut t = harness();
    let say = Cell::new(true);
    let mut ui = |ui: &mut Ui| {
        if say.replace(false) {
            ui.show_toast(Toast::loading("Uploading").duration(30.0));
        }
    };
    t.run(0.5, &mut ui);
    assert!(t.animating);
    t.window.hidden = true;
    t.step(1.0, &mut ui);
    let frames = t.idle(60.0, &mut ui);
    assert!(frames < 5, "{frames} frames for nobody");
    t.window.hidden = false;
    t.run(0.5, &mut ui);
    assert!(t.get("Uploading").is_some() && t.animating, "it goes on");
}

/// A new look may come from another thread, when nothing else draws a frame.
#[test]
fn a_new_look_is_drawn_and_then_the_window_rests() {
    type Set = fn(&mut Ui);
    let all: [Set; 8] = [
        |ui| ui.set_scheme(Scheme::Light),
        |ui| ui.set_accent(Some(Color::hex(0xFF3366))),
        |ui| ui.set_glass_density(0.9),
        |ui| ui.set_quality(Quality::Balanced),
        |ui| ui.set_material(Material::FROSTED),
        // One after the other in the same frame: the last one counts.
        |ui| {
            ui.set_accent(None);
            ui.set_accent(Some(Color::hex(0xFF3366)));
        },
        |ui| {
            ui.set_scheme(Scheme::Auto);
            ui.set_scheme(Scheme::Light);
        },
        // No number at all.
        |ui| ui.set_accent(Some(Color::rgb(f32::NAN, 0.5, 0.5))),
    ];
    for (n, set) in all.into_iter().enumerate() {
        let mut t = harness();
        t.ui.set_accent(Some(Color::hex(0x3366FF)));
        t.settle(&mut |ui| _ = ui.button("Go"));
        assert!(!t.animating);
        // In every frame, as some programs do.
        let mut ui = |ui: &mut Ui| {
            set(ui);
            ui.button("Go");
        };
        t.step(DT, &mut ui);
        assert!(t.animating, "{n}: nobody would see it");
        t.settle(&mut ui);
        t.step(DT, &mut ui);
        assert!(!t.animating, "{n}: it goes on for ever");
    }
}

#[test]
fn a_drop_zone_follows_the_theme() {
    let see = |mut t: Harness, theme: f32, given: Option<f32>| {
        t.ui.set_scheme(Scheme::Dark);
        t.background(Background::color(Color::hex(0x30343C)));
        t.ui.customize_theme(move |t| *t = t.clone().scaled(theme));
        t.settle(&mut |ui| {
            Container::new(Style::column().fill().padding(20.0 * theme)).show(ui, |ui| {
                let zone = DropZone::new().title("Here");
                if let Some(h) = given { zone.min_height(h) } else { zone }.show(ui);
            })
        });
        (t.find("Here"), t.snapshot())
    };
    let (small, a) = see(Harness::with_scale(400.0, 240.0, 1.5), 1.0, None);
    let (large, b) = see(Harness::new(600.0, 360.0), 1.5, None);
    assert!(small.h >= 136.0 && (small.h * 1.5 - large.h).abs() < 1.0, "{small:?} {large:?}");
    // The thin dashes at the edge are the same in every theme.
    let inside = large.expand(-8.0);
    let within = |i: usize| inside.contains(vec2((i / 4 % 600) as f32, (i / 4 / 600) as f32));
    let off = a.pixels().iter().zip(b.pixels()).enumerate().filter(|(i, (a, b))| a.abs_diff(**b) > 24 && within(*i)).count() as f32 / a.pixels().len() as f32;
    assert!(off < 0.004, "{off}");
    // What the program gives stays.
    assert_eq!(see(Harness::new(600.0, 360.0), 1.5, Some(260.0)).0.h, 260.0);
}

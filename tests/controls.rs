//! Switches, choices, sliders and other controls.
use std::cell::{Cell, RefCell};
use synex_ui::input::Event;
use synex_ui::{prelude::*, testing::Harness};

const FRAME: f32 = 1.0 / 60.0;
const NONE: Modifiers = Modifiers::NONE;

/// Tab once, so that the first control has the keyboard.
fn tab(t: &mut Harness, ui: &mut dyn FnMut(&mut Ui)) {
    t.settle(ui);
    t.key(NONE, Key::Tab, ui);
}

fn value(t: &Harness, label: &str) -> String {
    t.get(label).and_then(|s| s.value).unwrap_or_default()
}

fn press_at(t: &mut Harness, p: Vec2, ui: &mut dyn FnMut(&mut Ui)) {
    t.move_to(p);
    t.step(FRAME, ui);
    t.press();
    t.step(FRAME, ui);
}

fn double_click(t: &mut Harness, p: Vec2, ui: &mut dyn FnMut(&mut Ui)) {
    for _ in 0..2 {
        press_at(t, p, ui);
        t.release();
        t.step(FRAME, ui);
    }
    t.settle(ui);
}

// --- On and off --------------------------------------------------------------

#[test]
fn switch_reacts_to_click_label_drag_and_keys() {
    let mut t = Harness::new(300.0, 100.0);
    let (on, changes) = (Cell::new(false), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        let mut v = on.get();
        if ui.switch("Wi-Fi", &mut v).changed() {
            changes.set(changes.get() + 1);
        }
        on.set(v);
    };
    t.settle(&mut ui);
    let row = t.find("Wi-Fi");
    let knob = vec2(row.right() - 27.0, row.center().y);
    t.click_at(knob, &mut ui);
    assert!(on.get() && t.get("Wi-Fi").unwrap().toggled == Some(true));
    t.click_at(vec2(row.x + 10.0, knob.y), &mut ui);
    assert!(!on.get(), "the label works as well");
    // Dragging across switches once, dragging and coming back does nothing.
    t.drag(knob - vec2(10.0, 0.0), knob + vec2(30.0, 0.0), &mut ui);
    assert!(on.get() && changes.get() == 3);
    press_at(&mut t, knob, &mut ui);
    for x in [-30.0, 4.0] {
        t.move_to(knob + vec2(x, 0.0));
        t.step(FRAME, &mut ui);
    }
    t.release();
    t.settle(&mut ui);
    assert!(on.get() && changes.get() == 3);
    tab(&mut t, &mut ui);
    t.key(NONE, Key::Space, &mut ui);
    assert!(!on.get());
    t.key(NONE, Key::Enter, &mut ui);
    assert!(on.get() && changes.get() == 5);
}

#[test]
fn disabled_controls_do_nothing() {
    let mut t = Harness::new(500.0, 400.0);
    let (a, b, c, d) = (Cell::new(false), Cell::new(0), Cell::new(0.5), Cell::new(3));
    let mut ui = |ui: &mut Ui| {
        let (mut va, mut vb, mut vc, mut vd) = (a.get(), b.get(), c.get(), d.get());
        Switch::new("switch").enabled(false).show(ui, &mut va);
        Checkbox::new("check").enabled(false).show(ui, &mut va);
        ToggleButton::new("toggle").enabled(false).show(ui, &mut va);
        Segmented::new(["A", "B"]).enabled(false).show(ui, &mut vb);
        RadioGroup::new(["C", "D"]).enabled(false).show(ui, &mut vb);
        Slider::new(0.0..=1.0).label("slider").enabled(false).show(ui, &mut vc);
        Knob::new(0.0..=1.0).label("knob").enabled(false).show(ui, &mut vc);
        Stepper::new(0..=9).label("stepper").enabled(false).show(ui, &mut vd);
        a.set(va);
        b.set(vb);
        c.set(vc);
        d.set(vd);
    };
    t.settle(&mut ui);
    for l in ["switch", "check", "toggle", "B", "D", "slider", "Increase stepper"] {
        let r = t.find(l);
        t.click_at(r.at(0.9, 0.5), &mut ui);
        assert!(!t.get(l).unwrap().enabled, "{l}");
    }
    let knob = t.find("knob").center();
    t.drag(knob, knob - vec2(0.0, 60.0), &mut ui);
    t.event(Event::Wheel(vec2(0.0, 60.0)));
    t.settle(&mut ui);
    for key in [Key::Tab, Key::Space, Key::Right] {
        t.key(NONE, key, &mut ui);
    }
    assert_eq!((a.get(), b.get(), c.get(), d.get()), (false, 0, 0.5, 3));
}

#[test]
fn checkbox_and_its_mixed_state() {
    let mut t = Harness::new(300.0, 200.0);
    let (plain, all, three) = (Cell::new(false), Cell::new(false), Cell::new(None::<bool>));
    let mut ui = |ui: &mut Ui| {
        let (mut p, mut a, mut m) = (plain.get(), all.get(), three.get());
        ui.checkbox("plain", &mut p);
        Checkbox::new("all").mixed(!a).show(ui, &mut a);
        Checkbox::new("three").show_mixed(ui, &mut m);
        plain.set(p);
        all.set(a);
        three.set(m);
    };
    t.settle(&mut ui);
    assert_eq!(value(&t, "all"), "mixed");
    assert_eq!(t.get("three").unwrap().toggled, None);
    for _ in 0..3 {
        t.click("plain", &mut ui);
    }
    assert!(plain.get());
    t.click("all", &mut ui);
    assert!(all.get(), "a click on a mixed box ticks it");
    t.click("three", &mut ui);
    assert_eq!(three.get(), Some(true));
    t.click("three", &mut ui);
    assert_eq!(three.get(), Some(false));
    // In a column the box is only as wide as its content.
    let r = t.find("plain");
    assert!(r.w < 120.0, "{r:?}");
}

// --- One of several ----------------------------------------------------------

#[test]
fn radio_works_for_any_value() {
    #[derive(Clone, Debug, PartialEq)]
    enum Shape {
        Circle,
        Named(String),
    }
    let mut t = Harness::new(300.0, 200.0);
    let shape = RefCell::new(Shape::Circle);
    let mut ui = |ui: &mut Ui| {
        let mut s = shape.borrow_mut();
        ui.radio("circle", &mut *s, Shape::Circle);
        ui.radio("star", &mut *s, Shape::Named("star".into()));
    };
    t.settle(&mut ui);
    t.click("star", &mut ui);
    assert_eq!(t.get("star").unwrap().toggled, Some(true));
    assert_eq!(t.get("circle").unwrap().toggled, Some(false));
    t.key(NONE, Key::Tab, &mut ui);
    t.key(NONE, Key::Space, &mut ui);
    assert_eq!(*shape.borrow(), Shape::Circle);
}

#[test]
fn radio_group_is_one_tab_stop_with_arrow_keys() {
    let mut t = Harness::new(300.0, 300.0);
    let (sel, changes, after) = (Cell::new(1), Cell::new(0), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        let mut s = sel.get();
        if RadioGroup::new(["A", "B", "C"]).label("group").show(ui, &mut s).changed() {
            changes.set(changes.get() + 1);
        }
        sel.set(s);
        if ui.button("after").clicked() {
            after.set(after.get() + 1);
        }
    };
    tab(&mut t, &mut ui);
    for (key, to) in [(Key::Down, 2), (Key::Down, 0), (Key::Up, 2), (Key::Left, 1), (Key::Home, 0), (Key::End, 2)] {
        t.key(NONE, key, &mut ui);
        assert_eq!(sel.get(), to, "{key:?}");
    }
    assert_eq!(changes.get(), 6);
    assert_eq!(value(&t, "group"), "C");
    t.key(NONE, Key::Tab, &mut ui);
    t.key(NONE, Key::Enter, &mut ui);
    assert_eq!(after.get(), 1, "Tab leaves the group");
    // The keyboard follows a click.
    t.click("A", &mut ui);
    t.key(NONE, Key::Right, &mut ui);
    assert_eq!((sel.get(), changes.get()), (1, 8));
}

#[test]
fn segmented_by_click_drag_and_keys() {
    let mut t = Harness::new(400.0, 100.0);
    let (sel, changes) = (Cell::new(0), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        let mut s = sel.get();
        if Segmented::new(["A", "B", "C", "D"]).label("view").show(ui, &mut s).changed() {
            changes.set(changes.get() + 1);
        }
        sel.set(s);
    };
    t.settle(&mut ui);
    t.click("C", &mut ui);
    assert_eq!((sel.get(), value(&t, "view")), (2, "C".into()));
    // Take the highlight along, also from its edge.
    let from = t.find("C").at(0.9, 0.5);
    let to = t.find("A").at(0.9, 0.5);
    t.drag(from, to, &mut ui);
    assert_eq!(sel.get(), 0);
    // Far outside it stops at the last one.
    let from = t.find("A").center();
    t.drag(from, vec2(900.0, 300.0), &mut ui);
    assert_eq!((sel.get(), changes.get()), (3, 3));
    for (key, to) in [(Key::Right, 3), (Key::Left, 2), (Key::Home, 0), (Key::Left, 0), (Key::End, 3)] {
        t.key(NONE, key, &mut ui);
        assert_eq!(sel.get(), to, "{key:?}");
    }
    // Space has no place, so it must not pick anything.
    t.move_to(t.find("A").center());
    t.key(NONE, Key::Space, &mut ui);
    assert_eq!(sel.get(), 3);
}

#[test]
fn segments_are_equal_or_fit_and_can_be_icons_only() {
    let mut t = Harness::new(500.0, 200.0);
    let mut ui = |ui: &mut Ui| {
        ui.row(|ui| Segmented::new(["i", "a long one"]).show(ui, &mut 0));
        ui.row(|ui| Segmented::new(["j", "another long one"]).fit().show(ui, &mut 0));
        ui.row(|ui| Segmented::new(["list", "grid"]).icons([icons::LIST]).hide_labels().show(ui, &mut 5));
    };
    t.settle(&mut ui);
    assert!((t.find("i").w - t.find("a long one").w).abs() <= 1.0);
    assert!(t.find("another long one").w > t.find("j").w * 2.0);
    assert!(t.find("list").w > 0.0 && t.find("grid").w > 0.0);
}

#[test]
fn toggles_are_independent() {
    let mut t = Harness::new(400.0, 200.0);
    let v = RefCell::new([false; 3]);
    let mut ui = |ui: &mut Ui| {
        let [a, b, c] = &mut *v.borrow_mut();
        ToggleGroup::new().show(ui, |bar| {
            bar.toggle(icons::BOLD, "Bold", a);
            bar.separator();
            bar.toggle(icons::ITALIC, "Italic", b);
        });
        ui.toggle_button("Mute", c);
    };
    t.settle(&mut ui);
    for l in ["Bold", "Italic", "Mute", "Bold"] {
        t.click(l, &mut ui);
    }
    assert_eq!(*v.borrow(), [false, true, true]);
    assert_eq!(t.get("Italic").unwrap().toggled, Some(true));
}

// --- Sliders -----------------------------------------------------------------

/// A slider over the whole width of a 400 px window. Its knob goes from 14 to 386.
fn slide(t: &mut Harness, v: &Cell<f32>, f: impl Fn() -> Slider, act: impl FnOnce(&mut Harness, &mut dyn FnMut(&mut Ui))) {
    let mut ui = |ui: &mut Ui| {
        let mut x = v.get();
        f().label("s").show(ui, &mut x);
        v.set(x);
    };
    t.settle(&mut ui);
    act(t, &mut ui);
}

fn track(v: f32) -> Vec2 {
    // The track lies below the line with the label.
    vec2(14.0 + 372.0 * v, 35.0)
}

#[test]
fn slider_by_drag_click_and_double_click() {
    let mut t = Harness::new(400.0, 200.0);
    let v = Cell::new(0.25);
    slide(&mut t, &v, || Slider::new(0.0..=1.0).default_value(0.4), |t, ui| {
        // Grabbing the knob off its middle must not move it.
        press_at(t, track(0.25) + vec2(8.0, 0.0), ui);
        assert_eq!(v.get(), 0.25);
        t.move_to(track(0.5) + vec2(8.0, 0.0));
        t.step(FRAME, ui);
        assert!((v.get() - 0.5).abs() < 0.002, "{}", v.get());
        t.move_to(track(3.0));
        t.step(FRAME, ui);
        assert_eq!(v.get(), 1.0);
        t.release();
        t.settle(ui);
        t.click_at(track(0.75), ui);
        assert!((v.get() - 0.75).abs() < 0.002);
        assert_eq!(value(t, "s"), "0.75");
        t.run(0.5, ui);
        double_click(t, track(0.1), ui);
        assert_eq!(v.get(), 0.4);
    });
}

#[test]
fn without_a_default_a_quick_second_press_still_drags() {
    let mut t = Harness::new(400.0, 300.0);
    let (v, k) = (Cell::new(0.25), Cell::new(0.25));
    let mut ui = |ui: &mut Ui| {
        let (mut a, mut b) = (v.get(), k.get());
        ui.slider("s", &mut a, 0.0..=1.0);
        ui.knob("k", &mut b, 0.0..=1.0);
        v.set(a);
        k.set(b);
    };
    t.settle(&mut ui);
    let knob = t.find("k").center();
    for (from, to) in [(track(0.25), track(0.5)), (knob, knob - vec2(0.0, 40.0))] {
        press_at(&mut t, from, &mut ui);
        t.release();
        t.step(FRAME, &mut ui);
        press_at(&mut t, from, &mut ui);
        t.move_to(to);
        t.step(FRAME, &mut ui);
        t.release();
        t.settle(&mut ui);
    }
    assert!((v.get() - 0.5).abs() < 0.002, "slider {}", v.get());
    assert!((k.get() - 0.5).abs() < 0.002, "knob {}", k.get());
}

#[test]
fn slider_keys_and_steps() {
    let mut t = Harness::new(400.0, 200.0);
    let v = Cell::new(4.0);
    slide(&mut t, &v, || Slider::new(0.0..=10.0).step(3.0).ticks(), |t, ui| {
        t.key(NONE, Key::Tab, ui);
        // 10 does not fit the steps but is the end of the range.
        for (key, to) in [(Key::Right, 6.0), (Key::Up, 9.0), (Key::Right, 10.0), (Key::Right, 10.0), (Key::Left, 6.0), (Key::Home, 0.0), (Key::Left, 0.0), (Key::End, 10.0)] {
            t.key(NONE, key, ui);
            assert_eq!(v.get(), to, "{key:?}");
        }
        t.click_at(track(0.33), ui);
        assert_eq!(v.get(), 3.0);
    });
    slide(&mut t, &v, || Slider::new(0.0..=200.0), |t, ui| {
        t.key(NONE, Key::Tab, ui);
        t.key(NONE, Key::PageUp, ui);
        assert_eq!(v.get(), 23.0);
        t.key(NONE, Key::Left, ui);
        t.key(Modifiers::SHIFT, Key::Left, ui);
        assert_eq!(v.get(), 1.0);
    });
}

#[test]
fn slider_leaves_values_alone_until_it_is_used() {
    let mut t = Harness::new(400.0, 200.0);
    let v = Cell::new(3.3);
    slide(&mut t, &v, || Slider::new(0.0..=10.0).step(1.0), |t, ui| {
        // Pressing the knob without moving it.
        press_at(t, track(0.33), ui);
        t.release();
        t.settle(ui);
        assert_eq!(v.get(), 3.3);
    });
    v.set(99.0);
    slide(&mut t, &v, || Slider::new(0.0..=10.0), |t, ui| {
        t.settle(ui);
        assert_eq!((v.get(), value(t, "s")), (99.0, "10.0".into()));
    });
}

#[test]
fn slider_survives_nonsense() {
    let (inf, nan) = (f32::INFINITY, f32::NAN);
    #[allow(clippy::reversed_empty_ranges)]
    let ranges = [0.0..=0.0, 5.0..=-5.0, nan..=nan, -inf..=inf, f32::MIN..=f32::MAX, 0.0..=1.0e-30];
    let mut t = Harness::new(200.0, 100.0);
    for range in ranges {
        for step in [0.0, -1.0, nan, inf, 1.0e-20, 0.3] {
            for start in [nan, inf, 0.0] {
                let v = Cell::new(start);
                slide(&mut t, &v, || Slider::new(range.clone()).step(step).ticks().default_value(nan).fill_from(nan), |t, ui| {
                    t.drag(vec2(50.0, 35.0), vec2(120.0, 35.0), ui);
                    t.key(NONE, Key::Tab, ui);
                    t.key(NONE, Key::Right, ui);
                    t.key(NONE, Key::PageDown, ui);
                    t.settle(ui);
                    assert!(v.get().is_finite(), "{range:?} {step} {start}");
                    assert!(!t.animating);
                });
            }
        }
    }
}

#[test]
fn thick_slider_drags_relatively_and_jumps_on_click() {
    let mut t = Harness::new(300.0, 300.0);
    let v = Cell::new(0.5);
    let mut ui = |ui: &mut Ui| {
        let mut x = v.get();
        ui.row(|ui| ThickSlider::new(0.0..=1.0).label("light").icon(icons::SUN).height(200.0).show(ui, &mut x));
        v.set(x);
    };
    t.settle(&mut ui);
    let r = t.find("light");
    assert_eq!(r.h, 200.0);
    t.drag(r.at(0.5, 0.9), r.at(0.5, 0.8), &mut ui);
    assert!((v.get() - 0.6).abs() < 0.01, "{}", v.get());
    t.click_at(r.at(0.5, 0.75), &mut ui);
    assert!((v.get() - 0.25).abs() < 0.01);
    t.drag(r.at(0.5, 0.5), vec2(r.center().x, -500.0), &mut ui);
    assert_eq!(v.get(), 1.0);
    t.key(NONE, Key::Tab, &mut ui);
    t.move_to(r.at(0.5, 0.75));
    t.key(NONE, Key::Enter, &mut ui);
    assert_eq!(v.get(), 1.0, "Enter is no click at the pointer");
    t.key(NONE, Key::PageDown, &mut ui);
    assert!((v.get() - 0.9).abs() < 1e-4);
}

#[test]
fn range_slider_knobs_cannot_cross() {
    let mut t = Harness::new(400.0, 200.0);
    let v = Cell::new((0.2, 0.6));
    let gap = Cell::new(0.0);
    let mut ui = |ui: &mut Ui| {
        let mut x = v.get();
        RangeSlider::new(0.0..=1.0).label("s").min_gap(gap.get()).show(ui, &mut x);
        v.set(x);
    };
    t.settle(&mut ui);
    let close = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 0.003 && (a.1 - b.1).abs() < 0.003;
    t.drag(track(0.2), track(0.4), &mut ui);
    assert!(close(v.get(), (0.4, 0.6)), "{:?}", v.get());
    t.drag(track(0.4), track(0.9), &mut ui);
    assert!(close(v.get(), (0.6, 0.6)), "{:?}", v.get());
    // On top of each other, the direction decides which one moves.
    t.run(0.5, &mut ui);
    t.drag(track(0.6), track(0.8), &mut ui);
    assert!(close(v.get(), (0.6, 0.8)), "{:?}", v.get());
    v.set((0.6, 0.6));
    t.run(0.5, &mut ui);
    t.drag(track(0.6), track(0.1), &mut ui);
    assert!(close(v.get(), (0.1, 0.6)), "{:?}", v.get());
    // The nearer knob comes to a click on the track.
    t.click_at(track(0.9), &mut ui);
    assert!(close(v.get(), (0.1, 0.9)));
    gap.set(0.2);
    t.drag(track(0.1), track(1.0), &mut ui);
    assert!(close(v.get(), (0.7, 0.9)), "{:?}", v.get());
    t.key(NONE, Key::End, &mut ui);
    assert!(close(v.get(), (0.7, 0.9)));
    t.key(NONE, Key::Tab, &mut ui);
    t.key(NONE, Key::Home, &mut ui);
    assert!(close(v.get(), (0.7, 0.9)), "the upper knob keeps its distance: {:?}", v.get());
    assert_eq!((value(&t, "s min"), value(&t, "s max")), ("0.70".into(), "0.90".into()));
    // Values in the wrong order come back sorted.
    v.set((0.9, f32::NAN));
    t.settle(&mut ui);
    t.key(NONE, Key::Left, &mut ui);
    assert!(v.get().0 <= v.get().1);
}

#[test]
fn a_dragged_slider_shows_its_value_and_scrolls_nothing() {
    let mut t = Harness::new(300.0, 200.0);
    let v = Cell::new(0.5);
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().height(200.0).content(|s| s.padding(20.0)).show(ui, |ui| {
            let mut x = v.get();
            ui.slider("s", &mut x, 0.0..=1.0);
            v.set(x);
            ui.space(400.0);
        })
    };
    t.settle(&mut ui);
    let before = t.find("s");
    t.key(NONE, Key::Tab, &mut ui);
    t.move_to(before.center());
    t.key(NONE, Key::End, &mut ui);
    t.settle(&mut ui);
    assert_eq!((v.get(), t.find("s")), (1.0, before));
    press_at(&mut t, before.center(), &mut ui);
    t.settle(&mut ui);
    assert!(!t.animating, "holding still is no reason to repaint");
}

// --- Numbers -----------------------------------------------------------------

#[test]
fn stepper_clicks_repeats_and_stops() {
    let mut t = Harness::new(400.0, 100.0);
    let v = Cell::new(3);
    let mut ui = |ui: &mut Ui| {
        let mut x = v.get();
        ui.stepper("n", &mut x, 0..=1000);
        v.set(x);
    };
    t.settle(&mut ui);
    t.click("Increase n", &mut ui);
    t.click("Decrease n", &mut ui);
    t.click("Decrease n", &mut ui);
    assert_eq!((v.get(), value(&t, "n")), (2, "2".into()));
    // Held: the second second brings more than the first.
    let p = t.find("Increase n").center();
    press_at(&mut t, p, &mut ui);
    t.run(1.0, &mut ui);
    let first = v.get() - 2;
    t.run(1.0, &mut ui);
    let second = v.get() - 2 - first;
    assert!(first >= 4 && second > first * 2, "{first} then {second}");
    // Leaving the button pauses.
    t.move_to(p + vec2(0.0, 60.0));
    t.step(FRAME, &mut ui);
    let paused = v.get();
    t.run(0.5, &mut ui);
    assert_eq!(v.get(), paused);
    t.release();
    t.settle(&mut ui);
    for (key, by) in [(Key::Up, 1), (Key::Left, -1), (Key::PageUp, 10)] {
        let before = v.get();
        t.key(NONE, key, &mut ui);
        assert_eq!(v.get(), before + by);
    }
    t.key(NONE, Key::End, &mut ui);
    t.click("Increase n", &mut ui);
    assert_eq!(v.get(), 1000);
    t.key(NONE, Key::Home, &mut ui);
    t.click("Decrease n", &mut ui);
    assert_eq!(v.get(), 0);
}

#[test]
fn stepper_at_the_limits_of_i32() {
    let mut t = Harness::new(600.0, 100.0);
    let v = Cell::new(i32::MAX - 1);
    #[allow(clippy::reversed_empty_ranges)]
    let ranges = [i32::MIN..=i32::MAX, i32::MAX..=i32::MIN];
    let i = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        let mut x = v.get();
        Stepper::new(ranges[i.get()].clone()).step(i32::MIN).label("n").show(ui, &mut x);
        v.set(x);
    };
    for k in 0..2 {
        i.set(k);
        v.set(i32::MAX - 1);
        t.settle(&mut ui);
        t.click("Increase n", &mut ui);
        assert_eq!(v.get(), i32::MAX);
        for _ in 0..3 {
            t.click("Decrease n", &mut ui);
        }
        assert_eq!(v.get(), i32::MIN);
    }
}

#[test]
fn rating_by_click_and_keys() {
    let mut t = Harness::new(400.0, 200.0);
    let (whole, half, fixed) = (Cell::new(2.0), Cell::new(0.0), Cell::new(4.3));
    let mut ui = |ui: &mut Ui| {
        let (mut a, mut b, mut c) = (whole.get(), half.get(), fixed.get());
        ui.row(|ui| Rating::new(5).label("whole").show(ui, &mut a));
        ui.row(|ui| Rating::new(5).label("half").half_steps().show(ui, &mut b));
        ui.row(|ui| Rating::new(5).label("fixed").read_only().show(ui, &mut c));
        whole.set(a);
        half.set(b);
        fixed.set(c);
    };
    t.settle(&mut ui);
    let at = |t: &Harness, l: &str, star: f32| t.find(l).at(star / 5.0, 0.5);
    t.click_at(at(&t, "whole", 3.5), &mut ui);
    assert_eq!((whole.get(), value(&t, "whole")), (4.0, "4 / 5".into()));
    t.click_at(at(&t, "whole", 3.5), &mut ui);
    assert_eq!(whole.get(), 0.0, "the same star again takes it back");
    t.click_at(at(&t, "half", 2.3), &mut ui);
    assert_eq!(half.get(), 2.5);
    t.key(NONE, Key::Right, &mut ui);
    t.key(NONE, Key::Right, &mut ui);
    assert_eq!(half.get(), 3.5);
    t.key(NONE, Key::End, &mut ui);
    assert_eq!(half.get(), 5.0);
    t.click_at(at(&t, "fixed", 1.5), &mut ui);
    assert_eq!((fixed.get(), value(&t, "fixed")), (4.3, "4.3 / 5".into()));
}

#[test]
fn knob_by_drag_wheel_and_double_click() {
    let mut t = Harness::new(300.0, 200.0);
    let v = Cell::new(20.0);
    let mut ui = |ui: &mut Ui| {
        let mut x = v.get();
        Knob::new(0.0..=100.0).step(1.0).label("gain").default_value(50.0).show(ui, &mut x);
        v.set(x);
    };
    t.settle(&mut ui);
    let c = t.find("gain").center();
    t.drag(c, c - vec2(0.0, 80.0), &mut ui);
    assert_eq!(v.get(), 70.0);
    t.drag(c, c + vec2(0.0, 900.0), &mut ui);
    assert_eq!(v.get(), 0.0);
    // The wheel works once the pointer has been there for a moment.
    t.move_to(c);
    t.step(FRAME, &mut ui);
    t.event(Event::Wheel(vec2(0.0, 60.0)));
    t.step(FRAME, &mut ui);
    assert_eq!(v.get(), 0.0, "still part of scrolling the page");
    t.run(0.4, &mut ui);
    for _ in 0..3 {
        t.event(Event::Wheel(vec2(0.0, 60.0)));
        t.step(FRAME, &mut ui);
    }
    assert_eq!(v.get(), 3.0);
    double_click(&mut t, c, &mut ui);
    assert_eq!(v.get(), 50.0);
    t.key(NONE, Key::Up, &mut ui);
    t.key(NONE, Key::PageDown, &mut ui);
    assert_eq!(v.get(), 41.0);
}

// --- Everything --------------------------------------------------------------

/// One of each.
fn all(ui: &mut Ui, on: &mut bool, i: &mut usize, v: &mut f32, n: &mut i32) {
    Switch::new("switch").description("with a longer explanation that has to wrap").show(ui, on);
    Checkbox::new("checkbox with a rather long label that wraps").show(ui, on);
    RadioGroup::new(["one", "two", "three"]).horizontal().show(ui, i);
    Segmented::new(["first", "second one", "third"]).icons([icons::LIST; 3]).show(ui, i);
    ToggleButton::new("toggle").icon(icons::STAR).show(ui, on);
    ToggleGroup::new().show(ui, |bar| {
        bar.toggle(icons::BOLD, "bold", on);
        bar.toggle(icons::ITALIC, "italic", on);
    });
    Slider::new(0.0..=1.0).label("a slider with a long label that does not fit").icons(icons::SUN, icons::MOON).show(ui, v);
    ui.range_slider("range", &mut (*v * 0.5, *v), 0.0..=1.0);
    ThickSlider::new(0.0..=1.0).horizontal().label("thick").show(ui, v);
    Slider::new(0.0..=1.0).vertical().label("vertical").show(ui, v);
    ui.stepper("stepper", n, 0..=100);
    ui.rating("rating", v);
    ui.knob("knob", v, 0.0..=1.0);
}

#[test]
fn everything_comes_to_rest() {
    let mut t = Harness::new(400.0, 1100.0);
    let (mut on, mut i, mut v, mut n) = (false, 0, 0.3, 9);
    let mut ui = |ui: &mut Ui| all(ui, &mut on, &mut i, &mut v, &mut n);
    t.settle(&mut ui);
    assert!(!t.animating);
    let labels = ["switch", "three", "third", "toggle", "italic", "range", "thick", "vertical", "Increase stepper", "rating", "knob"];
    for l in labels {
        let p = t.find(l).at(0.8, 0.5);
        t.move_to(p);
        t.press();
        t.step(FRAME, &mut ui);
        t.release();
        t.run(1.6, &mut ui);
        assert!(!t.animating, "{l} keeps moving");
    }
    for _ in 0..16 {
        t.key(NONE, Key::Tab, &mut ui);
        t.run(1.0, &mut ui);
        assert!(!t.animating);
    }
}

#[test]
fn everything_fits_into_a_narrow_box() {
    let mut t = Harness::new(240.0, 1300.0);
    let (mut on, mut i, mut v, mut n) = (false, 0, 0.3, 9);
    let mut ui = |ui: &mut Ui| all(ui, &mut on, &mut i, &mut v, &mut n);
    t.settle(&mut ui);
    for s in t.semantics() {
        let Some(id) = t.id_of(&s.label) else { continue };
        let r = t.ui.rect_of(id).unwrap_or_default();
        assert!(r.x >= -0.5 && r.right() <= 240.5, "{} {r:?}", s.label);
    }
}

#[test]
fn reduced_motion_needs_no_time() {
    let mut t = Harness::new(400.0, 1100.0);
    t.ui.set_reduced_motion(true);
    let on = Cell::new(false);
    let (mut i, mut v, mut n) = (0, 0.3, 9);
    let mut ui = |ui: &mut Ui| {
        let mut o = on.get();
        all(ui, &mut o, &mut i, &mut v, &mut n);
        on.set(o);
    };
    t.settle(&mut ui);
    on.set(true);
    t.step(FRAME, &mut ui);
    assert!(!t.animating);
}

#[test]
fn state_follows_items_when_a_list_is_reordered() {
    let mut t = Harness::new(300.0, 300.0);
    let items = RefCell::new(vec![("a", true, 1), ("b", false, 9), ("c", true, 5)]);
    let mut ui = |ui: &mut Ui| {
        for (name, on, n) in items.borrow_mut().iter_mut() {
            ui.push_id(*name, |ui| {
                ui.switch("on", on);
                ui.stepper("n", n, 0..=9);
            });
        }
    };
    t.settle(&mut ui);
    items.borrow_mut().rotate_left(1);
    // One more frame because the layout changed; nothing may slide or roll.
    t.step(FRAME, &mut ui);
    t.step(FRAME, &mut ui);
    assert!(!t.animating);
}

#[test]
fn empty_and_endless_input() {
    let mut t = Harness::new(400.0, 300.0);
    let long: String = "很长的文字 long ".repeat(400);
    let (mut none, mut nan) = (usize::MAX, f32::NAN);
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().height(300.0).show(ui, |ui| {
            let nothing: [&str; 0] = [];
            Segmented::new(nothing).show(ui, &mut none);
            RadioGroup::new(nothing).show(ui, &mut none);
            Rating::new(0).label("no stars").show(ui, &mut nan);
            Rating::new(usize::MAX).show(ui, &mut f32::INFINITY.clone());
            ToggleGroup::new().show(ui, |_| {});
            ui.switch("", &mut false);
            ui.checkbox(&*long, &mut true);
            ui.slider(&*long, &mut 0.5, 0.0..=1.0);
            Stepper::new(0..=9).label(&*long).format(|_| "x".repeat(500)).show(ui, &mut 3);
            Segmented::new([&*long, ""]).show(ui, &mut 0);
        })
    };
    tab(&mut t, &mut ui);
    for y in [20.0, 100.0, 180.0, 260.0] {
        t.click_at(vec2(100.0, y), &mut ui);
        t.key(NONE, Key::Down, &mut ui);
    }
}

#[test]
fn ten_thousand_options() {
    let many: Vec<String> = (0..10_000).map(|i| i.to_string()).collect();
    let mut sel = usize::MAX;
    let mut t = Harness::new(400.0, 300.0);
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().height(300.0).show(ui, |ui| {
            Segmented::new(many.iter().map(|s| &**s)).show(ui, &mut sel);
            RadioGroup::new(many.iter().map(|s| &**s)).show(ui, &mut sel);
        })
    };
    t.step(FRAME, &mut ui);
    t.key(NONE, Key::Tab, &mut ui);
    t.key(NONE, Key::End, &mut ui);
    assert_eq!(sel, 9_999);
}

#[test]
fn a_hidden_label_is_only_spoken() {
    let mut t = Harness::new(400.0, 500.0);
    let (v, range, n) = (Cell::new(0.4), Cell::new((0.2, 0.6)), Cell::new(3));
    let hidden = Cell::new(false);
    let mut ui = |ui: &mut Ui| {
        let (mut a, mut b, mut c) = (v.get(), range.get(), n.get());
        if hidden.get() {
            Slider::new(0.0..=1.0).hidden_label("Volume").id(Id::new("a")).show(ui, &mut a);
            RangeSlider::new(0.0..=1.0).hidden_label("Price").id(Id::new("b")).show(ui, &mut b);
            Knob::new(0.0..=1.0).hidden_label("Gain").id(Id::new("c")).show(ui, &mut a);
            Stepper::new(0..=9).hidden_label("Guests").id(Id::new("d")).show(ui, &mut c);
        } else {
            Slider::new(0.0..=1.0).label("Volume").id(Id::new("a")).show(ui, &mut a);
            RangeSlider::new(0.0..=1.0).label("Price").id(Id::new("b")).show(ui, &mut b);
            Knob::new(0.0..=1.0).label("Gain").id(Id::new("c")).show(ui, &mut a);
            Stepper::new(0..=9).label("Guests").id(Id::new("d")).show(ui, &mut c);
        }
        (v.set(a), range.set(b), n.set(c));
    };
    let shown = |t: &Harness| ["a", "b", "c", "d"].map(|k| t.ui.rect_of(Id::new(k).with("label")).is_some());
    t.settle(&mut ui);
    assert_eq!(shown(&t), [true; 4]);
    hidden.set(true);
    t.settle(&mut ui);
    assert_eq!(shown(&t), [false; 4]);
    for w in ["Volume", "Gain", "Guests"] {
        assert!(t.semantics().iter().any(|s| s.role == Role::Slider && &*s.label == w), "{w}");
    }
    // Nothing is left above the rail.
    assert!(t.ui.rect_of(Id::new("a").with("header")).is_none());
}

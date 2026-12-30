//! Floating panels, floating buttons, capsules and the bars of a voice.
use std::cell::{Cell, RefCell};
use synex_ui::id::Id;
use synex_ui::input::{Event, TouchPhase};
use synex_ui::{geom::rect, prelude::*, testing::Harness};

const FRAME: f32 = 1.0 / 60.0;
const PLAIN: Modifiers = Modifiers::NONE;
type Show<'a> = &'a mut dyn FnMut(&mut Ui);

/// Nothing keeps drawing when the user does nothing.
fn rests(t: &mut Harness, ui: Show) {
    t.settle(ui);
    t.move_to(vec2(-50.0, -50.0));
    // Long enough for scroll bars and idle buttons.
    t.run(4.0, ui);
    for _ in 0..5 {
        t.step(FRAME, ui);
        assert!(!t.animating, "still repainting");
    }
}
/// Press at `from`, move to `to` in small steps and hold still before letting go.
fn carry(t: &mut Harness, from: Vec2, to: Vec2, ui: Show) {
    move_and_hold(t, from, to, ui);
    t.release();
    t.settle(ui);
}
fn move_and_hold(t: &mut Harness, from: Vec2, to: Vec2, ui: Show) {
    t.move_to(from);
    t.step(FRAME, ui);
    t.press();
    t.step(FRAME, ui);
    for i in 1..=10 {
        t.move_to(from.lerp(to, i as f32 / 10.0));
        t.step(FRAME, ui);
    }
    t.run(1.2, ui);
    assert!(!t.animating, "a hand that rests moves nothing");
}
/// Something large to click.
fn tile(ui: &mut Ui, w: f32, h: f32) -> Response {
    let id = ui.make_id("tile");
    let r = ui.interact(id, Sense::CLICK);
    ui.leaf(Node::new(id, Style::row().size(w, h)));
    r
}
fn near(a: Vec2, b: Vec2) -> bool {
    (a - b).length() < 1.5
}

/// What a test wants to know about a panel.
#[derive(Clone, Copy, Default)]
struct Seen {
    rect: Rect,
    collapsed: bool,
    moved: u32,
    resized: u32,
    closed: u32,
}
impl Seen {
    fn note<R>(s: &Cell<Seen>, r: FloatingPanelResponse<R>) {
        let o = s.get();
        s.set(Seen { rect: r.rect, collapsed: r.collapsed, moved: o.moved + r.moved as u32, resized: o.resized + r.resized as u32, closed: o.closed + r.closed as u32 });
    }
}

// --- Panel ---------------------------------------------------------------------

#[test]
fn a_panel_opens_in_its_corner_and_is_as_high_as_its_content() {
    let mut t = Harness::new(800.0, 600.0);
    let (open, seen, value) = (Cell::new(true), Cell::new(Seen::default()), Cell::new(None));
    let mut ui = |ui: &mut Ui| {
        let mut o = open.get();
        let r = FloatingPanel::new("Tools").show(ui, &mut o, |ui| {
            ui.button("Inside");
            7
        });
        value.set(r.inner);
        Seen::note(&seen, r);
        open.set(o);
    };
    t.settle(&mut ui);
    let r = seen.get().rect;
    assert_eq!((r.right(), r.y, r.w), (786.0, 14.0, 280.0));
    assert!(r.h > 80.0 && r.h < 140.0, "{r:?}");
    assert_eq!(value.get(), Some(7));
    let inside = t.find("Inside");
    assert!(r.contains(inside.min()) && r.contains(inside.max()));
    assert_eq!(t.get("Tools").map(|s| s.role), Some(Role::Dialog));
    rests(&mut t, &mut ui);
    // Its round button closes it, and it is gone after the animation.
    t.click("Close", &mut ui);
    assert!(!open.get() && seen.get().closed == 1);
    t.settle(&mut ui);
    assert!(t.get("Inside").is_none() && value.get().is_none());
    rests(&mut t, &mut ui);
    // It opens again where it was.
    open.set(true);
    t.settle(&mut ui);
    assert_eq!(seen.get().rect, r);
}

#[test]
fn a_panel_is_carried_by_its_header_and_keeps_its_place_in_the_window() {
    let mut t = Harness::new(800.0, 600.0);
    let seen = Cell::new(Seen::default());
    let mut ui = |ui: &mut Ui| Seen::note(&seen, FloatingPanel::new("").place(FloatPlace::TopLeft).show(ui, &mut true, |ui| ui.label("Text")));
    t.settle(&mut ui);
    assert!(near(seen.get().rect.min(), vec2(14.0, 14.0)));
    carry(&mut t, vec2(120.0, 34.0), vec2(220.0, 134.0), &mut ui);
    assert!(near(seen.get().rect.min(), vec2(114.0, 114.0)), "{:?}", seen.get().rect);
    assert!(seen.get().moved > 0);
    // The content is not a handle.
    let at = t.find("Text").center();
    carry(&mut t, at, at + vec2(80.0, 0.0), &mut ui);
    assert!(near(seen.get().rect.min(), vec2(114.0, 114.0)));
    // Near a corner it goes into the corner, and stays there when the window changes its size.
    let h = seen.get().rect;
    carry(&mut t, vec2(220.0, 134.0), vec2(220.0, 134.0) + vec2(786.0, 586.0) - h.max() - vec2(15.0, 11.0), &mut ui);
    assert!(near(seen.get().rect.max(), vec2(786.0, 586.0)), "{:?}", seen.get().rect);
    t.resize(1000.0, 500.0);
    t.step(FRAME, &mut ui);
    t.step(FRAME, &mut ui);
    assert!(near(seen.get().rect.max(), vec2(986.0, 486.0)));
    assert!(near(t.find("Panel").max(), vec2(986.0, 486.0)), "at once, not with a spring: {:?}", t.find("Panel"));
    rests(&mut t, &mut ui);
}

#[test]
fn a_thrown_panel_glides_and_stays_in_the_window() {
    let mut t = Harness::new(900.0, 600.0);
    let seen = Cell::new(Seen::default());
    let mut ui = |ui: &mut Ui| Seen::note(&seen, FloatingPanel::new("Tools").at(vec2(60.0, 200.0)).snap(0.0).show(ui, &mut true, |ui| ui.label("Text")));
    t.settle(&mut ui);
    assert_eq!(seen.get().rect.min(), vec2(60.0, 200.0));
    let from = vec2(120.0, 220.0);
    t.move_to(from);
    t.step(FRAME, &mut ui);
    t.press();
    t.step(FRAME, &mut ui);
    for i in 1..=6 {
        t.move_to(from + vec2(15.0 * i as f32, 0.0));
        t.step(FRAME, &mut ui);
    }
    let let_go = t.find("Tools").x;
    t.release();
    t.step(FRAME, &mut ui);
    t.run(0.1, &mut ui);
    assert!(t.find("Tools").x > let_go + 10.0, "it goes on");
    t.settle(&mut ui);
    let x = seen.get().rect.x;
    assert!(x > let_go + 60.0 && x < 606.0, "{x}");
    // Much too fast: it ends at the edge.
    t.press();
    t.move_to(vec2(x + 60.0, 220.0));
    t.step(FRAME, &mut ui);
    for i in 1..=5 {
        t.move_to(vec2(x + 60.0 + 50.0 * i as f32, 220.0));
        t.step(FRAME, &mut ui);
    }
    t.release();
    t.settle(&mut ui);
    rests(&mut t, &mut ui);
    assert!(seen.get().rect.right() <= 886.5);
}

#[test]
fn the_window_edge_gives_way_like_rubber() {
    let mut t = Harness::new(600.0, 400.0);
    let seen = Cell::new(Seen::default());
    let mut ui = |ui: &mut Ui| Seen::note(&seen, FloatingPanel::new("").place(FloatPlace::TopLeft).show(ui, &mut true, |ui| ui.label("Text")));
    t.settle(&mut ui);
    move_and_hold(&mut t, vec2(100.0, 30.0), vec2(-200.0, 30.0), &mut ui);
    let x = t.find("Panel").x;
    assert!(x < 0.0 && x > -40.0, "{x}");
    t.release();
    t.settle(&mut ui);
    assert!(near(t.find("Panel").min(), vec2(14.0, 14.0)));
}

#[test]
fn a_panel_stays_below_the_title_bar() {
    let mut t = Harness::new(700.0, 500.0);
    t.window.frameless = true;
    let mut ui = |ui: &mut Ui| {
        TitleBar::new("App").show(ui);
        FloatingPanel::new("Tools").show(ui, &mut true, |ui| ui.label("Text"));
        FloatingButton::new(icons::PLUS, "New").place(FloatPlace::TopLeft).show(ui);
        Capsule::text("Saved").place(FloatPlace::Top).show(ui, true);
    };
    t.settle(&mut ui);
    for name in ["Tools", "New", "Saved"] {
        assert!(t.find(name).y >= 44.0, "{name} {:?}", t.find(name));
    }
}

#[test]
fn clicks_beside_a_panel_go_through_and_the_last_one_touched_is_on_top() {
    let mut t = Harness::new(700.0, 500.0);
    let hits = RefCell::new(Vec::new());
    let mut ui = |ui: &mut Ui| {
        if ui.button("Behind").clicked() {
            hits.borrow_mut().push("behind".to_string());
        }
        // Five on top of each other, each a little further to the right.
        for i in 0..5 {
            FloatingPanel::new(format!("P{i}")).at(vec2(100.0 + 60.0 * i as f32, 100.0)).size(300.0, 200.0).show(ui, &mut true, |ui| {
                if tile(ui, 260.0, 130.0).clicked() {
                    hits.borrow_mut().push(format!("{i}"));
                }
            });
        }
    };
    t.settle(&mut ui);
    t.click("Behind", &mut ui);
    // All five are here.
    let shared = vec2(370.0, 200.0);
    t.click_at(shared, &mut ui);
    // Touched, the first one comes to the front.
    t.click_at(vec2(108.0, 200.0), &mut ui);
    t.click_at(shared, &mut ui);
    // To the right of it the others still lie in their order.
    t.click_at(vec2(430.0, 200.0), &mut ui);
    // That was the last one, which is at the front again.
    t.click_at(shared, &mut ui);
    assert_eq!(*hits.borrow(), ["behind", "4", "0", "4", "4"]);
    rests(&mut t, &mut ui);
}

#[test]
fn a_panel_collapses_to_its_header_and_back() {
    let mut t = Harness::new(700.0, 500.0);
    let seen = Cell::new(Seen::default());
    let place = Cell::new(FloatPlace::TopRight);
    let mut ui = |ui: &mut Ui| {
        let p = FloatingPanel::new("Tools").id(Id::new(place.get() as u32)).place(place.get()).collapsible(FloatCollapse::Header);
        Seen::note(&seen, p.show(ui, &mut true, |ui| ui.button("Inside")));
    };
    for at in [FloatPlace::TopRight, FloatPlace::Bottom] {
        place.set(at);
        t.settle(&mut ui);
        let whole = seen.get().rect;
        t.click("Collapse", &mut ui);
        t.settle(&mut ui);
        let small = seen.get().rect;
        assert!(seen.get().collapsed && small.h == 44.0 && small.w == whole.w);
        assert!(t.get("Inside").is_none());
        // It stays at the edge it lies on.
        if at == FloatPlace::Bottom {
            assert_eq!(small.bottom(), whole.bottom());
        } else {
            assert_eq!(small.y, whole.y);
        }
        rests(&mut t, &mut ui);
        // A double click on the header brings it back.
        for _ in 0..2 {
            t.move_to(vec2(small.x + 90.0, small.center().y));
            t.press();
            t.step(FRAME, &mut ui);
            t.release();
            t.step(FRAME, &mut ui);
        }
        t.settle(&mut ui);
        assert_eq!((seen.get().collapsed, seen.get().rect), (false, whole));
        assert!(t.get("Inside").is_some());
        t.run(1.0, &mut ui);
    }
}

#[test]
fn a_panel_collapses_to_a_bubble_that_can_be_carried_to_the_other_side() {
    let mut t = Harness::new(700.0, 500.0);
    let seen = Cell::new(Seen::default());
    let mut ui = |ui: &mut Ui| {
        let p = FloatingPanel::new("Tools").icon(icons::PALETTE).collapsible(FloatCollapse::Bubble);
        Seen::note(&seen, p.show(ui, &mut true, |ui| ui.button("Inside")));
    };
    t.settle(&mut ui);
    let whole = seen.get().rect;
    t.click("Collapse", &mut ui);
    t.settle(&mut ui);
    let ball = seen.get().rect;
    assert!(seen.get().collapsed && ball.w == ball.h && ball.right() == whole.right());
    assert_eq!(t.get("Tools").map(|s| s.role), Some(Role::Button));
    // Not opened by carrying it.
    carry(&mut t, ball.center(), vec2(200.0, 300.0), &mut ui);
    let ball = seen.get().rect;
    assert!(seen.get().collapsed && ball.x == 14.0, "at the nearest side: {ball:?}");
    t.click_at(ball.center(), &mut ui);
    t.settle(&mut ui);
    let r = seen.get().rect;
    assert!(!seen.get().collapsed && r.x == 14.0 && near(r.min(), ball.min()) && r.size() == whole.size(), "{r:?}");
    rests(&mut t, &mut ui);
}

#[test]
fn a_panel_can_begin_collapsed() {
    let mut t = Harness::new(700.0, 500.0);
    let seen = Cell::new(Seen::default());
    let to = Cell::new(FloatCollapse::Header);
    let mut ui = |ui: &mut Ui| {
        let p = FloatingPanel::new("Tools").id(Id::new(to.get() as u32)).place(FloatPlace::BottomRight).collapsible(to.get()).start_collapsed(true);
        Seen::note(&seen, p.show(ui, &mut true, |ui| ui.space(150.0)));
    };
    t.settle(&mut ui);
    assert_eq!(seen.get().rect, rect(406.0, 442.0, 280.0, 44.0));
    t.click("Expand", &mut ui);
    t.settle(&mut ui);
    assert!(near(seen.get().rect.max(), vec2(686.0, 486.0)) && seen.get().rect.h > 190.0, "{:?}", seen.get().rect);
    to.set(FloatCollapse::Bubble);
    t.settle(&mut ui);
    assert!(near(seen.get().rect.max(), vec2(686.0, 486.0)) || seen.get().rect.right() == 686.0, "{:?}", seen.get().rect);
}

#[test]
fn edges_and_corners_change_the_size() {
    let mut t = Harness::new(800.0, 600.0);
    let seen = Cell::new(Seen::default());
    let mut ui = |ui: &mut Ui| {
        let p = FloatingPanel::new("Tools").at(vec2(200.0, 150.0)).size(300.0, 200.0).min_size(200.0, 120.0).max_size(500.0, 400.0);
        Seen::note(&seen, p.show(ui, &mut true, |ui| (0..30).for_each(|i| ui.label(format!("line {i}")))));
    };
    t.settle(&mut ui);
    assert_eq!(seen.get().rect, rect(200.0, 150.0, 300.0, 200.0));
    carry(&mut t, vec2(499.0, 349.0), vec2(559.0, 389.0), &mut ui);
    assert_eq!(seen.get().rect, rect(200.0, 150.0, 360.0, 240.0));
    // At the left edge the right one stays where it is.
    carry(&mut t, vec2(200.0, 260.0), vec2(150.0, 260.0), &mut ui);
    assert_eq!(seen.get().rect, rect(150.0, 150.0, 410.0, 240.0));
    // Neither smaller nor larger than allowed.
    carry(&mut t, vec2(560.0, 260.0), vec2(20.0, 260.0), &mut ui);
    assert_eq!(seen.get().rect.w, 200.0);
    carry(&mut t, vec2(349.0, 389.0), vec2(790.0, 590.0), &mut ui);
    assert_eq!(seen.get().rect.size(), vec2(500.0, 400.0));
    assert!(seen.get().resized > 0);
    rests(&mut t, &mut ui);
}

#[test]
fn a_panel_never_leaves_a_window_that_got_small() {
    let mut t = Harness::new(900.0, 700.0);
    let seen = Cell::new(Seen::default());
    let mut ui = |ui: &mut Ui| {
        let p = FloatingPanel::new("Tools").at(vec2(300.0, 250.0)).size(300.0, 300.0);
        Seen::note(&seen, p.show(ui, &mut true, |ui| (0..30).for_each(|i| ui.label(format!("line {i}")))));
    };
    t.settle(&mut ui);
    for (w, h) in [(500.0, 420.0), (260.0, 200.0), (40.0, 30.0), (1.0, 1.0), (900.0, 700.0)] {
        t.resize(w, h);
        t.settle(&mut ui);
        let r = seen.get().rect;
        assert!(r.x >= -1.0 && r.y >= -1.0 && r.right() <= w + 1.0, "{w} x {h}: {r:?}");
    }
    assert_eq!(seen.get().rect, rect(300.0, 250.0, 300.0, 300.0), "it remembers its place and size");
}

#[test]
fn content_that_is_higher_than_the_panel_scrolls_and_the_footer_stays() {
    let mut t = Harness::new(600.0, 300.0);
    let seen = Cell::new(Seen::default());
    let mut ui = |ui: &mut Ui| {
        let p = FloatingPanel::new("Notes").footer(|ui| {
            ui.button("Done");
        });
        Seen::note(&seen, p.show(ui, &mut true, |ui| (0..30).for_each(|i| ui.label(format!("line {i}")))));
    };
    t.settle(&mut ui);
    assert_eq!(seen.get().rect.h, 272.0);
    let (first, done) = (t.find("line 0").y, t.find("Done"));
    t.move_to(t.find("line 2").center());
    t.event(Event::Wheel(vec2(0.0, -40.0)));
    t.settle(&mut ui);
    let now = t.find("line 1").y;
    assert!(now < first, "{first} {now}");
    assert_eq!(t.find("Done"), done);
    assert!(done.bottom() < 286.0);
}

#[test]
fn the_keyboard_moves_and_resizes_a_panel_and_closes_only_the_focused_one() {
    let mut t = Harness::new(800.0, 600.0);
    let (a, b, seen, escaped) = (Cell::new(true), Cell::new(true), Cell::new(Seen::default()), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        ui.button("Behind");
        let (mut x, mut y) = (a.get(), b.get());
        Seen::note(&seen, FloatingPanel::new("A").at(vec2(100.0, 100.0)).show(ui, &mut x, |ui| ui.button("In A")));
        FloatingPanel::new("B").at(vec2(450.0, 100.0)).show(ui, &mut y, |ui| ui.button("In B"));
        a.set(x);
        b.set(y);
        if ui.consume_key(PLAIN, Key::Escape) {
            escaped.set(escaped.get() + 1);
        }
    };
    t.settle(&mut ui);
    // Without the focus Escape belongs to the app.
    t.key(PLAIN, Key::Escape, &mut ui);
    assert_eq!((a.get(), b.get(), escaped.get()), (true, true, 1));
    t.key(PLAIN, Key::Tab, &mut ui);
    t.key(PLAIN, Key::Tab, &mut ui);
    let before = seen.get().rect;
    t.key(PLAIN, Key::Right, &mut ui);
    t.key(PLAIN, Key::Down, &mut ui);
    t.settle(&mut ui);
    assert_eq!(seen.get().rect, before.translate(vec2(12.0, 12.0)));
    t.key(Modifiers::SHIFT, Key::Right, &mut ui);
    t.key(Modifiers::SHIFT, Key::Down, &mut ui);
    t.settle(&mut ui);
    assert_eq!(seen.get().rect.size(), before.size() + vec2(12.0, 12.0));
    t.key(PLAIN, Key::Escape, &mut ui);
    t.settle(&mut ui);
    assert_eq!((a.get(), b.get(), escaped.get(), seen.get().closed), (false, true, 1, 1));
    // The focus does not stay in something that is gone.
    assert!(t.ui.focused().is_none_or(|f| t.id_of("A") != Some(f)));
    rests(&mut t, &mut ui);
}

#[test]
fn a_bubble_keeps_the_keyboard() {
    let mut t = Harness::new(700.0, 500.0);
    let seen = Cell::new(Seen::default());
    let mut ui = |ui: &mut Ui| {
        ui.button("Behind");
        Seen::note(&seen, FloatingPanel::new("Tools").collapsible(FloatCollapse::Bubble).show(ui, &mut true, |ui| ui.button("Inside")));
    };
    t.settle(&mut ui);
    // Behind, the panel itself, its first button.
    (0..3).for_each(|_| t.key(PLAIN, Key::Tab, &mut ui));
    assert_eq!(t.ui.focused(), t.id_of("Collapse"));
    t.key(PLAIN, Key::Enter, &mut ui);
    t.settle(&mut ui);
    assert!(seen.get().collapsed && t.ui.focused().is_some() && t.ui.focused() == t.id_of("Tools"));
    // An arrow takes it to the other side, and Enter opens it there.
    t.key(PLAIN, Key::Left, &mut ui);
    t.settle(&mut ui);
    assert_eq!(seen.get().rect.x, 14.0);
    t.key(PLAIN, Key::Enter, &mut ui);
    t.settle(&mut ui);
    assert!(!seen.get().collapsed && seen.get().rect.x == 14.0);
    rests(&mut t, &mut ui);
}

#[test]
fn an_edge_can_be_caught_while_the_panel_glides() {
    let mut t = Harness::new(1200.0, 600.0);
    let mut ui = |ui: &mut Ui| {
        FloatingPanel::new("").at(vec2(60.0, 200.0)).snap(0.0).show(ui, &mut true, |ui| ui.label("Text"));
    };
    t.settle(&mut ui);
    let from = vec2(120.0, 220.0);
    t.move_to(from);
    t.step(FRAME, &mut ui);
    t.press();
    t.step(FRAME, &mut ui);
    for i in 1..=6 {
        t.move_to(from + vec2(25.0 * i as f32, 0.0));
        t.step(FRAME, &mut ui);
    }
    t.release();
    (0..3).for_each(|_| t.step(FRAME, &mut ui));
    let at = t.find("Panel");
    t.move_to(vec2(at.center().x, at.bottom() - 1.0));
    t.press();
    t.step(FRAME, &mut ui);
    let caught = t.find("Panel");
    for i in 1..=5 {
        t.move_to(vec2(at.center().x, at.bottom() - 1.0 + 4.0 * i as f32));
        t.step(FRAME, &mut ui);
    }
    let now = t.find("Panel");
    assert!((now.x - caught.x).abs() < 25.0 && now.h > caught.h + 15.0, "{caught:?} {now:?}");
    let x = now.x;
    t.run(0.3, &mut ui);
    assert_eq!(t.find("Panel").x, x, "the hand holds it");
    t.release();
    t.settle(&mut ui);
    assert_eq!(t.find("Panel").x, x);
}

#[test]
fn escape_closes_what_is_open_in_a_panel_first() {
    let mut t = Harness::new(800.0, 600.0);
    let open = Cell::new(true);
    let mut ui = |ui: &mut Ui| {
        let mut o = open.get();
        FloatingPanel::new("A").show(ui, &mut o, |ui| Select::new(&["Red", "Green"]).label("Colour").show(ui, &mut 0));
        open.set(o);
    };
    t.settle(&mut ui);
    t.click("Colour", &mut ui);
    t.settle(&mut ui);
    assert!(t.get("Green").is_some());
    t.key(PLAIN, Key::Escape, &mut ui);
    t.settle(&mut ui);
    assert!(open.get() && t.get("Green").is_none());
    t.key(PLAIN, Key::Escape, &mut ui);
    assert!(!open.get());
}

#[test]
fn a_finger_carries_a_panel() {
    let mut t = Harness::new(500.0, 500.0);
    let seen = Cell::new(Seen::default());
    let mut ui = |ui: &mut Ui| Seen::note(&seen, FloatingPanel::new("Tools").at(vec2(100.0, 100.0)).drag_anywhere().show(ui, &mut true, |ui| ui.label("Text")));
    t.settle(&mut ui);
    for from in [vec2(180.0, 122.0), vec2(200.0, 210.0)] {
        let before = seen.get().rect;
        t.event(Event::Touch { phase: TouchPhase::Started, at: from });
        t.step(FRAME, &mut ui);
        for i in 1..=8 {
            t.event(Event::Touch { phase: TouchPhase::Moved, at: from + vec2(0.0, 10.0 * i as f32) });
            t.step(FRAME, &mut ui);
        }
        t.run(0.2, &mut ui);
        t.event(Event::Touch { phase: TouchPhase::Ended, at: from + vec2(0.0, 80.0) });
        t.settle(&mut ui);
        assert!(near(seen.get().rect.min(), before.min() + vec2(0.0, 80.0)), "{:?}", seen.get().rect);
    }
}

#[test]
fn a_panel_survives_strange_input() {
    let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -50.0, 0.0, 1.0e30];
    let mut t = Harness::new(300.0, 200.0);
    for v in bad {
        let mut ui = |ui: &mut Ui| {
            ui.push_id(v.to_bits(), |ui| {
                let p = FloatingPanel::new("").at(vec2(v, v)).size(v, v).min_size(v, v).max_size(v, v).snap(v).radius(v).margin(v).collapsible(FloatCollapse::Bubble);
                p.show(ui, &mut true, |_| ());
                FloatingPanel::new("x").closable(false).keep_inside(false).size(v, Len::Pct(v)).show(ui, &mut true, |ui| ui.label("x"));
                FloatingButton::new(icons::PLUS, "").margin(v).progress(v).idle_opacity(v).extended(true).draggable(true).show(ui);
                Capsule::text("x").margin(v).height(v).duration(v).show(ui, true);
                Waveform::new(v).scale(v).bars(0).show(ui);
                Waveform::new(1.0).bars(usize::MAX).show(ui);
            });
        };
        t.run(0.3, &mut ui);
        t.drag(vec2(150.0, 100.0), vec2(-4000.0, 9000.0), &mut ui);
        t.run(0.3, &mut ui);
        t.draw();
    }
}

// --- Button --------------------------------------------------------------------

#[test]
fn a_floating_button_is_clicked_or_carried_but_never_both() {
    let mut t = Harness::new(600.0, 400.0);
    let (clicks, at) = (Cell::new(0), Cell::new(Rect::ZERO));
    let mut ui = |ui: &mut Ui| {
        let b = FloatingButton::new(icons::PLUS, "New").draggable(true).show(ui);
        clicks.set(clicks.get() + b.clicked() as u32);
        at.set(b.rect);
    };
    t.settle(&mut ui);
    assert_eq!(at.get(), rect(524.0, 324.0, 56.0, 56.0));
    // A hand that trembles still clicks.
    let c = at.get().center();
    carry(&mut t, c, c + vec2(3.0, 1.0), &mut ui);
    assert_eq!((clicks.get(), at.get().center()), (1, c));
    // Carried, it goes to the nearest side and is not clicked.
    carry(&mut t, c, vec2(200.0, 150.0), &mut ui);
    assert_eq!(clicks.get(), 1);
    assert_eq!(at.get(), rect(20.0, 122.0, 56.0, 56.0));
    assert!(near(t.find("New").center(), at.get().center()));
    rests(&mut t, &mut ui);
    t.resize(700.0, 800.0);
    t.settle(&mut ui);
    assert_eq!(at.get().x, 20.0);
}

#[test]
fn actions_come_out_of_a_floating_button() {
    let mut t = Harness::new(500.0, 500.0);
    let (picked, open, behind) = (Cell::new(None), Cell::new(false), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        behind.set(behind.get() + ui.button("Behind").clicked() as u32);
        let b = FloatingButton::new(icons::PLUS, "New").action(icons::EDIT, "Note").action(icons::CAMERA, "Photo").show(ui);
        picked.set(b.picked.or(picked.get()));
        open.set(b.open);
    };
    t.settle(&mut ui);
    assert!(t.get("Note").is_none() && t.get("New").is_some_and(|s| s.expanded == Some(false)));
    t.click("New", &mut ui);
    t.settle(&mut ui);
    assert!(open.get());
    assert!(t.find("Photo").y < t.find("Note").y && t.find("Note").y < t.find("New").y);
    t.click("Photo", &mut ui);
    t.settle(&mut ui);
    assert_eq!((picked.get(), open.get()), (Some(1), false));
    // By keyboard, and closed by Escape.
    t.key(PLAIN, Key::Enter, &mut ui);
    t.settle(&mut ui);
    t.key(PLAIN, Key::Up, &mut ui);
    t.key(PLAIN, Key::Enter, &mut ui);
    t.settle(&mut ui);
    assert_eq!((picked.get(), open.get()), (Some(0), false));
    t.click("New", &mut ui);
    t.settle(&mut ui);
    t.key(PLAIN, Key::Escape, &mut ui);
    assert!(!open.get());
    // A click elsewhere closes it and is not lost.
    t.click("New", &mut ui);
    t.settle(&mut ui);
    t.click("Behind", &mut ui);
    assert!(!open.get() && behind.get() == 1);
    rests(&mut t, &mut ui);
}

#[test]
fn a_button_that_nobody_uses_slips_out_of_the_way() {
    let mut t = Harness::new(500.0, 400.0);
    let clicks = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        let b = FloatingButton::new(icons::CHAT, "Help").half_hidden(true).idle_opacity(0.6).show(ui);
        clicks.set(clicks.get() + b.clicked() as u32);
    };
    t.step(FRAME, &mut ui);
    assert!(t.find("Help").right() < 485.0);
    t.run(3.0, &mut ui);
    let hidden = t.find("Help");
    assert!(near(vec2(hidden.center().x, 0.0), vec2(500.0, 0.0)), "half of it is out: {hidden:?}");
    rests(&mut t, &mut ui);
    // The pointer at the edge of the window brings it back, and it stays while it is there.
    t.move_to(vec2(492.0, hidden.center().y));
    t.run(4.0, &mut ui);
    assert_eq!(t.find("Help").right(), 480.0);
    assert!(!t.animating);
    t.click("Help", &mut ui);
    assert_eq!(clicks.get(), 1);
    rests(&mut t, &mut ui);
    assert!(t.find("Help").center().x > 498.0);
}

#[test]
fn a_button_that_comes_back_is_whole() {
    let mut t = Harness::new(500.0, 400.0);
    let (visible, called) = (Cell::new(true), Cell::new(true));
    let mut ui = |ui: &mut Ui| {
        if called.get() {
            FloatingButton::new(icons::CHAT, "Help").half_hidden(true).action(icons::EDIT, "Note").visible(visible.get()).show(ui);
        }
    };
    for switch in [&visible, &called] {
        t.run(3.0, &mut ui);
        assert!(t.find("Help").center().x > 498.0);
        t.click_at(vec2(492.0, 352.0), &mut ui);
        t.settle(&mut ui);
        assert!(t.get("Note").is_some());
        switch.set(false);
        t.run(4.0, &mut ui);
        assert!(t.get("Help").is_none());
        t.move_to(vec2(-50.0, -50.0));
        switch.set(true);
        t.run(1.0, &mut ui);
        assert!(t.find("Help").right() < 485.0 && t.get("Note").is_none());
    }
    rests(&mut t, &mut ui);
    assert!(t.find("Help").center().x > 498.0);
}

#[test]
fn arrow_keys_carry_a_floating_button() {
    let mut t = Harness::new(500.0, 400.0);
    let (at, clicks) = (Cell::new(Rect::ZERO), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        let b = FloatingButton::new(icons::PLUS, "New").draggable(true).show(ui);
        at.set(b.rect);
        clicks.set(clicks.get() + b.clicked() as u32);
    };
    t.settle(&mut ui);
    t.key(PLAIN, Key::Tab, &mut ui);
    let r = at.get();
    t.key(PLAIN, Key::Up, &mut ui);
    t.settle(&mut ui);
    assert_eq!(at.get(), r.translate(vec2(0.0, -12.0)));
    t.key(PLAIN, Key::Left, &mut ui);
    t.settle(&mut ui);
    assert_eq!(at.get(), rect(20.0, r.y - 12.0, 56.0, 56.0));
    // Not further than the window goes.
    (0..40).for_each(|_| t.key(PLAIN, Key::Down, &mut ui));
    t.settle(&mut ui);
    assert_eq!((at.get(), clicks.get()), (rect(20.0, 324.0, 56.0, 56.0), 0));
    rests(&mut t, &mut ui);
}

#[test]
fn a_floating_button_says_how_far_the_work_is() {
    let mut t = Harness::new(500.0, 400.0);
    let p = Cell::new(Some(0.25));
    let mut ui = |ui: &mut Ui| {
        FloatingButton::new(icons::MIC, "Record").progress(p.get()).badge(Badge::count(3)).extended(true).show(ui);
    };
    t.settle(&mut ui);
    assert_eq!(t.get("Record").and_then(|s| s.value), Some("25%".into()));
    assert!(t.get("3").is_some());
    assert!(t.find("Record").w > 110.0, "with its label");
    rests(&mut t, &mut ui);
    p.set(None);
    t.settle(&mut ui);
    assert_eq!(t.get("Record").and_then(|s| s.value), None);
    rests(&mut t, &mut ui);
}

// --- Capsule -------------------------------------------------------------------

/// The size of a capsule while it comes and goes, seen through the words in it.
#[test]
fn a_capsule_springs_in_and_leaves_in_a_straight_line() {
    let mut t = Harness::new(500.0, 300.0);
    let open = Cell::new(true);
    let mut ui = |ui: &mut Ui| Capsule::text("Copied").show(ui, open.get());
    // The first frame only measures the words.
    t.step(FRAME, &mut ui);
    let full = 38.0;
    let (mut x, mut v) = (0.0f32, 0.0f32);
    let mut most = 0.0f32;
    for _ in 0..60 {
        t.step(FRAME, &mut ui);
        // The motion it was copied from, in steps that are fine enough.
        for _ in 0..100 {
            v += ((1.0 - x) * 420.0 - v * 30.0) * FRAME / 100.0;
            x += v * FRAME / 100.0;
        }
        let drawn = (t.find("Copied").h / full - 0.72) / 0.28;
        assert!((drawn - x).abs() < 0.02 || drawn < 0.0, "{drawn} instead of {x}");
        most = most.max(drawn);
    }
    assert!(most > 1.01 && most < 1.06, "{most}");
    t.settle(&mut ui);
    assert_eq!(t.find("Copied").h, 38.0);
    assert!((t.find("Copied").center().x - 250.0).abs() <= 1.0 && t.find("Copied").bottom() == 274.0);
    rests(&mut t, &mut ui);
    open.set(false);
    for i in 1..=6 {
        t.step(0.02, &mut ui);
        let x = 1.0 - 0.02 * i as f32 / 0.13;
        let drawn = (t.find("Copied").h / full - 0.72) / 0.28;
        assert!((drawn - x).abs() < 0.02, "{drawn} instead of {x}");
    }
    t.step(0.02, &mut ui);
    t.step(0.02, &mut ui);
    assert!(t.get("Copied").is_none());
    rests(&mut t, &mut ui);
}

#[test]
fn a_capsule_is_as_wide_as_what_is_in_it() {
    let mut t = Harness::new(700.0, 300.0);
    let words = Cell::new("Copied");
    let mut ui = |ui: &mut Ui| Capsule::text(words.get()).id(Id::new("c")).show(ui, true);
    t.settle(&mut ui);
    let narrow = t.find("Copied").w;
    words.set("Saved to the library");
    t.step(FRAME, &mut ui);
    t.step(FRAME, &mut ui);
    t.step(FRAME, &mut ui);
    let between = t.find("Saved to the library").w;
    t.settle(&mut ui);
    let wide = t.find("Saved to the library").w;
    assert!(narrow < between && between < wide - 20.0, "{narrow} {between} {wide}");
    assert!(wide > 150.0 && wide < 220.0);
    // Far too much is cut off at the window.
    words.set("a very long message that goes on and on, and on and on, and never comes to its point, however long one listens to it");
    t.settle(&mut ui);
    assert!(t.find(words.get()).w <= 648.5);
    rests(&mut t, &mut ui);
}

#[test]
fn a_capsule_can_show_anything_and_lets_clicks_beside_it_through() {
    let mut t = Harness::new(500.0, 300.0);
    let (stop, behind) = (Cell::new(0), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        behind.set(behind.get() + tile(ui, 480.0, 290.0).clicked() as u32);
        let r = Capsule::new().show_with(ui, true, |ui| ui.icon_button(icons::STOP, "Stop").clicked());
        stop.set(stop.get() + r.unwrap_or(false) as u32);
    };
    t.settle(&mut ui);
    t.click("Stop", &mut ui);
    let at = t.find("Stop");
    t.click_at(vec2(at.right() + 80.0, at.center().y), &mut ui);
    assert_eq!((stop.get(), behind.get()), (1, 1));
}

#[test]
fn a_message_in_a_capsule_vanishes_by_itself() {
    let mut t = Harness::new(500.0, 300.0);
    let say = Cell::new(None);
    let mut ui = |ui: &mut Ui| {
        if let Some(s) = say.take() {
            ui.show_capsule(Capsule::text(s).icon(icons::CHECK).duration(1.5));
        }
    };
    t.settle(&mut ui);
    say.set(Some("Copied"));
    t.run(1.2, &mut ui);
    assert!(t.get("Copied").is_some());
    // Another one takes over and gets its whole time.
    say.set(Some("Saved"));
    t.run(1.2, &mut ui);
    assert!(t.get("Saved").is_some() && t.get("Copied").is_none());
    t.run(0.6, &mut ui);
    assert!(t.get("Saved").is_none());
    rests(&mut t, &mut ui);
    // Between two motions nothing is drawn.
    say.set(Some("Again"));
    t.run(1.0, &mut ui);
    t.step(FRAME, &mut ui);
    assert!(!t.animating && t.get("Again").is_some());
}

#[test]
fn capsules_at_one_place_line_up() {
    let mut t = Harness::new(500.0, 600.0);
    let (first, say, place) = (Cell::new(true), Cell::new(false), Cell::new(FloatPlace::Bottom));
    let mut ui = |ui: &mut Ui| {
        Capsule::text("Recording").id(Id::new("a")).place(place.get()).show(ui, first.get());
        // This one keeps its distance by itself.
        Capsule::text("Apart").id(Id::new("b")).place(place.get()).margin(140.0).show(ui, true);
        if say.take() {
            ui.show_capsule(Capsule::text("Copied").place(place.get()).duration(60.0));
        }
    };
    for (at, dir) in [(FloatPlace::Bottom, -1.0), (FloatPlace::Top, 1.0)] {
        place.set(at);
        first.set(true);
        t.settle(&mut ui);
        let (a, b) = (t.find("Recording"), t.find("Apart"));
        assert!(if dir < 0.0 { a.bottom() == 574.0 } else { a.y == 26.0 }, "{a:?}");
        say.set(true);
        t.step(FRAME, &mut ui);
        t.settle(&mut ui);
        assert_eq!((t.find("Recording"), t.find("Apart")), (a, b), "nobody has to make room");
        assert_eq!(t.find("Copied").y, a.y + dir * 48.0);
        rests(&mut t, &mut ui);
        // The first one leaves, and the other one takes its place.
        first.set(false);
        t.settle(&mut ui);
        assert_eq!(t.find("Copied").y, a.y);
        rests(&mut t, &mut ui);
        t.ui.hide_capsule();
        t.settle(&mut ui);
        assert!(t.get("Copied").is_none());
    }
}

// --- Waveform ------------------------------------------------------------------

/// Heights of the bars in a picture, from the pixels in the middle of every bar.
fn bars(t: &mut Harness, n: usize) -> Vec<f32> {
    let r = t.find("Voice");
    let img = t.snapshot();
    let (w, sf) = (img.width() as usize, img.width() as f32 / 300.0);
    let px = img.pixels();
    (0..n)
        .map(|b| {
            let x = r.center().x + (b as f32 - (n - 1) as f32 * 0.5) * 5.4;
            let x = (x * sf) as usize;
            (0..img.height() as usize).map(|y| px[(y * w + x) * 4] as f32 / 255.0).sum::<f32>() / sf
        })
        .collect()
}

#[test]
fn a_voice_moves_its_bars_as_it_should() {
    let mut t = Harness::with_scale(300.0, 60.0, 4.0);
    t.background(Background::color(Color::BLACK));
    let level = Cell::new(1.0);
    let time = Cell::new(0.0);
    let mut ui = |ui: &mut Ui| {
        time.set(ui.time());
        Waveform::new(level.get()).color(Color::WHITE).show(ui);
    };
    t.run(1.0, &mut ui);
    assert!(t.animating);
    let seen = bars(&mut t, 17);
    for (b, h) in seen.iter().enumerate() {
        let i = b as f64 - 8.0;
        let envelope = (-(i / 5.0) * (i / 5.0)).exp();
        let wobble = 0.62 + 0.38 * (time.get() * (7.0 + 2.5 * (1.7 * i).sin()) + 2.1 * i).sin();
        let right = (3.0 + 21.0 * envelope * wobble) * 0.96;
        assert!((*h as f64 - right).abs() < 0.8, "bar {b}: {h} instead of {right}");
    }
    // Silence: a row of dots, and nothing more to do.
    level.set(0.0);
    t.run(1.0, &mut ui);
    assert!(!t.animating);
    assert!(bars(&mut t, 17).iter().all(|h| (*h - 2.9).abs() < 0.4));
    rests(&mut t, &mut ui);
    // The noise of a microphone in a quiet room is not a voice.
    level.set(0.002);
    rests(&mut t, &mut ui);
}

#[test]
fn bars_follow_a_louder_voice_faster_than_a_quieter_one() {
    let mut t = Harness::with_scale(300.0, 60.0, 4.0);
    t.background(Background::color(Color::BLACK));
    // The size of the wobble does not matter here.
    t.ui.set_reduced_motion(false);
    let level = Cell::new(0.0);
    let mut ui = |ui: &mut Ui| {
        Waveform::new(level.get()).bars(1).color(Color::WHITE).show(ui);
    };
    let mut after = |to: f32, secs: f32| {
        level.set(to);
        t.run(secs, &mut ui);
        bars(&mut t, 1)[0]
    };
    after(0.0, 0.5);
    let up = after(1.0, 0.1);
    assert!(up > 7.0, "{up}");
    after(1.0, 0.5);
    let down = after(0.0, 0.05);
    assert!(down > 5.0, "{down}");
}

#[test]
fn thinking_moves_a_light_and_reduced_motion_keeps_it_still() {
    let mut t = Harness::with_scale(300.0, 60.0, 4.0);
    t.background(Background::color(Color::BLACK));
    let mut ui = |ui: &mut Ui| {
        Waveform::new(0.0).thinking(true).color(Color::WHITE).show(ui);
    };
    t.run(1.0, &mut ui);
    let a = bars(&mut t, 17);
    t.run(0.2, &mut ui);
    let b = bars(&mut t, 17);
    assert!(t.animating && a.iter().zip(&b).any(|(a, b)| (a - b).abs() > 1.0));
    assert!(a.iter().all(|h| *h < 7.0));
    t.ui.set_reduced_motion(true);
    t.run(0.3, &mut ui);
    assert!(!t.animating);
}

#[test]
fn bars_out_of_view_do_not_draw() {
    let mut t = Harness::new(300.0, 100.0);
    let far = Cell::new(false);
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().fill().show(ui, |ui| {
            if far.get() {
                ui.space(2000.0);
            }
            Waveform::new(1.0).show(ui);
            ui.space(2000.0);
        });
    };
    t.run(0.5, &mut ui);
    assert!(t.animating);
    far.set(true);
    t.run(3.0, &mut ui);
    assert!(!t.animating);
}

#[test]
fn everything_that_floats_knows_the_language() {
    let mut t = Harness::new(700.0, 500.0);
    let mut ui = |ui: &mut Ui| {
        ui.set_locale(Locale::CHINESE);
        FloatingPanel::new("").collapsible(FloatCollapse::Header).show(ui, &mut true, |ui| {
            Waveform::new(0.0).show(ui);
        });
    };
    t.settle(&mut ui);
    for word in ["面板", "收起", "关闭", "语音"] {
        assert!(t.get(word).is_some(), "{word}");
    }
}

#[test]
fn less_motion_means_no_motion() {
    let mut t = Harness::new(700.0, 500.0);
    t.ui.set_reduced_motion(true);
    let (open, seen) = (Cell::new(true), Cell::new(Seen::default()));
    let mut ui = |ui: &mut Ui| {
        let mut o = open.get();
        Seen::note(&seen, FloatingPanel::new("Tools").collapsible(FloatCollapse::Bubble).show(ui, &mut o, |ui| ui.button("Inside")));
        FloatingButton::new(icons::PLUS, "New").action(icons::EDIT, "Note").half_hidden(true).show(ui);
        Capsule::text("Saved").wave(Waveform::new(1.0)).show(ui, open.get());
        open.set(o);
    };
    (0..4).for_each(|_| t.step(FRAME, &mut ui));
    assert!(!t.animating);
    assert_eq!(t.find("Saved").h, 38.0);
    t.click("Collapse", &mut ui);
    (0..3).for_each(|_| t.step(FRAME, &mut ui));
    assert!(!t.animating && seen.get().collapsed && t.find("Tools").w == t.find("Tools").h);
    open.set(false);
    (0..3).for_each(|_| t.step(FRAME, &mut ui));
    assert!(!t.animating && t.get("Saved").is_none() && t.get("Tools").is_none());
    rests(&mut t, &mut ui);
}

#[test]
fn a_panel_grows_with_its_content() {
    let mut t = Harness::new(700.0, 500.0);
    let (lines, seen) = (Cell::new(2), Cell::new(Seen::default()));
    let mut ui = |ui: &mut Ui| {
        Seen::note(&seen, FloatingPanel::new("").place(FloatPlace::BottomLeft).show(ui, &mut true, |ui| (0..lines.get()).for_each(|i| ui.label(format!("line {i}")))));
    };
    // Never larger than it ends up while it opens. In the first frame it is not seen yet.
    t.step(FRAME, &mut ui);
    let mut most = 0.0f32;
    for _ in 0..60 {
        t.step(FRAME, &mut ui);
        most = most.max(t.find("Panel").h);
    }
    let low = seen.get().rect;
    assert!(most <= low.h * 1.03, "{most} {low:?}");
    lines.set(5);
    (0..4).for_each(|_| t.step(FRAME, &mut ui));
    let between = t.find("Panel").h;
    t.settle(&mut ui);
    let high = seen.get().rect;
    assert!(low.h < between && between < high.h - 5.0, "{low:?} {between} {high:?}");
    // It keeps to the corner it lies in.
    assert_eq!((high.x, high.bottom()), (14.0, 486.0));
    rests(&mut t, &mut ui);
}

/// A bubble at the bottom opens into a panel that has no room there, and must go up on its way.
#[test]
fn a_panel_changes_its_shape_without_a_jump() {
    let mut t = Harness::new(600.0, 500.0);
    let seen = Cell::new(Seen::default());
    let mut ui = |ui: &mut Ui| {
        let p = FloatingPanel::new("").collapsible(FloatCollapse::Bubble);
        Seen::note(&seen, p.show(ui, &mut true, |ui| ui.space(260.0)));
    };
    t.settle(&mut ui);
    t.click("Collapse", &mut ui);
    t.settle(&mut ui);
    carry(&mut t, seen.get().rect.center(), vec2(90.0, 450.0), &mut ui);
    let mut last = t.find("Panel");
    let ball = last;
    t.move_to(ball.center());
    t.step(FRAME, &mut ui);
    t.press();
    t.release();
    for i in 0..90 {
        t.step(1.0 / 240.0, &mut ui);
        let now = t.find("Panel");
        let far = (now.min() - last.min()).length().max((now.max() - last.max()).length());
        assert!(far < 24.0, "frame {i}: {last:?} to {now:?}");
        last = now;
    }
    t.settle(&mut ui);
    let open = seen.get().rect;
    assert!(open.bottom() > 480.0 && open.x == 14.0 && !seen.get().collapsed, "{open:?}");
    // And back to where the bubble was, at the height of the panel now.
    t.click("Collapse", &mut ui);
    t.settle(&mut ui);
    assert_eq!((seen.get().rect.x, seen.get().rect.w), (14.0, ball.w));
    rests(&mut t, &mut ui);
}

#[path = "../examples/floating/app.rs"]
mod demo;

/// The demo with every material: hold the space bar to talk, copy, and open the floating button.
#[test]
fn the_demo_works() {
    let mut t = Harness::new(1080.0, 700.0);
    t.window.frameless = true;
    t.background(demo::wallpaper());
    t.ui.set_locale(Locale::CHINESE);
    let mut d = demo::Demo::default();
    t.settle(&mut |ui| d.show(ui));
    for (i, m) in demo::MATERIALS.iter().enumerate() {
        t.click(m.0, &mut |ui| d.show(ui));
        t.settle(&mut |ui| d.show(ui));
        assert_eq!((d.material, t.ui.material()), (i, m.2), "{}", m.0);
        // The panel, the button and the cards all fit beside one another.
        let (panel, button) = (t.find("画笔"), t.find("更多"));
        assert!(!panel.intersects(&button) && button.bottom() <= 700.0 && panel.right() <= 1080.0, "{}: {panel:?} {button:?}", m.0);
    }
    let key = |pressed| Event::Key { key: Key::Space, pressed, repeat: false };
    t.event(key(true));
    t.run(0.5, &mut |ui| d.show(ui));
    assert!(d.talking);
    assert!(t.get("正在听").is_some());
    t.event(key(false));
    t.run(0.5, &mut |ui| d.show(ui));
    assert!(!d.talking && t.get("已输入到光标处").is_none());
    t.run(1.5, &mut |ui| d.show(ui));
    assert!(t.get("已输入到光标处").is_some());
    t.run(5.0, &mut |ui| d.show(ui));
    assert!(t.get("已输入到光标处").is_none(), "it leaves by itself");
    // In a text field the space bar writes a space.
    t.click("名字", &mut |ui| d.show(ui));
    t.event(key(true));
    t.run(0.2, &mut |ui| d.show(ui));
    assert!(!d.talking);
    t.event(key(false));
    t.click("更多", &mut |ui| d.show(ui));
    t.settle(&mut |ui| d.show(ui));
    t.click("显示窗口", &mut |ui| d.show(ui));
    assert!(t.commands.contains(&WindowCommand::Show));
}

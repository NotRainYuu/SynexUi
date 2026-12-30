//! Middle button and long press, dragging between widgets, hover cards, forms, shortcut fields,
//! timelines and tours.
use std::cell::{Cell, RefCell};
use synex_ui::input::{Event, PointerButton, TouchPhase};
use synex_ui::{prelude::*, testing::Harness};

const FRAME: f32 = 1.0 / 60.0;
type Show<'a> = &'a mut dyn FnMut(&mut Ui);

fn middle(t: &mut Harness, at: Vec2, ui: Show) {
    t.move_to(at);
    t.step(FRAME, ui);
    for pressed in [true, false] {
        t.event(Event::PointerButton { button: PointerButton::Middle, pressed });
        t.step(FRAME, ui);
    }
    t.settle(ui);
}
fn touch(t: &mut Harness, phase: TouchPhase, at: Vec2, ui: Show) {
    t.event(Event::Touch { phase, at });
    t.step(FRAME, ui);
}
/// Pick something up and carry it to `to`, without letting go.
fn carry(t: &mut Harness, from: Vec2, to: Vec2, ui: Show) {
    t.move_to(from);
    t.step(FRAME, ui);
    t.press();
    t.step(FRAME, ui);
    for i in 1..=8 {
        t.move_to(from.lerp(to, i as f32 / 8.0));
        t.step(FRAME, ui);
    }
    t.run(0.4, ui);
}
fn let_go(t: &mut Harness, ui: Show) {
    t.release();
    t.step(FRAME, ui);
    t.settle(ui);
}

// --- Middle button and long press ----------------------------------------------------------------

#[test]
fn the_middle_button_reaches_what_is_around_the_pointer() {
    let (label, card, other) = (Cell::new(0), Cell::new(0), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        let id = Id::new("card");
        Panel::card().id(id).show(ui, |ui| {
            let r = ui.button("In the card");
            label.set(label.get() + ui.middle_clicked(r.id) as u32);
            assert!(!r.clicked && !r.pressed);
        });
        card.set(card.get() + ui.middle_clicked(id) as u32);
        let r = ui.button("Other");
        other.set(other.get() + ui.middle_clicked(r.id) as u32);
        ui.disabled(true, |ui| assert!(!ui.middle_clicked(id)));
        let off = Button::new("Off").enabled(false).show(ui);
        assert!(!ui.middle_clicked(off.id));
    };
    let mut t = Harness::new(400.0, 300.0);
    t.settle(&mut ui);
    let at = t.find("In the card").center();
    middle(&mut t, at, &mut ui);
    assert_eq!((label.get(), card.get(), other.get()), (1, 1, 0));
    let off = t.find("Off").center();
    middle(&mut t, off, &mut ui);
    // Pressed on one thing and let go on another is a click on neither.
    let to = t.find("Other").center();
    t.move_to(at);
    t.event(Event::PointerButton { button: PointerButton::Middle, pressed: true });
    t.step(FRAME, &mut ui);
    t.move_to(to);
    t.event(Event::PointerButton { button: PointerButton::Middle, pressed: false });
    t.settle(&mut ui);
    assert_eq!((label.get(), card.get(), other.get()), (1, 1, 0));
}

#[test]
fn the_middle_button_closes_tabs_that_can_be_closed() {
    let (tabs, at) = (RefCell::new(vec!["One", "Two", "Pinned", "Four"]), Cell::new(0usize));
    let mut ui = |ui: &mut Ui| {
        let mut sel = at.get();
        let items = tabs.borrow().iter().map(|t| if *t == "Pinned" { TabItem::new(*t).closable(false) } else { TabItem::new(*t) }).collect::<Vec<_>>();
        let r = Tabs::new(items).closable().show(ui, &mut sel);
        at.set(sel);
        r.apply(&mut tabs.borrow_mut());
    };
    let mut t = Harness::new(700.0, 200.0);
    t.settle(&mut ui);
    for name in ["Two", "Pinned"] {
        let p = t.find(name).center();
        middle(&mut t, p, &mut ui);
    }
    assert_eq!(*tabs.borrow(), ["One", "Pinned", "Four"]);
    assert_eq!(at.get(), 0, "the tab that was open stays open");
}

#[test]
fn a_long_press_fires_once_in_a_window_at_rest_and_is_no_click() {
    let (long, clicks) = (Cell::new(0), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        let r = ui.button("Hold me");
        long.set(long.get() + ui.long_pressed(&r, 0.6) as u32);
        clicks.set(clicks.get() + r.clicked as u32);
        for odd in [f32::NAN, f32::INFINITY] {
            let r = ui.button("Odd");
            _ = ui.long_pressed(&r, odd);
        }
    };
    let mut t = Harness::new(300.0, 300.0);
    t.settle(&mut ui);
    let at = t.find("Hold me").center();
    t.click_at(at, &mut ui);
    assert_eq!((long.get(), clicks.get()), (0, 1), "a short press is a click");
    t.press();
    t.run(0.4, &mut ui);
    assert_eq!(long.get(), 0);
    t.run(1.5, &mut ui);
    assert_eq!(long.get(), 1);
    let_go(&mut t, &mut ui);
    assert_eq!((long.get(), clicks.get()), (1, 1), "letting go does nothing more");
    t.click_at(at, &mut ui);
    assert_eq!((long.get(), clicks.get()), (1, 2), "the next click counts again");
    // Moved away, it is something else.
    t.press();
    t.step(FRAME, &mut ui);
    t.move_to(at + vec2(12.0, 0.0));
    t.run(1.5, &mut ui);
    let_go(&mut t, &mut ui);
    assert_eq!(long.get(), 1);
}

#[test]
fn a_finger_and_the_space_bar_can_press_long() {
    let (long, clicks) = (Cell::new(0), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        ui.scroll(|ui| {
            let r = ui.button("Hold me");
            long.set(long.get() + ui.long_pressed(&r, 0.6) as u32);
            clicks.set(clicks.get() + r.clicked as u32);
            for i in 0..60 {
                ui.label(format!("line {i}"));
            }
        });
    };
    let mut t = Harness::new(300.0, 300.0);
    t.settle(&mut ui);
    let at = t.find("Hold me").center();
    touch(&mut t, TouchPhase::Started, at, &mut ui);
    t.run(1.0, &mut ui);
    assert_eq!(long.get(), 1);
    touch(&mut t, TouchPhase::Ended, at, &mut ui);
    t.settle(&mut ui);
    assert_eq!((long.get(), clicks.get()), (1, 0));
    touch(&mut t, TouchPhase::Started, at, &mut ui);
    touch(&mut t, TouchPhase::Ended, at, &mut ui);
    t.settle(&mut ui);
    assert_eq!((long.get(), clicks.get()), (1, 1), "a tap still is a click");

    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    let id = t.id_of("Hold me").unwrap();
    t.ui.focus(id);
    t.settle(&mut ui);
    t.event(Event::Key { key: Key::Space, pressed: true, repeat: false });
    t.run(0.3, &mut ui);
    t.move_to(vec2(250.0, 250.0));
    t.run(0.7, &mut ui);
    assert_eq!(long.get(), 2, "wherever the pointer goes meanwhile");
    t.event(Event::Key { key: Key::Space, pressed: false, repeat: false });
    t.settle(&mut ui);
    assert_eq!((long.get(), clicks.get()), (2, 1));
    t.key(Modifiers::NONE, Key::Space, &mut ui);
    assert_eq!((long.get(), clicks.get()), (2, 2));
}

#[test]
fn a_resting_finger_means_one_thing_only() {
    let (card, drag) = (Cell::new(false), Cell::new(false));
    let (long, open) = (Cell::new(0), Cell::new(false));
    let mut ui = |ui: &mut Ui| {
        ui.scroll(|ui| {
            let r = ui.button("Hold me");
            if drag.get() {
                ui.drag_source(&r, || 1u32, |ui| ui.button("Hold me"));
            }
            if card.get() {
                open.set(HoverCard::new(&r).show(ui, |ui| ui.label("More")).is_some());
            } else {
                long.set(long.get() + ui.long_pressed(&r, 0.4) as u32);
            }
            ContextMenu::new(&r).show(ui, |m| {
                m.item("Copy");
            });
            Container::new(Style::column().height(400.0)).show(ui, |_| {});
        });
    };
    // With and without something to scroll, which touch tells apart.
    for (height, drags) in [(300.0, false), (300.0, true), (700.0, false), (700.0, true)] {
        drag.set(drags);
        for with_card in [false, true] {
            card.set(with_card);
            (long.set(0), open.set(false));
            let mut t = Harness::new(300.0, height);
            t.settle(&mut ui);
            let at = t.find("Hold me").center();
            touch(&mut t, TouchPhase::Started, at, &mut ui);
            t.run(0.45, &mut ui);
            assert_eq!(long.get(), !with_card as u32, "counted from the touch");
            t.run(0.6, &mut ui);
            assert!(!open.get());
            touch(&mut t, TouchPhase::Ended, at, &mut ui);
            t.settle(&mut ui);
            assert_eq!(t.get("Copy").is_some(), with_card, "{height} {drags}: the menu comes before the card and after the long press");
        }
    }
}

#[test]
fn a_hover_card_makes_way_for_a_drag() {
    let (open, held) = (Cell::new(false), Cell::new(false));
    let mut ui = |ui: &mut Ui| {
        let r = ui.button("Take me");
        held.set(ui.drag_source(&r, || 1u32, |ui| ui.button("Take me")));
        open.set(HoverCard::new(&r).show(ui, |ui| ui.label("More")).is_some());
    };
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    let at = t.find("Take me").center();
    touch(&mut t, TouchPhase::Started, at, &mut ui);
    t.run(1.0, &mut ui);
    assert!(open.get());
    for i in 1..=5 {
        touch(&mut t, TouchPhase::Moved, at + vec2(0.0, i as f32 * 20.0), &mut ui);
    }
    t.run(0.5, &mut ui);
    assert!(held.get() && !open.get());
    touch(&mut t, TouchPhase::Ended, at + vec2(0.0, 100.0), &mut ui);
    t.settle(&mut ui);
    assert!(!held.get() && !open.get() && !t.animating);
}

#[test]
fn a_long_press_wakes_the_window_only_once() {
    let mut ui = |ui: &mut Ui| {
        let r = ui.button("Hold me");
        ui.long_pressed(&r, 0.5);
    };
    let mut t = Harness::new(300.0, 300.0);
    t.settle(&mut ui);
    assert!(!t.animating);
    t.move_to(t.find("Hold me").center());
    t.press();
    t.run(3.0, &mut ui);
    assert!(!t.animating, "nothing moves while it is held on");
}

// --- Drag and drop -------------------------------------------------------------------------------

struct Task(usize);

/// Two boxes with cards in them, the last one asked for its drops before the cards are shown.
struct Board {
    boxes: RefCell<[Vec<&'static str>; 2]>,
    clicks: Cell<u32>,
    lit: Cell<Option<usize>>,
    held: RefCell<Option<String>>,
    /// Sources first or targets first.
    late: bool,
}

impl Board {
    fn new(late: bool) -> Self {
        Board { boxes: RefCell::new([vec!["Paint", "Sing"], vec!["Rest"]]), clicks: Cell::new(0), lit: Cell::new(None), held: RefCell::default(), late }
    }
    fn target(&self, ui: &mut Ui, i: usize) {
        let id = Id::new(("box", i));
        if ui.drop_hovered::<Task>(id) {
            self.lit.set(Some(i));
        }
        assert!(ui.drop_target::<String>(id).is_none(), "of another type");
        if let Some(Task(n)) = ui.drop_target::<Task>(id) {
            let mut b = self.boxes.borrow_mut();
            let name = b[n / 10].remove(n % 10);
            b[i].push(name);
        }
    }
    fn show(&self, ui: &mut Ui) {
        self.lit.set(None);
        *self.held.borrow_mut() = None;
        ui.row(|ui| {
            for i in 0..2 {
                if !self.late {
                    self.target(ui, i);
                }
                let cards = self.boxes.borrow()[i].clone();
                Panel::card().id(Id::new(("box", i))).width(180.0).height(220.0).show(ui, |ui| {
                    for (j, name) in cards.iter().enumerate() {
                        let r = ui.button(*name);
                        self.clicks.set(self.clicks.get() + r.clicked as u32);
                        if ui.drag_source(&r, || Task(i * 10 + j), |ui| ui.button(*name)) {
                            *self.held.borrow_mut() = Some(name.to_string());
                        }
                    }
                });
                if self.late {
                    self.target(ui, i);
                }
            }
        });
    }
}

#[test]
fn a_widget_is_dragged_into_another_one_whoever_comes_first() {
    for late in [false, true] {
        let b = Board::new(late);
        let mut ui = |ui: &mut Ui| b.show(ui);
        let mut t = Harness::new(500.0, 400.0);
        t.settle(&mut ui);
        let (from, to) = (t.find("Paint").center(), t.find("Rest").center() + vec2(0.0, 80.0));
        carry(&mut t, from, to, &mut ui);
        assert_eq!(b.held.borrow().as_deref(), Some("Paint"));
        assert_eq!(b.lit.get(), Some(1));
        assert_eq!(t.semantics().iter().filter(|s| s.label == "Paint").count(), 1, "the ghost is not read out");
        t.release();
        t.step(FRAME, &mut ui);
        assert_eq!(*b.boxes.borrow(), [vec!["Sing"], vec!["Rest", "Paint"]], "at once, late: {late}");
        assert_eq!(b.lit.get(), None);
        t.settle(&mut ui);
        assert!(!t.animating);
        assert_eq!((b.clicks.get(), b.boxes.borrow()[1].len()), (0, 2));
        // What it was is a button like before.
        t.click("Paint", &mut ui);
        assert_eq!(b.clicks.get(), 1);
        t.drag(t.find("Paint").center(), from, &mut ui);
        t.settle(&mut ui);
        assert_eq!(*b.boxes.borrow(), [vec!["Sing", "Paint"], vec!["Rest"]], "and back");
    }
}

#[test]
fn dropped_nowhere_it_goes_home_and_escape_gives_up() {
    let b = Board::new(false);
    let open = Cell::new(true);
    let mut ui = |ui: &mut Ui| {
        let mut o = open.get();
        Dialog::new("Board").width(520.0).show(ui, &mut o, |ui| b.show(ui));
        open.set(o);
    };
    let before = b.boxes.borrow().clone();
    let mut t = Harness::new(700.0, 600.0);
    t.settle(&mut ui);
    let (from, to) = (t.find("Paint").center(), t.find("Rest").center() + vec2(0.0, 80.0));
    carry(&mut t, from, vec2(20.0, 20.0), &mut ui);
    assert!(b.held.borrow().is_some());
    assert_eq!(b.lit.get(), None);
    t.release();
    t.step(FRAME, &mut ui);
    assert!(b.held.borrow().is_none());
    t.settle(&mut ui);
    assert!(!t.animating);
    assert_eq!(*b.boxes.borrow(), before);

    carry(&mut t, from, to, &mut ui);
    assert_eq!(b.lit.get(), Some(1));
    t.key(Modifiers::NONE, Key::Escape, &mut ui);
    assert!(b.held.borrow().is_none() && b.lit.get().is_none());
    assert!(open.get(), "Escape took back the drag, not the dialog");
    let_go(&mut t, &mut ui);
    assert_eq!((b.boxes.borrow().clone(), b.clicks.get()), (before, 0));
    t.key(Modifiers::NONE, Key::Escape, &mut ui);
    assert!(!open.get());
}

#[test]
fn a_finger_drags_after_a_moment_and_scrolls_otherwise() {
    let got = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        let bin = Id::new("bin");
        Panel::card().id(bin).height(90.0).show(ui, |ui| ui.label("Bin"));
        got.set(got.get() + ui.drop_target::<Task>(bin).map_or(0, |t| t.0));
        ui.scroll(|ui| {
            for i in 0..40 {
                let r = ui.button(format!("Task {i}"));
                ui.drag_source(&r, || Task(i), |ui| ui.label("one"));
            }
        });
    };
    let mut t = Harness::new(300.0, 400.0);
    t.settle(&mut ui);
    let (at, bin) = (t.find("Task 3").center(), t.find("Bin").center());
    let swipe = |t: &mut Harness, rest: f32, ui: Show| {
        touch(t, TouchPhase::Started, at, ui);
        t.run(rest, ui);
        for i in 1..=8 {
            touch(t, TouchPhase::Moved, at.lerp(bin, i as f32 / 8.0), ui);
        }
        touch(t, TouchPhase::Ended, bin, ui);
        t.settle(ui);
    };
    swipe(&mut t, 0.0, &mut ui);
    assert_eq!(got.get(), 0);
    let now = t.ui.rect_of(t.id_of("Task 3").unwrap()).unwrap();
    assert!(now.center().y < at.y - 50.0, "it scrolled");
    let mut t = Harness::new(300.0, 400.0);
    t.settle(&mut ui);
    swipe(&mut t, 0.5, &mut ui);
    assert_eq!(got.get(), 3);
}

#[test]
fn a_list_scrolls_while_something_is_held_near_its_end() {
    let got = Cell::new(None);
    let area = Id::new("list");
    let mut ui = |ui: &mut Ui| {
        let r = ui.button("Take me");
        ui.drag_source(&r, || 7u32, |ui| ui.label("7"));
        ScrollArea::vertical().id(area).height(300.0).show(ui, |ui| {
            for i in 0..60 {
                let id = Id::new(("row", i));
                Panel::card().id(id).show(ui, |ui| ui.label(format!("row {i}")));
                if ui.drop_target::<u32>(id).is_some() {
                    got.set(Some(i));
                }
            }
        });
    };
    let mut t = Harness::new(300.0, 400.0);
    t.settle(&mut ui);
    let (from, list) = (t.find("Take me").center(), t.ui.rect_of(area).unwrap());
    carry(&mut t, from, list.center(), &mut ui);
    assert_eq!(t.ui.scroll_offset(area).y, 0.0);
    t.move_to(vec2(list.center().x, list.bottom() - 8.0));
    t.run(1.0, &mut ui);
    let at = t.ui.scroll_offset(area).y;
    assert!(at > 300.0, "{at}");
    let end = vec2(list.center().x, list.y + 90.0);
    t.move_to(end);
    t.run(0.5, &mut ui);
    let_go(&mut t, &mut ui);
    let i = got.get().expect("a row was under it");
    assert!(i > 3 && t.ui.rect_of(Id::new(("row", i))).unwrap().contains(end));
}

#[test]
fn of_targets_inside_each_other_the_inner_one_gets_it() {
    let got = RefCell::new(Vec::new());
    let mut ui = |ui: &mut Ui| {
        let r = ui.button("Take me");
        ui.drag_source(&r, || 7u32, |ui| ui.label("7"));
        let (outer, inner) = (Id::new("outer"), Id::new("inner"));
        Panel::card().id(outer).padding(30.0).show(ui, |ui| {
            Panel::card().id(inner).show(ui, |ui| ui.label("Inside"));
            if ui.drop_target::<u32>(inner).is_some() {
                got.borrow_mut().push("inner");
            }
        });
        if ui.drop_target::<u32>(outer).is_some() {
            got.borrow_mut().push("outer");
        }
    };
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    let from = t.find("Take me").center();
    let inner = t.find("Inside");
    for to in [inner.center(), vec2(inner.center().x, inner.y - 30.0)] {
        t.drag(from, to, &mut ui);
        t.settle(&mut ui);
    }
    assert_eq!(*got.borrow(), ["inner", "outer"]);
}

#[test]
fn a_drag_survives_what_happens_around_it() {
    let (there, got, still) = (Cell::new(true), Cell::new(0), Cell::new(false));
    let mut ui = |ui: &mut Ui| {
        ui.set_reduced_motion(still.get());
        if there.get() {
            let r = ui.button("Take me");
            ui.drag_source(&r, || 7u32, |ui| ui.label("7"));
        }
        let id = Id::new("target");
        Panel::card().id(id).show(ui, |ui| ui.label("Here"));
        got.set(got.get() + ui.drop_target::<u32>(id).unwrap_or(0));
    };
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    let (from, to) = (t.find("Take me").center(), t.find("Here").center());
    // All of it between two frames, also when no motion keeps the window awake.
    for k in 1..=2 {
        still.set(k == 2);
        t.move_to(from);
        t.step(FRAME, &mut ui);
        t.press();
        t.move_to(to);
        t.release();
        t.step(FRAME, &mut ui);
        while t.animating {
            t.step(FRAME, &mut ui);
        }
        assert_eq!(got.get(), 7 * k);
    }
    still.set(false);
    // The window loses the keyboard while something is held.
    carry(&mut t, from, to, &mut ui);
    t.event(Event::WindowFocus(false));
    t.settle(&mut ui);
    t.event(Event::WindowFocus(true));
    let_go(&mut t, &mut ui);
    assert!(!t.animating && got.get() <= 21);
    let now = got.get();
    // What is dragged goes away.
    carry(&mut t, from, vec2(300.0, 350.0), &mut ui);
    there.set(false);
    t.run(0.5, &mut ui);
    let_go(&mut t, &mut ui);
    assert!(!t.animating);
    assert_eq!(got.get(), now);
}

// --- HoverCard -----------------------------------------------------------------------------------

#[test]
fn a_hover_card_waits_and_lets_the_pointer_in() {
    let (inside, pressed, note) = (Cell::new(false), Cell::new(0), RefCell::new(String::new()));
    let mut ui = |ui: &mut Ui| {
        let r = ui.button("Ada");
        inside.set(false);
        HoverCard::new(&r).width(200.0).show(ui, |ui| {
            inside.set(true);
            pressed.set(pressed.get() + ui.button("Follow").clicked as u32);
            ui.text_field("Note", &mut note.borrow_mut());
        });
        ui.button("Elsewhere");
    };
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    let ada = t.find("Ada");
    t.move_to(ada.center());
    t.run(0.2, &mut ui);
    assert!(!inside.get(), "not at once");
    t.run(0.5, &mut ui);
    assert!(inside.get());
    t.settle(&mut ui);
    assert!(!t.animating, "an open card rests");
    // Across the gap, slowly.
    let follow = t.find("Follow").center();
    t.move_to(vec2(ada.center().x, ada.bottom() + 5.0));
    t.run(0.15, &mut ui);
    t.move_to(follow);
    t.run(1.0, &mut ui);
    assert!(inside.get());
    t.click_at(follow, &mut ui);
    assert_eq!(pressed.get(), 1);
    t.move_to(vec2(380.0, 380.0));
    t.run(1.0, &mut ui);
    assert!(!inside.get(), "a click in it does not keep it open");
    // Into the gap after the window has slept for a while.
    t.move_to(ada.center());
    t.run(1.0, &mut ui);
    t.move_to(vec2(ada.center().x, ada.bottom() + 5.0));
    t.step(10.0, &mut ui);
    t.step(FRAME, &mut ui);
    t.move_to(follow);
    t.run(1.0, &mut ui);
    assert!(inside.get());
    // While the user types in it, it stays.
    t.click("Note", &mut ui);
    t.move_to(vec2(380.0, 380.0));
    t.event(Event::PointerLeft);
    t.run(1.0, &mut ui);
    assert!(inside.get());
    t.click_at(vec2(380.0, 380.0), &mut ui);
    assert!(!inside.get());
}

#[test]
fn a_hover_card_higher_than_the_window_scrolls() {
    let mut ui = |ui: &mut Ui| {
        let r = ui.button("Ada");
        HoverCard::new(&r).width(200.0).show(ui, |ui| {
            for i in 0..14 {
                ui.label(format!("line {i}"));
            }
            ui.button("Last");
        });
    };
    let mut t = Harness::new(300.0, 240.0);
    t.settle(&mut ui);
    t.move_to(t.find("Ada").center());
    t.run(1.0, &mut ui);
    t.move_to(vec2(150.0, 150.0));
    t.run(0.1, &mut ui);
    t.event(Event::Wheel(vec2(0.0, -2000.0)));
    t.run(1.0, &mut ui);
    assert!(t.find("Last").bottom() < 232.0);
}

#[test]
fn a_hover_card_closes_on_leaving_escape_and_a_click() {
    let (inside, clicks) = (Cell::new(false), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        let r = ui.button("Ada");
        clicks.set(clicks.get() + r.clicked as u32);
        inside.set(HoverCard::new(&r).show(ui, |ui| ui.button("Follow")).is_some());
    };
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    let ada = t.find("Ada").center();
    let open = |t: &mut Harness, ui: Show| {
        t.move_to(vec2(380.0, 380.0));
        t.run(1.0, ui);
        t.move_to(ada);
        t.run(1.0, ui);
        assert!(inside.get());
    };
    open(&mut t, &mut ui);
    t.move_to(vec2(380.0, 380.0));
    t.run(0.8, &mut ui);
    assert!(!inside.get());
    open(&mut t, &mut ui);
    t.key(Modifiers::NONE, Key::Escape, &mut ui);
    t.run(2.0, &mut ui);
    assert!(!inside.get(), "and it stays closed while the pointer rests there");
    open(&mut t, &mut ui);
    t.click_at(ada, &mut ui);
    t.run(2.0, &mut ui);
    assert!(!inside.get());
    assert_eq!(clicks.get(), 1);
}

#[test]
fn a_hover_card_opens_for_the_keyboard_and_for_a_finger() {
    let (inside, clicks, follow) = (Cell::new(false), Cell::new(0), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        let r = ui.button("Ada");
        clicks.set(clicks.get() + r.clicked as u32);
        inside.set(false);
        HoverCard::new(&r).show(ui, |ui| {
            inside.set(true);
            follow.set(follow.get() + ui.button("Follow").clicked as u32);
        });
        ui.button("After");
    };
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    t.run(1.0, &mut ui);
    assert!(inside.get());
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    t.run(1.0, &mut ui);
    assert_eq!(t.ui.focused(), t.id_of("Follow"), "Tab leads into the card");
    assert!(inside.get());
    t.key(Modifiers::NONE, Key::Escape, &mut ui);
    t.run(1.0, &mut ui);
    assert!(!inside.get());
    assert_eq!(t.ui.focused(), t.id_of("Ada"));

    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    let ada = t.find("Ada").center();
    touch(&mut t, TouchPhase::Started, ada, &mut ui);
    t.run(1.0, &mut ui);
    assert!(inside.get());
    touch(&mut t, TouchPhase::Ended, ada, &mut ui);
    t.run(2.0, &mut ui);
    assert!(inside.get(), "it stays when the finger is lifted");
    assert_eq!(clicks.get(), 0, "which is no click");
    let at = t.find("Follow").center();
    touch(&mut t, TouchPhase::Started, at, &mut ui);
    touch(&mut t, TouchPhase::Ended, at, &mut ui);
    t.settle(&mut ui);
    assert_eq!(follow.get(), 1);
    let at = vec2(380.0, 380.0);
    touch(&mut t, TouchPhase::Started, at, &mut ui);
    touch(&mut t, TouchPhase::Ended, at, &mut ui);
    t.run(1.0, &mut ui);
    assert!(!inside.get());
}

// --- Form ----------------------------------------------------------------------------------------

#[test]
fn the_controls_of_a_form_are_lined_up() {
    let (name, port, on) = (RefCell::new(String::new()), RefCell::new(String::new()), Cell::new(false));
    let bad = Cell::new(false);
    let mut ui = |ui: &mut Ui| {
        Form::new().show(ui, |ui| {
            FormRow::new("Name").hint("As others see it").show(ui, |ui| ui.text_field("Ada", &mut name.borrow_mut()));
            FormRow::new("Port of the server").error(bad.get().then_some("Not a number")).show(ui, |ui| ui.text_field("", &mut port.borrow_mut()));
            let mut v = on.get();
            FormRow::new("Encrypt").show(ui, |ui| ui.switch("", &mut v));
            on.set(v);
        });
    };
    let mut t = Harness::new(600.0, 400.0);
    t.settle(&mut ui);
    assert!(!t.animating);
    // The row gives its name to what has none.
    let all = ["Name", "Port of the server", "Encrypt"].map(|n| t.find(n));
    assert!(all.iter().all(|r| (r.x - all[0].x).abs() < 0.6 && r.x > 100.0), "{all:?}");
    assert!((all[0].w - all[1].w).abs() < 0.6 && all[0].right() > 540.0);
    // How red the upper edge of a field is.
    let red = |t: &mut Harness, r: Rect| {
        let shot = t.snapshot();
        let at = |y: usize| (y * shot.width() as usize + r.center().x as usize) * 4;
        (0..4).map(|d| at(r.y as usize + d)).map(|i| shot.pixels()[i] as i32 - shot.pixels()[i + 2] as i32).max().unwrap_or(0)
    };
    let quiet = red(&mut t, all[1]);
    // An error makes room below its row.
    let y = all[2].y;
    bad.set(true);
    t.settle(&mut ui);
    assert!(red(&mut t, all[1]) > quiet + 60 && (red(&mut t, all[0]) - red(&mut t, all[1])).abs() > 60, "only the field of the row turns red");
    assert!(t.find("Encrypt").y > y + 10.0);
    assert!(t.get("Not a number").is_some_and(|s| s.role == Role::Alert));
    bad.set(false);
    t.settle(&mut ui);
    assert!((t.find("Encrypt").y - y).abs() < 0.6);
    // Too narrow for both: one below the other.
    t.resize(300.0, 500.0);
    t.settle(&mut ui);
    let all = ["Name", "Port of the server", "Encrypt"].map(|n| t.find(n));
    assert!(all[0].x < 40.0 && all[0].w > 240.0 && all[0].y > 40.0, "{all:?}");
    // A click on the words goes to the control.
    t.resize(600.0, 400.0);
    t.settle(&mut ui);
    let port = t.find("Port of the server");
    t.click_at(vec2(40.0, port.center().y), &mut ui);
    assert_eq!(t.ui.focused(), t.id_of("Port of the server"));
    let encrypt = t.find("Encrypt");
    t.click_at(vec2(40.0, encrypt.center().y), &mut ui);
    t.settle(&mut ui);
    assert!(on.get());
}

#[test]
fn the_label_of_a_form_row_is_level_with_a_large_control() {
    let large = Cell::new(false);
    let mut ui = |ui: &mut Ui| {
        let size = if large.get() { ControlSize::Large } else { ControlSize::Medium };
        FormRow::new("Name").show(ui, |ui| TextField::new().control_size(size).show(ui, &mut String::new()));
        FormRow::new("Notes").show(ui, |ui| TextArea::new().rows(6, 9).show(ui, &mut String::new()));
    };
    let mut t = Harness::new(500.0, 400.0);
    t.settle(&mut ui);
    // The middle of the dark words on the left, beside a control that begins at `top`.
    let middle = |t: &mut Harness, top: f32| {
        let (shot, w) = (t.snapshot(), 500usize);
        let row = |y: usize| (0..60).map(|x| shot.pixels()[(y * w + x) * 4 + 1] as i32).collect::<Vec<_>>();
        let inked = |y: &usize| row(*y).windows(2).any(|p| (p[0] - p[1]).abs() > 60);
        let all: Vec<usize> = (top as usize..top as usize + 50).filter(inked).collect();
        (all[0] + all[all.len() - 1]) as f32 * 0.5 - top
    };
    let (name, notes) = (t.find("Name"), t.find("Notes"));
    let (a, b) = (middle(&mut t, name.y), middle(&mut t, notes.y));
    assert!((a - name.h * 0.5).abs() < 3.0 && (a - b).abs() < 2.0, "{a} {b}");
    large.set(true);
    t.settle(&mut ui);
    let name = t.find("Name");
    let c = middle(&mut t, name.y);
    assert!((c - a - 5.0).abs() < 1.1, "{a} {c}");
}

#[test]
fn forms_take_odd_numbers_and_long_words() {
    let text = RefCell::new(String::new());
    let mut ui = |ui: &mut Ui| {
        for w in [f32::NAN, f32::INFINITY, -5.0, 0.0, 1.0e9] {
            Form::new().label_width(w).control_width(w).show(ui, |ui| {
                FormRow::new("A label with far too many words for a label, one would think").hint("x".repeat(300)).show(ui, |ui| ui.text_field("", &mut text.borrow_mut()));
                FormRow::new("").show(ui, |_| {});
            });
        }
        FormRow::new("Alone").required().show(ui, |ui| ui.label("without a form"));
        Form::new().stacked().show(ui, |ui| FormRow::new("Stacked").show(ui, |ui| ui.text_field("", &mut text.borrow_mut())));
    };
    for w in [500.0, 90.0, 1.0] {
        let mut t = Harness::new(w, 400.0);
        t.settle(&mut ui);
        t.snapshot();
    }
}

// --- ShortcutField -------------------------------------------------------------------------------

const SAVE: (Modifiers, Key) = (Modifiers::COMMAND, Key::Char('s'));

#[test]
fn a_shortcut_field_records_and_nothing_else_hears_the_keys() {
    let (value, saved, open) = (Cell::new(None), Cell::new(0), Cell::new(true));
    let changed = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        saved.set(saved.get() + ui.shortcut(SAVE.0, SAVE.1) as u32);
        let mut o = open.get();
        Dialog::new("Settings").show(ui, &mut o, |ui| {
            saved.set(saved.get() + ui.shortcut(SAVE.0, SAVE.1) as u32);
            let mut v = value.get();
            let r = ShortcutField::new().label("Search").show(ui, &mut v);
            changed.set(changed.get() + r.changed as u32);
            value.set(v);
            ui.button("After");
        });
        open.set(o);
    };
    let mut t = Harness::new(500.0, 400.0);
    t.settle(&mut ui);
    t.key(SAVE.0, SAVE.1, &mut ui);
    assert_eq!(saved.get(), 1);
    t.click("Search", &mut ui);
    assert_eq!(t.get("Search").unwrap().value.as_deref(), Some("Press the keys"));
    t.settle(&mut ui);
    assert!(!t.animating, "it waits without drawing");
    t.key(SAVE.0, SAVE.1, &mut ui);
    assert_eq!((value.get(), saved.get(), changed.get()), (Some(SAVE), 1, 1));
    t.key(SAVE.0, SAVE.1, &mut ui);
    assert_eq!(saved.get(), 2, "it listens no longer");
    // Escape leaves everything as it was.
    t.click("Search", &mut ui);
    t.key(Modifiers::NONE, Key::Escape, &mut ui);
    assert!(open.get());
    assert_eq!((value.get(), changed.get()), (Some(SAVE), 1));
    // Enter begins as well, and Backspace takes it away.
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    assert_eq!(value.get(), Some((Modifiers::NONE, Key::Enter)), "Enter itself is a key like others");
    t.key(Modifiers::NONE, Key::Space, &mut ui);
    t.key(Modifiers::NONE, Key::Backspace, &mut ui);
    assert_eq!((value.get(), changed.get()), (None, 3));
    // Tab leads on.
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    assert_eq!(t.ui.focused(), t.id_of("After"));
    t.settle(&mut ui);
    t.key(SAVE.0, SAVE.1, &mut ui);
    assert_eq!((value.get(), saved.get()), (None, 3));
    // The button takes it away too, and the dialog closes as ever.
    value.set(Some(SAVE));
    t.settle(&mut ui);
    t.click("Clear", &mut ui);
    assert_eq!(value.get(), None);
    t.key(Modifiers::NONE, Key::Escape, &mut ui);
    assert!(!open.get());
}

#[test]
fn recording_alt_does_not_open_the_menu_bar() {
    let (value, file) = (Cell::new(None), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        MenuBar::new().show(ui, |m| m.menu("&File", |m| file.set(file.get() + m.item("Quit").clicked() as u32)));
        let mut v = value.get();
        ShortcutField::new().label("Search").show(ui, &mut v);
        value.set(v);
    };
    let mut t = Harness::new(400.0, 300.0);
    t.settle(&mut ui);
    t.click("Search", &mut ui);
    for k in [Key::Char('f'), Key::Char('q'), Key::F(10)] {
        t.event(Event::Modifiers(Modifiers::ALT));
        t.run(0.1, &mut ui);
        t.key(Modifiers::ALT, k, &mut ui);
        t.settle(&mut ui);
        assert_eq!(value.get(), Some((Modifiers::ALT, k)));
        assert_eq!(t.ui.focused(), t.id_of("Search"));
        assert!(t.get("Quit").is_none());
        t.key(Modifiers::NONE, Key::Enter, &mut ui);
    }
}

#[test]
fn a_shortcut_field_gives_way_in_a_narrow_place() {
    let mut value = Some((Modifiers::CTRL.with_shift(), Key::PageDown));
    let mut ui = |ui: &mut Ui| {
        ShortcutField::new().label("Narrow").show(ui, &mut value);
        ui.row(|ui| {
            ShortcutField::new().label("In a row").show(ui, &mut None);
        });
    };
    let mut t = Harness::new(400.0, 300.0);
    t.settle(&mut ui);
    assert!(t.find("In a row").w >= 148.0);
    t.resize(110.0, 300.0);
    t.settle(&mut ui);
    assert!(t.find("Narrow").w <= 110.0 && t.find("In a row").w <= 110.0);
}

#[test]
fn a_shortcut_field_turns_down_what_does_not_fit() {
    let value = Cell::new(None);
    let mut ui = |ui: &mut Ui| {
        let mut v = value.get();
        ShortcutField::new().label("Search").require_modifier().filter(|m, k| (m, k) != SAVE).show(ui, &mut v);
        value.set(v);
        ui.button("Beside");
    };
    let mut t = Harness::new(400.0, 300.0);
    t.settle(&mut ui);
    t.click("Search", &mut ui);
    for (m, k) in [(Modifiers::NONE, Key::Char('s')), (Modifiers::SHIFT, Key::Char('s')), SAVE] {
        t.key(m, k, &mut ui);
        assert_eq!(value.get(), None);
    }
    t.key(Modifiers::NONE, Key::F(5), &mut ui);
    assert_eq!(value.get(), Some((Modifiers::NONE, Key::F(5))));
    // A click elsewhere gives up.
    t.click("Search", &mut ui);
    t.click("Beside", &mut ui);
    t.key(Modifiers::CTRL, Key::Char('q'), &mut ui);
    assert_eq!(value.get(), Some((Modifiers::NONE, Key::F(5))));
    // So does another window.
    t.click("Search", &mut ui);
    for on in [false, true] {
        t.window.focused = on;
        t.event(Event::WindowFocus(on));
        t.settle(&mut ui);
    }
    t.key(Modifiers::CTRL, Key::Char('q'), &mut ui);
    assert_eq!(value.get(), Some((Modifiers::NONE, Key::F(5))));
}

// --- Separator and Timeline ----------------------------------------------------------------------

#[test]
fn words_stand_in_the_middle_of_a_line() {
    let mut ui = |ui: &mut Ui| {
        ui.separator_with("or");
        ui.row(|ui| {
            Panel::card().height(120.0).show(ui, |ui| ui.label("left"));
            ui.separator_with("and");
            Panel::card().height(120.0).show(ui, |ui| ui.label("right"));
        });
    };
    let mut t = Harness::new(400.0, 300.0);
    t.settle(&mut ui);
    let (or, and) = (t.find("or"), t.find("and"));
    assert!(or.w > 300.0 && or.h < 30.0, "{or:?}");
    assert!(and.h > 100.0 && and.w < 40.0, "{and:?}");
}

#[test]
fn a_timeline_takes_any_number_of_events() {
    let n = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        for first in [false, true] {
            let tl = if first { Timeline::new().times_first() } else { Timeline::new().spacing(f32::NAN) };
            tl.show(ui, |ui| {
                for i in 0..n.get() {
                    let e = TimelineEvent::new(format!("{first} {i}")).time("10:00").text("Something happened");
                    let e = if i % 2 == 0 { e.icon(icons::CHECK) } else { e.pending(i > 3) };
                    e.content(|ui| _ = ui.button(format!("b {first} {i}"))).show(ui);
                }
            });
        }
        TimelineEvent::new("Alone").show(ui);
    };
    let mut t = Harness::new(400.0, 2000.0);
    for k in [0, 1, 6] {
        n.set(k);
        t.settle(&mut ui);
        t.snapshot();
        assert!(!t.animating);
    }
    let (a, b) = (t.find("true 0"), t.find("true 1"));
    assert!(b.y >= a.bottom() - 0.6 && a.h > 60.0);
    assert_eq!(t.get("true 0").unwrap().value.as_deref(), Some("10:00, Something happened"));
}

// --- Tour ----------------------------------------------------------------------------------------

#[test]
fn a_tour_leads_from_widget_to_widget() {
    let (step, ends, clicks) = (Cell::new(None), RefCell::new(Vec::new()), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        let new = ui.button("New");
        clicks.set(clicks.get() + new.clicked as u32);
        let mut far = new.id;
        ScrollArea::vertical().height(200.0).show(ui, |ui| {
            for i in 0..40 {
                far = ui.button(format!("Item {i}")).id;
            }
        });
        let mut s = step.get();
        let steps = [
            TourStep::new("Welcome").text("Two things."),
            TourStep::new("Start here").target(new.id),
            TourStep::new("Far down").target(far),
            TourStep::new("Gone").target(Id::new("nobody")),
        ];
        ends.borrow_mut().extend(Tour::new(steps).show(ui, &mut s));
        step.set(s);
    };
    let mut t = Harness::new(600.0, 500.0);
    t.settle(&mut ui);
    let new = t.find("New").center();
    t.click_at(new, &mut ui);
    assert_eq!(clicks.get(), 1);
    let focused = t.ui.focused();
    step.set(Some(0));
    t.settle(&mut ui);
    assert!(!t.animating);
    assert!(t.get("1 of 4").is_none() && t.get("Welcome").is_some_and(|s| s.role == Role::Dialog));
    t.click_at(new, &mut ui);
    assert_eq!((clicks.get(), step.get()), (1, Some(0)), "the rest is out of reach");
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    assert_eq!(step.get(), Some(1));
    t.settle(&mut ui);
    t.key(Modifiers::NONE, Key::Right, &mut ui);
    t.settle(&mut ui);
    assert_eq!(step.get(), Some(2));
    let far = t.find("Item 39");
    assert!(far.h > 10.0 && far.bottom() < 300.0, "it was scrolled into view: {far:?}");
    t.click("Back", &mut ui);
    assert_eq!(step.get(), Some(1));
    t.key(Modifiers::NONE, Key::Left, &mut ui);
    t.key(Modifiers::NONE, Key::Left, &mut ui);
    assert_eq!(step.get(), Some(0));
    for _ in 0..3 {
        t.settle(&mut ui);
        t.click("Next", &mut ui);
    }
    assert_eq!(step.get(), Some(3));
    t.settle(&mut ui);
    assert!(t.get("Skip").is_none());
    t.click("Done", &mut ui);
    t.settle(&mut ui);
    assert_eq!((step.get(), &ends.borrow()[..]), (None, &[TourEnd::Finished][..]));
    assert_eq!(t.ui.focused(), focused, "the keyboard is back where it was");
    t.click_at(new, &mut ui);
    assert_eq!(clicks.get(), 2);
    step.set(Some(99));
    t.settle(&mut ui);
    t.key(Modifiers::NONE, Key::Escape, &mut ui);
    t.settle(&mut ui);
    assert_eq!((step.get(), ends.borrow().last().copied()), (None, Some(TourEnd::Skipped)));
}

#[test]
fn the_buttons_of_a_tour_stay_in_a_low_window() {
    let step = Cell::new(Some(0));
    let text = "Much longer than it should be. ".repeat(20);
    let mut ui = |ui: &mut Ui| {
        let r = ui.button("New");
        let mut s = step.get();
        Tour::new([TourStep::new("Start here").text(&*text).target(r.id), TourStep::new("And then").text(&*text)]).show(ui, &mut s);
        step.set(s);
    };
    let mut t = Harness::new(260.0, 200.0);
    t.settle(&mut ui);
    let (skip, next) = (t.find("Skip"), t.find("Next"));
    assert!(next.bottom() < 188.0 && next.right() < 248.0 && skip.x > 0.0, "{skip:?} {next:?}");
    let title = |t: &mut Harness| {
        let shot = t.snapshot();
        let y = skip.y as usize - 90;
        shot.pixels()[y * 260 * 4..(y + 60) * 260 * 4].to_vec()
    };
    t.move_to(vec2(130.0, 80.0));
    t.step(FRAME, &mut ui);
    let top = title(&mut t);
    t.event(Event::Wheel(vec2(0.0, -300.0)));
    t.settle(&mut ui);
    assert_ne!(title(&mut t), top, "it scrolls");
    t.click("Next", &mut ui);
    assert_eq!(step.get(), Some(1));
    t.move_to(vec2(130.0, 80.0));
    t.run(1.5, &mut ui);
    let top = title(&mut t);
    t.event(Event::Wheel(vec2(0.0, 300.0)));
    t.run(1.5, &mut ui);
    assert!(title(&mut t) == top, "the next text begins at its top");
    t.click("Done", &mut ui);
    assert_eq!(step.get(), None);
}

#[test]
fn a_tour_without_steps_is_over_at_once() {
    let step = Cell::new(Some(3));
    let mut ui = |ui: &mut Ui| {
        let mut s = step.get();
        assert_eq!(Tour::new([]).show(ui, &mut s), None);
        step.set(s);
    };
    let mut t = Harness::new(300.0, 300.0);
    t.settle(&mut ui);
    assert_eq!(step.get(), None);
}

#[test]
fn without_motion_everything_still_works() {
    let (tour, got, over) = (Cell::new(None), Cell::new(0), Cell::new(None));
    let mut ui = |ui: &mut Ui| {
        ui.set_reduced_motion(true);
        let r = ui.button("Take me");
        ui.drag_source(&r, || 7u32, |ui| ui.button("Take me"));
        HoverCard::new(&r).show(ui, |ui| ui.label("More"));
        let bin = Id::new("bin");
        Panel::card().id(bin).show(ui, |ui| ui.label("Bin"));
        got.set(got.get() + ui.drop_target::<u32>(bin).unwrap_or(0));
        let mut s = tour.get();
        if let Some(e) = Tour::new([TourStep::new("One").target(r.id), TourStep::new("Two").target(bin)]).show(ui, &mut s) {
            over.set(Some(e));
        }
        tour.set(s);
    };
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    let (from, to) = (t.find("Take me").center(), t.find("Bin").center());
    carry(&mut t, from, vec2(390.0, 390.0), &mut ui);
    let_go(&mut t, &mut ui);
    assert!(!t.animating && got.get() == 0);
    carry(&mut t, from, to, &mut ui);
    let_go(&mut t, &mut ui);
    assert_eq!(got.get(), 7);
    tour.set(Some(0));
    t.settle(&mut ui);
    for _ in 0..2 {
        t.key(Modifiers::NONE, Key::Right, &mut ui);
    }
    t.settle(&mut ui);
    assert_eq!((tour.get(), over.get()), (None, Some(TourEnd::Finished)));
    assert!(!t.animating);
}

/// All of them take a [`Material`], and what is inside of them has it too.
#[test]
fn of_another_material() {
    let seen = std::cell::RefCell::new(Vec::new());
    let mut t = Harness::new(700.0, 700.0);
    let (mut keys, mut step) = (None, Some(0));
    let see = |ui: &mut Ui| seen.borrow_mut().push(ui.material());
    let mut ui = |ui: &mut Ui| {
        Form::new().material(Material::BLACK).show(ui, |ui| {
            see(ui);
            FormRow::new("Name").material(Material::WHITE).show(ui, see);
        });
        Timeline::new().material(Material::CLEAN).show(ui, |ui| {
            TimelineEvent::new("Sent").content(see).show(ui);
        });
        ShortcutField::new().material(Material::BLACK).show(ui, &mut keys);
        let b = ui.button("Person");
        HoverCard::new(&b).delay(0.0).material(Material::FROSTED).show(ui, see);
        Tour::new([TourStep::new("Here").target(b.id)]).material(Material::BLACK).show(ui, &mut step);
        assert_eq!(ui.material(), Material::LIQUID);
    };
    t.settle(&mut ui);
    // The tour lies above the page, so the card opens by the keyboard only when that is over.
    t.click("Done", &mut ui);
    t.settle(&mut ui);
    let at = t.find("Person").center();
    t.move_to(at);
    seen.borrow_mut().clear();
    t.run(1.0, &mut ui);
    let last: Vec<_> = seen.borrow().iter().rev().take(4).rev().copied().collect();
    assert_eq!(last, [Material::BLACK, Material::WHITE, Material::CLEAN, Material::FROSTED]);
}

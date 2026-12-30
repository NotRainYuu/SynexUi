//! Dialogs, alerts, sheets, toasts, banners, figures, badges, chips and avatars.
use std::cell::{Cell, RefCell};
use synex_ui::input::Event;
use synex_ui::{prelude::*, testing::Harness};

const FRAME: f32 = 1.0 / 60.0;

fn esc(t: &mut Harness, ui: &mut dyn FnMut(&mut Ui)) {
    t.key(Modifiers::NONE, Key::Escape, ui);
    t.settle(ui);
}
fn focused_label(t: &Harness) -> Option<String> {
    let f = t.ui.focused()?;
    t.semantics().into_iter().map(|s| s.label).find(|l| t.id_of(l) == Some(f))
}
fn has(t: &Harness, label: &str) -> bool {
    t.get(label).is_some()
}
/// Something that looks like a text field to the dialog.
fn field(ui: &mut Ui, label: &str) -> Response {
    let id = ui.make_id(label);
    let r = ui.interact(id, Sense::CLICK);
    ui.describe(id, Semantics::new(Role::TextField, label));
    ui.leaf(Node::new(id, Style::row().height(30.0)));
    r
}
/// A press, some moves and a release, one frame each.
fn drag_by(t: &mut Harness, from: Vec2, moves: &[Vec2], ui: &mut dyn FnMut(&mut Ui)) {
    t.move_to(from);
    t.step(FRAME, ui);
    t.press();
    t.step(FRAME, ui);
    for m in moves {
        t.move_to(from + *m);
        t.step(FRAME, ui);
    }
    t.release();
    t.step(FRAME, ui);
}
/// Slowly, and then held still, so that nothing is thrown.
fn slowly(to: Vec2) -> Vec<Vec2> {
    (1..=20).map(|i| to * (i as f32 / 20.0)).chain([to; 20]).collect()
}

// --- Dialog --------------------------------------------------------------------

struct Demo {
    open: Cell<bool>,
    dismissable: Cell<bool>,
    created: Cell<usize>,
    behind: Cell<usize>,
}
impl Demo {
    fn new(open: bool) -> Self {
        Demo { open: Cell::new(open), dismissable: Cell::new(true), created: Cell::new(0), behind: Cell::new(0) }
    }
    fn show(&self, ui: &mut Ui) {
        ui.row(|ui| {
            if ui.button("Open").clicked() {
                self.open.set(true);
            }
            if ui.button("Behind").clicked() {
                self.behind.set(self.behind.get() + 1);
            }
        });
        let mut open = self.open.get();
        let mut close = false;
        Dialog::new("New project").dismissable(self.dismissable.get()).show(ui, &mut open, |ui| {
            field(ui, "Name");
            field(ui, "Notes");
            ui.dialog_footer(|ui| {
                close |= ui.button("Cancel").clicked();
                if ui.primary_button("Create").clicked() {
                    self.created.set(self.created.get() + 1);
                    close = true;
                }
            });
        });
        self.open.set(open && !close);
    }
}

#[test]
fn a_dialog_opens_and_closes_in_every_way() {
    let mut t = Harness::new(800.0, 600.0);
    let d = Demo::new(false);
    let mut ui = |ui: &mut Ui| d.show(ui);
    t.settle(&mut ui);
    assert!(!has(&t, "New project"));
    t.click("Open", &mut ui);
    assert!(d.open.get());
    let r = t.find("New project");
    assert!(r.w > 0.0);
    // Everything in its place: title, content, footer; close button in the corner.
    assert!(t.find("Name").y > 100.0 && t.find("Create").y > t.find("Notes").bottom());
    let (close, create) = (t.find("Close"), t.find("Create"));
    assert!(close.x > 400.0 && close.y < t.find("Name").y && create.right() < close.right() + 20.0);
    t.click("Close", &mut ui);
    assert!(!d.open.get() && !has(&t, "Name"));
    for how in 0..3 {
        t.click("Open", &mut ui);
        assert!(d.open.get());
        match how {
            0 => esc(&mut t, &mut ui),
            1 => t.click_at(vec2(20.0, 580.0), &mut ui),
            _ => t.click("Cancel", &mut ui),
        }
        assert!(!d.open.get() && !has(&t, "Name"), "{how}");
    }
    // Clicks inside that hit nothing do not close it.
    t.click("Open", &mut ui);
    let gap = vec2(t.find("Name").center().x, t.find("Notes").bottom() + 8.0);
    t.click_at(gap, &mut ui);
    assert!(d.open.get());
    t.click("Create", &mut ui);
    assert_eq!((d.created.get(), d.open.get(), d.behind.get()), (1, false, 0));
    assert!(!t.animating);
}

#[test]
fn a_dialog_keeps_the_rest_out_of_reach() {
    let mut t = Harness::new(800.0, 600.0);
    let d = Demo::new(false);
    let mut ui = |ui: &mut Ui| d.show(ui);
    t.settle(&mut ui);
    let behind = t.find("Behind").center();
    t.click("Open", &mut ui);
    t.click_at(behind, &mut ui);
    assert_eq!(d.behind.get(), 0, "the click only closes the dialog");
    assert!(!d.open.get());
    t.click_at(behind, &mut ui);
    assert_eq!(d.behind.get(), 1);
}

#[test]
fn a_dialog_that_must_be_answered_bounces() {
    let mut t = Harness::new(800.0, 600.0);
    let d = Demo::new(true);
    d.dismissable.set(false);
    let mut ui = |ui: &mut Ui| d.show(ui);
    t.settle(&mut ui);
    assert!(!has(&t, "Close"));
    let sheet = t.find("Create");
    t.move_to(vec2(10.0, 590.0));
    t.press();
    t.step(FRAME, &mut ui);
    t.release();
    t.step(FRAME, &mut ui);
    let mut largest: f32 = 0.0;
    for _ in 0..20 {
        t.step(FRAME, &mut ui);
        largest = largest.max(t.find("Create").w);
    }
    assert!(d.open.get());
    assert!(largest > sheet.w * 1.005, "{largest} {}", sheet.w);
    t.settle(&mut ui);
    assert!((t.find("Create").w - sheet.w).abs() < 0.01 && !t.animating);
    esc(&mut t, &mut ui);
    assert!(d.open.get());
}

#[test]
fn the_focus_moves_in_stays_inside_and_returns() {
    let mut t = Harness::new(800.0, 600.0);
    let d = Demo::new(false);
    let mut ui = |ui: &mut Ui| d.show(ui);
    t.settle(&mut ui);
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    assert_eq!(focused_label(&t).as_deref(), Some("Open"));
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    t.settle(&mut ui);
    assert_eq!(focused_label(&t).as_deref(), Some("Name"), "the first text field");
    let mut seen = Vec::new();
    for _ in 0..10 {
        t.key(Modifiers::NONE, Key::Tab, &mut ui);
        seen.push(focused_label(&t).unwrap_or_default());
    }
    for l in ["Name", "Notes", "Cancel", "Create", "Close"] {
        assert!(seen.iter().any(|s| s == l), "{l} in {seen:?}");
    }
    assert!(!seen.iter().any(|s| s == "Open" || s == "Behind" || s.is_empty()), "{seen:?}");
    esc(&mut t, &mut ui);
    assert_eq!(focused_label(&t).as_deref(), Some("Open"));
}

#[test]
fn without_a_field_the_main_button_gets_the_focus() {
    let mut t = Harness::new(800.0, 600.0);
    let open = Cell::new(true);
    let mut ui = |ui: &mut Ui| {
        let mut o = open.get();
        Dialog::new("Ready?").show(ui, &mut o, |ui| {
            ui.button("More");
            ui.dialog_footer(|ui| {
                ui.button("Later");
                ui.primary_button("Now");
            });
        });
        open.set(o);
    };
    t.settle(&mut ui);
    assert_eq!(focused_label(&t).as_deref(), Some("Now"));
}

#[test]
fn dialogs_stack() {
    let mut t = Harness::new(800.0, 600.0);
    let (first, second, answer) = (Cell::new(true), Cell::new(false), Cell::new(None));
    let mut ui = |ui: &mut Ui| {
        // Built before the dialog it is opened from, and still on top of it.
        let (mut a, mut b) = (first.get(), second.get());
        if let Some(i) = Alert::new("Sure?").buttons(["No", "Yes"]).show(ui, &mut b) {
            answer.set(Some(i));
        }
        Dialog::new("Lower").show(ui, &mut a, |ui| {
            if ui.button("Delete").clicked() {
                b = true;
            }
        });
        (first.set(a), second.set(b));
    };
    t.settle(&mut ui);
    let before = t.find("Delete");
    t.click("Delete", &mut ui);
    assert!(first.get() && second.get());
    let after = t.find("Delete");
    assert!(after.w < before.w && after.y < before.y, "the lower one recedes");
    // Only the upper one hears Escape.
    esc(&mut t, &mut ui);
    assert_eq!((first.get(), second.get(), answer.get()), (true, false, Some(0)));
    assert!((t.find("Delete").w - before.w).abs() < 0.01, "and comes back");
    // Clicks beside both only reach the upper one, which insists on an answer.
    t.click("Delete", &mut ui);
    t.click_at(vec2(5.0, 5.0), &mut ui);
    assert!(first.get() && second.get());
    t.click("Yes", &mut ui);
    assert_eq!((first.get(), second.get(), answer.get()), (true, false, Some(1)));
    assert_eq!(focused_label(&t).as_deref(), Some("Delete"), "the focus goes back one step");
    esc(&mut t, &mut ui);
    assert!(!first.get() && !t.animating);
}

#[test]
fn a_popover_in_a_dialog_is_on_top_and_closes_first() {
    let mut t = Harness::new(800.0, 600.0);
    let (open, menu, hits) = (Cell::new(true), Cell::new(false), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        let (mut o, mut m) = (open.get(), menu.get());
        Dialog::new("Settings").show(ui, &mut o, |ui| {
            let b = ui.button("Options");
            m ^= b.clicked();
            Popover::new(&b).show(ui, &mut m, |ui| {
                if ui.button("Inside").clicked() {
                    hits.set(hits.get() + 1);
                }
            });
            ui.dialog_footer(|ui| ui.button("Done"));
        });
        (open.set(o), menu.set(m));
    };
    t.settle(&mut ui);
    t.click("Options", &mut ui);
    t.click("Inside", &mut ui);
    assert_eq!((open.get(), menu.get(), hits.get()), (true, true, 1));
    esc(&mut t, &mut ui);
    assert_eq!((open.get(), menu.get()), (true, false));
    esc(&mut t, &mut ui);
    assert!(!open.get());
}

#[test]
fn a_tall_dialog_scrolls_between_header_and_footer() {
    let mut t = Harness::new(500.0, 360.0);
    let mut ui = |ui: &mut Ui| {
        let mut open = true;
        Dialog::new("Terms").show(ui, &mut open, |ui| {
            for i in 0..60 {
                ui.label(format!("Line {i}"));
            }
            ui.dialog_footer(|ui| ui.primary_button("Agree"));
        });
    };
    t.settle(&mut ui);
    let (title, agree) = (t.find("Terms"), t.find("Agree"));
    assert!(title.y >= 0.0 && agree.bottom() < 360.0, "{title:?} {agree:?}");
    t.move_to(vec2(250.0, 180.0));
    t.event(Event::Wheel(vec2(0.0, -300.0)));
    t.settle(&mut ui);
    assert_eq!(t.find("Agree"), agree);
    assert!(t.find("Line 14").y < agree.y);
}

#[test]
fn odd_dialogs_do_no_harm() {
    for (w, h) in [(1.0, 1.0), (60.0, 40.0), (240.0, 200.0)] {
        let mut t = Harness::new(w, h);
        let mut ui = |ui: &mut Ui| {
            let mut yes = true;
            Dialog::new("").width(f32::NAN).show(ui, &mut yes, |_| {});
            Dialog::new("Long ".repeat(200)).subtitle("word".repeat(300)).width(-5.0).show(ui, &mut yes, |ui| {
                ui.dialog_footer(|_| {});
            });
            Alert::new("").buttons(Vec::<String>::new()).default_button(9).cancel_button(9).show(ui, &mut yes);
            Sheet::new(Edge::Left).size(f32::NAN).margin(f32::INFINITY).show(ui, &mut yes, |_| {});
            Sheet::new(Edge::Bottom).detents(Vec::<Len>::new()).max_breadth(f32::NAN).show(ui, &mut yes, |_| {});
            // Outside of any dialog it is a plain row.
            ui.dialog_footer(|ui| ui.button("Alone"));
        };
        t.settle(&mut ui);
        assert!(!t.animating, "{w}");
    }
}

#[test]
fn an_interrupted_dialog_turns_around() {
    let mut t = Harness::new(800.0, 600.0);
    let d = Demo::new(true);
    let mut ui = |ui: &mut Ui| d.show(ui);
    t.settle(&mut ui);
    let full = t.find("Create").w;
    d.open.set(false);
    t.run(0.06, &mut ui);
    let small = t.find("Create").w;
    assert!(small < full);
    d.open.set(true);
    t.step(FRAME, &mut ui);
    assert!((t.find("Create").w - small).abs() < full * 0.04, "no jump");
    t.settle(&mut ui);
    assert!((t.find("Create").w - full).abs() < 0.01);
}

// --- Alert ---------------------------------------------------------------------

#[test]
fn an_alert_answers_with_an_index() {
    let mut t = Harness::new(800.0, 600.0);
    let (open, answers) = (Cell::new(false), RefCell::new(Vec::new()));
    let mut ui = |ui: &mut Ui| {
        let mut o = open.get();
        if ui.button("Ask").clicked() {
            o = true;
        }
        answers.borrow_mut().extend(Alert::new("Delete file?").message("It is gone then.").danger().buttons(["Cancel", "Delete"]).show(ui, &mut o));
        open.set(o);
    };
    t.settle(&mut ui);
    let mut ask = |t: &mut Harness, how: &dyn Fn(&mut Harness, &mut dyn FnMut(&mut Ui))| {
        t.click("Ask", &mut ui);
        assert!(open.get());
        assert_eq!(focused_label(t).as_deref(), Some("Delete"));
        how(t, &mut ui);
        t.settle(&mut ui);
        assert!(!open.get() && t.get("Delete").is_none() && !t.animating);
        std::mem::take(&mut *answers.borrow_mut())
    };
    assert_eq!(ask(&mut t, &|t, ui| t.key(Modifiers::NONE, Key::Enter, ui)), [1]);
    assert_eq!(ask(&mut t, &|t, ui| t.key(Modifiers::NONE, Key::Escape, ui)), [0]);
    assert_eq!(ask(&mut t, &|t, ui| t.click("Cancel", ui)), [0]);
    assert_eq!(ask(&mut t, &|t, ui| t.click("Delete", ui)), [1]);
    // The focus decides what Enter means.
    let other = |t: &mut Harness, ui: &mut dyn FnMut(&mut Ui)| {
        t.key(Modifiers::NONE, Key::Tab, ui);
        assert_eq!(focused_label(t).as_deref(), Some("Cancel"));
        t.key(Modifiers::NONE, Key::Enter, ui);
    };
    assert_eq!(ask(&mut t, &other), [0]);
}

#[test]
fn holding_enter_opens_an_alert_but_does_not_answer_it() {
    let mut t = Harness::new(800.0, 600.0);
    let (open, answer) = (Cell::new(false), Cell::new(None));
    let mut ui = |ui: &mut Ui| {
        let mut o = open.get() || ui.button("Ask").clicked();
        answer.set(answer.get().or(Alert::new("Sure?").buttons(["No", "Yes"]).show(ui, &mut o)));
        open.set(o);
    };
    t.settle(&mut ui);
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    t.event(Event::Key { key: Key::Enter, pressed: true, repeat: false });
    t.step(FRAME, &mut ui);
    for _ in 0..30 {
        t.event(Event::Key { key: Key::Enter, pressed: true, repeat: true });
        t.step(FRAME, &mut ui);
    }
    assert!(open.get() && answer.get().is_none());
    t.event(Event::Key { key: Key::Enter, pressed: false, repeat: false });
    t.settle(&mut ui);
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    assert_eq!((open.get(), answer.get()), (false, Some(1)));
}

#[test]
fn long_answers_are_stacked() {
    let mut t = Harness::new(800.0, 600.0);
    let labels = Cell::new(["No", "Yes"]);
    let mut ui = |ui: &mut Ui| {
        let mut open = true;
        Alert::new("Install?").buttons(labels.get()).show(ui, &mut open);
    };
    t.settle(&mut ui);
    let (no, yes) = (t.find("No"), t.find("Yes"));
    assert!(no.y == yes.y && no.right() < yes.x && (no.w - yes.w).abs() < 0.5);
    labels.set(["Remind me tomorrow evening", "Install now and restart the computer"]);
    t.settle(&mut ui);
    let (no, yes) = (t.find(labels.get()[0]), t.find(labels.get()[1]));
    assert!(yes.bottom() < no.y && yes.x == no.x, "the likely answer is on top");
}

// --- Sheet ---------------------------------------------------------------------

fn sheet_id() -> Id {
    Id::new("demo-sheet")
}

struct SheetDemo {
    edge: Edge,
    open: Cell<bool>,
    detent: Cell<usize>,
    dismissable: bool,
    modeless: bool,
}
impl SheetDemo {
    fn new(edge: Edge) -> Self {
        SheetDemo { edge, open: Cell::new(true), detent: Cell::new(0), dismissable: true, modeless: false }
    }
    fn show(&self, ui: &mut Ui) {
        if ui.button("Behind").clicked() {
            self.open.set(true);
        }
        let (mut open, mut at) = (self.open.get(), self.detent.get());
        let mut s = Sheet::new(self.edge).id(sheet_id()).title("Queue").size(300.0).dismissable(self.dismissable);
        if self.edge == Edge::Bottom {
            s = s.detents([200.0, 480.0]);
        }
        if self.modeless {
            s = s.modeless();
        }
        s.show_at(ui, &mut open, &mut at, |ui| ui.button("Song"));
        (self.open.set(open), self.detent.set(at));
    }
    /// The glass.
    fn rect(&self, t: &Harness) -> Rect {
        t.ui.rect_of(sheet_id().with("sheet")).unwrap_or(Rect::ZERO)
    }
}

#[test]
fn a_sheet_floats_at_its_edge() {
    for edge in [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom] {
        let mut t = Harness::new(800.0, 600.0);
        let d = SheetDemo::new(edge);
        let mut ui = |ui: &mut Ui| d.show(ui);
        t.settle(&mut ui);
        let r = d.rect(&t);
        match edge {
            Edge::Left => assert_eq!((r.x, r.y, r.w, r.h), (12.0, 12.0, 300.0, 576.0)),
            Edge::Right => assert_eq!((r.right(), r.y, r.w, r.h), (788.0, 12.0, 300.0, 576.0)),
            Edge::Top => assert_eq!((r.x, r.y, r.w, r.h), (80.0, 12.0, 640.0, 300.0)),
            Edge::Bottom => assert_eq!((r.x, r.bottom(), r.w, r.h), (80.0, 588.0, 640.0, 200.0)),
        }
        assert!(!t.animating);
        esc(&mut t, &mut ui);
        assert!(!d.open.get() && !has(&t, "Song") && !t.animating, "{edge:?}");
    }
}

/// Where to grab a sheet: its title.
fn grip(t: &Harness) -> Vec2 {
    t.find("Queue").min() + vec2(6.0, 6.0)
}

#[test]
fn a_sheet_follows_the_pointer_and_springs_back_or_closes() {
    for (edge, out) in [(Edge::Left, vec2(-1.0, 0.0)), (Edge::Right, vec2(1.0, 0.0)), (Edge::Top, vec2(0.0, -1.0)), (Edge::Bottom, vec2(0.0, 1.0))] {
        let mut t = Harness::new(800.0, 600.0);
        let d = SheetDemo::new(edge);
        let mut ui = |ui: &mut Ui| d.show(ui);
        t.settle(&mut ui);
        let (at, rest) = (grip(&t), t.find("Song"));
        // It follows.
        t.move_to(at);
        t.step(FRAME, &mut ui);
        t.press();
        for i in 1..=10 {
            t.move_to(at + out * (4.0 * i as f32));
            t.step(FRAME, &mut ui);
        }
        t.step(FRAME, &mut ui);
        let moved = (t.find("Song").min() - rest.min()).dot(out);
        assert!((25.0..50.0).contains(&moved), "{edge:?} {moved}");
        for _ in 0..20 {
            t.step(FRAME, &mut ui);
        }
        t.release();
        t.settle(&mut ui);
        assert!(d.open.get(), "{edge:?} springs back");
        assert_eq!(t.find("Song"), rest);
        // Far enough out it closes.
        drag_by(&mut t, at, &slowly(out * 170.0), &mut ui);
        t.settle(&mut ui);
        assert!(!d.open.get() && !has(&t, "Song"), "{edge:?} closes");
    }
}

#[test]
fn a_quick_flick_closes_a_sheet() {
    let mut t = Harness::new(800.0, 600.0);
    let d = SheetDemo::new(Edge::Right);
    let mut ui = |ui: &mut Ui| d.show(ui);
    t.settle(&mut ui);
    let at = grip(&t);
    let flick: Vec<Vec2> = (1..=4).map(|i| vec2(22.0 * i as f32, 0.0)).collect();
    drag_by(&mut t, at, &flick, &mut ui);
    assert!(!d.open.get());
    t.settle(&mut ui);
    assert!(!has(&t, "Song") && !t.animating);
}

#[test]
fn a_sheet_resists_being_pulled_the_wrong_way() {
    let mut t = Harness::new(800.0, 600.0);
    let d = SheetDemo { dismissable: false, ..SheetDemo::new(Edge::Right) };
    let mut ui = |ui: &mut Ui| d.show(ui);
    t.settle(&mut ui);
    let at = grip(&t);
    for (pull, dir) in [(vec2(-250.0, 0.0), -1.0), (vec2(250.0, 0.0), 1.0)] {
        t.move_to(at);
        t.step(FRAME, &mut ui);
        t.press();
        let mut last = Vec2::ZERO;
        for m in slowly(pull) {
            t.move_to(at + m);
            t.step(FRAME, &mut ui);
            last = m;
        }
        let r = d.rect(&t);
        let slid = if dir < 0.0 { 300.0 - r.w } else { r.w - 300.0 };
        assert!(slid.abs() < 57.0, "{r:?} after {last:?}");
        t.release();
        t.settle(&mut ui);
        assert!(d.open.get());
        assert_eq!((d.rect(&t).w, d.rect(&t).right()), (300.0, 788.0));
    }
}

#[test]
fn a_sheet_snaps_to_its_detents() {
    let mut t = Harness::new(800.0, 600.0);
    let d = SheetDemo::new(Edge::Bottom);
    let mut ui = |ui: &mut Ui| d.show(ui);
    t.settle(&mut ui);
    assert_eq!(d.rect(&t).h, 200.0);
    let at = grip(&t);
    drag_by(&mut t, at, &slowly(vec2(0.0, -180.0)), &mut ui);
    t.settle(&mut ui);
    assert_eq!((d.detent.get(), d.rect(&t).h), (1, 480.0));
    // From the large one a pull goes to the small one and does not close it.
    let at = grip(&t);
    drag_by(&mut t, at, &slowly(vec2(0.0, 260.0)), &mut ui);
    t.settle(&mut ui);
    assert_eq!((d.open.get(), d.detent.get(), d.rect(&t).h), (true, 0, 200.0));
    // By click, by keyboard and by the app.
    assert_eq!(t.get("Resize").map(|s| s.value), Some(Some("1/2".to_string())));
    t.click("Resize", &mut ui);
    assert_eq!(d.detent.get(), 1);
    let id = t.id_of("Resize").expect("handle");
    t.ui.focus(id);
    t.key(Modifiers::NONE, Key::Down, &mut ui);
    assert_eq!(d.detent.get(), 0);
    t.key(Modifiers::NONE, Key::Down, &mut ui);
    t.key(Modifiers::NONE, Key::Up, &mut ui);
    assert_eq!(d.detent.get(), 1);
    d.detent.set(0);
    t.settle(&mut ui);
    assert_eq!(d.rect(&t).h, 200.0);
    d.detent.set(77);
    t.settle(&mut ui);
    assert_eq!((d.detent.get(), d.rect(&t).h), (1, 480.0));
}

#[test]
fn a_modeless_sheet_leaves_the_rest_usable() {
    let mut t = Harness::new(800.0, 600.0);
    let d = SheetDemo { modeless: true, ..SheetDemo::new(Edge::Right) };
    let mut ui = |ui: &mut Ui| d.show(ui);
    t.settle(&mut ui);
    t.click("Close", &mut ui);
    assert!(!d.open.get());
    t.click("Behind", &mut ui);
    assert!(d.open.get());
    t.click("Behind", &mut ui);
    assert!(d.open.get(), "a click beside it does not close it");
}

#[test]
fn a_sheet_is_as_high_as_its_content() {
    let mut t = Harness::new(800.0, 600.0);
    let lines = Cell::new(2);
    let mut ui = |ui: &mut Ui| {
        let mut open = true;
        Sheet::new(Edge::Bottom).id(sheet_id()).title("Queue").show(ui, &mut open, |ui| {
            for i in 0..lines.get() {
                ui.label(format!("Line {i}"));
            }
        });
    };
    t.settle(&mut ui);
    let d = SheetDemo::new(Edge::Bottom);
    let low = d.rect(&t);
    assert!(low.h > 80.0 && low.h < 200.0 && t.find("Line 1").bottom() < low.bottom());
    lines.set(5);
    t.settle(&mut ui);
    let high = d.rect(&t);
    assert!(high.h > low.h + 60.0 && t.find("Line 4").bottom() < high.bottom());
    lines.set(500);
    t.settle(&mut ui);
    assert!(d.rect(&t).h <= 600.0 && !t.animating);
}

// --- Toasts --------------------------------------------------------------------

/// Runs `f` once, in the next frame.
struct Once(RefCell<Option<Box<dyn FnOnce(&mut Ui)>>>);
impl Once {
    fn new() -> Self {
        Once(RefCell::new(None))
    }
    fn set(&self, f: impl FnOnce(&mut Ui) + 'static) {
        *self.0.borrow_mut() = Some(Box::new(f));
    }
    fn run(&self, ui: &mut Ui) {
        let f = self.0.borrow_mut().take();
        if let Some(f) = f {
            f(ui);
        }
    }
}

#[test]
fn a_toast_comes_and_goes_by_itself() {
    let mut t = Harness::new(800.0, 600.0);
    let next = Once::new();
    let mut ui = |ui: &mut Ui| next.run(ui);
    t.settle(&mut ui);
    assert!(!t.animating);
    next.set(|ui| {
        ui.toast("Saved");
    });
    t.run(1.0, &mut ui);
    let r = t.find("Saved");
    assert!(r.right() <= 780.5 && r.bottom() <= 580.5 && r.x > 400.0, "{r:?}");
    t.run(1.5, &mut ui);
    assert!(has(&t, "Saved"));
    t.run(6.0, &mut ui);
    assert!(!has(&t, "Saved") && !t.animating);
}

#[test]
fn toasts_time_out_without_motion_too() {
    let mut t = Harness::new(800.0, 600.0);
    t.ui.set_reduced_motion(true);
    let next = Once::new();
    let mut ui = |ui: &mut Ui| next.run(ui);
    next.set(|ui| {
        ui.show_toast(Toast::new("Saved").duration(2.0));
    });
    t.settle(&mut ui);
    assert!(has(&t, "Saved") && !t.animating, "no frames while it waits");
    // The window sleeps and wakes up for it.
    t.step(2.1, &mut ui);
    t.settle(&mut ui);
    assert!(!has(&t, "Saved"));
}

#[test]
fn the_newest_toast_is_in_front_and_the_deck_spreads() {
    let mut t = Harness::new(800.0, 600.0);
    let next = Once::new();
    let mut ui = |ui: &mut Ui| next.run(ui);
    next.set(|ui| {
        for l in ["One", "Two", "Three", "Four", "Five"] {
            ui.toast(l);
        }
    });
    t.run(1.0, &mut ui);
    assert!(!has(&t, "One") && !has(&t, "Two"), "three at most");
    let (a, b, c) = (t.find("Three"), t.find("Four"), t.find("Five"));
    assert!(a.w < b.w && b.w < c.w && a.y < b.y && b.y < c.y && c.y - a.y < 30.0, "{a:?} {b:?} {c:?}");
    // Under the pointer they spread and stop ageing.
    t.move_to(c.center());
    t.run(30.0, &mut ui);
    let (a, b, c) = (t.find("Three"), t.find("Four"), t.find("Five"));
    assert!(a.w == c.w && a.bottom() < b.y && b.bottom() < c.y, "{a:?} {b:?} {c:?}");
    // The gaps between them belong to the deck.
    t.move_to(vec2(b.center().x, (b.bottom() + c.y) * 0.5));
    t.run(1.0, &mut ui);
    assert_eq!(t.find("Four"), b);
    t.move_to(vec2(10.0, 10.0));
    t.run(0.8, &mut ui);
    assert!(t.find("Five").y - t.find("Four").y < 20.0);
    t.run(12.0, &mut ui);
    assert!(!has(&t, "Five") && !has(&t, "One") && !t.animating);
}

#[test]
fn an_action_is_reported_once() {
    let mut t = Harness::new(800.0, 600.0);
    let (next, hits) = (Once::new(), Cell::new(0));
    let id = Id::new("undo");
    let mut ui = |ui: &mut Ui| {
        next.run(ui);
        if ui.toast_action(id) {
            hits.set(hits.get() + 1);
        }
    };
    let show = move |ui: &mut Ui| {
        ui.show_toast(Toast::success("Deleted").description("3 files").action("Undo").id(id));
    };
    next.set(show);
    t.run(1.0, &mut ui);
    t.click("Undo", &mut ui);
    assert_eq!(hits.get(), 1);
    assert!(!has(&t, "Deleted"));
    // By keyboard; while it has the focus it waits.
    next.set(show);
    t.move_to(vec2(5.0, 5.0));
    t.run(0.6, &mut ui);
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    assert_eq!(focused_label(&t).as_deref(), Some("Undo"));
    t.run(20.0, &mut ui);
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    t.settle(&mut ui);
    assert_eq!(hits.get(), 2);
    next.set(show);
    t.run(0.6, &mut ui);
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    esc(&mut t, &mut ui);
    assert!(!has(&t, "Deleted") && hits.get() == 2);
}

#[test]
fn toasts_are_swiped_away() {
    for (position, away, back) in [
        (ToastPosition::BottomRight, vec2(1.0, 0.0), vec2(-1.0, 0.0)),
        (ToastPosition::TopLeft, vec2(-1.0, 0.0), vec2(1.0, 0.0)),
        (ToastPosition::TopCenter, vec2(0.0, -1.0), vec2(0.0, 1.0)),
    ] {
        let mut t = Harness::new(800.0, 600.0);
        let next = Once::new();
        let mut ui = |ui: &mut Ui| next.run(ui);
        next.set(move |ui| {
            ui.set_toast_options(ToastOptions { position, ..Default::default() });
            ui.show_toast(Toast::new("Saved").persistent());
        });
        t.settle(&mut ui);
        let at = t.find("Saved");
        // The wrong way it only gives a little.
        t.move_to(at.center());
        t.step(FRAME, &mut ui);
        t.press();
        for m in slowly(back * 300.0) {
            t.move_to(at.center() + m);
            t.step(FRAME, &mut ui);
        }
        assert!((t.find("Saved").min() - at.min()).length() < 45.0);
        t.release();
        t.settle(&mut ui);
        assert_eq!(t.find("Saved"), at, "{position:?} springs back");
        drag_by(&mut t, at.center(), &slowly(away * 160.0), &mut ui);
        t.move_to(vec2(400.0, 300.0));
        t.settle(&mut ui);
        assert!(!has(&t, "Saved") && !t.animating, "{position:?}");
    }
}

#[test]
fn a_toast_changes_in_place() {
    let mut t = Harness::new(800.0, 600.0);
    let next = Once::new();
    let mut ui = |ui: &mut Ui| next.run(ui);
    let id = Id::new("upload");
    next.set(move |ui| {
        ui.show_toast(Toast::loading("Uploading").progress(0.3).id(id));
    });
    t.run(20.0, &mut ui);
    let at = t.find("Uploading");
    next.set(move |ui| {
        ui.show_toast(Toast::success("Uploaded").id(id));
    });
    t.run(0.6, &mut ui);
    assert!(!has(&t, "Uploading"));
    assert_eq!(t.find("Uploaded"), at);
    t.run(6.0, &mut ui);
    assert!(!has(&t, "Uploaded") && !t.animating);
    // Early, by the app or the cross.
    next.set(move |ui| {
        ui.show_toast(Toast::new("A").persistent().id(id));
        assert!(ui.has_toast(id));
        ui.dismiss_toast(id);
        ui.dismiss_toast(Id::new("nobody"));
        assert!(!ui.has_toast(id));
    });
    t.settle(&mut ui);
    assert!(!has(&t, "A"));
    next.set(move |ui| {
        ui.show_toast(Toast::new("B").persistent().id(id));
    });
    t.settle(&mut ui);
    let c = t.find("B").center();
    t.move_to(c);
    t.run(0.5, &mut ui);
    t.click("Close", &mut ui);
    assert!(!has(&t, "B"));
}

#[test]
fn toasts_work_above_a_dialog() {
    let mut t = Harness::new(800.0, 600.0);
    let next = Once::new();
    let (id, hits, open) = (Id::new("x"), Cell::new(0), Cell::new(true));
    let mut ui = |ui: &mut Ui| {
        next.run(ui);
        hits.set(hits.get() + usize::from(ui.toast_action(id)));
        let mut o = open.get();
        Dialog::new("Form").show(ui, &mut o, |ui| {
            field(ui, "Name");
        });
        open.set(o);
    };
    next.set(move |ui| {
        ui.show_toast(Toast::new("Saved").action("Undo").persistent().id(id));
    });
    t.settle(&mut ui);
    t.click("Undo", &mut ui);
    assert_eq!((hits.get(), open.get()), (1, true));
}

#[test]
fn a_flood_of_toasts_is_harmless() {
    let mut t = Harness::new(240.0, 200.0);
    let next = Once::new();
    let mut ui = |ui: &mut Ui| next.run(ui);
    next.set(|ui| {
        ui.set_toast_options(ToastOptions { max_visible: usize::MAX, margin: Edges::all(f32::NAN), width: f32::NAN, ..Default::default() });
        for i in 0..10_000 {
            ui.show_toast(Toast::new(format!("Toast {i} {}", "x".repeat(i % 200))).description("").duration(f32::NAN).progress(f32::NAN));
        }
        ui.set_toast_options(ToastOptions { max_visible: 0, ..Default::default() });
    });
    t.run(0.5, &mut ui);
    let shown = t.semantics().iter().filter(|s| s.role == Role::Alert).count();
    assert!(shown <= 2, "{shown}");
    let r = t.semantics().iter().find(|s| s.role == Role::Alert).map(|s| t.find(&s.label));
    assert!(r.is_some_and(|r| r.x >= 0.0 && r.right() <= 240.0), "{r:?}");
    next.set(|ui| ui.dismiss_all_toasts());
    t.settle(&mut ui);
    assert!(!t.semantics().iter().any(|s| s.role == Role::Alert) && !t.animating);
}

// --- Status --------------------------------------------------------------------

#[test]
fn a_banner_folds_away_with_its_gap() {
    let mut t = Harness::new(600.0, 400.0);
    let (open, actions, changes) = (Cell::new(true), Cell::new(0), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        column().gap(20.0).show(ui, |ui| {
            let mut o = open.get();
            let r = Banner::warning("Offline").text("Changes are kept.").action("Retry").show(ui, &mut o);
            actions.set(actions.get() + usize::from(r.clicked()));
            changes.set(changes.get() + usize::from(r.changed));
            open.set(o);
            ui.button("Below");
        });
    };
    t.settle(&mut ui);
    let below = t.find("Below").y;
    assert!(below > 60.0);
    t.click("Retry", &mut ui);
    assert_eq!((actions.get(), open.get()), (1, true));
    let at = t.find("Close").center();
    t.move_to(at);
    t.step(FRAME, &mut ui);
    t.press();
    t.step(FRAME, &mut ui);
    t.release();
    let mut last = below;
    for _ in 0..90 {
        t.step(FRAME, &mut ui);
        let y = t.find("Below").y;
        assert!(y <= last + 0.01 && last - y < 25.0, "smooth: {last} -> {y}");
        last = y;
    }
    assert_eq!((last, open.get(), changes.get()), (0.0, false, 1));
    assert!(!t.animating && !has(&t, "Offline"));
    open.set(true);
    t.settle(&mut ui);
    assert_eq!(t.find("Below").y, below);
}

#[test]
fn numbers_count_and_settle() {
    let mut t = Harness::new(600.0, 400.0);
    let value = Cell::new(100.0);
    let mut ui = |ui: &mut Ui| {
        CountUp::new(value.get()).suffix(" km").show(ui);
        Stat::new("Speed", value.get()).delta(value.get()).show(ui);
    };
    t.step(FRAME, &mut ui);
    // Says the final value at once.
    assert!(has(&t, "100 km") && t.animating);
    t.settle(&mut ui);
    assert!(!t.animating);
    for v in [1_234_567.0, f64::NAN, f64::INFINITY, -0.0001, f64::MAX, f64::MIN, 0.0, -5.0] {
        value.set(v);
        t.run(0.2, &mut ui);
        t.settle(&mut ui);
        assert!(!t.animating, "{v}");
    }
    assert!(has(&t, "\u{2212}5 km"));
}

#[test]
fn a_stat_reads_as_one_thing() {
    let mut t = Harness::new(240.0, 400.0);
    let mut ui = |ui: &mut Ui| {
        ui.card(|ui| {
            Stat::new("Latency", 42.0).suffix(" ms").delta(-8.4).lower_is_better().note("last 24 hours").show_with(ui, |ui| {
                ui.button("Slot");
            });
        });
        Stat::new("", 0.0).delta(f64::NAN).show(ui);
        EmptyState::new(icons::IMAGE, "Nothing here ".repeat(20)).text("").action("Add").show(ui);
    };
    t.settle(&mut ui);
    assert!(has(&t, "Slot") && has(&t, "\u{2212}8.4%"), "{:?}", t.semantics());
    for s in t.semantics().iter().filter(|s| !s.label.is_empty()) {
        let r = t.find(&s.label);
        assert!(r.x >= -0.5 && r.right() <= 240.5, "{} {r:?}", s.label);
    }
}

#[test]
fn an_empty_state_offers_a_way_out() {
    let mut t = Harness::new(400.0, 400.0);
    let hits = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        let r = EmptyState::new(icons::IMAGE, "No photos").text("Add some.").action("Choose").show(ui);
        hits.set(hits.get() + usize::from(r.clicked()));
    };
    t.settle(&mut ui);
    t.click("Choose", &mut ui);
    assert_eq!(hits.get(), 1);
    assert!(!t.animating);
}

#[test]
fn a_value_can_be_copied() {
    let mut t = Harness::new(240.0, 300.0);
    let mut ui = |ui: &mut Ui| {
        KeyValue::new("Serial", "SX-7F2A").copyable().show(ui);
        KeyValue::new("Serial number of the thing", "A".repeat(300)).icon(icons::KEY).show(ui);
        ui.key_value("", "");
        ui.kbd("Ctrl+Shift+K");
        ui.kbd("");
        ui.kbd("+");
    };
    t.settle(&mut ui);
    t.click("Serial", &mut ui);
    assert_eq!(t.ui.clipboard_text().as_deref(), Some("SX-7F2A"));
    t.ui.copy_text("something else");
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    assert_eq!(t.ui.clipboard_text().as_deref(), Some("SX-7F2A"));
    let r = t.find("Serial number of the thing");
    assert!(r.right() <= 240.5, "{r:?}");
    t.run(2.0, &mut ui);
    assert!(!t.animating);
}

// --- Badge, chip, avatar -------------------------------------------------------

#[test]
fn badges_sit_on_corners() {
    let mut t = Harness::new(400.0, 300.0);
    let n = Cell::new(3);
    let mut ui = |ui: &mut Ui| {
        ui.space(20.0);
        row().gap(40.0).padding(20.0).show(ui, |ui| {
            for (i, c) in [BadgeCorner::TopLeft, BadgeCorner::TopRight, BadgeCorner::BottomLeft, BadgeCorner::BottomRight].into_iter().enumerate() {
                let r = ui.push_id(i, |ui| ui.icon_button(icons::MAIL, format!("Mail {i}")));
                Badge::count(n.get() + i as u64).corner(c).on(ui, &r);
            }
        });
    };
    t.settle(&mut ui);
    let of = |t: &Harness, l: &str, i: usize| {
        let (b, w) = (t.find(l).center(), t.find(&format!("Mail {i}")).center());
        ((b.x - w.x).signum(), (b.y - w.y).signum(), (b - w).length() < 30.0)
    };
    assert_eq!(of(&t, "3", 0), (-1.0, -1.0, true));
    assert_eq!(of(&t, "4", 1), (1.0, -1.0, true));
    assert_eq!(of(&t, "5", 2), (-1.0, 1.0, true));
    assert_eq!(of(&t, "6", 3), (1.0, 1.0, true));
    let mail = t.find("Mail 1");
    n.set(150);
    t.step(FRAME, &mut ui);
    t.step(FRAME, &mut ui);
    assert!(t.animating);
    t.settle(&mut ui);
    assert!(has(&t, "99+") && !t.animating);
    assert_eq!(t.find("Mail 1"), mail, "a badge takes no space");
    n.set(0);
    t.settle(&mut ui);
    assert!(!has(&t, "0") && has(&t, "1"));
}

#[test]
fn badges_say_what_they_are_told() {
    let mut t = Harness::new(400.0, 300.0);
    let mut ui = |ui: &mut Ui| {
        Badge::count(0).show_zero().show(ui);
        Badge::count(u64::MAX).max(999).show(ui);
        Badge::text("NEW").tone(Tone::Accent).show(ui);
        Badge::text("GONE").visible(false).show(ui);
        Badge::text("").show(ui);
        Badge::dot().show(ui);
    };
    t.settle(&mut ui);
    assert!(has(&t, "0") && has(&t, "999+") && has(&t, "NEW") && !has(&t, "GONE") && !t.animating);
}

#[test]
fn a_chip_switches() {
    let mut t = Harness::new(400.0, 300.0);
    let on = Cell::new(false);
    let mut ui = |ui: &mut Ui| {
        let mut o = on.get();
        ui.chip("Mine", &mut o);
        on.set(o);
    };
    t.settle(&mut ui);
    assert!(t.find("Mine").w < 100.0, "as wide as its content, in a column too");
    t.click("Mine", &mut ui);
    assert!(on.get());
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    t.key(Modifiers::NONE, Key::Space, &mut ui);
    assert!(!on.get());
    t.settle(&mut ui);
    assert!(!t.animating);
}

#[test]
fn a_removed_chip_gives_up_its_space_first() {
    let mut t = Harness::new(600.0, 300.0);
    let tags = RefCell::new(vec!["Red", "Green", "Blue"]);
    let mut ui = |ui: &mut Ui| {
        row().gap(10.0).show(ui, |ui| {
            tags.borrow_mut().retain(|l| !Chip::new(*l).removable().show(ui).removed);
        });
    };
    t.settle(&mut ui);
    let (red, green) = (t.find("Red"), t.find("Green"));
    let cross = vec2(green.right() - 15.0, green.center().y);
    t.move_to(cross);
    t.step(FRAME, &mut ui);
    t.press();
    t.step(FRAME, &mut ui);
    t.release();
    let mut last = t.find("Blue").x;
    for _ in 0..60 {
        t.step(FRAME, &mut ui);
        let x = t.find("Blue").x;
        assert!(x <= last + 0.6 && last - x < 30.0, "smooth: {last} -> {x}");
        last = x;
    }
    t.settle(&mut ui);
    assert_eq!(*tags.borrow(), ["Red", "Blue"]);
    assert!((t.find("Blue").x - red.right() - 10.0).abs() < 0.6);
    // By keyboard; the focus goes on to the next one.
    let id = t.id_of("Red").expect("chip");
    t.ui.focus(id);
    t.key(Modifiers::NONE, Key::Delete, &mut ui);
    t.settle(&mut ui);
    assert_eq!(*tags.borrow(), ["Blue"]);
    assert_eq!(focused_label(&t).as_deref(), Some("Blue"));
    // One that comes back starts over instead of leaving again.
    tags.borrow_mut().push("Green");
    t.settle(&mut ui);
    assert_eq!(*tags.borrow(), ["Blue", "Green"]);
    assert_eq!(t.find("Green").w, green.w);
    assert!(!t.animating);
}

#[test]
fn state_follows_reordered_chips() {
    let mut t = Harness::new(600.0, 300.0);
    let tags = RefCell::new(vec!["Red", "Green", "Blue"]);
    let mut ui = |ui: &mut Ui| {
        row().gap(10.0).show(ui, |ui| {
            for l in tags.borrow().iter() {
                Chip::new(*l).show(ui);
            }
        });
    };
    t.settle(&mut ui);
    let id = t.id_of("Blue").expect("chip");
    t.ui.focus(id);
    tags.borrow_mut().reverse();
    t.settle(&mut ui);
    assert_eq!((focused_label(&t).as_deref(), t.id_of("Blue")), (Some("Blue"), Some(id)));
    assert_eq!(t.find("Blue").x, 0.0);
}

#[test]
fn a_group_of_avatars_spreads_under_the_pointer() {
    let mut t = Harness::new(600.0, 300.0);
    let names = RefCell::new(vec!["Ada Lovelace", "\u{6797}\u{77e5}\u{590f}", "Alan", "", "\u{1f600}", "Edsger", "Grace"]);
    let mut ui = |ui: &mut Ui| {
        ui.space(60.0);
        AvatarGroup::new(names.borrow().iter().copied()).max(5).show(ui);
        AvatarGroup::new(Vec::<String>::new()).show(ui);
        AvatarGroup::new(["A", "B"]).max(0).avatar_size(f32::NAN).show(ui);
        ui.avatar("Ada");
        Avatar::new("x".repeat(10_000)).size(f32::NAN).status(AvatarStatus::Away).ring(Color::WHITE).show(ui);
    };
    t.settle(&mut ui);
    assert!(has(&t, "+2") && has(&t, "Alan") && !has(&t, "Grace"));
    let group = t.get("7").expect("group");
    assert_eq!(group.role, Role::Group);
    // By id, because their tooltips have the same label.
    let (first, third) = (t.id_of("Ada Lovelace"), t.id_of("Alan"));
    let rect = |t: &Harness, id: Option<Id>| id.and_then(|i| t.ui.rect_of(i)).unwrap_or(Rect::ZERO);
    let (a, b) = (rect(&t, first), rect(&t, third));
    assert!(a.w == 36.0 && b.x - a.x < a.w * 2.0);
    t.move_to(a.center());
    t.run(1.0, &mut ui);
    assert!(t.semantics().iter().filter(|s| s.label == "Ada Lovelace").count() > 1, "a tooltip with the name");
    let (a2, b2) = (rect(&t, first), rect(&t, third));
    assert!(a2.x == a.x && b2.x - a2.x > a.w * 2.0, "{a2:?} {b2:?}");
    t.move_to(vec2(590.0, 290.0));
    t.settle(&mut ui);
    assert_eq!(rect(&t, third), b);
    assert!(!t.animating);
}

#[test]
fn a_clickable_avatar_is_a_button() {
    let mut t = Harness::new(300.0, 300.0);
    let hits = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        hits.set(hits.get() + usize::from(Avatar::new("Ada").clickable().status(AvatarStatus::Busy).show(ui).clicked()));
        Avatar::new("Bob").show(ui);
    };
    t.settle(&mut ui);
    let s = t.get("Ada").expect("avatar");
    assert_eq!((s.role, s.value.as_deref()), (Role::Button, Some("busy")));
    assert_eq!(t.get("Bob").map(|s| s.role), Some(Role::Image));
    t.click("Ada", &mut ui);
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    assert_eq!(hits.get(), 2);
}

#[test]
fn everything_together_comes_to_rest() {
    let mut t = Harness::new(900.0, 1400.0);
    let mut open = [false; 3];
    let mut first = true;
    let level = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        let mut yes = true;
        for k in [StatusKind::Info, StatusKind::Success, StatusKind::Warning, StatusKind::Danger] {
            Banner::new(k, "Title").text("Text").action("Action").show(ui, &mut yes);
        }
        for i in 0..2 {
            ui.card(|ui| {
                let s = Stat::new("Users", 9_000.0).icon(icons::USERS).delta(2.0).note("last week");
                if i == 0 { s.show(ui) } else { s.show_with(ui, |ui| ui.label("Slot")) }
            });
            KeyValue::new("Key", "Value").icon(icons::KEY).copyable().show(ui);
            EmptyState::new(icons::IMAGE, "Nothing").text("Text").action("Add").action_icon(icons::PLUS).show(ui);
            ui.count_up(12.0);
            ui.kbd("Ctrl+K");
            Chip::new("Tag").icon(icons::USER).removable().show(ui);
            let b = ui.icon_button(icons::MAIL, "Mail");
            Badge::count(3).on(ui, &b);
            Avatar::new("Ada").status(AvatarStatus::Offline).ring(Color::WHITE).show(ui);
            AvatarGroup::new(["A", "A", "B", "C", "D", "E", "F"]).show(ui);
        }
        open = [level.get() > 0, level.get() > 1, level.get() > 2];
        Dialog::new("Dialog").subtitle("Subtitle").icon(icons::USER).show(ui, &mut open[0], |ui| {
            ui.label("Text");
            ui.dialog_footer(|ui| ui.button("OK"));
        });
        Sheet::new(Edge::Bottom).title("Sheet").subtitle("Subtitle").icon(icons::USER).show(ui, &mut open[1], |ui| {
            ui.label("Text");
            ui.dialog_footer(|ui| ui.button("OK"));
        });
        Alert::new("Alert").message("Text").icon(icons::TRASH).buttons(["A", "B", "C"]).show(ui, &mut open[2]);
        if std::mem::take(&mut first) {
            ui.toast("Plain");
            ui.show_toast(Toast::success("Icon").description("Text").action("Undo").persistent());
            ui.show_toast(Toast::warning("Icon").progress(0.4).persistent());
        }
    };
    for l in [0, 1, 2, 3, 0] {
        level.set(l);
        t.settle(&mut ui);
        assert!(!t.animating, "still moving with {l} surfaces open");
    }
}

#[test]
fn everything_works_without_motion() {
    let mut t = Harness::new(800.0, 600.0);
    t.ui.set_reduced_motion(true);
    let d = Demo::new(false);
    let s = SheetDemo::new(Edge::Bottom);
    s.open.set(false);
    let banner = Cell::new(true);
    let mut ui = |ui: &mut Ui| {
        d.show(ui);
        s.show(ui);
        let mut b = banner.get();
        Banner::info("Hint").show(ui, &mut b);
        banner.set(b);
    };
    t.settle(&mut ui);
    t.click("Open", &mut ui);
    assert!(d.open.get() && has(&t, "Create"));
    esc(&mut t, &mut ui);
    assert!(!d.open.get() && !has(&t, "Create"));
    s.open.set(true);
    t.settle(&mut ui);
    assert_eq!(s.rect(&t).h, 200.0);
    let at = grip(&t);
    drag_by(&mut t, at, &slowly(vec2(0.0, 170.0)), &mut ui);
    t.settle(&mut ui);
    assert!(!s.open.get() && !has(&t, "Song"));
    t.click("Close", &mut ui);
    assert!(!banner.get() && !has(&t, "Hint") && !t.animating);
}

// --- Core ----------------------------------------------------------------------

#[test]
fn absolute_children_belong_to_their_parent() {
    let mut t = Harness::new(400.0, 300.0);
    let mut ui = |ui: &mut Ui| {
        ui.space(50.0);
        ui.add(Node::new(Id::new("box"), Style::row().size(100.0, 60.0)), |ui| {
            ui.leaf(Node::new(Id::new("corner"), Style::row().size(10.0, 10.0).absolute(None, None, Some(2.0), Some(4.0))));
        });
    };
    t.settle(&mut ui);
    let (b, c) = (t.ui.rect_of(Id::new("box")), t.ui.rect_of(Id::new("corner")));
    let (Some(b), Some(c)) = (b, c) else { panic!("{b:?} {c:?}") };
    assert_eq!((c.right(), c.bottom()), (b.right() - 2.0, b.bottom() - 4.0));
}

/// Whatever is open, the window can be moved, minimised and closed.
#[test]
fn a_frameless_window_stays_in_reach() {
    let mut t = Harness::new(700.0, 500.0);
    t.window.frameless = true;
    let (dialog, sheet, search) = (Cell::new(false), Cell::new(false), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        TitleBar::new("Notes")
            .buttons(TitleBarButtons::Windows)
            .end(|ui| {
                if ui.button("Search").clicked() {
                    search.set(search.get() + 1);
                }
            })
            .show(ui);
        let (mut a, mut b) = (dialog.get(), sheet.get());
        Dialog::new("Question").show(ui, &mut a, |ui| ui.label("Really?"));
        Sheet::new(Edge::Right).title("Side").modeless().show(ui, &mut b, |ui| ui.label("Text"));
        dialog.set(a);
        sheet.set(b);
    };
    t.settle(&mut ui);
    let buttons = t.find("Minimize");
    sheet.set(true);
    ui_toast(&mut t);
    t.settle(&mut ui);
    assert!(t.find("Side").y >= buttons.bottom() && t.find("Saved").y >= buttons.bottom(), "nothing covers the title bar");
    t.commands.clear();
    dialog.set(true);
    t.settle(&mut ui);
    t.click("Minimize", &mut ui);
    assert_eq!(t.commands, [WindowCommand::Minimize]);
    t.drag(vec2(300.0, 15.0), vec2(340.0, 40.0), &mut ui);
    assert_eq!(t.commands, [WindowCommand::Minimize, WindowCommand::StartDrag]);
    t.click("Search", &mut ui);
    assert!(dialog.get() && search.get() == 0, "the app's own buttons are out of reach");
    // Beside the dialog, below the title bar, a click still closes it.
    t.click_at(vec2(20.0, 480.0), &mut ui);
    assert!(!dialog.get());
}
fn ui_toast(t: &mut Harness) {
    t.ui.show_toast(Toast::success("Saved").duration(60.0));
}

#[test]
fn escape_closes_a_sheet_beside_the_page() {
    let mut t = Harness::new(700.0, 500.0);
    let (open, menu, mut text) = (Cell::new(true), Cell::new(0), String::from("draft"));
    let mut ui = |ui: &mut Ui| {
        let mut b = open.get();
        Sheet::new(Edge::Right).title("Side").modeless().show(ui, &mut b, |ui| ui.button("Inside"));
        open.set(b);
        Container::new(Style::column().width(300.0)).show(ui, |ui| {
            TextField::new().label("Note").show(ui, &mut text);
            Select::new(&["A", "B"]).label("Letter").show(ui, &mut menu.get());
        });
    };
    t.settle(&mut ui);
    // What is on top goes first, and a text field that is being edited keeps the key.
    t.click("Letter", &mut ui);
    t.settle(&mut ui);
    assert!(has(&t, "B"), "the list is open");
    t.key(Modifiers::NONE, Key::Escape, &mut ui);
    assert!(open.get());
    t.click("Note", &mut ui);
    esc(&mut t, &mut ui);
    assert!(open.get());
    t.click("Inside", &mut ui);
    esc(&mut t, &mut ui);
    assert!(!open.get());
}

// --- Together with other widgets -----------------------------------------------------

type Build<'a> = &'a mut dyn FnMut(&mut Ui);

/// Put widgets into a dialog and into a sheet, do something there and press Escape. Returns
/// whether they are still open.
fn escape_inside(mut inside: impl FnMut(&mut Ui), mut act: impl FnMut(&mut Harness, Build)) -> [bool; 2] {
    [false, true].map(|sheet| {
        let mut open = true;
        let mut ui = |ui: &mut Ui| {
            if sheet {
                Sheet::new(Edge::Right).title("Edit").show(ui, &mut open, &mut inside);
            } else {
                Dialog::new("Edit").show(ui, &mut open, &mut inside);
            }
        };
        let mut t = Harness::new(700.0, 600.0);
        t.settle(&mut ui);
        act(&mut t, &mut ui);
        esc(&mut t, &mut ui);
        open
    })
}

#[test]
fn escape_belongs_to_a_field_before_the_dialog() {
    let mut text = String::from("abc");
    let search = |ui: &mut Ui| {
        ui.search_field("Search", &mut text);
    };
    assert_eq!(escape_inside(search, |t, ui| t.click("Search", ui)), [true, false], "the second time there is nothing to clear");
    assert_eq!(text, "");

    // A number that is being typed goes back to what it was.
    let mut n = 5.0;
    let number = |ui: &mut Ui| {
        NumberField::new().label("Size").show(ui, &mut n);
    };
    let typing = |t: &mut Harness, ui: Build| {
        t.click("Size", ui);
        t.type_text("77", ui);
    };
    assert_eq!(escape_inside(number, typing), [true, true]);
    assert_eq!(n, 5.0);
    let number = |ui: &mut Ui| {
        NumberField::new().label("Size").show(ui, &mut n);
    };
    assert_eq!(escape_inside(number, |t, ui| t.click("Size", ui)), [false, false], "nothing was typed");

    // The candidates of an input method.
    let mut name = String::new();
    let field = |ui: &mut Ui| {
        TextField::new().label("Name").show(ui, &mut name);
    };
    let composing = |t: &mut Harness, ui: Build| {
        t.click("Name", ui);
        t.event(Event::ImePreedit { text: "ni".into(), cursor: None });
        t.step(FRAME, ui);
    };
    assert_eq!(escape_inside(field, composing), [true, true]);
}

#[test]
fn escape_cancels_moving_a_row_before_it_closes_the_dialog() {
    let mut items = vec!["One", "Two", "Three"];
    let list = |ui: &mut Ui| {
        let out = List::new().reorderable().show(ui, &mut (), &items, |s| *s, |ui, s, _| ListRow::new(*s).show(ui));
        if let Some(m) = out.moved {
            m.apply(&mut items);
        }
    };
    let drag = |t: &mut Harness, ui: Build| {
        let p = t.find("One").center();
        t.move_to(p);
        t.step(FRAME, ui);
        t.press();
        for i in 0..20 {
            t.move_to(p + vec2(0.0, i as f32 * 3.0));
            t.step(FRAME, ui);
        }
    };
    assert_eq!(escape_inside(list, drag), [true, true]);
    assert_eq!(items, ["One", "Two", "Three"]);
}

/// Press "Remove" in a dialog, which shows a toast with "Undo", and go on from there.
/// Returns whether that was pressed, and whether the dialog is still open.
fn with_a_toast(steps: impl FnOnce(&mut Harness, Build)) -> (bool, bool) {
    let (mut toast, mut undone, mut open) = (None, false, true);
    let mut ui = |ui: &mut Ui| {
        Dialog::new("Edit").show(ui, &mut open, |ui| {
            field(ui, "Name");
            if ui.button("Remove").clicked() {
                toast = Some(ui.show_toast(Toast::new("Removed").action("Undo").duration(300.0)));
            }
            undone |= toast.is_some_and(|id| ui.toast_action(id));
        });
    };
    let mut t = Harness::new(700.0, 600.0);
    t.settle(&mut ui);
    t.click("Remove", &mut ui);
    t.run(0.8, &mut ui);
    assert!(has(&t, "Undo"));
    steps(&mut t, &mut ui);
    (undone, open)
}

#[test]
fn a_toast_over_a_dialog_is_reached_with_tab() {
    let out = with_a_toast(|t, ui| {
        let mut way = Vec::new();
        while way.len() < 8 && focused_label(t).as_deref() != Some("Undo") {
            t.key(Modifiers::NONE, Key::Tab, ui);
            t.run(0.1, ui);
            way.push(focused_label(t));
        }
        assert_eq!(focused_label(t).as_deref(), Some("Undo"), "{way:?}");
        t.key(Modifiers::NONE, Key::Enter, ui);
        t.run(1.0, ui);
        assert!(!has(t, "Undo"));
        // The dialog has the keyboard again.
        assert!(focused_label(t).is_some());
        assert_ne!(focused_label(t).as_deref(), Some("Undo"));
    });
    assert_eq!(out, (true, true));
}

#[test]
fn a_toast_gives_the_keyboard_back() {
    let out = with_a_toast(|t, ui| {
        t.click("Undo", ui);
        t.run(1.0, ui);
        assert_eq!(focused_label(t).as_deref(), Some("Remove"));
    });
    assert_eq!(out, (true, true));
    // Escape closes the toast that has the focus and not the dialog below it.
    let out = with_a_toast(|t, ui| {
        for _ in 0..8 {
            if focused_label(t).as_deref() != Some("Undo") {
                t.key(Modifiers::NONE, Key::Tab, ui);
                t.run(0.1, ui);
            }
        }
        t.key(Modifiers::NONE, Key::Escape, ui);
        t.run(1.0, ui);
        assert!(!has(t, "Undo") && has(t, "Remove"));
    });
    assert_eq!(out, (false, true));
}

#[test]
fn dialogs_above_dialogs_close_one_by_one() {
    let (mut open, mut fruit) = ([false; 3], 0usize);
    let state = Cell::new(open);
    let mut ui = |ui: &mut Ui| {
        open[0] |= ui.button("Open one").clicked();
        let [a, b, c] = &mut open;
        Dialog::new("One").show(ui, a, |ui| {
            *b |= ui.button("Open two").clicked();
            Dialog::new("Two").show(ui, b, |ui| {
                ui.select("Fruit", &mut fruit, &["Apple", "Banana"]);
                *c |= ui.button("Open three").clicked();
                Alert::new("Three").buttons(["No", "Yes"]).show(ui, c);
            });
        });
        state.set(open);
    };
    let mut t = Harness::new(700.0, 600.0);
    t.settle(&mut ui);
    for name in ["Open one", "Open two", "Open three"] {
        t.click(name, &mut ui);
    }
    assert_eq!(state.get(), [true, true, true]);
    esc(&mut t, &mut ui);
    assert_eq!((state.get(), focused_label(&t).as_deref()), ([true, true, false], Some("Open three")));
    t.click("Fruit", &mut ui);
    assert!(has(&t, "Banana"));
    esc(&mut t, &mut ui);
    assert!(!has(&t, "Banana") && state.get()[1]);
    esc(&mut t, &mut ui);
    assert_eq!((state.get(), focused_label(&t).as_deref()), ([true, false, false], Some("Open two")));
    esc(&mut t, &mut ui);
    assert_eq!((state.get(), focused_label(&t).as_deref()), ([false, false, false], Some("Open one")));
}

/// Whatever pops up in a dialog or a sheet takes Escape first and then gives the focus back.
#[test]
fn popups_in_a_dialog_close_before_it() {
    for (i, name) in ["City", "Due", "Tint", "Actions", "Many", "More"].into_iter().enumerate() {
        for sheet in [false, true] {
            let (mut text, mut day, mut tint, mut many, mut more) = (String::new(), Date::new(2026, 12, 16), Color::WHITE, Vec::<usize>::new(), false);
            let open = Cell::new(true);
            let mut inside = |ui: &mut Ui| {
                match i {
                    0 => ComboBox::new(&["One", "Two"]).label(name).show(ui, &mut text).response,
                    1 => ui.date_picker(name, &mut day),
                    2 => ui.color_well(name, &mut tint),
                    3 => MenuButton::new(name).show(ui, |m| {
                        m.item("Copy");
                    }),
                    4 => MultiSelect::new(&["One", "Two"]).label(name).show(ui, &mut many),
                    _ => {
                        let b = ui.button(name);
                        more |= b.clicked();
                        Popover::new(&b).show(ui, &mut more, |ui| ui.button("Inside"));
                        b
                    }
                };
            };
            let mut ui = |ui: &mut Ui| {
                let mut o = open.get();
                if sheet {
                    Sheet::new(Edge::Bottom).title("Edit").show(ui, &mut o, &mut inside);
                } else {
                    Dialog::new("Edit").show(ui, &mut o, &mut inside);
                }
                open.set(o);
            };
            let mut t = Harness::new(700.0, 700.0);
            t.settle(&mut ui);
            let closed = t.semantics().len();
            t.click(name, &mut ui);
            assert!(t.semantics().len() > closed, "{name}");
            esc(&mut t, &mut ui);
            assert_eq!((open.get(), t.semantics().len(), t.ui.focused()), (true, closed, t.id_of(name)), "{name}");
            esc(&mut t, &mut ui);
            assert!(!open.get(), "{name}");
        }
    }
}

#[test]
fn toasts_keep_clear_of_a_bar_at_the_bottom() {
    for (position, x) in [(ToastPosition::BottomRight, 800.0 - 20.0 - 178.0), (ToastPosition::BottomCenter, 400.0), (ToastPosition::BottomLeft, 30.0 + 178.0)] {
        let mut t = Harness::new(800.0, 600.0);
        let hits = Cell::new(0);
        let mut ui = |ui: &mut Ui| {
            ui.set_toast_options(ToastOptions { position, margin: Edges::new(30.0, 20.0, 20.0, 104.0), ..Default::default() });
            if ui.button("Remove").clicked() {
                ui.show_toast(Toast::new("Removed").action("Undo").id(Id::new("removed")));
            }
            hits.set(hits.get() + ui.button("Other").clicked() as u32);
        };
        t.settle(&mut ui);
        t.click("Remove", &mut ui);
        // A click does not wait until the toast is gone.
        let r = t.ui.rect_of(Id::new("removed")).expect("the toast");
        assert!((r.center().x - x).abs() < 1.0 && (r.bottom() - 496.0).abs() < 1.0, "{position:?}: {r:?}");
        t.click("Other", &mut ui);
        assert_eq!(hits.get(), 1);
        assert!(has(&t, "Undo"));
        // Its time still runs.
        t.run(8.0, &mut ui);
        assert!(!has(&t, "Removed") && !t.animating);
    }
}

/// What the tray menu lists and tells, and that only web addresses are opened.
#[test]
fn a_tray_and_messages_of_the_system() {
    let state = std::cell::RefCell::new((false, 1u8, Vec::<String>::new()));
    let there = std::cell::Cell::new(true);
    let mut ui = |ui: &mut Ui| {
        let (on, pick, log) = &mut *state.borrow_mut();
        if there.get() {
            let r = Tray::new("Tip").symbol(icons::BELL, Color::hex(0x0A84FF)).show(ui, |m| {
                m.separator();
                if m.item("Open").bold().clicked() {
                    log.push("open".into());
                }
                m.toggle("Watch", on);
                m.separator();
                m.separator();
                m.submenu("Speed", |m| {
                    m.radio("Slow", pick, 0);
                    m.radio("Fast", pick, 1);
                });
                m.submenu("Nothing", |_| {});
                if m.item("Off").enabled(false).clicked() {
                    log.push("never".into());
                }
            });
            if r.clicked {
                log.push("click".into());
            }
        }
        if ui.button("Send").clicked() {
            Notification::new("Done").body("3 files").id(Id::new("n")).show(ui);
            ui.open_url("https://example.com/a");
            ui.open_url("file:///C:/Windows/notepad.exe");
            ui.open_url("notepad.exe");
        }
        if ui.notification_clicked(Id::new("n")) {
            log.push("note".into());
        }
    };
    let mut t = Harness::new(400.0, 300.0);
    t.settle(&mut ui);
    assert_eq!(t.tray().unwrap(), ["Open", "Watch", "---", "Speed >", "  Slow", "  [x] Fast", "(Nothing >)", "(Off)"]);
    t.choose_in_tray("Watch", &mut ui);
    t.choose_in_tray("Slow", &mut ui);
    t.settle(&mut ui);
    let lines = t.tray().unwrap();
    assert!(lines[1] == "[x] Watch" && lines[4] == "  [x] Slow" && lines[5] == "  Fast", "{lines:?}");
    t.choose_in_tray("Open", &mut ui);
    t.click_tray(&mut ui);
    t.click("Send", &mut ui);
    assert_eq!(t.notifications, [("Done".to_string(), "3 files".to_string())]);
    assert_eq!(t.commands, [WindowCommand::OpenUrl("https://example.com/a".into())]);
    t.click_notification("Done", &mut ui);
    assert_eq!(state.borrow().2, ["open", "click", "note"]);
    there.set(false);
    t.settle(&mut ui);
    assert!(t.tray().is_none());
}

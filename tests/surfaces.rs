//! Surfaces that lie on each other: dialogs, alerts, sheets and the command palette.
use std::cell::Cell;
use synex_ui::id::Id;
use synex_ui::input::Event;
use synex_ui::prelude::*;
use synex_ui::testing::Harness;

const FRAME: f32 = 1.0 / 60.0;
type Build<'a> = &'a mut dyn FnMut(&mut Ui);

/// Press a key and let everything settle.
fn key(t: &mut Harness, key: Key, ui: Build) {
    t.key(Modifiers::NONE, key, ui);
    t.settle(ui);
}

fn harness(still: bool) -> Harness {
    let mut t = Harness::new(700.0, 500.0);
    t.ui.set_reduced_motion(still);
    t
}

/// A dialog that asks before it closes.
struct Editor {
    open: Cell<bool>,
    ask: Cell<bool>,
    /// The question comes first in the code.
    before: bool,
}

impl Editor {
    fn new(before: bool) -> Self {
        Editor { open: Cell::new(true), ask: Cell::new(false), before }
    }
    fn question(&self, ui: &mut Ui) {
        let mut a = self.ask.get();
        if Alert::new("Discard?").buttons(["Keep", "Discard"]).show(ui, &mut a) == Some(1) {
            self.open.set(false);
        }
        self.ask.set(a);
    }
    fn show(&self, ui: &mut Ui) {
        if self.before {
            self.question(ui);
        }
        let mut o = self.open.get();
        Dialog::new("Edit").show(ui, &mut o, |ui| {
            TextField::new().label("Name").show(ui, &mut String::new());
            ui.button("Second");
        });
        if self.open.get() && !o {
            (o, _) = (true, self.ask.set(true));
        }
        self.open.set(o);
        if !self.before {
            self.question(ui);
        }
    }
    fn state(&self) -> (bool, bool) {
        (self.open.get(), self.ask.get())
    }
}

#[test]
fn a_question_lies_on_its_dialog_with_and_without_motion() {
    for (still, before) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut t = harness(still);
        let app = Editor::new(before);
        let mut ui = |ui: &mut Ui| app.show(ui);
        t.settle(&mut ui);
        t.click("Second", &mut ui);
        key(&mut t, Key::Escape, &mut ui);
        assert_eq!((app.state(), t.ui.focused()), ((true, true), t.id_of("Discard")), "{still} {before}");
        t.click("Keep", &mut ui);
        assert_eq!((app.state(), t.ui.focused()), ((true, false), t.id_of("Second")), "{still} {before}");
        key(&mut t, Key::Escape, &mut ui);
        t.click("Discard", &mut ui);
        assert_eq!(app.state(), (false, false), "{still} {before}");
    }
}

#[test]
fn a_surface_that_refuses_to_close_does_not_flicker() {
    for (still, kind) in (0..8).map(|i| (i % 2 == 1, i / 2)) {
        let mut t = harness(still);
        let mut text = String::new();
        let mut ui = |ui: &mut Ui| {
            let inside = |ui: &mut Ui| {
                TextField::new().label("Name").show(ui, &mut text);
                ui.button("Saving");
            };
            // Whatever the user does, the app says that it is open.
            match kind {
                0 => _ = Dialog::new("Busy").show(ui, &mut true, inside),
                1 => _ = Sheet::new(Edge::Right).title("Busy").show(ui, &mut true, inside),
                2 => _ = Sheet::new(Edge::Bottom).title("Busy").show(ui, &mut true, inside),
                _ => _ = Sheet::new(Edge::Right).title("Busy").modeless().show(ui, &mut true, inside),
            }
        };
        t.settle(&mut ui);
        t.click("Saving", &mut ui);
        let at = t.find("Saving");
        t.event(Event::Key { key: Key::Escape, pressed: true, repeat: false });
        for frame in 0..4 {
            t.step(FRAME, &mut ui);
            let now = t.get("Saving").map(|_| t.find("Saving"));
            // It gives way a little, unless there is no motion at all.
            let limit = if still { 0.5 } else { 60.0 };
            assert!(now.is_some_and(|r| (r.x - at.x).abs() < limit && (r.y - at.y).abs() < limit), "{kind} {still} {frame}: {now:?}, before {at:?}");
        }
        t.settle(&mut ui);
        assert_eq!((t.ui.focused(), t.find("Saving"), t.animating), (t.id_of("Saving"), at, false), "{kind} {still}");
    }
}

#[test]
fn an_alert_that_comes_while_the_palette_is_open_gets_the_keyboard_after_it() {
    for (still, first) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut t = harness(still);
        let (a, p, hits, answer) = (Cell::new(false), Cell::new(false), Cell::new(0), Cell::new(None));
        let mut ui = |ui: &mut Ui| {
            if ui.button("Delete everything").clicked() {
                hits.set(hits.get() + 1);
            }
            let palette = |ui: &mut Ui| {
                let mut y = p.get();
                CommandPalette::new(&[Command::new("a", "Alpha")]).show(ui, &mut y);
                p.set(y);
            };
            if first {
                palette(ui);
            }
            let mut x = a.get();
            if let Some(i) = Alert::new("Connection lost").buttons(["Wait", "Retry"]).show(ui, &mut x) {
                answer.set(Some(i));
            }
            a.set(x);
            if !first {
                palette(ui);
            }
        };
        t.settle(&mut ui);
        t.key(Modifiers::NONE, Key::Tab, &mut ui);
        let page = t.ui.focused();
        p.set(true);
        t.settle(&mut ui);
        a.set(true);
        t.settle(&mut ui);
        // The palette lies on top and closes first.
        key(&mut t, Key::Escape, &mut ui);
        assert_eq!((p.get(), a.get(), t.ui.focused()), (false, true, t.id_of("Retry")), "{still} {first}");
        key(&mut t, Key::Enter, &mut ui);
        assert_eq!((hits.get(), answer.get(), a.get()), (0, Some(1), false), "{still} {first}");
        assert_eq!(t.ui.focused(), page, "{still} {first}");
    }
}

#[test]
fn a_dialog_opened_from_the_palette_gets_the_keyboard() {
    for (still, first) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut t = harness(still);
        let (pal, dlg, saves) = (Cell::new(false), Cell::new(false), Cell::new(0));
        let mut name = String::new();
        let mut ui = |ui: &mut Ui| {
            saves.set(saves.get() + ui.shortcut(Modifiers::COMMAND, Key::Char('s')) as u32);
            pal.set(pal.get() | ui.button("Open").clicked());
            let mut dialog = |ui: &mut Ui| {
                let mut d = dlg.get();
                Dialog::new("New project").show(ui, &mut d, |ui| TextField::new().label("Name").show(ui, &mut name));
                dlg.set(d);
            };
            if first {
                dialog(ui);
            }
            let mut p = pal.get();
            if CommandPalette::new(&[Command::new("new", "New one")]).show(ui, &mut p).is_some() {
                dlg.set(true);
            }
            pal.set(p);
            if !first {
                dialog(ui);
            }
        };
        t.settle(&mut ui);
        t.click("Open", &mut ui);
        let button = t.id_of("Open");
        t.event(Event::Key { key: Key::Enter, pressed: true, repeat: false });
        for frame in 0..30 {
            t.step(FRAME, &mut ui);
            assert!(t.ui.is_modal_open(), "{still} {first} {frame}");
            assert!(frame < 3 || t.ui.focused() == t.id_of("Name"), "{still} {first} {frame}");
        }
        t.key(Modifiers::COMMAND, Key::Char('s'), &mut ui);
        t.settle(&mut ui);
        assert_eq!((dlg.get(), saves.get()), (true, 0), "{still} {first}");
        // The palette is long gone, so the focus goes to the button that had opened it.
        key(&mut t, Key::Escape, &mut ui);
        assert_eq!((dlg.get(), t.ui.focused()), (false, button), "{still} {first}");
    }
}

#[test]
fn a_dialog_that_is_only_shown_while_it_is_open_gets_the_focus_every_time() {
    for (still, kind) in (0..6).map(|i| (i % 2 == 1, i / 2)) {
        let mut t = harness(still);
        let (open, starts) = (Cell::new(false), Cell::new(0));
        let mut ui = |ui: &mut Ui| {
            if ui.button("Start").clicked() {
                starts.set(starts.get() + 1);
                open.set(true);
            }
            if open.get() {
                let inside = |ui: &mut Ui| {
                    if ui.button("Done").clicked() {
                        open.set(false);
                    }
                };
                match kind {
                    0 => _ = Dialog::new("One").show(ui, &mut true, inside),
                    1 => _ = Sheet::new(Edge::Right).title("One").show(ui, &mut true, inside),
                    _ => {
                        if Alert::new("One").buttons(["Done"]).show(ui, &mut true).is_some() {
                            open.set(false);
                        }
                    }
                }
            }
        };
        t.settle(&mut ui);
        for (round, wait) in [0.0, 0.1, 6.0].into_iter().enumerate() {
            t.run(wait, &mut ui);
            t.click("Start", &mut ui);
            assert_eq!(t.ui.focused(), t.id_of("Done"), "{kind} {still} {round}");
            key(&mut t, Key::Enter, &mut ui);
            assert_eq!((starts.get(), open.get()), (round + 1, false), "{kind} {still} {round}");
        }
    }
}

#[test]
fn a_surface_that_is_only_shown_while_it_is_open_comes_in_every_time() {
    for kind in 0..2 {
        let mut t = harness(false);
        let open = Cell::new(false);
        let mut ui = |ui: &mut Ui| {
            let inside = |ui: &mut Ui| _ = ui.button("Inside");
            match kind {
                _ if !open.get() => {}
                0 => _ = Dialog::new("One").show(ui, &mut true, inside),
                _ => _ = Sheet::new(Edge::Right).title("One").show(ui, &mut true, inside),
            }
        };
        t.settle(&mut ui);
        for round in 0..2 {
            open.set(true);
            t.run(0.06, &mut ui);
            let early = t.find("Inside");
            t.settle(&mut ui);
            let late = t.find("Inside");
            assert!((early.x - late.x).abs() + (early.y - late.y).abs() > 4.0, "{kind} {round}: {early:?} {late:?}");
            open.set(false);
            t.settle(&mut ui);
        }
    }
}

#[test]
fn the_focus_finds_its_way_back_through_a_chain_of_dialogs() {
    for (still, later, kind) in (0..12).map(|i| (i % 2 == 1, i / 2 % 2 == 1, i / 4)) {
        let mut t = harness(still);
        let (a, b) = (Cell::new(false), Cell::new(false));
        let mut ui = |ui: &mut Ui| {
            a.set(a.get() | ui.button("Start").clicked());
            let one = |ui: &mut Ui| {
                let (mut x, mut next) = (a.get(), false);
                if kind == 2 {
                    Sheet::new(Edge::Right).title("One").modeless().show(ui, &mut x, |ui| next = ui.button("Next").clicked());
                } else {
                    Dialog::new("One").show(ui, &mut x, |ui| next = ui.button("Next").clicked());
                }
                a.set(x);
                if next {
                    (a.set(false), b.set(true));
                }
            };
            let two = |ui: &mut Ui| {
                let mut y = b.get();
                if kind == 1 {
                    Alert::new("Two").buttons(["No", "Yes"]).show(ui, &mut y);
                } else {
                    Dialog::new("Two").show(ui, &mut y, |ui| ui.label("Text"));
                }
                b.set(y);
            };
            if later {
                (two(ui), one(ui));
            } else {
                (one(ui), two(ui));
            }
        };
        t.settle(&mut ui);
        t.click("Start", &mut ui);
        t.click("Next", &mut ui);
        assert_eq!((a.get(), b.get()), (false, true));
        key(&mut t, Key::Escape, &mut ui);
        assert_eq!((a.get(), b.get(), t.ui.focused()), (false, false, t.id_of("Start")), "still {still}, later {later}, kind {kind}");
    }
}

#[test]
fn dialogs_that_close_at_the_same_time_give_the_focus_back_to_the_page() {
    for (still, later) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut t = harness(still);
        let (a, b) = (Cell::new(false), Cell::new(false));
        let mut ui = |ui: &mut Ui| {
            a.set(a.get() | ui.button("Start").clicked());
            for one in [!later, later] {
                let cell = if one { &a } else { &b };
                let mut x = cell.get();
                Dialog::new(if one { "One" } else { "Two" }).id(Id::new(one)).show(ui, &mut x, |ui| {
                    if ui.button(if one { "Next" } else { "All" }).clicked() {
                        b.set(true);
                    }
                });
                cell.set(x);
            }
        };
        t.settle(&mut ui);
        t.click("Start", &mut ui);
        t.click("Next", &mut ui);
        assert_eq!(t.ui.focused(), t.id_of("All"));
        (a.set(false), b.set(false));
        t.settle(&mut ui);
        assert_eq!(t.ui.focused(), t.id_of("Start"), "still {still}, later {later}");
    }
}

#[test]
fn a_modeless_sheet_gives_the_focus_back() {
    for still in [false, true] {
        let mut t = harness(still);
        t.resize(1000.0, 500.0);
        let open = Cell::new(false);
        let mut ui = |ui: &mut Ui| {
            let mut o = open.get() | ui.button("Start").clicked();
            ui.button("Other");
            Sheet::new(Edge::Right).title("Side").modeless().show(ui, &mut o, |ui| ui.button("Inside"));
            open.set(o);
        };
        t.settle(&mut ui);
        t.click("Start", &mut ui);
        t.click("Inside", &mut ui);
        key(&mut t, Key::Escape, &mut ui);
        assert_eq!((open.get(), t.ui.focused()), (false, t.id_of("Start")), "{still}");
        // The close button has the focus itself.
        t.click("Start", &mut ui);
        t.click("Close", &mut ui);
        assert_eq!((open.get(), t.ui.focused()), (false, t.id_of("Start")), "{still}");
        // Somebody who went on with the page stays there.
        t.click("Start", &mut ui);
        t.click("Inside", &mut ui);
        t.click("Other", &mut ui);
        key(&mut t, Key::Escape, &mut ui);
        assert_eq!((open.get(), t.ui.focused()), (false, t.id_of("Other")), "{still}");
        t.click("Start", &mut ui);
        t.click_at(vec2(20.0, 480.0), &mut ui);
        open.set(false);
        t.settle(&mut ui);
        assert_eq!(t.ui.focused(), None, "{still}");
    }
}

#[test]
fn a_sheet_as_high_as_its_content_comes_to_rest() {
    let mut restless = Vec::new();
    // Some windows and contents with which it did not.
    for (i, scale) in [(0, 1.0), (8, 2.0), (10, 1.25), (14, 2.0), (22, 1.25), (24, 1.0)] {
        let mut t = Harness::with_scale(700.0, 500.0 + (i / 3) as f32 * 0.7, scale);
        let (mut text, open) = (String::new(), Cell::new(true));
        let mut ui = |ui: &mut Ui| {
            let edge = if i % 2 == 0 { Edge::Bottom } else { Edge::Top };
            Sheet::new(edge).title("Queue").show(ui, &mut open.get(), |ui| {
                TextField::new().label("Name").show(ui, &mut text);
                (0..i / 3).for_each(|n| ui.label(format!("Song {n}")));
                ui.button("Play");
            });
        };
        t.settle(&mut ui);
        let rested = !t.animating;
        t.run(0.5, &mut ui);
        t.settle(&mut ui);
        if !rested || t.animating {
            restless.push(i);
        }
    }
    assert!(restless.is_empty(), "{restless:?}");
}

/// A sheet beside the page that turns into a modal one when the window gets narrow.
#[test]
fn a_sheet_may_become_modal_and_modeless_again() {
    let mut t = harness(false);
    let open = Cell::new(false);
    let mut ui = |ui: &mut Ui| {
        let mut o = open.get() | ui.button("Start").clicked();
        let s = Sheet::new(Edge::Right).title("Side");
        let s = if ui.window_size().x < 600.0 { s } else { s.modeless() };
        s.show(ui, &mut o, |ui| ui.button("Inside"));
        open.set(o);
        Dialog::new("Other").show(ui, &mut false, |_| ());
    };
    t.settle(&mut ui);
    t.click("Start", &mut ui);
    t.resize(500.0, 500.0);
    t.settle(&mut ui);
    assert!(t.ui.is_modal_open());
    assert_eq!(t.ui.focused(), t.id_of("Inside"));
    t.resize(700.0, 500.0);
    t.settle(&mut ui);
    assert!(!t.ui.is_modal_open());
    assert_eq!(t.ui.focused(), t.id_of("Inside"));
    t.resize(500.0, 500.0);
    t.settle(&mut ui);
    key(&mut t, Key::Escape, &mut ui);
    assert_eq!((open.get(), t.ui.focused()), (false, t.id_of("Start")));
}

#[test]
fn a_command_may_move_the_focus() {
    let mut t = harness(false);
    let (pal, mut text) = (Cell::new(false), String::new());
    let search = Id::new("search");
    let mut ui = |ui: &mut Ui| {
        let mut p = pal.get() | ui.button("Open").clicked();
        TextField::new().label("Search").id(search).show(ui, &mut text);
        if CommandPalette::new(&[Command::new("find", "Find")]).show(ui, &mut p).is_some() {
            ui.focus(search);
        }
        pal.set(p);
    };
    t.settle(&mut ui);
    t.click("Open", &mut ui);
    key(&mut t, Key::Enter, &mut ui);
    assert_eq!((pal.get(), t.ui.focused()), (false, Some(search)));
    // Without a wish the focus goes back to where it was.
    t.click("Open", &mut ui);
    key(&mut t, Key::Escape, &mut ui);
    assert_eq!((pal.get(), t.ui.focused()), (false, t.id_of("Open")));
}

#[test]
fn the_palette_gives_the_focus_to_what_is_still_there() {
    let mut t = harness(false);
    let (dialog, pal) = (Cell::new(false), Cell::new(false));
    let mut ui = |ui: &mut Ui| {
        let (mut d, mut p) = (dialog.get() | ui.button("Start").clicked(), pal.get());
        Dialog::new("One").show(ui, &mut d, |ui| ui.button("Inside"));
        CommandPalette::new(&[Command::new("a", "Alpha")]).show(ui, &mut p);
        (dialog.set(d), pal.set(p));
    };
    t.settle(&mut ui);
    t.click("Start", &mut ui);
    pal.set(true);
    t.settle(&mut ui);
    dialog.set(false);
    t.settle(&mut ui);
    key(&mut t, Key::Escape, &mut ui);
    assert_eq!((pal.get(), t.ui.focused()), (false, t.id_of("Start")));
}

/// Enter must not press a button that is out of reach for the pointer.
#[test]
fn the_focus_cannot_get_behind_a_dialog() {
    for (still, how) in (0..8).map(|i| (i % 2 == 1, i / 2)) {
        let mut t = harness(still);
        let (open, wish, more, hits) = (Cell::new(false), Cell::new(false), Cell::new(false), Cell::new(0));
        let mut ui = |ui: &mut Ui| {
            let start = ui.button("Start");
            hits.set(hits.get() + start.clicked() as u32);
            if wish.get() {
                ui.focus(start.id);
                wish.set(how == 1);
            }
            let mut m = more.get();
            Popover::new(&start).show(ui, &mut m, |ui| ui.button("Inside"));
            more.set(m);
            // With one that is never happy, the app at least does not run for ever.
            Dialog::new("One").close_button(how != 3).show(ui, &mut open.get(), |ui| ui.label("Text"));
        };
        t.settle(&mut ui);
        if how == 2 {
            more.set(true);
            t.settle(&mut ui);
        }
        open.set(true);
        t.settle(&mut ui);
        (wish.set(how < 2), more.set(false));
        t.settle(&mut ui);
        // Long enough for the tooltip of the close button.
        t.run(1.0, &mut ui);
        t.settle(&mut ui);
        assert!(!t.animating, "{how} {still}");
        if how != 1 {
            assert_eq!(t.ui.focused(), t.id_of("Close"), "{how} {still}");
            t.key(Modifiers::NONE, Key::Enter, &mut ui);
            assert_eq!(hits.get(), 0, "{how} {still}");
        }
    }
}

#[test]
fn a_click_beside_an_alert_leaves_the_focus_in_it() {
    for (still, kind) in (0..6).map(|i| (i % 2 == 1, i / 2)) {
        let mut t = harness(still);
        let mut ui = |ui: &mut Ui| match kind {
            0 => _ = Alert::new("Sure?").buttons(["No", "Yes"]).show(ui, &mut true),
            1 => _ = Dialog::new("Sure?").dismissable(false).show(ui, &mut true, |ui| (ui.button("No"), ui.button("Yes"))),
            _ => _ = Sheet::new(Edge::Right).title("Sure?").dismissable(false).show(ui, &mut true, |ui| (ui.button("No"), ui.button("Yes"))),
        };
        t.settle(&mut ui);
        t.key(Modifiers::NONE, Key::Tab, &mut ui);
        let had = t.ui.focused();
        assert!(had.is_some());
        t.click_at(vec2(5.0, 5.0), &mut ui);
        assert_eq!(t.ui.focused(), had, "{kind} {still}");
    }
}

#[test]
fn a_dialog_that_closes_takes_the_one_inside_with_it() {
    for still in [false, true] {
        let mut t = harness(still);
        let (a, b) = (Cell::new(false), Cell::new(false));
        let mut ui = |ui: &mut Ui| {
            let mut x = a.get() | ui.button("Start").clicked();
            Dialog::new("One").show(ui, &mut x, |ui| {
                let mut y = b.get() | ui.button("More").clicked();
                Dialog::new("Two").show(ui, &mut y, |ui| ui.button("Inside"));
                b.set(y);
            });
            a.set(x);
        };
        t.settle(&mut ui);
        t.click("Start", &mut ui);
        t.click("More", &mut ui);
        assert_eq!(t.ui.focused(), t.id_of("Inside"));
        a.set(false);
        t.settle(&mut ui);
        assert_eq!((t.get("Inside").is_none(), t.ui.focused()), (true, t.id_of("Start")), "{still}");
        assert!(!t.ui.is_modal_open());
    }
}

/// What was opened in a surface does not stay behind and then vanish from one frame to the next.
#[test]
fn a_sheet_leaves_together_with_what_it_was_opened_in() {
    for (around, modeless) in [("dialog", false), ("dialog", true), ("sheet", false), ("sheet", true)] {
        let mut t = harness(false);
        let open = Cell::new(true);
        let mut ui = |ui: &mut Ui| {
            let mut o = open.get();
            let inside = |ui: &mut Ui| {
                let s = Sheet::new(Edge::Right).title("Two");
                let s = if modeless { s.modeless() } else { s };
                s.show(ui, &mut true, |ui| ui.button("Inside"));
            };
            match around {
                "dialog" => _ = Dialog::new("One").show(ui, &mut o, inside),
                _ => _ = Sheet::new(Edge::Bottom).title("One").modeless().show(ui, &mut o, inside),
            }
        };
        t.settle(&mut ui);
        let rest = t.find("Inside").x;
        open.set(false);
        let mut last = rest;
        while t.get("Inside").is_some() {
            last = t.find("Inside").x;
            t.step(FRAME, &mut ui);
        }
        assert!(last > rest + 200.0, "{around} {modeless}: {rest} {last}");
    }
}

/// When the lower one of two goes, the page gets lighter and not darker first.
#[test]
fn the_backdrop_does_not_flicker_when_the_lower_dialog_closes() {
    for still in [false, true] {
        let mut t = harness(still);
        let (a, b) = (Cell::new(true), Cell::new(true));
        let mut ui = |ui: &mut Ui| {
            Dialog::new("One").show(ui, &mut a.get(), |ui| ui.label("Text"));
            Dialog::new("Two").show(ui, &mut b.get(), |ui| ui.label("Text"));
        };
        t.settle(&mut ui);
        a.set(false);
        let mut light = Vec::new();
        for _ in 0..12 {
            let shot = t.snapshot();
            let corner = shot.pixels().chunks(4 * 700).take(20).flat_map(|row| &row[..80]).map(|v| *v as f32).sum::<f32>();
            light.push(corner / 1600.0);
            t.step(FRAME, &mut ui);
        }
        assert!(light.windows(2).all(|w| w[1] > w[0] - 1.0), "{still}: {light:?}");
        assert!(light[11] > light[0] + 1.0, "{still}: {light:?}");
    }
}

/// An item of a menu often leads to a dialog, and a dialog may come while a menu is open.
#[test]
fn dialogs_and_menus_hand_over_the_focus() {
    for (still, by_item, first) in (0..8).map(|i| (i % 2 == 1, i / 2 % 2 == 1, i / 4 == 1)) {
        let mut t = harness(still);
        let (open, hits) = (Cell::new(false), Cell::new(0));
        let mut ui = |ui: &mut Ui| {
            let dialog = |ui: &mut Ui| {
                let mut o = open.get();
                Dialog::new("Sure?").show(ui, &mut o, |ui| ui.button("Inside"));
                open.set(o);
            };
            if first {
                dialog(ui);
            }
            ui.menu_button("Menu", |m| {
                hits.set(hits.get() + 1);
                if m.item("Delete").clicked() {
                    open.set(true);
                }
            });
            if !first {
                dialog(ui);
            }
        };
        t.settle(&mut ui);
        t.click("Menu", &mut ui);
        if by_item {
            t.click("Delete", &mut ui);
        } else {
            open.set(true);
            t.settle(&mut ui);
        }
        // The menu is part of the page: a dialog that is shown later in the code covers it.
        let menu = |t: &Harness| t.semantics().iter().any(|s| s.label == "Delete");
        assert_eq!(menu(&t), !by_item);
        if menu(&t) && first {
            key(&mut t, Key::Escape, &mut ui);
            assert!(!menu(&t));
        }
        assert_eq!((open.get(), t.ui.focused()), (true, t.id_of("Inside")), "{still} {by_item} {first}");
        key(&mut t, Key::Escape, &mut ui);
        if menu(&t) {
            assert!(!open.get());
            key(&mut t, Key::Escape, &mut ui);
        }
        assert_eq!((open.get(), t.ui.focused()), (false, t.id_of("Menu")), "{still} {by_item} {first}");
    }
}

#[test]
fn a_dialog_opened_from_a_popover_gives_the_focus_back() {
    for (still, stays, first) in (0..8).map(|i| (i % 2 == 1, i / 2 % 2 == 1, i / 4 == 1)) {
        let mut t = harness(still);
        let (more, ask) = (Cell::new(false), Cell::new(false));
        let mut ui = |ui: &mut Ui| {
            let question = |ui: &mut Ui| {
                let mut a = ask.get();
                Alert::new("Sure?").buttons(["No", "Yes"]).show(ui, &mut a);
                ask.set(a);
            };
            if first {
                question(ui);
            }
            let b = ui.button("More");
            let mut m = more.get() | b.clicked();
            Popover::new(&b).show(ui, &mut m, |ui| {
                if ui.button("Delete").clicked() {
                    ask.set(true);
                }
            });
            more.set(m && (stays || !ask.get()));
            if !first {
                question(ui);
            }
        };
        t.settle(&mut ui);
        t.click("More", &mut ui);
        t.click("Delete", &mut ui);
        assert_eq!((ask.get(), t.ui.focused()), (true, t.id_of("Yes")), "{still} {stays} {first}");
        key(&mut t, Key::Escape, &mut ui);
        let back = if stays { "Delete" } else { "More" };
        assert_eq!((ask.get(), more.get(), t.ui.focused()), (false, stays, t.id_of(back)), "{still} {stays} {first}");
    }
}

// --- In any order ------------------------------------------------------------------

/// The same numbers in every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % n
    }
    fn one_of(&mut self, from: &[usize]) -> Option<usize> {
        (!from.is_empty()).then(|| from[self.below(from.len())])
    }
}

const PALETTE: usize = 0;
const BESIDE: usize = 1;
const ALERT: usize = 2;
const EDITOR: usize = 3;
const COUNT: usize = 8;

fn surface(i: usize) -> Id {
    Id::new(("surface", i))
}

/// A page with a surface of every kind.
#[derive(Default)]
struct Many {
    open: [Cell<bool>; COUNT],
    /// What the buttons in the surfaces open.
    next: Cell<usize>,
    /// The editor asks before it closes.
    dirty: Cell<bool>,
    asking: Cell<bool>,
    /// Clicks that reached the page.
    page: Cell<usize>,
    order: Vec<usize>,
}

impl Many {
    fn show(&self, ui: &mut Ui) {
        for name in ["Page one", "Page two"] {
            self.page.set(self.page.get() + ui.button(name).clicked() as usize);
        }
        for &i in &self.order {
            let mut open = self.open[i].get();
            let inside = |ui: &mut Ui| {
                if i == EDITOR {
                    TextField::new().label("Name").show(ui, &mut String::new());
                }
                if ui.button(format!("More {i}")).clicked() {
                    self.open[self.next.get()].set(true);
                }
                if ui.button(format!("Next {i}")).clicked() {
                    self.open[self.next.get()].set(true);
                    self.open[i].set(false);
                }
            };
            let title = format!("Surface {i}");
            let was = open;
            match i {
                PALETTE => {
                    if CommandPalette::new(&[Command::new("next", "Next")]).id(surface(i)).show(ui, &mut open).is_some() {
                        self.open[self.next.get()].set(true);
                    }
                }
                ALERT => {
                    if let Some(answer) = Alert::new(title).buttons(["No", "Yes"]).id(surface(i)).show(ui, &mut open)
                        && self.asking.take()
                        && answer == 1
                    {
                        self.open[EDITOR].set(false);
                    }
                }
                BESIDE => _ = Sheet::new(Edge::Right).title(title).size(200.0).modeless().id(surface(i)).show(ui, &mut open, inside),
                EDITOR | 4 => _ = Dialog::new(title).id(surface(i)).show(ui, &mut open, inside),
                5 => _ = Dialog::new(title).close_button(false).width(300.0).id(surface(i)).show(ui, &mut open, inside),
                6 => _ = Sheet::new(Edge::Bottom).title(title).id(surface(i)).show(ui, &mut open, inside),
                _ => _ = Sheet::new(Edge::Left).title(title).id(surface(i)).show(ui, &mut open, inside),
            }
            if was && !open {
                self.open[i].set(false);
                if i == EDITOR && self.dirty.get() && !self.open[ALERT].get() {
                    (self.open[i].set(true), self.open[ALERT].set(true), self.asking.set(true));
                }
            }
        }
    }
}

/// What should be open: modal surfaces from the lowest to the highest.
fn topmost(stack: &[usize], open: &[bool; COUNT]) -> Option<usize> {
    if open[PALETTE] { Some(PALETTE) } else { stack.last().copied().or(open[BESIDE].then_some(BESIDE)) }
}

fn in_any_order(still: bool, seed: u64) {
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15 ^ (seed + 1).wrapping_mul(0xD1B5_4A32_D192_ED03));
    let mut order: Vec<usize> = (0..COUNT).collect();
    (1..COUNT).rev().for_each(|i| order.swap(i, dice.below(i + 1)));
    let app = Many { order, ..Default::default() };
    let mut ui = |ui: &mut Ui| app.show(ui);
    let mut t = Harness::new(900.0, 500.0);
    t.ui.set_reduced_motion(still);
    t.settle(&mut ui);
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    // What we expect: the modal surfaces but for the palette, lowest first, and what is open.
    let (mut stack, mut open) = (Vec::<usize>::new(), [false; COUNT]);
    let mut log: Vec<String> = Vec::new();
    let raise = |stack: &mut Vec<usize>, open: &mut [bool; COUNT], i: usize| {
        open[i] = true;
        if i != PALETTE && i != BESIDE {
            stack.push(i);
        }
    };
    let drop = |stack: &mut Vec<usize>, open: &mut [bool; COUNT], i: usize| {
        open[i] = false;
        stack.retain(|s| *s != i);
    };
    for step in 0..24 {
        // Everything is closed one by one in the end.
        let ending = step >= 14;
        let closed: Vec<usize> = (0..COUNT).filter(|i| !open[*i]).collect();
        let shown: Vec<usize> = (0..COUNT).filter(|i| open[*i]).collect();
        let top = topmost(&stack, &open);
        // Escape comes after everything else, so that it is tried in every state.
        let what = if ending || step % 2 == 1 { 9 } else { dice.below(9) };
        match (what, top) {
            (0..=2, _) => {
                if let Some(i) = dice.one_of(&closed) {
                    log.push(format!("open {i}"));
                    app.open[i].set(true);
                    raise(&mut stack, &mut open, i);
                }
            }
            // Two at once, in the order of the code.
            (3, _) => {
                let mut two = [dice.one_of(&closed), dice.one_of(&closed)].map(|i| i.unwrap_or(PALETTE));
                two.sort_by_key(|i| app.order.iter().position(|o| o == i));
                log.push(format!("open {two:?}"));
                for i in two.into_iter().filter(|i| !app.open[*i].replace(true)) {
                    raise(&mut stack, &mut open, i);
                }
            }
            // The app closes something, wherever it lies.
            (4, _) => {
                for _ in 0..1 + dice.below(2) {
                    if let Some(i) = dice.one_of(&shown) {
                        log.push(format!("close {i}"));
                        app.open[i].set(false);
                        app.asking.set(app.asking.get() && i != ALERT);
                        drop(&mut stack, &mut open, i);
                    }
                }
            }
            // A button inside opens another one, and may close its own surface.
            (5 | 6, Some(i)) if !closed.is_empty() && i != ALERT => {
                let next = dice.one_of(&closed).unwrap();
                app.next.set(next);
                log.push(format!("{what} in {i} opens {next}"));
                if i == PALETTE {
                    t.key(Modifiers::NONE, Key::Enter, &mut ui);
                } else {
                    t.click(&format!("{} {i}", if what == 5 { "More" } else { "Next" }), &mut ui);
                }
                if what == 6 || i == PALETTE {
                    drop(&mut stack, &mut open, i);
                }
                raise(&mut stack, &mut open, next);
            }
            // A click beside it.
            (7, Some(i)) if i != BESIDE => {
                log.push(format!("beside {i}"));
                app.dirty.set(false);
                t.click_at(vec2(450.0, 3.0), &mut ui);
                if i != ALERT {
                    drop(&mut stack, &mut open, i);
                }
            }
            (8, _) => {
                log.push("tab".into());
                t.key(Modifiers::NONE, Key::Tab, &mut ui);
            }
            (_, Some(i)) => {
                app.dirty.set(!ending && dice.below(2) == 0);
                log.push(format!("escape {i}, dirty {}", app.dirty.get()));
                t.key(Modifiers::NONE, Key::Escape, &mut ui);
                if i == EDITOR && app.dirty.get() && !open[ALERT] {
                    raise(&mut stack, &mut open, ALERT);
                } else {
                    drop(&mut stack, &mut open, i);
                }
            }
            _ => {}
        }
        // Not everybody waits until it has settled.
        if !ending && dice.below(4) == 0 {
            t.run(FRAME * (3 + dice.below(9)) as f32, &mut ui);
            log.push("(at once)".into());
            continue;
        }
        t.settle(&mut ui);
        let about = || format!("still {still}, seed {seed}, order {:?}, step {step}: {log:#?}, expected {stack:?} {open:?}", app.order);
        assert!(!t.animating, "it moves on: {}", about());
        assert_eq!(app.open.each_ref().map(Cell::get), open, "{}", about());
        let top = topmost(&stack, &open);
        let within = top.filter(|i| *i != BESIDE).map_or(Id::ROOT, surface);
        let reach = t.ui.focusable_in(within);
        assert!(t.ui.focused().is_some_and(|f| reach.contains(&f)), "the focus is not in {top:?} but at {:?}: {}", t.ui.focused(), about());
        assert_eq!(app.page.get(), 0, "{}", about());
    }
    assert_eq!(open, [false; COUNT]);
}

#[test]
fn surfaces_in_any_order_keep_the_focus_and_close_from_the_top() {
    (0..12).for_each(|seed| in_any_order(false, seed));
}

#[test]
fn surfaces_in_any_order_work_without_motion_too() {
    (0..12).for_each(|seed| in_any_order(true, seed));
}

/// The app does not say that a dialog was closed, it only does not show it any more.
#[test]
fn a_dialog_that_is_not_shown_any_more_gives_the_focus_back() {
    for palette in [false, true] {
        let open = std::cell::Cell::new(false);
        let mut ui = |ui: &mut Ui| {
            ui.button("First");
            if ui.button("Open").clicked() {
                open.set(true);
            }
            if open.get() && palette {
                let mut o = true;
                CommandPalette::new(&[Command::new("a", "Close it")]).show(ui, &mut o).is_some().then(|| open.set(false));
            } else if open.get() {
                Dialog::new("Question").show(ui, &mut true, |ui| {
                    if ui.button("Close it").clicked() {
                        open.set(false);
                    }
                });
            }
        };
        let mut t = Harness::new(700.0, 500.0);
        t.settle(&mut ui);
        t.click("Open", &mut ui);
        t.settle(&mut ui);
        for _ in 0..2 {
            assert!(open.get() && t.get("Close it").is_some());
            t.key(Modifiers::NONE, Key::Enter, &mut ui);
            t.settle(&mut ui);
            assert!(!open.get(), "palette {palette}");
            let back = t.ui.focused().and_then(|f| t.ui.rect_of(f));
            assert_eq!(back, Some(t.find("Open")), "palette {palette}");
            t.key(Modifiers::NONE, Key::Enter, &mut ui);
            t.settle(&mut ui);
        }
    }
}

/// In a very low window the content needs the room more than the margins do.
#[test]
fn a_dialog_in_a_low_window_shows_the_field_with_the_focus() {
    for (w, h) in [(400.0, 200.0), (300.0, 200.0), (480.0, 320.0)] {
        let (id, mut text) = (Id::new("name"), String::new());
        let mut ui = |ui: &mut Ui| {
            Dialog::new("Booking").subtitle("Everything in one place").show(ui, &mut true, |ui| {
                for i in 0..4 {
                    ui.label(format!("Line {i}"));
                }
                TextField::new().label("Name").id(id).show(ui, &mut text);
                ui.dialog_footer(|ui| _ = ui.primary_button("Book"));
            });
        };
        let mut t = Harness::new(w, h);
        t.settle(&mut ui);
        let (all, seen) = (t.ui.rect_of(id).unwrap(), t.ui.visible_rect(id).unwrap());
        assert!(t.ui.focused() == Some(id) && seen.h > all.h * 0.8, "{w} x {h}: {seen:?} of {all:?}");
    }
}

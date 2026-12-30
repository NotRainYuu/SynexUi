//! Several parts of the library at work together.
use std::cell::{Cell, RefCell};
use synex_ui::id::Id;
use synex_ui::input::{Event, PointerButton, TouchPhase};
use synex_ui::prelude::*;
use synex_ui::testing::Harness;

const FRAME: f32 = 1.0 / 60.0;

fn cells(ui: &mut Ui, n: usize) {
    ui.add(Node::new(Id::new("grid"), Style::grid_fit(100.0).gap(10.0)), |ui| {
        for i in 0..n {
            ui.leaf(Node::new(Id::new(("cell", i)), Style::column().height(30.0)));
        }
    });
}

#[test]
fn a_fitting_grid_in_an_overlay_keeps_its_smallest_column() {
    let mut t = Harness::new(800.0, 600.0);
    let mut plain = |ui: &mut Ui| {
        ui.add(Node::new(Id::new("box"), Style::column().width(330.0)), |ui| cells(ui, 8));
    };
    t.settle(&mut plain);
    let main = t.ui.rect_of(Id::new(("cell", 0usize))).unwrap();
    let mut t = Harness::new(800.0, 600.0);
    let mut over = |ui: &mut Ui| {
        let n = Node::new(Id::new("box"), Style::column().width(330.0)).overlay(Placement::At(vec2(20.0, 20.0)));
        ui.add(n, |ui| cells(ui, 8));
    };
    t.settle(&mut over);
    let float = t.ui.rect_of(Id::new(("cell", 0usize))).unwrap();
    assert!((main.w - float.w).abs() < 1.0, "main {main:?} overlay {float:?}");
}

/// The same in the library's own dialog, with a card that is two columns wide.
#[test]
fn a_fitting_grid_in_a_dialog_wraps() {
    let mut t = Harness::new(900.0, 700.0);
    let mut open = true;
    let mut ui = |ui: &mut Ui| {
        Dialog::new("Pick one").width(420.0).show(ui, &mut open, |ui| {
            grid_fit(110.0).gap(10.0).show(ui, |ui| {
                for i in 0..8 {
                    ui.push_id(i, |ui| ui.button(format!("Colour {i}")));
                }
            });
        });
    };
    t.settle(&mut ui);
    let at: Vec<_> = (0..8).map(|i| t.find(&format!("Colour {i}"))).collect();
    assert!(at.iter().all(|r| r.w >= 100.0), "{:?}", at.iter().map(|r| r.w).collect::<Vec<_>>());
}

/// A grid in a cell of another one: its room is only known after the outer one was adapted.
#[test]
fn a_fitting_grid_in_another_one_uses_the_final_width() {
    let mut t = Harness::new(500.0, 700.0);
    let mut ui = |ui: &mut Ui| {
        ui.add(Node::new(Id::new("outer"), Style::grid_fit(300.0).gap(10.0)), |ui| {
            ui.leaf(Node::new(Id::new("wide"), Style::column().height(20.0).col_span(2)));
            ui.add(Node::new(Id::new("cell"), Style::column()), |ui| {
                ui.add(Node::new(Id::new("inner"), Style::grid_fit(280.0).gap(10.0)), |ui| {
                    for i in 0..4usize {
                        ui.leaf(Node::new(Id::new(("in", i)), Style::column().height(30.0)));
                    }
                });
            });
        });
    };
    t.settle(&mut ui);
    let w = |t: &Harness, id: Id| t.ui.rect_of(id).unwrap().w;
    assert!(w(&t, Id::new(("in", 0usize))) >= 280.0, "inner grid {} wide, its cards {}", w(&t, Id::new("inner")), w(&t, Id::new(("in", 0usize))));
}

/// Press a key and let everything settle.
fn key(t: &mut Harness, mods: Modifiers, key: Key, ui: &mut dyn FnMut(&mut Ui)) {
    t.key(mods, key, ui);
    t.settle(ui);
}

fn swipe(t: &mut Harness, from: Vec2, by: Vec2, steps: usize, ui: &mut dyn FnMut(&mut Ui)) {
    t.event(Event::Touch { phase: TouchPhase::Started, at: from });
    t.step(FRAME, ui);
    for i in 1..=steps {
        t.event(Event::Touch { phase: TouchPhase::Moved, at: from + by * (i as f32 / steps as f32) });
        t.step(FRAME, ui);
    }
    t.event(Event::Touch { phase: TouchPhase::Ended, at: from + by });
    t.step(FRAME, ui);
    t.settle(ui);
}

/// The wheel scrolls a list that is switched off. A finger has to do that as well.
#[test]
fn a_finger_scrolls_a_disabled_list_like_the_wheel() {
    for on in [true, false] {
        for touch in [false, true] {
            let mut t = Harness::new(400.0, 300.0);
            let list = Id::new("list");
            let mut ui = |ui: &mut Ui| _ = VirtualList::new(200).id(list).row_height(30.0).enabled(on).show(ui, &mut (), |ui, i| ui.label(format!("row {i}")));
            t.settle(&mut ui);
            if touch {
                swipe(&mut t, vec2(200.0, 200.0), vec2(0.0, -120.0), 12, &mut ui);
            } else {
                t.move_to(vec2(200.0, 200.0));
                t.step(FRAME, &mut ui);
                t.event(Event::Wheel(vec2(0.0, -120.0)));
                t.settle(&mut ui);
            }
            let y = t.ui.scroll_offset(list).y;
            assert!(y > 100.0, "enabled {on}, finger {touch}: {y}");
        }
    }
}

/// A page is scrolled with the finger, beginning on a button in a carousel.
#[test]
fn a_finger_scrolls_the_page_from_a_button_in_a_carousel() {
    let mut out = Vec::new();
    for (what, steps) in [("button in carousel", 60), ("button in carousel", 12), ("carousel", 12)] {
        let mut t = Harness::new(400.0, 300.0);
        let page = Id::new("page");
        let mut at = 0;
        let mut ui = |ui: &mut Ui| {
            ScrollArea::vertical().id(page).show(ui, |ui| {
                Carousel::new(4).card_height(150.0).show(ui, &mut at, |ui, i| _ = ui.button(format!("b{i}")));
                for i in 0..40 {
                    ui.label(format!("line {i}"));
                }
            });
        };
        t.settle(&mut ui);
        let from = if what == "carousel" { vec2(200.0, 120.0) } else { t.find("b0").center() };
        swipe(&mut t, from, vec2(0.0, -120.0), steps, &mut ui);
        out.push((what, steps, t.ui.scroll_offset(page).y));
    }
    assert!(out.iter().all(|o| o.2 > 60.0), "{out:?}");
}

/// Sideways the finger moves the cards, also when it wanders up or down afterwards.
#[test]
fn a_finger_turns_the_cards_of_a_carousel_sideways() {
    let mut t = Harness::new(400.0, 300.0);
    let (page, at) = (Id::new("page"), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().id(page).show(ui, |ui| {
            let mut a = at.get();
            Carousel::new(4).card_height(150.0).show(ui, &mut a, |ui, i| _ = ui.button(format!("b{i}")));
            at.set(a);
            (0..40).for_each(|i| ui.label(format!("line {i}")));
        });
    };
    t.settle(&mut ui);
    let from = vec2(300.0, 120.0);
    t.event(Event::Touch { phase: TouchPhase::Started, at: from });
    t.step(FRAME, &mut ui);
    for i in 1..=12 {
        t.event(Event::Touch { phase: TouchPhase::Moved, at: from + vec2(-18.0 * i as f32, 0.0) });
        t.step(FRAME, &mut ui);
    }
    t.event(Event::Touch { phase: TouchPhase::Moved, at: from + vec2(-216.0, 170.0) });
    t.step(FRAME, &mut ui);
    t.event(Event::Touch { phase: TouchPhase::Ended, at: from + vec2(-216.0, 170.0) });
    t.settle(&mut ui);
    assert_eq!((at.get(), t.ui.scroll_offset(page).y), (1, 0.0));
}

/// A form can be scrolled from its fields. A tap still goes into them.
#[test]
fn a_finger_scrolls_a_form_from_a_text_field() {
    let mut t = Harness::new(400.0, 300.0);
    let (page, mut text) = (Id::new("page"), "Some words".to_string());
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().id(page).show(ui, |ui| {
            (0..6).for_each(|i| ui.label(format!("line {i}")));
            TextField::new().label("Name").show(ui, &mut text);
            (0..40).for_each(|i| ui.label(format!("more {i}")));
        });
    };
    t.settle(&mut ui);
    let at = t.find("Name").center();
    swipe(&mut t, at, vec2(4.0, -120.0), 30, &mut ui);
    assert!(t.ui.scroll_offset(page).y > 60.0);
    let at = t.find("Name").center();
    if at.y > 0.0 {
        swipe(&mut t, at, vec2(0.0, 1.0), 1, &mut ui);
        assert_eq!(t.ui.focused(), t.id_of("Name"));
    }
}

/// Keys for a scroll area that is gone in the next frame must not wait for it.
#[test]
fn a_scroll_key_does_not_wait_for_ever() {
    let mut t = Harness::new(400.0, 300.0);
    let (page, shown) = (Id::new("page"), Cell::new(true));
    let mut ui = |ui: &mut Ui| {
        if shown.get() {
            ScrollArea::vertical().id(page).show(ui, |ui| (0..40).for_each(|i| ui.label(format!("line {i}"))));
        }
    };
    t.settle(&mut ui);
    t.event(Event::Key { key: Key::End, pressed: true, repeat: false });
    t.step(FRAME, &mut ui);
    shown.set(false);
    t.run(3.0, &mut ui);
    shown.set(true);
    t.settle(&mut ui);
    let y = t.ui.scroll_offset(page).y;
    assert!(y < 1.0, "{y}");
}

/// `ui.focus` works for a widget that is shown from the next frame on, also in a dialog, and
/// closing the dialog brings the focus back to the button.
#[test]
fn focus_asked_for_while_a_dialog_opens() {
    let mut t = Harness::new(600.0, 500.0);
    let (first, second) = (Id::new("first"), Id::new("second"));
    let (mut a, mut b, mut open) = (String::new(), String::new(), false);
    let mut ui = |ui: &mut Ui| {
        if ui.button("Rename").clicked() {
            open = true;
            ui.focus(second);
        }
        Dialog::new("Rename").show(ui, &mut open, |ui| {
            TextField::new().label("First").id(first).show(ui, &mut a);
            TextField::new().label("Second").id(second).show(ui, &mut b);
        });
    };
    t.settle(&mut ui);
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    assert_eq!(t.ui.focused(), t.id_of("Rename"));
    let button = t.ui.focused();
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    t.settle(&mut ui);
    let got = t.ui.focused();
    t.key(Modifiers::NONE, Key::Escape, &mut ui);
    t.settle(&mut ui);
    let back = t.ui.focused();
    assert_eq!((got == Some(second), back == button), (true, true), "(focus where it was asked for, back at the button)");
}

/// Many cards that are loading, and a dialog on top of them.
#[test]
fn a_dialog_covers_a_page_full_of_loading_cards() {
    let mut words = Vec::new();
    for cards in [2, 12, 30] {
        let mut t = Harness::new(900.0, 700.0);
        t.ui.set_reduced_motion(true);
        let mut open = true;
        let label = Cell::new("Loading");
        let mut ui = |ui: &mut Ui| {
            grid_fit(130.0).gap(8.0).show(ui, |ui| {
                for i in 0..cards {
                    ui.push_id(i, |ui| {
                        LoadingOverlay::new(true).label(label.get()).progress(0.5).show(ui, |ui| ui.panel(|ui| ui.leaf(Node::new(Id::new(("body", i)), Style::column().height(70.0)))));
                    });
                }
            });
            Dialog::new("Question").width(700.0).show(ui, &mut open, |ui| ui.leaf(Node::new(Id::new("room"), Style::column().height(420.0))));
        };
        t.settle(&mut ui);
        let r = t.ui.rect_of(Id::new("room")).unwrap();
        let a = t.snapshot();
        label.set("Waiting");
        t.settle(&mut ui);
        let b = t.snapshot();
        let mut most = 0;
        for y in (r.y as u32 + 4)..(r.bottom() as u32 - 4) {
            for x in (r.x as u32 + 4)..(r.right() as u32 - 4) {
                let i = ((y * a.width() + x) * 4) as usize;
                most = most.max((0..3).map(|k| a.pixels()[i + k].abs_diff(b.pixels()[i + k])).max().unwrap());
            }
        }
        words.push((cards, most));
    }
    assert!(words.iter().all(|w| w.1 < 60), "{words:?}");
}

/// Changing the font of the interface reaches a field that is on show.
#[test]
fn a_new_font_reaches_text_fields() {
    let mut t = Harness::new(400.0, 300.0);
    let mut text = "WWWWiiiiWWWW".to_string();
    let mut ui = |ui: &mut Ui| _ = TextField::new().label("Name").show(ui, &mut text);
    t.settle(&mut ui);
    t.click("Name", &mut ui);
    t.key(Modifiers::NONE, Key::End, &mut ui);
    let before = t.ime.unwrap().x;
    if !t.ui.text_system().set_ui_family("Consolas") {
        return;
    }
    t.settle(&mut ui);
    let after = t.ime.unwrap().x;
    assert!((before - after).abs() > 3.0);
}

/// Going away from a page and back keeps the place in a long text.
#[test]
fn a_text_area_keeps_its_place() {
    for (what, line, lines) in [("short lines", "one two three", 400), ("long lines", &*"The quick brown fox jumps over the lazy dog. ".repeat(6), 60)] {
        for away in [1.0, 25.0] {
            let mut t = Harness::new(400.0, 300.0);
            let (mut text, shown, id) = (vec![line; lines].join("\n"), Cell::new(true), Id::new("text"));
            let mut ui = |ui: &mut Ui| {
                if shown.get() {
                    _ = TextArea::new().id(id).show(ui, &mut text);
                } else {
                    ui.label("elsewhere");
                }
            };
            t.settle(&mut ui);
            t.move_to(vec2(150.0, 40.0));
            for _ in 0..40 {
                t.event(Event::Wheel(vec2(0.0, -300.0)));
                t.step(FRAME, &mut ui);
            }
            t.settle(&mut ui);
            let area = id.with("area");
            let before = t.ui.scroll_offset(area).y;
            shown.set(false);
            t.run(away, &mut ui);
            shown.set(true);
            t.settle(&mut ui);
            let after = t.ui.scroll_offset(area).y;
            assert!(before > 100.0 && (before - after).abs() < 1.0, "{what}, away {away} s: {before} -> {after}");
        }
    }
}

/// Everything comes to rest after a swipe.
#[test]
fn rest_after_a_swipe() {
    let mut t = Harness::new(400.0, 300.0);
    let log = RefCell::new(0);
    let mut ui = |ui: &mut Ui| {
        *log.borrow_mut() += 1;
        ui.scroll(|ui| (0..60).for_each(|i| ui.label(format!("line {i}"))));
    };
    t.settle(&mut ui);
    swipe(&mut t, vec2(200.0, 200.0), vec2(30.0, -120.0), 6, &mut ui);
    t.run(3.0, &mut ui);
    assert!(!t.animating);
}

/// The same dialog without anybody asking for the focus, to compare.
#[test]
fn closing_a_dialog_gives_the_focus_back() {
    let mut t = Harness::new(600.0, 500.0);
    let (mut a, mut open) = (String::new(), false);
    let mut ui = |ui: &mut Ui| {
        open |= ui.button("Rename").clicked();
        Dialog::new("Rename").show(ui, &mut open, |ui| _ = TextField::new().label("First").show(ui, &mut a));
    };
    t.settle(&mut ui);
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    let button = t.ui.focused();
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    t.settle(&mut ui);
    assert!(t.ui.focused().is_some() && t.ui.focused() != button);
    t.key(Modifiers::NONE, Key::Escape, &mut ui);
    t.settle(&mut ui);
    assert_eq!(t.ui.focused(), button);
}

/// A sheet beside the page, and something open on the page: Escape closes what was opened last.
#[test]
fn escape_closes_a_popover_beside_a_sheet() {
    let mut t = Harness::new(900.0, 600.0);
    let open = RefCell::new((true, false));
    let mut ui = |ui: &mut Ui| {
        let mut o = open.borrow_mut();
        let b = ui.button("More");
        o.1 |= b.clicked();
        Popover::new(&b).show(ui, &mut o.1, |ui| ui.button("Inside"));
        Sheet::new(Edge::Right).modeless().title("Details").size(260.0).show(ui, &mut o.0, |ui| ui.label("text"));
    };
    t.settle(&mut ui);
    t.click("More", &mut ui);
    assert_eq!(*open.borrow(), (true, true));
    t.key(Modifiers::NONE, Key::Escape, &mut ui);
    t.settle(&mut ui);
    assert_eq!(*open.borrow(), (true, false), "(sheet, popover)");
}

/// Escape gives up a drag on the page. The sheet beside it stays.
#[test]
fn escape_gives_up_a_drag_beside_a_sheet() {
    let mut t = Harness::new(900.0, 600.0);
    let open = Cell::new(true);
    let mut ui = |ui: &mut Ui| {
        ui.add(Node::new(Id::new("left"), Style::column().width(300.0)), |ui| {
            _ = List::new().reorderable().show(ui, &mut (), &["One", "Two", "Three"], |s| *s, |ui, s, _| ListRow::new(*s).show(ui));
        });
        let mut o = open.get();
        Sheet::new(Edge::Right).modeless().title("Details").size(260.0).show(ui, &mut o, |ui| ui.label("text"));
        open.set(o);
    };
    t.settle(&mut ui);
    let at = t.find("One").center();
    t.move_to(at);
    t.step(FRAME, &mut ui);
    t.press();
    t.step(FRAME, &mut ui);
    for i in 1..8 {
        t.move_to(at + vec2(0.0, 6.0 * i as f32));
        t.step(FRAME, &mut ui);
    }
    t.key(Modifiers::NONE, Key::Escape, &mut ui);
    assert!(open.get());
}

/// What is typed into has the first claim on Escape, not the sheet beside it, whatever comes
/// first in the code.
#[test]
fn escape_belongs_to_what_is_being_used_beside_a_sheet() {
    let mut out = Vec::new();
    for what in ["palette", "combo box", "drag"] {
        let mut t = Harness::new(900.0, 600.0);
        let (sheet, palette) = (Cell::new(true), Cell::new(what == "palette"));
        let mut value = String::new();
        let mut ui = |ui: &mut Ui| {
            let mut o = sheet.get();
            Sheet::new(Edge::Right).modeless().title("Details").size(260.0).show(ui, &mut o, |ui| ui.label("text"));
            sheet.set(o);
            ui.add(Node::new(Id::new("left"), Style::column().width(300.0)), |ui| match what {
                "palette" => {
                    let mut p = palette.get();
                    _ = CommandPalette::new(&[Command::new("a", "Alpha"), Command::new("b", "Beta")]).show(ui, &mut p);
                    palette.set(p);
                }
                "combo box" => _ = ComboBox::new(&["Apple", "Banana"]).label("Fruit").show(ui, &mut value),
                _ => _ = List::new().reorderable().show(ui, &mut (), &["One", "Two", "Three"], |s| *s, |ui, s, _| ListRow::new(*s).show(ui)),
            });
        };
        t.settle(&mut ui);
        match what {
            "palette" => {}
            "combo box" => {
                t.click("Fruit", &mut ui);
                t.type_text("a", &mut ui);
            }
            _ => {
                let at = t.find("One").center();
                t.move_to(at);
                t.step(FRAME, &mut ui);
                t.press();
                t.step(FRAME, &mut ui);
                for i in 1..8 {
                    t.move_to(at + vec2(0.0, 6.0 * i as f32));
                    t.step(FRAME, &mut ui);
                }
            }
        }
        t.key(Modifiers::NONE, Key::Escape, &mut ui);
        t.settle(&mut ui);
        out.push((what, sheet.get(), palette.get()));
    }
    assert!(out.iter().all(|o| o.1 && !o.2), "{out:?}");
}

// --- Menus for rows --------------------------------------------------------------

const SONGS: [&str; 12] = ["Alder", "Birch", "Cedar", "Dogwood", "Elm", "Fir", "Ginkgo", "Hazel", "Ivy", "Juniper", "Kapok", "Larch"];

/// A list in one of four widgets, with a menu that removes a row.
struct Rows {
    kind: usize,
    songs: RefCell<Vec<&'static str>>,
    selected: RefCell<Option<&'static str>>,
    index: Cell<Option<usize>>,
    removed: RefCell<Vec<&'static str>>,
}

impl Rows {
    fn new(kind: usize) -> Self {
        Rows { kind, songs: RefCell::new(SONGS.to_vec()), selected: RefCell::new(None), index: Cell::new(None), removed: Default::default() }
    }
    fn show(&self, ui: &mut Ui) {
        let mut remove = None;
        let (songs, mut sel) = (self.songs.borrow().clone(), self.selected.borrow_mut());
        let mut menu = |m: &mut MenuUi, i: usize| {
            m.header(format!("About {}", songs[i]));
            if m.item("Remove").clicked() {
                remove = Some(songs[i]);
            }
        };
        ui.add(Node::new(Id::new("box"), Style::column().size(400.0, 500.0).padding(20.0)), |ui| match self.kind {
            0 => {
                let table = Table::new().column(TableColumn::new("Song"));
                table.show(ui, &mut *sel, &songs, |s| *s, |ui, s, _| ui.label(*s)).context_menu(ui, menu);
            }
            1 => _ = List::new().show(ui, &mut *sel, &songs, |s| *s, |ui, s, _| ui.label(*s)).context_menu(ui, menu),
            2 => {
                let mut i = self.index.get();
                VirtualList::new(songs.len()).show(ui, &mut i, |ui, i| ui.label(songs[i])).context_menu(ui, menu);
                self.index.set(i);
            }
            _ => {
                let tree = Tree::new().show(ui, &mut *sel, |t| songs.iter().for_each(|s| t.leaf(TreeItem::new(*s, *s))));
                tree.context_menu(ui, |m, s| menu(m, songs.iter().position(|x| x == s).unwrap_or(0)));
            }
        });
        if let Some(s) = remove {
            self.songs.borrow_mut().retain(|x| *x != s);
            self.removed.borrow_mut().push(s);
        }
    }
    /// Where a song is: the row, or the words in it.
    fn at(&self, t: &Harness, song: &str) -> Vec2 {
        let i = self.songs.borrow().iter().position(|s| *s == song).expect("still there");
        // Rows of a tree are known by their label.
        t.find(&if self.kind == 3 { song.to_string() } else { format!("Row {}", i + 1) }).center()
    }
}

#[test]
fn a_menu_belongs_to_the_row_that_was_clicked() {
    for kind in 0..4 {
        let rows = Rows::new(kind);
        let mut t = Harness::new(500.0, 560.0);
        let mut ui = |ui: &mut Ui| rows.show(ui);
        t.settle(&mut ui);
        t.right_click_at(rows.at(&t, "Cedar"), &mut ui);
        assert!(t.get("About Cedar").is_some(), "{kind}");
        // A right click on another row while it is open moves it there. The menu of the first
        // one covers the rows below it.
        t.right_click_at(rows.at(&t, "Birch"), &mut ui);
        assert!(t.get("About Birch").is_some(), "{kind}");
        t.click("Remove", &mut ui);
        assert_eq!(*rows.removed.borrow(), ["Birch"], "{kind}");
        assert!(t.get("Remove").is_none() && !t.animating, "{kind}");
    }
}

#[test]
fn the_menu_key_opens_at_the_row_of_the_keyboard() {
    for kind in 0..4 {
        for used in [false, true] {
            let rows = Rows::new(kind);
            let mut t = Harness::new(500.0, 560.0);
            let mut ui = |ui: &mut Ui| rows.show(ui);
            t.settle(&mut ui);
            if used {
                // The mouse was used for a menu before.
                t.right_click_at(rows.at(&t, "Cedar"), &mut ui);
                t.click("Remove", &mut ui);
                rows.removed.borrow_mut().clear();
            }
            t.click_at(rows.at(&t, "Elm"), &mut ui);
            key(&mut t, Modifiers::NONE, Key::Down, &mut ui);
            key(&mut t, Modifiers::NONE, Key::ContextMenu, &mut ui);
            assert!(t.get("About Fir").is_some(), "{kind} {used}");
            let (row, item) = (rows.at(&t, "Fir"), t.find("Remove"));
            assert!((item.y - row.y).abs() < 80.0 && item.y > row.y, "{kind} {used}: menu at {item:?}, row at {row:?}");
            key(&mut t, Modifiers::NONE, Key::Down, &mut ui);
            key(&mut t, Modifiers::NONE, Key::Enter, &mut ui);
            assert_eq!(*rows.removed.borrow(), ["Fir"], "{kind} {used}");
            // The keyboard goes on in the list.
            key(&mut t, Modifiers::NONE, Key::Down, &mut ui);
            key(&mut t, Modifiers::SHIFT, Key::F(10), &mut ui);
            assert!(t.get("Remove").is_some(), "{kind} {used}");
        }
    }
}

#[test]
fn a_menu_stays_with_its_row_when_the_items_change() {
    // Rows of a virtual list are only known by their place.
    for kind in [0, 1, 3] {
        let rows = Rows::new(kind);
        let mut t = Harness::new(500.0, 560.0);
        let mut ui = |ui: &mut Ui| rows.show(ui);
        t.settle(&mut ui);
        t.right_click_at(rows.at(&t, "Cedar"), &mut ui);
        rows.songs.borrow_mut().reverse();
        t.settle(&mut ui);
        assert!(t.get("About Cedar").is_some(), "{kind}");
        // Without the row there is nothing left to choose.
        rows.songs.borrow_mut().retain(|s| *s != "Cedar");
        t.settle(&mut ui);
        assert!(t.get("Remove").is_none(), "{kind}");
        t.right_click_at(rows.at(&t, "Dogwood"), &mut ui);
        t.click("Remove", &mut ui);
        assert_eq!(*rows.removed.borrow(), ["Dogwood"], "{kind}");
    }
}

// --- Asking before a dialog closes -------------------------------------------------

#[test]
fn a_question_lies_on_top_of_the_dialog_that_was_dismissed() {
    for outside in [false, true] {
        let mut t = Harness::new(800.0, 600.0);
        let (open, ask, dirty) = (Cell::new(false), Cell::new(false), Cell::new(true));
        let text = RefCell::new("typed".to_string());
        let mut ui = |ui: &mut Ui| {
            if ui.button("Settings").clicked() {
                open.set(true);
            }
            let mut o = open.get();
            Dialog::new("Settings of the app").show(ui, &mut o, |ui| {
                ui.button("Before");
                TextField::new().label("Name").show(ui, &mut text.borrow_mut());
            });
            if open.get() && !o && dirty.get() {
                // Not so fast.
                o = true;
                ask.set(true);
            }
            open.set(o);
            let mut a = ask.get();
            if let Some(1) = Alert::new("Discard changes?").buttons(["Keep", "Discard"]).danger().cancel_button(0).show(ui, &mut a) {
                open.set(false);
            }
            ask.set(a);
        };
        t.settle(&mut ui);
        key(&mut t, Modifiers::NONE, Key::Tab, &mut ui);
        key(&mut t, Modifiers::NONE, Key::Enter, &mut ui);
        assert_eq!(t.ui.focused(), t.id_of("Name"));
        let leave = |t: &mut Harness, ui: &mut dyn FnMut(&mut Ui)| {
            if outside {
                t.click_at(vec2(5.0, 595.0), ui);
            } else {
                key(t, Modifiers::NONE, Key::Escape, ui);
            }
        };
        leave(&mut t, &mut ui);
        assert_eq!((open.get(), ask.get()), (true, true));
        // The first answer: go on where one was.
        t.click("Keep", &mut ui);
        assert_eq!((open.get(), ask.get()), (true, false));
        assert_eq!(t.ui.focused(), t.id_of("Name"));
        leave(&mut t, &mut ui);
        t.click("Discard", &mut ui);
        assert_eq!((open.get(), ask.get()), (false, false));
        assert_eq!(t.ui.focused(), t.id_of("Settings"));
        assert!(!t.animating);
        // An app may also refuse without a question.
        dirty.set(false);
    }
}

#[test]
fn a_dialog_opened_from_another_one_is_on_top_even_if_it_was_open_just_before() {
    let mut t = Harness::new(800.0, 600.0);
    let (first, second) = (Cell::new(true), Cell::new(false));
    let hits = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        let (mut a, mut b) = (first.get(), second.get());
        Dialog::new("First").show(ui, &mut a, |ui| {
            if ui.button("Next").clicked() {
                hits.set(hits.get() + 1);
            }
        });
        Dialog::new("Second").width(700.0).show(ui, &mut b, |ui| ui.label("Text"));
        first.set(a);
        second.set(b);
    };
    t.settle(&mut ui);
    first.set(false);
    second.set(true);
    t.run(0.08, &mut ui);
    first.set(true);
    t.settle(&mut ui);
    t.click("Next", &mut ui);
    assert_eq!(hits.get(), 1);
}

/// Twelve rows with a menu that removes one.
fn rows(ui: &mut Ui, items: &RefCell<Vec<u32>>, sel: &mut Option<u32>, on: bool) {
    let (now, mut remove) = (items.borrow().clone(), None);
    let out = List::new().enabled(on).show(ui, sel, &now, |s| *s, |ui, s, _| ListRow::new(format!("n{s}")).show(ui));
    out.context_menu(ui, |m, i| {
        m.header(format!("About {}", now[i]));
        if m.item("Remove").clicked() {
            remove = Some(i);
        }
    });
    if let Some(i) = remove {
        items.borrow_mut().remove(i);
    }
}
fn tree(ui: &mut Ui, items: &RefCell<Vec<u32>>, sel: &mut Option<u32>, on: bool) {
    let (now, mut remove) = (items.borrow().clone(), None);
    let out = Tree::new().id(Id::new("tree")).enabled(on).show(ui, sel, |t| now.iter().for_each(|s| t.leaf(TreeItem::new(*s, &format!("n{s}")))));
    out.context_menu(ui, |m, s| {
        m.header(format!("About {s}"));
        if m.item("Remove").clicked() {
            remove = Some(*s);
        }
    });
    if let Some(s) = remove {
        items.borrow_mut().retain(|x| *x != s);
    }
}
fn table(ui: &mut Ui, items: &RefCell<Vec<u32>>, sel: &mut Option<u32>, on: bool) {
    let (now, mut remove) = (items.borrow().clone(), None);
    let table = Table::new().column(TableColumn::new("Name"));
    let out = table.enabled(on).show(ui, sel, &now, |s| *s, |ui, s, _| ui.label(format!("n{s}")));
    out.context_menu(ui, |m, i| {
        m.header(format!("About {}", now[i]));
        if m.item("Remove").clicked() {
            remove = Some(i);
        }
    });
    if let Some(i) = remove {
        items.borrow_mut().remove(i);
    }
}
type Show = fn(&mut Ui, &RefCell<Vec<u32>>, &mut Option<u32>, bool);
const ALL: [(&str, Show); 3] = [("list", rows), ("tree", tree), ("table", table)];
const NONE: Modifiers = Modifiers::NONE;

fn twelve() -> RefCell<Vec<u32>> {
    RefCell::new((0..12).collect())
}

/// Remove rows with the keyboard alone, one after the other.
#[test]
fn the_keyboard_goes_on_where_a_row_was_removed() {
    for (what, show) in ALL {
        let (items, sel) = (twelve(), RefCell::new(None));
        let mut ui = |ui: &mut Ui| show(ui, &items, &mut sel.borrow_mut(), true);
        let mut t = Harness::new(400.0, 600.0);
        t.settle(&mut ui);
        t.click("n5", &mut ui);
        for k in [Key::ContextMenu, Key::Down, Key::Enter] {
            key(&mut t, NONE, k, &mut ui);
        }
        assert!(!items.borrow().contains(&5), "{what}");
        key(&mut t, NONE, Key::ContextMenu, &mut ui);
        assert!(t.get("About 6").is_some() && *sel.borrow() == Some(6), "{what}");
        key(&mut t, NONE, Key::Escape, &mut ui);
        key(&mut t, NONE, Key::Down, &mut ui);
        assert_eq!(*sel.borrow(), Some(7), "{what}");
        // The last one: the row above takes over.
        key(&mut t, NONE, Key::End, &mut ui);
        for k in [Key::ContextMenu, Key::Down, Key::Enter, Key::Up] {
            key(&mut t, NONE, k, &mut ui);
        }
        assert_eq!(*sel.borrow(), Some(9), "{what}");
        // Something else altogether starts from the top.
        *items.borrow_mut() = (100..130).collect();
        t.settle(&mut ui);
        key(&mut t, NONE, Key::Down, &mut ui);
        assert_eq!(*sel.borrow(), Some(100), "{what}");
    }
}

#[test]
fn a_menu_right_after_another_one_is_about_the_new_row() {
    for (what, show) in ALL {
        let (items, mut sel) = (twelve(), None);
        let mut ui = |ui: &mut Ui| show(ui, &items, &mut sel, true);
        let mut t = Harness::new(400.0, 600.0);
        t.settle(&mut ui);
        t.click("n3", &mut ui);
        key(&mut t, NONE, Key::ContextMenu, &mut ui);
        for k in [Key::Escape, Key::Down, Key::ContextMenu] {
            t.key(NONE, k, &mut ui);
        }
        t.settle(&mut ui);
        assert!(t.get("About 4").is_some() && t.get("About 3").is_none(), "{what}");
    }
}

#[test]
fn a_row_menu_closes_with_its_list_or_row_and_gives_the_keyboard_back() {
    for (what, show) in ALL {
        let (items, mut sel, on) = (twelve(), None, Cell::new(true));
        let mut ui = |ui: &mut Ui| show(ui, &items, &mut sel, on.get());
        let mut t = Harness::new(400.0, 600.0);
        t.settle(&mut ui);
        t.click("n5", &mut ui);
        let list = t.ui.focused();
        key(&mut t, NONE, Key::ContextMenu, &mut ui);
        items.borrow_mut().retain(|x| *x != 5);
        t.step(FRAME, &mut ui);
        t.step(FRAME, &mut ui);
        let sheet = list.unwrap().with("context-menu").with("sheet");
        assert!(t.ui.rect_of(sheet).is_some(), "{what}: it fades out");
        t.settle(&mut ui);
        assert!(t.get("Remove").is_none() && list.is_some() && t.ui.focused() == list, "{what}");

        let at = t.find("n3").center();
        t.right_click_at(at, &mut ui);
        t.settle(&mut ui);
        assert!(t.get("Remove").is_some(), "{what}");
        on.set(false);
        t.settle(&mut ui);
        assert!(t.get("Remove").is_none(), "{what}");
    }
}

#[test]
fn a_right_click_on_a_row_gives_the_list_the_keyboard() {
    for (what, show) in ALL {
        let (items, sel, mut text) = (twelve(), RefCell::new(None), "abc".to_string());
        let mut ui = |ui: &mut Ui| {
            TextField::new().label("Search").show(ui, &mut text);
            show(ui, &items, &mut sel.borrow_mut(), true);
        };
        let mut t = Harness::new(400.0, 660.0);
        t.settle(&mut ui);
        t.click("Search", &mut ui);
        let at = t.find("n5").center();
        t.right_click_at(at, &mut ui);
        key(&mut t, NONE, Key::Escape, &mut ui);
        key(&mut t, NONE, Key::Down, &mut ui);
        assert_eq!(*sel.borrow(), Some(6), "{what}");
    }
}

#[test]
fn the_menu_key_scrolls_to_the_row_and_opens_beside_the_list() {
    for (what, show) in [ALL[0], ALL[1]] {
        let (items, mut sel) = (RefCell::new((0..200).collect()), None);
        let mut ui = |ui: &mut Ui| {
            ui.space(300.0);
            ui.add(Node::new(Id::new("box"), Style::column().size(400.0, 250.0)), |ui| {
                ScrollArea::vertical().fill().show(ui, |ui| show(ui, &items, &mut sel, true));
            })
        };
        let mut t = Harness::new(500.0, 560.0);
        t.settle(&mut ui);
        t.click("n3", &mut ui);
        t.event(Event::Wheel(vec2(0.0, -2000.0)));
        t.settle(&mut ui);
        assert!(t.get("n3").is_none(), "{what}");
        key(&mut t, NONE, Key::ContextMenu, &mut ui);
        assert!(t.find("Remove").y > 300.0 && t.get("n3").is_some(), "{what}: {:?}", t.find("Remove"));
    }
}

/// Apps act on the selection, so the menu has to be about it.
#[test]
fn the_menu_key_selects_the_row_the_keyboard_is_at() {
    let (sel, items, seen) = (RefCell::new(std::collections::BTreeSet::new()), (0..10).collect::<Vec<u32>>(), Cell::new(None));
    let mut ui = |ui: &mut Ui| {
        let mut s = sel.borrow_mut();
        let out = List::new().show(ui, &mut *s, &items, |s| *s, |ui, s, _| ui.label(format!("n{s}")));
        out.context_menu(ui, |m, i| {
            seen.set(Some(items[i]));
            m.item("Remove");
        });
    };
    let mut t = Harness::new(500.0, 560.0);
    t.settle(&mut ui);
    t.click("n1", &mut ui);
    key(&mut t, Modifiers::SHIFT, Key::Down, &mut ui);
    key(&mut t, NONE, Key::ContextMenu, &mut ui);
    assert_eq!((seen.get(), sel.borrow().len()), (Some(2), 2), "one of several selected rows");
    key(&mut t, NONE, Key::Escape, &mut ui);
    key(&mut t, Modifiers::COMMAND, Key::Down, &mut ui);
    key(&mut t, NONE, Key::ContextMenu, &mut ui);
    assert_eq!((seen.get(), sel.borrow().iter().copied().collect::<Vec<_>>()), (Some(3), vec![3]));
}

#[test]
fn a_menu_nobody_asked_for_stays_closed() {
    let mut ui = |ui: &mut Ui| {
        ui.add(Node::new(Id::new("box"), Style::column().padding(40.0).gap(30.0).align(Align::Start)), |ui| {
            for name in ["One", "Two"] {
                ui.button(name).context_menu(ui, |m| _ = m.item(format!("Menu {name}")));
            }
        })
    };
    let mut t = Harness::new(500.0, 400.0);
    t.settle(&mut ui);
    let (one, two) = (t.find("One").center(), t.find("Two").center());
    t.right_click_at(one, &mut ui);
    let nothing = vec2(10.0, two.y);
    t.right_click_at(nothing, &mut ui);
    t.right_click_at(one, &mut ui);
    t.move_to(nothing);
    for pressed in [true, false] {
        t.event(Event::PointerButton { button: PointerButton::Secondary, pressed });
        t.step(FRAME, &mut ui);
    }
    for i in 1..=6 {
        t.move_to(nothing.lerp(two, i as f32 / 6.0));
        t.step(FRAME, &mut ui);
    }
    t.settle(&mut ui);
    assert!(t.get("Menu Two").is_none() && t.get("Menu One").is_none());
}

/// Everything in a row belongs to the row, unless it has a menu of its own.
#[test]
fn a_right_click_on_a_button_in_a_row_opens_the_menu_of_the_row() {
    let mut ui = |ui: &mut Ui| {
        let out = List::new().show(ui, &mut (), &["a", "b"], |s| *s, |ui, s, _| {
            ListRow::new(*s)
                .trailing(|ui| {
                    ui.button(format!("Go {s}"));
                    ui.button(format!("Own {s}")).context_menu(ui, |m| _ = m.item("Mine"));
                })
                .show(ui)
        });
        out.context_menu(ui, |m, i| _ = m.item(format!("Remove {i}")));
        Tree::new().show(ui, &mut None, |t| t.branch(TreeItem::new("src", "src"), |_| {})).context_menu(ui, |m, s| _ = m.item(format!("Open {s}")));
    };
    let mut t = Harness::new(400.0, 300.0);
    t.settle(&mut ui);
    let row = t.find("src");
    for (at, name) in [(t.find("Go b").center(), "Remove 1"), (t.find("Own b").center(), "Mine"), (vec2(row.x + 16.0, row.center().y), "Open src")] {
        t.right_click_at(at, &mut ui);
        t.settle(&mut ui);
        assert!(t.get(name).is_some(), "{name}");
        key(&mut t, NONE, Key::Escape, &mut ui);
        assert!(t.get(name).is_none(), "{name}");
    }
}

//! What a finger does: tap, swipe, rest, drag.
use std::cell::{Cell, RefCell};
use synex_ui::id::Id;
use synex_ui::input::{Event, TouchPhase};
use synex_ui::prelude::*;
use synex_ui::testing::Harness;

const FRAME: f32 = 1.0 / 60.0;
type Show<'a> = &'a mut dyn FnMut(&mut Ui);

fn touch(t: &mut Harness, phase: TouchPhase, at: Vec2, ui: Show) {
    t.event(Event::Touch { phase, at });
    t.step(FRAME, ui);
}
/// Put a finger down, rest, move and lift it.
fn finger(t: &mut Harness, from: Vec2, rest: f32, by: Vec2, ui: Show) {
    touch(t, TouchPhase::Started, from, ui);
    if rest > 0.0 {
        t.run(rest, ui);
    }
    if by != Vec2::ZERO {
        for i in 1..=8 {
            touch(t, TouchPhase::Moved, from + by * (i as f32 / 8.0), ui);
        }
    }
    touch(t, TouchPhase::Ended, from + by, ui);
    t.settle(ui);
}
fn tap(t: &mut Harness, name: &str, ui: Show) {
    let at = t.find(name).center();
    finger(t, at, 0.0, Vec2::ZERO, ui);
}
fn lines(ui: &mut Ui, n: usize) {
    for i in 0..n {
        ui.label(format!("line {i}"));
    }
}

#[test]
fn a_tap_chooses_in_menus_selects_and_palettes() {
    let (hit, pick, city, open) = (Cell::new(0), Cell::new(0usize), RefCell::new(String::new()), Cell::new(false));
    let mut ui = |ui: &mut Ui| {
        ui.menu_button("Menu", |m| hit.set(hit.get() + m.item("Copy").clicked() as u32));
        let mut i = pick.get();
        Select::new(&["Red", "Green", "Blue"]).label("Colour").show(ui, &mut i);
        pick.set(i);
        ComboBox::new(&["Oslo", "Paris"]).label("City").show(ui, &mut city.borrow_mut());
        if ui.button("Search").clicked() {
            open.set(true);
        }
        let mut o = open.get();
        if CommandPalette::new(&[Command::new("run", "Run it")]).show(ui, &mut o).is_some() {
            hit.set(hit.get() + 10);
        }
        open.set(o);
    };
    let mut t = Harness::new(500.0, 500.0);
    t.settle(&mut ui);
    tap(&mut t, "Menu", &mut ui);
    tap(&mut t, "Copy", &mut ui);
    assert_eq!(hit.get(), 1);
    assert!(t.get("Copy").is_none());
    tap(&mut t, "Colour", &mut ui);
    tap(&mut t, "Green", &mut ui);
    assert_eq!(pick.get(), 1);
    tap(&mut t, "City", &mut ui);
    tap(&mut t, "Paris", &mut ui);
    assert_eq!(*city.borrow(), "Paris");
    tap(&mut t, "Search", &mut ui);
    tap(&mut t, "Run it", &mut ui);
    assert_eq!(hit.get(), 11);
    assert!(t.ui.pointer().is_none() && !t.ui.is_pointer_down());
}

/// Swiping over something is not a press: nothing is selected, opened, focused or switched.
#[test]
fn a_swipe_only_scrolls() {
    let page = Id::new("page");
    let (mut text, mut on, mut seg, mut pick, mut sel, clicks) = (String::new(), false, 0usize, 0usize, None, Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().id(page).show(ui, |ui| {
            ui.menu_button("Menu", |m| _ = m.item("Copy"));
            Select::new(&["Red", "Green"]).label("Colour").show(ui, &mut pick);
            TextField::new().label("Name").show(ui, &mut text);
            Switch::new("Wifi").show(ui, &mut on);
            Segmented::new(["Day", "Week"]).show(ui, &mut seg);
            clicks.set(clicks.get() + ui.button("Go").clicked() as u32);
            List::new().show(ui, &mut sel, &[1, 2, 3], |s| *s, |ui, s, _| ui.label(format!("row {s}")));
            lines(ui, 60);
        })
    };
    let mut t = Harness::new(400.0, 420.0);
    t.settle(&mut ui);
    for name in ["Menu", "Colour", "Name", "Wifi", "Week", "Go", "row 2"] {
        t.ui.scroll_to(page, Vec2::ZERO);
        t.settle(&mut ui);
        let at = t.find(name).center();
        finger(&mut t, at, 0.0, vec2(0.0, -100.0), &mut ui);
        assert!(t.ui.scroll_offset(page).y > 80.0, "{name}: {}", t.ui.scroll_offset(page).y);
        assert!(t.get("Copy").is_none() && t.get("Red").is_none() && t.ui.focused().is_none(), "{name}");
    }
    assert_eq!((on, seg, sel, clicks.get()), (false, 0, None, 0));
}

/// The same widgets do what they should when they are tapped, or pulled to the side.
#[test]
fn taps_and_sideways_drags_in_something_that_scrolls() {
    let (text, on, seg, sel, v) = (RefCell::new(String::from("abc")), Cell::new(false), Cell::new(0usize), Cell::new(None), Cell::new(0.5f32));
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().show(ui, |ui| {
            TextField::new().label("Name").show(ui, &mut text.borrow_mut());
            let (mut a, mut b, mut c, mut d) = (on.get(), seg.get(), sel.get(), v.get());
            Switch::new("Wifi").show(ui, &mut a);
            Segmented::new(["Day", "Week"]).show(ui, &mut b);
            Slider::new(0.0..=1.0).label("Volume").show(ui, &mut d);
            List::new().show(ui, &mut c, &[1, 2, 3], |s| *s, |ui, s, _| ui.label(format!("row {s}")));
            (on.set(a), seg.set(b), sel.set(c), v.set(d));
            lines(ui, 60);
        })
    };
    let mut t = Harness::new(400.0, 420.0);
    t.settle(&mut ui);
    tap(&mut t, "Wifi", &mut ui);
    tap(&mut t, "Week", &mut ui);
    tap(&mut t, "row 2", &mut ui);
    assert_eq!((on.get(), seg.get(), sel.get()), (true, 1, Some(2)));
    let s = t.find("Volume");
    finger(&mut t, vec2(s.x + s.w * 0.8, s.center().y), 0.0, Vec2::ZERO, &mut ui);
    assert!((v.get() - 0.8).abs() < 0.05, "{}", v.get());
    finger(&mut t, vec2(s.x + s.w * 0.8, s.center().y), 0.0, vec2(s.w * -0.5, 6.0), &mut ui);
    assert!((v.get() - 0.3).abs() < 0.06, "{}", v.get());
    let day = t.find("Week").center();
    let by = vec2(t.find("Day").center().x - day.x, 5.0);
    finger(&mut t, day, 0.0, by, &mut ui);
    assert_eq!(seg.get(), 0);
    tap(&mut t, "Name", &mut ui);
    assert!(t.ui.is_typing());
    t.type_text("d", &mut ui);
    assert_eq!(text.borrow().len(), 4);
}

#[test]
fn a_reorderable_list_scrolls_quickly_and_drags_after_a_moment() {
    let (items, page) = (RefCell::new((0..30).collect::<Vec<u32>>()), Id::new("page"));
    let mut ui = |ui: &mut Ui| {
        let now = items.borrow().clone();
        ScrollArea::vertical().id(page).show(ui, |ui| {
            let out = List::new().reorderable().show(ui, &mut (), &now, |s| *s, |ui, s, _| ui.label(format!("n{s}")));
            if let Some(m) = out.moved {
                m.apply(&mut items.borrow_mut());
            }
        })
    };
    let mut t = Harness::new(400.0, 300.0);
    t.settle(&mut ui);
    let at = t.find("n4").center();
    let up = t.find("n2").center() - at;
    finger(&mut t, at, 0.0, up, &mut ui);
    assert!(t.ui.scroll_offset(page).y > 50.0 && items.borrow()[4] == 4);
    t.ui.scroll_to(page, Vec2::ZERO);
    t.settle(&mut ui);
    finger(&mut t, at, 0.4, up, &mut ui);
    assert_eq!((items.borrow()[..6].to_vec(), t.ui.scroll_offset(page).y), (vec![0, 1, 4, 2, 3, 5], 0.0));
}

#[test]
fn a_finger_scrolls_a_text_area_and_selects_after_a_moment() {
    let mut text = (0..60).map(|i| format!("line {i}\n")).collect::<String>();
    let page = Id::new("page");
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().id(page).show(ui, |ui| {
            TextArea::new().label("Notes").rows(6, 6).show(ui, &mut text);
            for i in 0..40 {
                ui.label(format!("more {i}"));
            }
        })
    };
    let mut t = Harness::new(400.0, 300.0);
    t.settle(&mut ui);
    let at = t.find("Notes").center();
    finger(&mut t, at, 0.0, vec2(0.0, -60.0), &mut ui);
    assert!(!t.ui.is_typing() && t.ui.scroll_offset(page).y < 1.0, "the text itself scrolls");
    finger(&mut t, at, 0.4, vec2(60.0, -40.0), &mut ui);
    t.key(Modifiers::COMMAND, Key::Char('c'), &mut ui);
    let copied = t.ui.clipboard_text().unwrap_or_default();
    assert!(copied.contains("line") && !copied.contains("line 0"), "{copied:?}");
}

#[test]
fn a_finger_that_rests_opens_the_menu() {
    let (items, sel, gone) = (RefCell::new((0..12).collect::<Vec<u32>>()), RefCell::new(None), Cell::new(false));
    for scrolls in [false, true] {
        let mut ui = |ui: &mut Ui| {
            let show = |ui: &mut Ui| {
                let (now, mut remove) = (items.borrow().clone(), None);
                List::new().show(ui, &mut *sel.borrow_mut(), &now, |s| *s, |ui, s, _| ListRow::new(format!("n{s}")).show(ui)).context_menu(ui, |m, i| {
                    if m.item("Remove").clicked() {
                        remove = Some(i);
                    }
                });
                if let Some(i) = remove {
                    items.borrow_mut().remove(i);
                    gone.set(true);
                }
            };
            if scrolls {
                ScrollArea::vertical().show(ui, |ui| {
                    show(ui);
                    lines(ui, 40);
                });
            } else {
                show(ui);
            }
        };
        gone.set(false);
        let mut t = Harness::new(400.0, 560.0);
        t.settle(&mut ui);
        let at = t.find("n5").center();
        touch(&mut t, TouchPhase::Started, at, &mut ui);
        t.run(0.3, &mut ui);
        assert!(t.get("Remove").is_none());
        t.run(0.4, &mut ui);
        assert!(t.get("Remove").is_some(), "in something that scrolls: {scrolls}");
        // Lifting the finger chooses nothing and closes nothing.
        touch(&mut t, TouchPhase::Ended, at, &mut ui);
        t.settle(&mut ui);
        assert!(t.get("Remove").is_some() && !gone.get() && *sel.borrow() == Some(5));
        tap(&mut t, "Remove", &mut ui);
        assert!(gone.get() && !items.borrow().contains(&5) && t.get("Remove").is_none());
        items.borrow_mut().insert(5, 5);
        *sel.borrow_mut() = None;
    }
}

/// A row that can be dragged has its menu when the finger is lifted again without moving it.
#[test]
fn the_menu_of_a_row_that_can_be_dragged() {
    let (items, moved) = ([1, 2, 3, 4], Cell::new(false));
    let mut ui = |ui: &mut Ui| {
        let out = List::new().reorderable().show(ui, &mut (), &items, |s| *s, |ui, s, _| ui.label(format!("n{s}")));
        moved.set(moved.get() | out.moved.is_some());
        out.context_menu(ui, |m, _| _ = m.item("Remove"));
    };
    let mut t = Harness::new(400.0, 300.0);
    t.settle(&mut ui);
    let at = t.find("n2").center();
    finger(&mut t, at, 0.8, Vec2::ZERO, &mut ui);
    assert!(t.get("Remove").is_some() && !moved.get());
}

/// What rests under the finger looks pressed before it is lifted, and nothing happens when the
/// finger moves away after all.
#[test]
fn a_button_under_a_resting_finger_looks_pressed() {
    let (down, clicks) = (Cell::new(false), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().show(ui, |ui| {
            let r = ui.button("Go");
            down.set(r.pressed);
            clicks.set(clicks.get() + r.clicked() as u32);
            lines(ui, 60);
        })
    };
    let mut t = Harness::new(400.0, 300.0);
    t.settle(&mut ui);
    let at = t.find("Go").center();
    touch(&mut t, TouchPhase::Started, at, &mut ui);
    assert!(!down.get());
    t.run(0.2, &mut ui);
    assert!(down.get() && clicks.get() == 0);
    for i in 1..=5 {
        touch(&mut t, TouchPhase::Moved, at - vec2(0.0, 10.0 * i as f32), &mut ui);
    }
    assert!(!down.get());
    touch(&mut t, TouchPhase::Ended, at - vec2(0.0, 50.0), &mut ui);
    t.settle(&mut ui);
    assert_eq!(clicks.get(), 0);
    let at = t.find("line 8").center();
    finger(&mut t, at, 0.0, vec2(0.0, 200.0), &mut ui);
    let at = t.find("Go").center();
    finger(&mut t, at, 0.2, Vec2::ZERO, &mut ui);
    assert_eq!(clicks.get(), 1);
}

/// The example of the guide: a tap sets the value, a drag to the side as well, a swipe does not.
#[test]
fn a_seek_bar_as_in_the_guide() {
    let v = Cell::new(0.0f32);
    let (bar, page) = (Id::new("bar"), Id::new("page"));
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().id(page).show(ui, |ui| {
            let resp = ui.interact(bar, Sense::DRAG_SIDEWAYS | Sense::FOCUS);
            if resp.pressed && let Some(p) = resp.pointer {
                v.set((p.x - resp.rect.x) / resp.rect.w.max(1.0));
            }
            ui.leaf(Node::new(bar, Style::row().height(28.0).width(Len::FULL)));
            Slider::new(0.0..=1.0).label("Volume").show(ui, &mut 0.5);
            lines(ui, 60);
        })
    };
    let mut t = Harness::new(400.0, 300.0);
    t.settle(&mut ui);
    let r = t.ui.rect_of(bar).unwrap();
    let at = vec2(r.x + r.w * 0.7, r.center().y);
    finger(&mut t, at, 0.0, vec2(0.0, -80.0), &mut ui);
    assert!(v.get() == 0.0 && t.ui.scroll_offset(page).y > 50.0);
    t.ui.scroll_to(page, Vec2::ZERO);
    t.settle(&mut ui);
    // Everything in one slow frame.
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        t.event(Event::Touch { phase, at });
    }
    t.settle(&mut ui);
    assert!((v.get() - 0.7).abs() < 0.01, "{}", v.get());
    finger(&mut t, at, 0.0, vec2(r.w * -0.4, 8.0), &mut ui);
    assert!((v.get() - 0.3).abs() < 0.01, "{}", v.get());
    // A page can also be scrolled from a slider.
    let s = t.find("Volume").center();
    finger(&mut t, s, 0.0, vec2(3.0, -80.0), &mut ui);
    assert!(t.ui.scroll_offset(page).y > 50.0);
}

/// Something that scrolls, with these widgets at the top.
fn page(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    ScrollArea::vertical().show(ui, |ui| {
        ui.column(|ui| {
            f(ui);
            lines(ui, 40);
        });
    });
}

#[test]
fn a_stepper_counts_one_for_one_tap() {
    let n = Cell::new(100);
    let mut ui = |ui: &mut Ui| page(ui, |ui| {
        let mut v = n.get();
        Stepper::new(0..=5000).label("Guests").show(ui, &mut v);
        n.set(v);
    });
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    let r = t.find("Guests");
    let plus = vec2(r.right() - 16.0, r.center().y);
    finger(&mut t, plus, 0.2, Vec2::ZERO, &mut ui);
    assert_eq!(n.get(), 101);
}

#[test]
fn a_number_field_counts_one_for_one_tap() {
    let n = Cell::new(100.0);
    let mut ui = |ui: &mut Ui| page(ui, |ui| {
        let mut v = n.get();
        NumberField::new().label("Angle").show(ui, &mut v);
        n.set(v);
    });
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    let at = t.find("Increase").center();
    finger(&mut t, at, 0.3, Vec2::ZERO, &mut ui);
    assert_eq!(n.get(), 101.0);
}

#[test]
fn a_swipe_from_the_label_of_a_number_field_scrolls() {
    let n = Cell::new(100.0);
    let mut ui = |ui: &mut Ui| page(ui, |ui| {
        let mut v = n.get();
        NumberField::new().label("Angle").show(ui, &mut v);
        n.set(v);
    });
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    let r = t.find("line 0");
    // The label is right above the field.
    let field = t.find("Angle");
    let label = vec2(field.x + 15.0, field.y - 10.0);
    finger(&mut t, label, 0.0, vec2(25.0, -100.0), &mut ui);
    assert_eq!(n.get(), 100.0);
    let y = t.id_of("line 0").and_then(|i| t.ui.rect_of(i)).map_or(-1000.0, |r| r.y);
    assert!(y < r.y - 50.0, "the page did not scroll");
}

#[test]
fn a_tap_is_not_for_what_slid_into_the_place() {
    let (there, hits) = (Cell::new(true), RefCell::new(Vec::new()));
    let mut ui = |ui: &mut Ui| page(ui, |ui| {
        for name in ["Archive", "Delete everything"] {
            if (name != "Archive" || there.get()) && Button::new(name).width(300.0).show(ui).clicked() {
                hits.borrow_mut().push(name);
            }
        }
    });
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    let at = t.find("Archive").center();
    touch(&mut t, TouchPhase::Started, at, &mut ui);
    t.run(0.2, &mut ui);
    there.set(false);
    t.run(0.2, &mut ui);
    touch(&mut t, TouchPhase::Ended, at, &mut ui);
    t.settle(&mut ui);
    assert!(hits.borrow().is_empty(), "{:?}", hits.borrow());
}

#[test]
fn a_tap_at_the_edge_of_a_button_counts() {
    let (button, card) = (Cell::new(0), Cell::new(0));
    let mut ui = |ui: &mut Ui| page(ui, |ui| {
        let id = Id::new("card");
        card.set(card.get() + ui.interact(id, Sense::CLICK).clicked as i32);
        ui.add(Node::new(id, Style::column().padding(16.0).align(Align::Start)), |ui| {
            button.set(button.get() + Button::new("Buy").width(200.0).show(ui).clicked() as i32);
        });
    });
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    let r = t.find("Buy");
    finger(&mut t, vec2(r.x + 1.5, r.center().y), 0.2, Vec2::ZERO, &mut ui);
    assert_eq!((button.get(), card.get()), (1, 0));
}

#[test]
fn a_drag_begins_where_the_finger_was_put_down() {
    let (v, text) = (Cell::new(0.5f32), RefCell::new(String::from("abcdefghijklmnopqrstuvwxyz abcdefghijklmnopqrstuvwxyz")));
    let mut ui = |ui: &mut Ui| page(ui, |ui| {
        let mut n = v.get();
        Slider::new(0.0..=1.0).label("Volume").show(ui, &mut n);
        v.set(n);
        TextField::new().label("Name").show(ui, &mut text.borrow_mut());
    });
    let mut got = Vec::new();
    for by_finger in [false, true] {
        v.set(0.5);
        let mut t = Harness::new(400.0, 400.0);
        t.settle(&mut ui);
        let (a, b) = (t.find("Volume").center(), t.find("Name"));
        for (from, by) in [(a, 90.0), (vec2(b.x + 30.0, b.center().y), 120.0)] {
            if by_finger {
                finger(&mut t, from, 0.0, vec2(by, 0.0), &mut ui);
                continue;
            }
            t.move_to(from);
            t.press();
            t.step(FRAME, &mut ui);
            for i in 1..=8 {
                t.move_to(from + vec2(by * i as f32 / 8.0, 0.0));
                t.step(FRAME, &mut ui);
            }
            t.release();
            t.settle(&mut ui);
        }
        t.key(Modifiers::COMMAND, Key::Char('c'), &mut ui);
        got.push((v.get(), t.ui.clipboard_text().unwrap_or_default()));
    }
    assert_eq!(got[0], got[1], "mouse and finger");
}

#[test]
fn a_finger_slides_from_a_menu_button_onto_an_item() {
    let hits = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        ui.menu_button("Menu", |m| {
            if m.item("Copy").clicked() {
                hits.set(hits.get() + 1);
            }
        });
    };
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    let at = t.find("Menu").center();
    touch(&mut t, TouchPhase::Started, at, &mut ui);
    t.run(0.5, &mut ui);
    let to = t.find("Copy").center();
    for i in 1..=8 {
        touch(&mut t, TouchPhase::Moved, at.lerp(to, i as f32 / 8.0), &mut ui);
    }
    t.run(0.3, &mut ui);
    touch(&mut t, TouchPhase::Ended, to, &mut ui);
    t.settle(&mut ui);
    assert_eq!(hits.get(), 1);
}

#[test]
fn a_toast_goes_back_when_the_touch_is_cancelled() {
    let mut first = true;
    let mut ui = |ui: &mut Ui| {
        if std::mem::take(&mut first) {
            ui.show_toast(Toast::success("Saved"));
        }
    };
    let mut t = Harness::new(500.0, 600.0);
    t.run(1.0, &mut ui);
    let at = t.find("Saved").center();
    touch(&mut t, TouchPhase::Started, at, &mut ui);
    for i in 1..=8 {
        touch(&mut t, TouchPhase::Moved, at + vec2(i as f32 * 7.5, 0.0), &mut ui);
    }
    touch(&mut t, TouchPhase::Cancelled, at + vec2(60.0, 0.0), &mut ui);
    t.run(1.0, &mut ui);
    assert!((t.find("Saved").center().x - at.x).abs() < 1.0, "{} instead of {}", t.find("Saved").center().x, at.x);
}

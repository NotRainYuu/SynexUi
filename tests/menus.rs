//! Menus, selects and wheel pickers.
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use synex_ui::{input::Event, prelude::*, testing::Harness};

const NONE: Modifiers = Modifiers::NONE;
const FRAME: f32 = 1.0 / 60.0;

fn page(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    Container::new(Style::column().padding(30.0).gap(12.0).align(Align::Start)).show(ui, f);
}
/// Move the pointer in steps, as a hand does.
fn glide(t: &mut Harness, from: Vec2, to: Vec2, steps: usize, ui: &mut dyn FnMut(&mut Ui)) {
    for i in 1..=steps {
        t.move_to(from.lerp(to, i as f32 / steps as f32));
        t.step(FRAME, ui);
    }
}
/// Press a key and let everything settle.
fn key(t: &mut Harness, mods: Modifiers, key: Key, ui: &mut dyn FnMut(&mut Ui)) {
    t.key(mods, key, ui);
    t.settle(ui);
}
fn outside(t: &mut Harness, ui: &mut dyn FnMut(&mut Ui)) {
    t.click_at(vec2(3.0, 3.0), ui);
}

// --- Menus ---------------------------------------------------------------------------

#[test]
fn a_menu_opens_acts_and_closes() {
    let mut t = Harness::new(500.0, 400.0);
    let (hits, grid, size) = (RefCell::new(Vec::new()), Cell::new(false), Cell::new(1));
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            MenuButton::new("Menu").show(ui, |m| {
                m.header("Edit");
                if m.item("Copy").icon(icons::COPY).shortcut("Ctrl+C").clicked() {
                    hits.borrow_mut().push("Copy");
                }
                if m.item("Paste").enabled(false).clicked() {
                    hits.borrow_mut().push("Paste");
                }
                m.separator();
                let mut g = grid.get();
                m.toggle("Grid", &mut g).keep_open();
                grid.set(g);
                let mut s = size.get();
                for (i, n) in ["Small", "Large"].into_iter().enumerate() {
                    m.radio(n, &mut s, i);
                }
                size.set(s);
                m.custom(|ui| {
                    if ui.button("Inside").clicked() {
                        hits.borrow_mut().push("Inside");
                    }
                });
            });
        })
    };
    t.settle(&mut ui);
    assert!(t.get("Copy").is_none());
    assert_eq!(t.get("Menu").unwrap().expanded, Some(false));

    t.click("Menu", &mut ui);
    assert_eq!(t.get("Menu").unwrap().expanded, Some(true));
    assert_eq!(t.get("Copy").unwrap().value.as_deref(), Some("Ctrl+C"));
    assert!(!t.get("Paste").unwrap().enabled);
    assert!(!t.animating, "an open menu rests");
    t.click("Copy", &mut ui);
    assert_eq!(*hits.borrow(), ["Copy"]);
    assert!(t.get("Copy").is_none(), "closed after the choice");
    assert!(!t.animating);

    t.click("Menu", &mut ui);
    t.click("Paste", &mut ui);
    assert!(t.get("Paste").is_some(), "a disabled item does nothing");
    t.click("Edit", &mut ui);
    t.click("Grid", &mut ui);
    assert!(grid.get() && t.get("Grid").unwrap().toggled == Some(true), "stays open");
    t.click("Inside", &mut ui);
    assert_eq!(*hits.borrow(), ["Copy", "Inside"]);
    t.click("Small", &mut ui);
    assert_eq!(size.get(), 0);
    assert!(t.get("Small").is_none());

    // Pressing the button again or anything else closes it.
    t.click("Menu", &mut ui);
    let b = t.find("Menu").center();
    t.click_at(b, &mut ui);
    assert!(t.get("Copy").is_none());
    t.click("Menu", &mut ui);
    outside(&mut t, &mut ui);
    assert!(t.get("Copy").is_none());
    assert_eq!(hits.borrow().len(), 2);
}

#[test]
fn press_drag_release_chooses() {
    let mut t = Harness::new(500.0, 400.0);
    let hits = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            MenuButton::new("Menu").show(ui, |m| {
                m.item("One");
                if m.item("Two").clicked() {
                    hits.set(hits.get() + 1);
                }
            });
        })
    };
    t.settle(&mut ui);
    let b = t.find("Menu").center();
    t.move_to(b);
    t.step(FRAME, &mut ui);
    t.press();
    t.run(0.5, &mut ui);
    let two = t.find("Two").center();
    glide(&mut t, b, two, 8, &mut ui);
    t.release();
    t.settle(&mut ui);
    assert_eq!(hits.get(), 1);
    assert!(t.get("Two").is_none());

    // Let go beside the menu: nothing happens, and it closes.
    t.move_to(b);
    t.step(FRAME, &mut ui);
    t.press();
    t.run(0.5, &mut ui);
    glide(&mut t, b, vec2(450.0, 380.0), 8, &mut ui);
    t.release();
    t.settle(&mut ui);
    assert_eq!(hits.get(), 1);
    assert!(t.get("Two").is_none());
}

#[test]
fn a_menu_is_fully_usable_with_the_keyboard() {
    let mut t = Harness::new(500.0, 400.0);
    let hit = RefCell::new(String::new());
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            MenuButton::new("Menu").show(ui, |m| {
                m.item("Off").enabled(false);
                for n in ["Apple", "Banana", "Blueberry", "Cherry"] {
                    if m.item(n).clicked() {
                        *hit.borrow_mut() = n.into();
                    }
                    m.separator();
                }
                m.submenu("Share", |m| {
                    for n in ["Mail", "Link"] {
                        if m.item(n).clicked() {
                            *hit.borrow_mut() = n.into();
                        }
                    }
                });
            });
        })
    };
    let open = |t: &mut Harness, ui: &mut dyn FnMut(&mut Ui)| key(t, NONE, Key::Enter, ui);
    t.settle(&mut ui);
    key(&mut t, NONE, Key::Tab, &mut ui);
    open(&mut t, &mut ui);
    // The first item that can be used is highlighted.
    key(&mut t, NONE, Key::Enter, &mut ui);
    assert_eq!(*hit.borrow(), "Apple");
    // The focus is back on the button.
    open(&mut t, &mut ui);
    assert!(t.get("Apple").is_some());
    key(&mut t, NONE, Key::Down, &mut ui);
    key(&mut t, NONE, Key::Down, &mut ui);
    key(&mut t, NONE, Key::Space, &mut ui);
    assert_eq!(*hit.borrow(), "Blueberry");
    open(&mut t, &mut ui);
    // Around the start to the end, and into the submenu.
    key(&mut t, NONE, Key::Up, &mut ui);
    assert!(t.get("Mail").is_none());
    key(&mut t, NONE, Key::Right, &mut ui);
    assert_eq!(t.get("Share").unwrap().expanded, Some(true));
    key(&mut t, NONE, Key::Down, &mut ui);
    key(&mut t, NONE, Key::Left, &mut ui);
    assert!(t.get("Mail").is_none() && t.get("Share").is_some());
    key(&mut t, NONE, Key::Enter, &mut ui);
    // Escape closes one level at a time.
    key(&mut t, NONE, Key::Escape, &mut ui);
    assert!(t.get("Mail").is_none() && t.get("Share").is_some());
    key(&mut t, NONE, Key::Right, &mut ui);
    key(&mut t, NONE, Key::End, &mut ui);
    key(&mut t, NONE, Key::Enter, &mut ui);
    assert_eq!(*hit.borrow(), "Link");
    assert!(t.get("Share").is_none());
    // Letters: b goes on to the next one with b, "blu" is a word.
    open(&mut t, &mut ui);
    t.type_text("bb", &mut ui);
    key(&mut t, NONE, Key::Enter, &mut ui);
    assert_eq!(*hit.borrow(), "Blueberry");
    open(&mut t, &mut ui);
    t.type_text("ch", &mut ui);
    key(&mut t, NONE, Key::Enter, &mut ui);
    assert_eq!(*hit.borrow(), "Cherry");
    open(&mut t, &mut ui);
    key(&mut t, NONE, Key::Escape, &mut ui);
    assert!(t.get("Apple").is_none() && !t.animating);
    open(&mut t, &mut ui);
    assert!(t.get("Apple").is_some());
}

#[test]
fn submenus_wait_and_let_the_pointer_cut_corners() {
    let mut t = Harness::new(600.0, 400.0);
    let hit = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            MenuButton::new("Menu").show(ui, |m| {
                m.submenu("First", |m| {
                    for i in 0..6 {
                        if m.item(format!("Sub {i}")).clicked() {
                            hit.set(i);
                        }
                    }
                });
                m.submenu("Second", |m| {
                    m.item("Other");
                });
                m.item("Third");
            });
        })
    };
    t.settle(&mut ui);
    t.click("Menu", &mut ui);
    let from = t.find("Menu").center();
    let first = t.find("First");
    glide(&mut t, from, first.center(), 6, &mut ui);
    assert!(t.get("Sub 0").is_none(), "not at once");
    t.run(0.5, &mut ui);
    assert!(t.get("Sub 0").is_some());
    let second = t.find("Second");
    assert!(t.find("Sub 0").x > first.right() - 20.0);
    // Diagonally across the second item to the last entry.
    let to = t.find("Sub 4").center();
    let from = first.center();
    glide(&mut t, from, to, 14, &mut ui);
    t.settle(&mut ui);
    assert!(t.get("Sub 4").is_some() && t.get("Other").is_none());
    t.click_at(to, &mut ui);
    assert_eq!(hit.get(), 4);
    assert!(t.get("First").is_none());

    // Straight down it changes to the other submenu.
    t.click("Menu", &mut ui);
    t.click("First", &mut ui);
    assert!(t.get("Sub 0").is_some(), "a click opens it, too");
    glide(&mut t, first.center(), second.center(), 6, &mut ui);
    t.settle(&mut ui);
    assert!(t.get("Sub 0").is_none() && t.get("Other").is_some());
    // Leaving the menu keeps it open.
    t.move_to(vec2(590.0, 390.0));
    t.settle(&mut ui);
    assert!(t.get("Other").is_some());
}

#[test]
fn submenus_flip_at_the_edge_and_stay_inside() {
    let mut t = Harness::new(340.0, 300.0);
    let mut ui = |ui: &mut Ui| {
        Container::new(Style::row().padding(10.0).justify(Justify::End)).show(ui, |ui| {
            MenuButton::new("Menu").show(ui, |m| {
                m.submenu("Deeper", |m| {
                    for i in 0..40 {
                        m.item(format!("Entry {i}"));
                    }
                });
            });
        });
    };
    t.settle(&mut ui);
    t.click("Menu", &mut ui);
    t.click("Deeper", &mut ui);
    let (outer, inner) = (t.find("Deeper"), t.find("Entry 0"));
    assert!(inner.right() < outer.x + 12.0, "{inner:?} {outer:?}");
    assert!(inner.x >= 8.0 && inner.y >= 8.0);
    // It is too long for the window and scrolls.
    assert!(t.get("Entry 39").is_none());
    key(&mut t, NONE, Key::Up, &mut ui);
    key(&mut t, NONE, Key::Right, &mut ui);
    key(&mut t, NONE, Key::End, &mut ui);
    let last = t.find("Entry 39");
    assert!(last.bottom() <= 300.0 - 8.0 && last.h > 20.0, "{last:?}");
}

#[test]
fn context_menus_open_by_mouse_and_keyboard() {
    let mut t = Harness::new(600.0, 400.0);
    let hits = RefCell::new(Vec::new());
    let order = RefCell::new(vec!["A", "B", "C"]);
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            for name in order.borrow().iter() {
                ui.push_id(name, |ui| {
                    Button::new(*name).show(ui).context_menu(ui, |m| {
                        if m.item(format!("Delete {name}")).danger().clicked() {
                            hits.borrow_mut().push(name.to_string());
                        }
                        m.submenu("More", |m| {
                            m.item("Deep");
                        });
                    });
                });
            }
        })
    };
    t.settle(&mut ui);
    let a = t.find("A").center();
    t.right_click_at(a, &mut ui);
    let d = t.find("Delete A");
    assert!((d.x - a.x).abs() < 12.0 && d.y > a.y, "at the pointer");
    // A right click elsewhere moves on to the other menu.
    let c = t.find("C").center();
    t.right_click_at(vec2(c.x - 8.0, c.y + 8.0), &mut ui);
    assert!(t.get("Delete A").is_none() && t.get("Delete C").is_some());
    // The menu stays with its item when the list is sorted.
    order.borrow_mut().reverse();
    t.settle(&mut ui);
    t.click("Delete C", &mut ui);
    assert_eq!(*hits.borrow(), ["C"]);

    for (mods, k) in [(Modifiers::SHIFT, Key::F(10)), (NONE, Key::ContextMenu)] {
        key(&mut t, NONE, Key::Tab, &mut ui);
        key(&mut t, mods, k, &mut ui);
        key(&mut t, NONE, Key::Enter, &mut ui);
    }
    // C is the first one now, then B.
    assert_eq!(*hits.borrow(), ["C", "C", "B"]);
    assert!(!t.animating);
}

#[test]
fn ten_thousand_items_and_none() {
    let mut t = Harness::new(500.0, 500.0);
    let (hit, count) = (Cell::new(0), Cell::new(10_000));
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            MenuButton::new("Menu").show(ui, |m| {
                for i in 0..count.get() {
                    if m.item(format!("Item {i}")).clicked() {
                        hit.set(i);
                    }
                }
            });
        })
    };
    t.settle(&mut ui);
    t.click("Menu", &mut ui);
    assert!(t.semantics().len() < 40, "only what can be seen");
    let r = t.find("Item 3");
    assert!(r.right() < 492.0 && r.bottom() < 492.0);
    key(&mut t, NONE, Key::End, &mut ui);
    key(&mut t, NONE, Key::Up, &mut ui);
    key(&mut t, NONE, Key::Enter, &mut ui);
    assert_eq!(hit.get(), 9_998);
    // Items vanish while the menu is open.
    t.click("Menu", &mut ui);
    count.set(3);
    t.settle(&mut ui);
    assert!(t.get("Item 2").is_some());
    count.set(0);
    t.settle(&mut ui);
    assert!(!t.animating);
    t.click("Menu", &mut ui);
    assert!(!t.animating);
}

#[test]
fn an_open_menu_whose_button_disappears_leaves_nothing_behind() {
    let mut t = Harness::new(400.0, 300.0);
    let (there, hits) = (Cell::new(true), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            if ui.button("Below").clicked() {
                hits.set(hits.get() + 1);
            }
            if there.get() {
                MenuButton::new("Menu").show(ui, |m| {
                    m.item("One");
                });
            }
        })
    };
    t.settle(&mut ui);
    t.click("Menu", &mut ui);
    there.set(false);
    t.settle(&mut ui);
    t.click("Below", &mut ui);
    assert_eq!(hits.get(), 1);
}

#[test]
fn a_menu_bar_works_like_one() {
    let mut t = Harness::new(600.0, 400.0);
    let hit = RefCell::new(String::new());
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            MenuBar::new().show(ui, |bar| {
                for (title, items) in [("文件(F)", ["New", "Open"]), ("Edit", ["Undo", "Redo"]), ("View", ["Zoom", "Grid"])] {
                    bar.menu(title, |m| {
                        for i in items {
                            if m.item(i).clicked() {
                                *hit.borrow_mut() = i.into();
                            }
                        }
                        m.submenu("More", |m| {
                            m.item("Deep");
                        });
                    });
                }
            });
            ui.button("Other");
        })
    };
    t.settle(&mut ui);
    let title = |t: &Harness, n: &str| t.find(n).center();
    // Hovering does nothing until a menu is open.
    t.move_to(title(&t, "Edit"));
    t.settle(&mut ui);
    assert!(t.get("Undo").is_none());
    t.click("文件(F)", &mut ui);
    assert!(t.get("New").is_some());
    t.move_to(title(&t, "Edit"));
    t.settle(&mut ui);
    assert!(t.get("New").is_none() && t.get("Undo").is_some());
    t.click("Redo", &mut ui);
    assert_eq!(*hit.borrow(), "Redo");
    assert!(t.get("Undo").is_none() && !t.animating);
    // A second click on the title closes.
    t.click("Edit", &mut ui);
    t.click("Edit", &mut ui);
    assert!(t.get("Undo").is_none());

    // The keyboard.
    key(&mut t, NONE, Key::F(10), &mut ui);
    key(&mut t, NONE, Key::Right, &mut ui);
    key(&mut t, NONE, Key::Down, &mut ui);
    assert!(t.get("Undo").is_some());
    key(&mut t, NONE, Key::Left, &mut ui);
    assert!(t.get("Undo").is_none() && t.get("New").is_some());
    key(&mut t, NONE, Key::Left, &mut ui);
    assert!(t.get("Zoom").is_some(), "around the end");
    key(&mut t, NONE, Key::Up, &mut ui);
    key(&mut t, NONE, Key::Right, &mut ui);
    assert!(t.get("Deep").is_some(), "right opens a submenu first");
    key(&mut t, NONE, Key::Right, &mut ui);
    assert!(t.get("Deep").is_none() && t.get("New").is_some(), "and then goes on");
    key(&mut t, NONE, Key::Down, &mut ui);
    key(&mut t, NONE, Key::Enter, &mut ui);
    assert_eq!(*hit.borrow(), "Open");
    key(&mut t, Modifiers::ALT, Key::Char('e'), &mut ui);
    assert!(t.get("Undo").is_some());
    key(&mut t, NONE, Key::Escape, &mut ui);
    key(&mut t, Modifiers::ALT, Key::Char('f'), &mut ui);
    assert!(t.get("New").is_some());
    key(&mut t, NONE, Key::Escape, &mut ui);
    // Alt alone.
    t.event(Event::Modifiers(Modifiers::ALT));
    t.step(FRAME, &mut ui);
    t.event(Event::Modifiers(NONE));
    t.settle(&mut ui);
    key(&mut t, NONE, Key::Enter, &mut ui);
    assert!(t.get("New").is_some());
    key(&mut t, NONE, Key::Escape, &mut ui);
    assert!(t.get("New").is_none() && !t.animating);
}

#[test]
fn a_split_button_has_two_halves() {
    let mut t = Harness::new(400.0, 300.0);
    let (main, other) = (Cell::new(0), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            let r = SplitButton::new("Save").menu_label("More ways to save").show(ui, |m| {
                if m.item("Save all").clicked() {
                    other.set(other.get() + 1);
                }
            });
            if r.clicked {
                main.set(main.get() + 1);
            }
        })
    };
    t.settle(&mut ui);
    t.click("Save", &mut ui);
    assert_eq!((main.get(), other.get()), (1, 0));
    assert!(t.get("Save all").is_none());
    t.click("More ways to save", &mut ui);
    t.click("Save all", &mut ui);
    assert_eq!((main.get(), other.get()), (1, 1));
}

// --- Select --------------------------------------------------------------------------

#[test]
fn the_current_option_lies_over_the_control() {
    let fruits = ["Apple", "Banana", "Cherry", "Date", "Elder"];
    for start in 0..fruits.len() {
        let mut t = Harness::new(500.0, 700.0);
        let value = Cell::new(start);
        let mut ui = |ui: &mut Ui| {
            Container::new(Style::column().padding((60.0, 300.0)).align(Align::Start)).show(ui, |ui| {
                let mut v = value.get();
                Select::new(&fruits).hidden_label("Fruit").show(ui, &mut v);
                value.set(v);
            });
        };
        t.settle(&mut ui);
        let control = t.find("Fruit");
        assert_eq!(t.get("Fruit").unwrap().value.as_deref(), Some(fruits[start]));
        t.click("Fruit", &mut ui);
        let row = t.find(fruits[start]);
        assert!((row.center().y - control.center().y).abs() < 1.0, "{row:?} {control:?}");
        assert_eq!(t.get(fruits[start]).unwrap().toggled, Some(true));
        assert!(!t.animating);
        t.click("Date", &mut ui);
        assert_eq!(value.get(), 3);
        assert!(t.get("Banana").is_none() && !t.animating);
    }
}

#[test]
fn a_select_can_be_used_without_opening_it() {
    let mut t = Harness::new(400.0, 400.0);
    let (value, changes) = (Cell::new(Some(1)), Cell::new(0));
    let options = [
        SelectOption::new("Ant"),
        SelectOption::new("Bear"),
        SelectOption::new("Beaver").enabled(false),
        SelectOption::new("Bee"),
        SelectOption::new("Cat"),
    ];
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            let mut v = value.get();
            if ui.select("Animal", &mut v, &options).changed {
                changes.set(changes.get() + 1);
            }
            value.set(v);
        })
    };
    t.settle(&mut ui);
    key(&mut t, NONE, Key::Tab, &mut ui);
    key(&mut t, NONE, Key::Down, &mut ui);
    assert_eq!(value.get(), Some(3), "over the disabled one");
    key(&mut t, NONE, Key::Up, &mut ui);
    key(&mut t, NONE, Key::Up, &mut ui);
    key(&mut t, NONE, Key::Up, &mut ui);
    assert_eq!(value.get(), Some(0));
    t.type_text("c", &mut ui);
    assert_eq!(value.get(), Some(4));
    t.run(1.0, &mut ui);
    t.type_text("bee", &mut ui);
    assert_eq!(value.get(), Some(3));
    key(&mut t, NONE, Key::Home, &mut ui);
    key(&mut t, NONE, Key::End, &mut ui);
    assert_eq!(value.get(), Some(4));
    assert!(!t.animating);
    let n = changes.get();
    key(&mut t, NONE, Key::End, &mut ui);
    assert_eq!(changes.get(), n, "nothing changed");
    // Open with the keyboard; the current one is highlighted.
    key(&mut t, NONE, Key::Space, &mut ui);
    assert!(t.get("Ant").is_some());
    key(&mut t, NONE, Key::Up, &mut ui);
    key(&mut t, NONE, Key::Enter, &mut ui);
    assert_eq!(value.get(), Some(3));
    key(&mut t, NONE, Key::Enter, &mut ui);
    key(&mut t, NONE, Key::Escape, &mut ui);
    assert_eq!(value.get(), Some(3));
    assert!(t.get("Ant").is_none());
}

#[test]
fn a_select_copes_with_strange_values() {
    let mut t = Harness::new(300.0, 300.0);
    let (value, none) = (Cell::new(99usize), Cell::new(None));
    let empty: [&str; 0] = [];
    let long = "word ".repeat(200);
    let long = [long.as_str(), ""];
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            let mut v = value.get();
            Select::new(&["A", "B"]).label("Far").placeholder("Nothing").show(ui, &mut v);
            value.set(v);
            let mut n = none.get();
            Select::new(&empty).label("Empty").empty_text("Nothing here").show(ui, &mut n);
            none.set(n);
            ui.select("Long", &mut 0usize, &long);
            Select::new(&["A"]).label("Off").enabled(false).show(ui, &mut 0usize);
        })
    };
    t.settle(&mut ui);
    assert_eq!(t.get("Far").unwrap().value, None);
    assert_eq!(value.get(), 99, "not touched");
    let long = t.find("Long");
    assert!(long.right() <= 270.5 && long.w > 60.0, "{long:?}");
    t.click("Empty", &mut ui);
    key(&mut t, NONE, Key::Down, &mut ui);
    key(&mut t, NONE, Key::Enter, &mut ui);
    assert_eq!(none.get(), None);
    key(&mut t, NONE, Key::Escape, &mut ui);
    t.click("Long", &mut ui);
    key(&mut t, NONE, Key::Escape, &mut ui);
    t.click("Off", &mut ui);
    assert!(t.get("A").is_none());
    t.click("Far", &mut ui);
    t.click("B", &mut ui);
    assert_eq!(value.get(), 1);
}

#[test]
fn long_lists_are_quick_and_start_at_the_choice() {
    let mut t = Harness::new(400.0, 600.0);
    let items: Vec<String> = (0..10_000).map(|i| format!("Row {i}")).collect();
    let value = Cell::new(5_000);
    let mut ui = |ui: &mut Ui| {
        Container::new(Style::column().padding((40.0, 280.0)).align(Align::Start)).show(ui, |ui| {
            let mut v = value.get();
            Select::new(&items).hidden_label("Many").show(ui, &mut v);
            value.set(v);
        });
    };
    t.settle(&mut ui);
    let control = t.find("Many").center();
    t.click("Many", &mut ui);
    let row = t.find("Row 5000").center();
    assert!((row.y - control.y).abs() < 1.0, "{row:?} {control:?}");
    assert!(t.semantics().len() < 40);
    key(&mut t, NONE, Key::PageDown, &mut ui);
    key(&mut t, NONE, Key::Enter, &mut ui);
    assert!(value.get() > 5_005 && value.get() < 5_020, "{}", value.get());
    t.click("Many", &mut ui);
    t.type_text("row 77", &mut ui);
    key(&mut t, NONE, Key::Enter, &mut ui);
    assert_eq!(value.get(), 7_700, "the next one, as everywhere");
}

#[test]
fn lists_stay_inside_the_window() {
    let items: Vec<String> = (0..12).map(|i| format!("Row {i}")).collect();
    for (y, value) in [(0.0, 11), (0.0, 0), (260.0, 0), (260.0, 11), (130.0, 6)] {
        let mut t = Harness::new(200.0, 300.0);
        let mut ui = |ui: &mut Ui| {
            Container::new(Style::column().padding((90.0, y, 0.0, 0.0)).align(Align::Start)).show(ui, |ui| {
                let mut v = value;
                Select::new(&items).hidden_label("Many").show(ui, &mut v);
            });
        };
        t.settle(&mut ui);
        t.click("Many", &mut ui);
        let r = t.find(&format!("Row {value}"));
        assert!(r.y >= 8.0 && r.bottom() <= 292.0 && r.x >= 8.0 && r.right() <= 192.0, "{y} {value} {r:?}");
        assert!(t.semantics().iter().filter(|s| s.role == Role::ListItem).count() >= 4);
    }
}

#[test]
fn typing_filters_a_searchable_list() {
    let mut t = Harness::new(400.0, 500.0);
    let value = Cell::new(None);
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            let mut v = value.get();
            let items = ["上海 Shanghai", "北京 Beijing", "Hong Kong", "Hamburg"];
            Select::new(&items).label("City").placeholder("Choose").searchable().empty_text("No city").show(ui, &mut v);
            value.set(v);
        })
    };
    t.settle(&mut ui);
    t.click("City", &mut ui);
    assert!(t.find("Hamburg").y > t.find("City").bottom());
    t.type_text("HA", &mut ui);
    assert!(t.get("上海 Shanghai").is_some() && t.get("Hamburg").is_some());
    assert!(t.get("Hong Kong").is_none() && t.get("北京 Beijing").is_none());
    key(&mut t, NONE, Key::Down, &mut ui);
    key(&mut t, NONE, Key::Enter, &mut ui);
    assert_eq!(value.get(), Some(3));
    // The filter starts empty again. An input method works, and so does Backspace.
    t.click("City", &mut ui);
    assert!(t.get("Hong Kong").is_some());
    t.event(Event::ImePreedit { text: "bei".into(), cursor: None });
    t.step(FRAME, &mut ui);
    t.event(Event::ImeCommit("北".into()));
    t.step(FRAME, &mut ui);
    t.type_text("x", &mut ui);
    assert!(t.get("北京 Beijing").is_none());
    key(&mut t, NONE, Key::Enter, &mut ui);
    assert_eq!(value.get(), Some(3));
    key(&mut t, NONE, Key::Backspace, &mut ui);
    assert!(t.get("北京 Beijing").is_some());
    key(&mut t, NONE, Key::Enter, &mut ui);
    assert_eq!(value.get(), Some(1));
    assert!(!t.animating, "the caret is gone");
}

#[test]
fn several_options_can_be_chosen() {
    let mut t = Harness::new(400.0, 500.0);
    let chosen = RefCell::new(BTreeSet::from([1]));
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            let days = [
                SelectOption::new("Mon"),
                SelectOption::new("Tue"),
                SelectOption::new("Wed"),
                SelectOption::new("Thu"),
                SelectOption::new("Fri").enabled(false),
            ];
            MultiSelect::new(&days).label("Days").placeholder("Never").select_all("All").show(ui, &mut *chosen.borrow_mut());
        })
    };
    let text = |t: &Harness| t.get("Days").unwrap().value.unwrap_or_default();
    t.settle(&mut ui);
    assert_eq!(text(&t), "Tue");
    t.click("Days", &mut ui);
    t.click("Mon", &mut ui);
    assert_eq!(text(&t), "Mon, Tue", "in the order of the options, and still open");
    t.click("Wed", &mut ui);
    assert_eq!(text(&t), "3 selected");
    t.click("Fri", &mut ui);
    t.click("All", &mut ui);
    assert_eq!(*chosen.borrow(), BTreeSet::from([0, 1, 2, 3]));
    assert_eq!(t.get("All").unwrap().toggled, Some(true));
    t.click("All", &mut ui);
    assert!(chosen.borrow().is_empty());
    key(&mut t, NONE, Key::Down, &mut ui);
    key(&mut t, NONE, Key::Space, &mut ui);
    assert_eq!(*chosen.borrow(), BTreeSet::from([0]));
    outside(&mut t, &mut ui);
    assert!(t.get("Mon").is_none() && !t.animating);
}

#[test]
fn everything_fits_into_a_narrow_column() {
    let mut t = Harness::new(300.0, 900.0);
    let mut ui = |ui: &mut Ui| {
        Container::new(Style::column().width(240.0).gap(12.0)).show(ui, |ui| {
            let long = ["A rather long option that does not fit anywhere", "Short"];
            ui.select("A label that is also long", &mut 0usize, &long);
            Select::new(&long).show(ui, &mut 0usize);
            ui.multi_select("Several of them", &mut vec![0usize, 1], &long);
            MenuButton::new("A menu button with a long title in it").show(ui, |_| {});
            SplitButton::new("A split button with a long title in it").show(ui, |_| {});
            MenuBar::new().show(ui, |b| {
                for n in ["Document", "Edit", "Appearance", "Window", "Help"] {
                    b.menu(n, |_| {});
                }
            });
            WheelPickerGroup::new().show(ui, |ui| {
                for n in ["a", "b", "c"] {
                    WheelPicker::new(&["Something long", "x"]).label(n).show(ui, &mut 0);
                }
            });
        });
    };
    t.settle(&mut ui);
    for s in t.semantics() {
        let r = t.find(&s.label);
        assert!(r.x >= -0.5 && r.right() <= 240.5, "{} {r:?}", s.label);
    }
}

// --- WheelPicker ------------------------------------------------------------------------

#[test]
fn a_wheel_rolls_in_every_way() {
    let mut t = Harness::new(300.0, 400.0);
    let value = Cell::new(5);
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            let mut v = value.get();
            WheelPicker::from_fn(60, |i| format!("{i:02}")).label("Minute").show(ui, &mut v);
            value.set(v);
        })
    };
    t.settle(&mut ui);
    let r = t.find("Minute");
    let c = r.center();
    assert_eq!(t.get("Minute").unwrap().value.as_deref(), Some("05"));
    t.move_to(c);
    t.event(Event::Wheel(vec2(0.0, -60.0)));
    t.settle(&mut ui);
    assert_eq!(value.get(), 6);
    assert!(!t.animating);
    // A touchpad sends small steps.
    for _ in 0..6 {
        t.event(Event::Wheel(vec2(0.0, 10.0)));
        t.step(FRAME, &mut ui);
    }
    t.settle(&mut ui);
    assert_eq!(value.get(), 5);
    // Click two rows further down.
    t.click_at(vec2(c.x, r.bottom() - 18.0), &mut ui);
    assert_eq!(value.get(), 7);
    key(&mut t, NONE, Key::Up, &mut ui);
    assert_eq!(value.get(), 6);
    key(&mut t, NONE, Key::PageDown, &mut ui);
    assert_eq!(value.get(), 10);
    key(&mut t, NONE, Key::End, &mut ui);
    assert_eq!(value.get(), 59);
    key(&mut t, NONE, Key::Down, &mut ui);
    assert_eq!(value.get(), 59, "that was the last one");
    t.type_text("42", &mut ui);
    assert_eq!(value.get(), 42);
    t.settle(&mut ui);
    // Drag slowly by two rows, then rest: no throw.
    t.move_to(c);
    t.step(FRAME, &mut ui);
    t.press();
    t.step(FRAME, &mut ui);
    glide(&mut t, c, c + vec2(0.0, -68.0), 20, &mut ui);
    t.run(0.4, &mut ui);
    t.release();
    t.settle(&mut ui);
    assert_eq!(value.get(), 44);
    // A quick flick goes further than the hand.
    t.move_to(c);
    t.step(FRAME, &mut ui);
    t.press();
    t.step(FRAME, &mut ui);
    glide(&mut t, c, c + vec2(0.0, 60.0), 4, &mut ui);
    t.release();
    t.step(FRAME, &mut ui);
    let heading = value.get();
    assert!(heading < 40, "{heading}");
    t.settle(&mut ui);
    assert_eq!(value.get(), heading, "it stops where it said");
    assert!(!t.animating);
    // Changed from outside: it rolls there.
    value.set(20);
    t.step(FRAME, &mut ui);
    assert!(t.animating);
    t.settle(&mut ui);
    assert_eq!(value.get(), 20);
}

#[test]
fn wheels_go_around_and_cope_with_strange_values() {
    let mut t = Harness::new(400.0, 700.0);
    let (hour, big, days) = (Cell::new(23), Cell::new(500), Cell::new(31));
    let empty: [&str; 0] = [];
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            WheelPickerGroup::new().show(ui, |ui| {
                let mut h = hour.get();
                WheelPicker::from_fn(24, |i| i.to_string()).label("Hour").looping().show(ui, &mut h);
                hour.set(h);
                let mut b = big.get();
                WheelPicker::from_fn(days.get(), |i| i.to_string()).label("Day").rows(4).show(ui, &mut b);
                big.set(b);
            });
            WheelPicker::new(&empty).label("Empty").show(ui, &mut 3);
            WheelPicker::new(&["One"]).label("One").looping().show(ui, &mut 0);
        })
    };
    t.settle(&mut ui);
    assert_eq!(big.get(), 30, "the last one there is");
    key(&mut t, NONE, Key::Tab, &mut ui);
    key(&mut t, NONE, Key::Down, &mut ui);
    assert_eq!(hour.get(), 0);
    key(&mut t, NONE, Key::Up, &mut ui);
    key(&mut t, NONE, Key::Up, &mut ui);
    assert_eq!(hour.get(), 22);
    // Right goes on to the next wheel.
    key(&mut t, NONE, Key::Right, &mut ui);
    key(&mut t, NONE, Key::Up, &mut ui);
    assert_eq!((hour.get(), big.get()), (22, 29));
    // The month got shorter.
    days.set(28);
    t.settle(&mut ui);
    assert_eq!(big.get(), 27);
    key(&mut t, NONE, Key::Tab, &mut ui);
    for k in [Key::Down, Key::Up, Key::End, Key::PageUp] {
        key(&mut t, NONE, k, &mut ui);
    }
    t.click("Empty", &mut ui);
    t.click("One", &mut ui);
    key(&mut t, NONE, Key::Down, &mut ui);
    assert!(!t.animating);
}

#[test]
fn a_wheel_at_its_end_lets_the_page_scroll() {
    let mut t = Harness::new(300.0, 200.0);
    let value = Cell::new(1);
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().show(ui, |ui| {
            let mut v = value.get();
            WheelPicker::new(&["a", "b", "c"]).label("Wheel").show(ui, &mut v);
            value.set(v);
            ui.leaf(Node::new(Id::new("tall"), Style::row().height(600.0)));
        });
    };
    t.settle(&mut ui);
    let end = t.find("Wheel").bottom();
    t.move_to(vec2(150.0, 80.0));
    let mut turn = |t: &mut Harness| {
        t.event(Event::Wheel(vec2(0.0, -60.0)));
        t.settle(&mut ui);
    };
    turn(&mut t);
    assert_eq!(value.get(), 2);
    assert_eq!(t.find("Wheel").bottom(), end, "the page rests while the wheel turns");
    turn(&mut t);
    assert!(t.find("Wheel").bottom() < end - 30.0);
}

#[test]
fn a_select_inside_a_menu() {
    let mut t = Harness::new(500.0, 500.0);
    let value = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            MenuButton::new("Menu").show(ui, |m| {
                m.item("Item");
                m.custom(|ui| {
                    let mut v = value.get();
                    ui.select("Size", &mut v, &["Small", "Medium", "Large"]);
                    value.set(v);
                });
            });
        })
    };
    t.settle(&mut ui);
    t.click("Menu", &mut ui);
    t.click("Size", &mut ui);
    assert!(t.get("Medium").is_some());
    t.click("Large", &mut ui);
    assert_eq!(value.get(), 2);
    assert!(t.get("Medium").is_none() && t.get("Item").is_some(), "only the list closes");
    t.click("Size", &mut ui);
    key(&mut t, NONE, Key::Escape, &mut ui);
    assert!(t.get("Medium").is_none() && t.get("Item").is_some());
    outside(&mut t, &mut ui);
    assert!(t.get("Item").is_none() && !t.animating);
}

#[test]
fn a_menu_closes_when_the_window_loses_the_focus() {
    let mut t = Harness::new(400.0, 300.0);
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            MenuButton::new("Menu").show(ui, |m| {
                m.item("Item");
            });
        })
    };
    t.settle(&mut ui);
    t.click("Menu", &mut ui);
    t.window.focused = false;
    t.settle(&mut ui);
    assert!(t.get("Item").is_none());
}

// --- Together with other widgets -----------------------------------------------------

#[test]
fn a_context_menu_is_used_with_the_right_button_held_down() {
    let hits = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            ui.button("Photo").context_menu(ui, |m| {
                if m.item("Copy").clicked() {
                    hits.set(hits.get() + 1);
                }
                m.item("Paste");
            });
        })
    };
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    let p = t.find("Photo").center();
    let right = |t: &mut Harness, pressed: bool, wait: f32, ui: &mut dyn FnMut(&mut Ui)| {
        t.event(Event::PointerButton { button: synex_ui::input::PointerButton::Secondary, pressed });
        t.run(wait, ui);
    };
    // Held down for long and let go in place: the menu stays.
    t.move_to(p);
    t.step(FRAME, &mut ui);
    right(&mut t, true, 0.6, &mut ui);
    right(&mut t, false, 0.6, &mut ui);
    assert!(t.get("Copy").is_some());
    // Dragged onto an item.
    outside(&mut t, &mut ui);
    assert!(t.get("Copy").is_none());
    t.move_to(p);
    t.step(FRAME, &mut ui);
    right(&mut t, true, 0.6, &mut ui);
    let to = t.find("Copy").center();
    glide(&mut t, p, to, 10, &mut ui);
    right(&mut t, false, 0.6, &mut ui);
    assert_eq!(hits.get(), 1);
    assert!(t.get("Copy").is_none());
    // Dragged away from it.
    t.move_to(p);
    t.step(FRAME, &mut ui);
    right(&mut t, true, 0.6, &mut ui);
    glide(&mut t, p, vec2(380.0, 380.0), 10, &mut ui);
    right(&mut t, false, 0.6, &mut ui);
    assert!(t.get("Copy").is_none());
    assert_eq!(hits.get(), 1);
}

#[test]
fn escape_first_takes_back_what_was_typed_into_a_select() {
    let v = Cell::new(0usize);
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            let mut x = v.get();
            Select::new(&["Apple", "Banana", "Cherry"]).label("Fruit").searchable().show(ui, &mut x);
            v.set(x);
        })
    };
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    t.click("Fruit", &mut ui);
    t.type_text("ban", &mut ui);
    t.settle(&mut ui);
    assert!(t.get("Banana").is_some() && t.get("Cherry").is_none());
    // While text is being composed Escape belongs to the input method.
    t.event(Event::ImePreedit { text: "ch".into(), cursor: None });
    t.step(FRAME, &mut ui);
    t.event(Event::Key { key: Key::Escape, pressed: true, repeat: false });
    t.step(FRAME, &mut ui);
    t.event(Event::ImePreedit { text: "".into(), cursor: None });
    t.settle(&mut ui);
    assert!(t.get("Banana").is_some() && t.get("Cherry").is_none());
    key(&mut t, NONE, Key::Escape, &mut ui);
    assert!(t.get("Banana").is_some() && t.get("Cherry").is_some(), "all are shown again");
    // The clipboard can be searched for.
    t.ui.copy_text("cher");
    key(&mut t, Modifiers::COMMAND, Key::Char('v'), &mut ui);
    assert!(t.get("Banana").is_none() && t.get("Cherry").is_some());
    key(&mut t, NONE, Key::Escape, &mut ui);
    key(&mut t, NONE, Key::Escape, &mut ui);
    assert!(t.get("Cherry").is_none(), "closed");
    assert_eq!(v.get(), 0);
}

#[test]
fn an_open_menu_that_is_disabled_closes() {
    let (off, v, hits) = (Cell::new(false), Cell::new(0usize), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            if ui.button("Stop").clicked() {
                hits.set(hits.get() + 1);
            }
            ui.disabled(off.get(), |ui| {
                let mut x = v.get();
                ui.select("Fruit", &mut x, &["Apple", "Banana", "Cherry"]);
                v.set(x);
                MenuButton::new("Actions").show(ui, |m| {
                    m.item("Copy");
                });
            });
        })
    };
    for (button, item) in [("Fruit", "Cherry"), ("Actions", "Copy")] {
        off.set(false);
        hits.set(0);
        let mut t = Harness::new(500.0, 500.0);
        t.settle(&mut ui);
        t.click(button, &mut ui);
        assert!(t.get(item).is_some());
        // Loading starts while the list is open.
        off.set(true);
        t.settle(&mut ui);
        assert!(t.get(item).is_none());
        t.click("Stop", &mut ui);
        assert_eq!(hits.get(), 1, "nothing covers the window any more");
    }
}

/// A screen reader hears of the item the arrow keys arrive at.
#[test]
fn menus_and_lists_tell_which_item_is_current() {
    let (mut v, mut many, mut text) = (0usize, Vec::<usize>::new(), String::new());
    let words = ["One", "Two", "Three", "Four"];
    for (i, about) in [Role::Menu, Role::List, Role::List, Role::ComboBox].into_iter().enumerate() {
        let mut ui = |ui: &mut Ui| {
            page(ui, |ui| {
                match i {
                    0 => MenuButton::new("Actions").show(ui, |m| {
                        words.iter().for_each(|w| {
                            m.item(*w);
                        })
                    }),
                    1 => ui.select("Fruit", &mut v, &words),
                    2 => MultiSelect::new(&words).label("Fruit").show(ui, &mut many),
                    _ => ComboBox::new(&words).label("City").show(ui, &mut text).response,
                };
            });
        };
        let mut t = Harness::new(500.0, 500.0);
        t.settle(&mut ui);
        key(&mut t, NONE, Key::Tab, &mut ui);
        key(&mut t, NONE, if i < 3 { Key::Enter } else { Key::Down }, &mut ui);
        let mut heard = Vec::new();
        for _ in 0..3 {
            key(&mut t, NONE, Key::Down, &mut ui);
            let s = t.semantics().into_iter().find(|s| s.role == about).unwrap();
            assert_eq!(t.id_of(&s.label), t.ui.focused());
            heard.push(words.iter().position(|w| s.active.is_some() && t.id_of(w) == s.active));
        }
        heard.dedup();
        assert!(heard.len() == 3 && !heard.contains(&None), "{about:?}: {heard:?}");
    }
}

/// Two controls with the same label work as soon as they have ids, or stand in scopes of their own.
#[test]
fn an_id_can_be_given_to_every_kind_of_select() {
    let ids = ["a", "b", "c", "d", "e"].map(Id::new);
    let (mut v, mut many, mut row) = (0usize, vec![true], 0usize);
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            Select::new(&["One"]).label("Select").id(ids[0]).show(ui, &mut v);
            MultiSelect::new(&["One"]).label("Many").id(ids[1]).show(ui, &mut many);
            WheelPicker::new(&["One"]).label("Wheel").id(ids[2]).show(ui, &mut row);
            MenuButton::new("Menu").small().id(ids[3]).show(ui, |_| {});
            SplitButton::new("Save").large().id(ids[4]).show(ui, |_| {});
        })
    };
    let mut t = Harness::new(500.0, 500.0);
    t.settle(&mut ui);
    let names = ["Select", "Many", "Wheel", "Menu"];
    assert_eq!(names.map(|n| t.id_of(n)), [0, 1, 2, 3].map(|i| Some(ids[i])));
    assert!(t.ui.rect_of(ids[4]).is_some());
}

/// The wheel turns a page. A picker that comes under the pointer on the way must not take it.
#[test]
fn a_wheel_that_scrolls_by_does_not_turn() {
    let area = Id::new("page");
    let row = Cell::new(2usize);
    let names: Vec<String> = (0..30).map(|i| format!("row {i}")).collect();
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().id(area).fill().show(ui, |ui| {
            (0..16).for_each(|i| ui.label(format!("above {i}")));
            let mut r = row.get();
            WheelPicker::new(&names).label("Row").show(ui, &mut r);
            row.set(r);
            (0..60).for_each(|i| ui.label(format!("below {i}")));
        });
    };
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    t.move_to(vec2(120.0, 200.0));
    t.settle(&mut ui);
    assert!(t.ui.rect_of(t.id_of("Row").unwrap()).unwrap().y > 200.0);
    for _ in 0..12 {
        t.event(Event::Wheel(vec2(0.0, -50.0)));
        t.run(0.05, &mut ui);
    }
    t.settle(&mut ui);
    assert_eq!((t.ui.scroll_offset(area).y, row.get()), (600.0, 2));
    // Someone who points at it means it.
    t.ui.scroll_to(area, vec2(0.0, 300.0));
    t.settle(&mut ui);
    t.move_to(t.find("Row").center());
    t.event(Event::Wheel(vec2(0.0, -60.0)));
    t.settle(&mut ui);
    assert_eq!((t.ui.scroll_offset(area).y, row.get()), (300.0, 3));
}

#[test]
fn a_disabled_wheel_does_not_turn() {
    let mut row = 3usize;
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            WheelPicker::new(&["a", "b", "c", "d", "e", "f"]).label("Row").enabled(false).show(ui, &mut row);
        })
    };
    let mut t = Harness::new(300.0, 300.0);
    t.settle(&mut ui);
    t.move_to(t.find("Row").center());
    t.run(0.5, &mut ui);
    t.event(Event::Wheel(vec2(0.0, -70.0)));
    t.settle(&mut ui);
    assert_eq!(row, 3);
}

#[test]
fn a_menu_bar_tells_its_title_and_can_be_disabled() {
    let (off, text) = (Cell::new(false), RefCell::new(String::new()));
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            ui.disabled(off.get(), |ui| {
                MenuBar::new().show(ui, |bar| {
                    bar.menu("File", |m| m.item("Open").clicked());
                    bar.menu("View", |m| m.item("Grid").clicked());
                });
            });
            TextField::new().label("Name").show(ui, &mut text.borrow_mut());
        })
    };
    let mut t = Harness::new(500.0, 400.0);
    t.settle(&mut ui);
    key(&mut t, NONE, Key::F(10), &mut ui);
    assert_eq!(t.ui.focused(), t.id_of("Menu bar"));
    assert_eq!(t.get("Menu bar").unwrap().active, t.id_of("File"));
    key(&mut t, NONE, Key::Right, &mut ui);
    assert_eq!(t.get("Menu bar").unwrap().active, t.id_of("View"));
    // A disabled one leaves the keyboard alone.
    off.set(true);
    t.click("Name", &mut ui);
    let field = t.ui.focused();
    key(&mut t, NONE, Key::F(10), &mut ui);
    t.event(Event::Modifiers(Modifiers::ALT));
    t.event(Event::Key { key: Key::Char('f'), pressed: true, repeat: false });
    t.step(FRAME, &mut ui);
    assert!(t.get("Open").is_none());
    t.event(Event::Modifiers(NONE));
    t.settle(&mut ui);
    assert!(field.is_some() && t.ui.focused() == field);
}

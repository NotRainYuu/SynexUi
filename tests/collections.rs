//! Accordions, split views, trees, lists, tables, carousels and pictures.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use synex_ui::input::Event;
use synex_ui::{prelude::*, testing::Harness};

const FRAME: f32 = 1.0 / 60.0;
const NONE: Modifiers = Modifiers::NONE;

fn page<R>(ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
    Container::new(Style::column().fill().padding(20.0).gap(10.0)).show(ui, f)
}

fn idle(t: &Harness) {
    assert!(!t.animating, "still repainting");
}

fn hold(t: &mut Harness, at: Vec2, ui: &mut dyn FnMut(&mut Ui)) {
    t.move_to(at);
    t.step(FRAME, ui);
    t.press();
    t.step(FRAME, ui);
}

fn double_click(t: &mut Harness, at: Vec2, ui: &mut dyn FnMut(&mut Ui)) {
    for _ in 0..2 {
        hold(t, at, ui);
        t.release();
        t.step(FRAME, ui);
    }
    t.settle(ui);
}

fn click_with(t: &mut Harness, m: Modifiers, label: &str, ui: &mut dyn FnMut(&mut Ui)) {
    t.event(Event::Modifiers(m));
    t.click(label, ui);
    t.event(Event::Modifiers(NONE));
    t.step(FRAME, ui);
}

// --- Accordion ------------------------------------------------------------------

#[test]
fn collapsible_opens_to_the_height_of_its_content() {
    let mut t = Harness::new(400.0, 400.0);
    let (open, built) = (Cell::new(false), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            let mut o = open.get();
            let r = Collapsible::new("Advanced").show(ui, &mut o, |ui| {
                built.set(built.get() + 1);
                ui.canvas(50.0, 120.0, Sense::HOVER, |_, _| {});
                ui.label("inside");
            });
            assert_eq!(r.changed, o != open.get());
            open.set(o);
            ui.label("below");
        })
    };
    t.settle(&mut ui);
    assert_eq!(built.get(), 0, "nothing is built while closed");
    let closed = t.find("below").y;
    t.click("Advanced", &mut ui);
    assert!(open.get());
    idle(&t);
    let opened = t.find("below").y;
    assert!(opened > closed + 130.0 && opened > t.find("inside").bottom());
    assert_eq!(t.get("Advanced").unwrap().expanded, Some(true));

    // Turning around halfway never jumps.
    let mut last = opened;
    for on in [false, true, false] {
        open.set(on);
        for _ in 0..5 {
            t.step(FRAME, &mut ui);
            let y = t.find("below").y;
            assert!((y - last).abs() < 45.0, "jumped from {last} to {y}");
            last = y;
        }
    }
    t.settle(&mut ui);
    assert_eq!(t.find("below").y, closed);
    let n = built.get();
    t.run(0.2, &mut ui);
    assert_eq!(built.get(), n);
    // By keyboard.
    t.key(NONE, Key::Tab, &mut ui);
    t.key(NONE, Key::Enter, &mut ui);
    assert!(open.get());
}

#[test]
fn accordion_keeps_one_section_open() {
    let mut t = Harness::new(400.0, 500.0);
    let open = RefCell::new(AccordionOpen::default().with("A"));
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            Accordion::new().exclusive().show(ui, &mut open.borrow_mut(), |a| {
                for name in ["A", "B", "C"] {
                    a.section(name, |ui| ui.label(format!("in {name}")));
                }
            });
        })
    };
    t.settle(&mut ui);
    t.find("in A");
    t.click("B", &mut ui);
    assert!(t.get("in A").is_none());
    t.find("in B");
    // Arrow keys go from heading to heading.
    t.key(NONE, Key::Down, &mut ui);
    t.key(NONE, Key::Enter, &mut ui);
    t.settle(&mut ui);
    t.find("in C");
    assert!(t.get("in B").is_none());
    t.click("C", &mut ui);
    assert!(!open.borrow().is_open("C"));
    idle(&t);
}

#[test]
fn collapse_animates_anything() {
    let mut t = Harness::new(300.0, 300.0);
    let open = Cell::new(true);
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            assert!(ui.collapse("x", open.get(), |ui| ui.label("content")).is_some() || !open.get());
            ui.collapse("empty", true, |_| {});
            ui.label("below");
        })
    };
    t.settle(&mut ui);
    let y = t.find("below").y;
    open.set(false);
    t.settle(&mut ui);
    assert!(t.get("content").is_none() && t.find("below").y < y);
    idle(&t);
}

// --- Split ------------------------------------------------------------------------

#[test]
fn split_is_dragged_reset_and_collapsed() {
    let mut t = Harness::new(626.0, 300.0);
    let (v, id) = (Cell::new(0.5f32), Id::new("split"));
    let mut ui = |ui: &mut Ui| {
        let mut x = v.get();
        let r = Split::horizontal().id(id).min_sizes(100.0, 150.0).collapsible(true, false).default_value(0.4).show(
            ui,
            &mut x,
            |ui| ui.label("left"),
            |ui| ui.label("right"),
        );
        assert_eq!(r.changed, x != v.get());
        v.set(x);
    };
    t.settle(&mut ui);
    let mid = |t: &Harness| t.find("Divider").center();
    assert!((mid(&t).x - 313.0).abs() < 1.0);
    let c = mid(&t);
    t.drag(c, c - vec2(100.0, 0.0), &mut ui);
    assert!((mid(&t).x - 213.0).abs() < 1.5, "{:?}", mid(&t));
    // Not below the least size of the other side.
    let c = mid(&t);
    t.drag(c, c + vec2(900.0, 0.0), &mut ui);
    assert!((626.0 - mid(&t).x - 150.0).abs() < 10.0, "{:?}", mid(&t));
    let c = mid(&t);
    double_click(&mut t, c, &mut ui);
    assert!((v.get() - 0.4).abs() < 0.001, "a double click resets, {}", v.get());
    // Far beyond the least size it closes.
    let c = mid(&t);
    t.drag(c, vec2(10.0, c.y), &mut ui);
    assert_eq!(v.get(), 0.0);
    assert!(t.get("left").is_none(), "not built while closed");
    idle(&t);
    // The keyboard opens it again.
    t.key(NONE, Key::Tab, &mut ui);
    t.key(NONE, Key::Enter, &mut ui);
    t.settle(&mut ui);
    assert!(v.get() > 0.1);
    let before = v.get();
    t.key(NONE, Key::Right, &mut ui);
    assert!(v.get() > before);
    t.key(NONE, Key::Home, &mut ui);
    t.settle(&mut ui);
    assert!(t.find("Divider").x >= 99.0);
}

#[test]
fn split_survives_strange_values() {
    for value in [f32::NAN, f32::INFINITY, -3.0, 7.0, 0.0] {
        for pixels in [false, true] {
            let mut t = Harness::new(200.0, 60.0);
            let mut v = value;
            let mut w = 0.5;
            let mut ui = |ui: &mut Ui| {
                let s = Split::vertical().min_sizes(500.0, f32::NAN);
                let s = if pixels { s.pixels() } else { s };
                s.show(ui, &mut v, |ui| ui.label("a"), |ui| {
                    Split::horizontal().min_sizes(90.0, 20.0).show(ui, &mut w, |ui| ui.label("b"), |ui| ui.label("c"));
                });
            };
            t.settle(&mut ui);
            t.drag(vec2(100.0, 30.0), vec2(100.0, 500.0), &mut ui);
            t.resize(0.0, 0.0);
            t.settle(&mut ui);
            t.resize(300.0, 300.0);
            t.settle(&mut ui);
            idle(&t);
        }
    }
}

// --- Tree -------------------------------------------------------------------------

fn sample(t: &mut TreeUi<&'static str>) {
    t.branch(TreeItem::new("src", "src").start_open(), |t| {
        t.leaf(TreeItem::new("main", "main.rs"));
        t.branch(TreeItem::new("ui", "ui"), |t| {
            t.leaf(TreeItem::new("button", "button.rs"));
            t.leaf(TreeItem::new("tree", "tree.rs"));
        });
    });
    t.leaf(TreeItem::new("readme", "readme.md"));
}

#[test]
fn tree_works_with_the_keyboard() {
    let mut t = Harness::new(400.0, 500.0);
    let selected = Cell::new(None);
    let log = RefCell::new(Vec::new());
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            let mut s = selected.get();
            let r = Tree::new().show(ui, &mut s, sample);
            assert_eq!(r.response.changed, s != selected.get());
            selected.set(s);
            log.borrow_mut().extend(r.toggled.map(|(k, on)| format!("{k} {on}")));
            log.borrow_mut().extend(r.activated.map(|k| format!("open {k}")));
        })
    };
    t.settle(&mut ui);
    assert!(t.get("button.rs").is_none(), "children are only added when needed");
    t.key(NONE, Key::Tab, &mut ui);
    assert_eq!(selected.get(), Some("src"));
    t.key(NONE, Key::Down, &mut ui);
    t.key(NONE, Key::Down, &mut ui);
    assert_eq!(selected.get(), Some("ui"));
    t.key(NONE, Key::Right, &mut ui);
    t.settle(&mut ui);
    t.find("button.rs");
    t.key(NONE, Key::Right, &mut ui);
    assert_eq!(selected.get(), Some("button"));
    t.key(NONE, Key::Enter, &mut ui);
    t.key(NONE, Key::Left, &mut ui);
    assert_eq!(selected.get(), Some("ui"));
    t.key(NONE, Key::End, &mut ui);
    assert_eq!(selected.get(), Some("readme"));
    t.key(NONE, Key::Home, &mut ui);
    assert_eq!(selected.get(), Some("src"));
    t.type_text("tr", &mut ui);
    t.step(FRAME, &mut ui);
    assert_eq!(selected.get(), Some("tree"));
    t.run(1.0, &mut ui);
    // The same letter goes on to the next match.
    t.type_text("m", &mut ui);
    assert_eq!(selected.get(), Some("main"));
    // Folding what contains the selected row selects the row that is left.
    t.click("tree.rs", &mut ui);
    let y = t.find("src").center().y;
    t.click_at(vec2(36.0, y), &mut ui);
    assert_eq!(selected.get(), Some("src"));
    assert!(t.get("main.rs").is_none());
    assert_eq!(*log.borrow(), ["ui true", "open button", "src false"]);
    idle(&t);
}

#[test]
fn tree_unfolds_smoothly_and_by_double_click() {
    let mut t = Harness::new(400.0, 500.0);
    let mut selected = None;
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            Tree::new().show(ui, &mut selected, sample);
        })
    };
    t.settle(&mut ui);
    let p = t.find("ui").center();
    let before = t.find("readme.md").y;
    t.click_at(p, &mut ui);
    assert!(t.get("tree.rs").is_none(), "one click only selects");
    for _ in 0..2 {
        hold(&mut t, p, &mut ui);
        t.release();
        t.step(FRAME, &mut ui);
    }
    let mut last = t.find("readme.md").y;
    for _ in 0..30 {
        t.step(FRAME, &mut ui);
        let y = t.find("readme.md").y;
        assert!((y - last).abs() < 16.0);
        last = y;
    }
    t.settle(&mut ui);
    assert!((t.find("readme.md").y - before - 60.0).abs() < 0.6);
    idle(&t);
}

#[test]
fn large_and_odd_trees() {
    let mut t = Harness::new(300.0, 300.0);
    let selected = Cell::new(Some(0usize));
    let trailing = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            ui.scroll(|ui| {
                let mut s = selected.get();
                Tree::new().row_height(f32::NAN).indent(-4.0).show(ui, &mut s, |t| {
                    for i in 0..100 {
                        t.branch(TreeItem::new(i * 1000, &format!("folder {i}")).start_open(), |t| {
                            for k in 1..=100 {
                                t.leaf(TreeItem::new(i * 1000 + k, &format!("file {i}/{k}")).trailing(|_| trailing.set(trailing.get() + 1)));
                            }
                        });
                    }
                    // The same key twice must not break anything.
                    t.leaf(TreeItem::new(500_000, ""));
                    t.leaf(TreeItem::new(500_000, ""));
                    t.leaf(TreeItem::new(600_000, "last"));
                });
                selected.set(s);
            })
        })
    };
    t.settle(&mut ui);
    trailing.set(0);
    t.step(FRAME, &mut ui);
    assert!((3..30).contains(&trailing.get()), "only visible rows are built, {}", trailing.get());
    t.click("file 0/3", &mut ui);
    assert_eq!(selected.get(), Some(3));
    t.key(NONE, Key::End, &mut ui);
    t.settle(&mut ui);
    assert_eq!(selected.get(), Some(600_000));
    t.key(NONE, Key::PageUp, &mut ui);
    t.settle(&mut ui);
    assert!(selected.get().is_some_and(|s| s > 99_050));
    t.find(&format!("file 99/{}", selected.get().unwrap() - 99_000));
    idle(&t);
}

// --- List -------------------------------------------------------------------------

#[test]
fn list_selects_one() {
    let mut t = Harness::new(300.0, 400.0);
    let (selected, activated) = (Cell::new(None), Cell::new(None));
    let items = ["a", "b", "c"];
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            let mut s = selected.get();
            let r = List::new().show(ui, &mut s, &items, |i| *i, |ui, i, _| ListRow::new(*i).show(ui));
            assert_eq!(r.response.changed, s != selected.get());
            selected.set(s);
            activated.set(r.activated.or(activated.get()));
        })
    };
    t.settle(&mut ui);
    t.click("b", &mut ui);
    assert_eq!(selected.get(), Some("b"));
    assert_eq!(t.get("b").unwrap().toggled, Some(true));
    t.key(NONE, Key::Down, &mut ui);
    assert_eq!(selected.get(), Some("c"));
    t.key(NONE, Key::Down, &mut ui);
    assert_eq!(selected.get(), Some("c"));
    t.key(NONE, Key::Home, &mut ui);
    assert_eq!(selected.get(), Some("a"));
    assert_eq!(activated.get(), None);
    t.key(NONE, Key::Enter, &mut ui);
    assert_eq!(activated.get(), Some(0));
    t.settle(&mut ui);
    idle(&t);
}

#[test]
fn list_selects_many() {
    let mut t = Harness::new(300.0, 400.0);
    let selected = RefCell::new(BTreeSet::new());
    let items = [1, 2, 3, 4, 5];
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            List::new().show(ui, &mut *selected.borrow_mut(), &items, |i| *i, |ui, i, _| ListRow::new(format!("row {i}")).show(ui));
        })
    };
    let is = |v: &[i32]| assert_eq!(selected.borrow().iter().copied().collect::<Vec<_>>(), v);
    t.settle(&mut ui);
    t.click("row 2", &mut ui);
    is(&[2]);
    click_with(&mut t, Modifiers::CTRL, "row 5", &mut ui);
    is(&[2, 5]);
    click_with(&mut t, Modifiers::CTRL, "row 2", &mut ui);
    is(&[5]);
    t.click("row 2", &mut ui);
    click_with(&mut t, Modifiers::SHIFT, "row 4", &mut ui);
    is(&[2, 3, 4]);
    click_with(&mut t, Modifiers::SHIFT, "row 1", &mut ui);
    is(&[1, 2]);
    t.key(Modifiers::CTRL, Key::Char('a'), &mut ui);
    is(&[1, 2, 3, 4, 5]);
    t.key(NONE, Key::Down, &mut ui);
    is(&[2]);
    t.key(Modifiers::SHIFT, Key::Down, &mut ui);
    is(&[2, 3]);
    t.settle(&mut ui);
    idle(&t);
}

#[test]
fn list_rows_are_dragged_and_keep_their_state() {
    let mut t = Harness::new(300.0, 400.0);
    let items = RefCell::new(vec!["a", "b", "c", "d"]);
    let selected = Cell::new(Some("b"));
    let count = Id::new("count");
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            let mut s = selected.get();
            let now = items.borrow().clone();
            let r = List::new().reorderable().show(ui, &mut s, &now, |i| *i, |ui, i, _| {
                // State that belongs to a row: how often it was built.
                let id = ui.make_id("state");
                let mut n: (u32, &str) = ui.state(id);
                n = if n.0 == 0 { (1, i) } else { (n.0 + 1, n.1) };
                assert_eq!(n.1, *i, "the state of another row");
                ui.set_state(id, n);
                ui.set_state(count.with(i), n.0);
                ListRow::new(*i).grip().show(ui);
            });
            if let Some(m) = r.moved {
                m.apply(&mut items.borrow_mut());
            }
            selected.set(s);
        })
    };
    t.settle(&mut ui);
    let (from, row) = (t.find("a").center(), t.find("b").y - t.find("a").y);
    hold(&mut t, from, &mut ui);
    for i in 1..=10 {
        t.move_to(from + vec2(0.0, row * 0.2 * i as f32));
        t.step(FRAME, &mut ui);
    }
    t.run(0.5, &mut ui);
    assert!(t.find("b").y < from.y, "the neighbours made room");
    assert_eq!(*items.borrow(), ["a", "b", "c", "d"], "nothing is moved before it is dropped");
    t.release();
    let y = t.find("a").y;
    t.step(FRAME, &mut ui);
    assert!((t.find("a").y - y).abs() < 6.0, "it goes on from the hand");
    t.settle(&mut ui);
    assert_eq!(*items.borrow(), ["b", "c", "a", "d"]);
    assert_eq!(selected.get(), Some("a"), "the selection follows the row");
    assert!(t.find("c").y < t.find("a").y && t.find("a").y < t.find("d").y);
    idle(&t);
}

#[test]
fn list_rows_come_and_go() {
    let mut t = Harness::new(300.0, 400.0);
    let items = RefCell::new(vec![1, 2, 3]);
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            let now = items.borrow().clone();
            List::new().empty(icons::LIST, "nothing", "").show(ui, &mut (), &now, |i| *i, |ui, i, _| ListRow::new(format!("row {i}")).show(ui));
            ui.label("below");
        })
    };
    t.settle(&mut ui);
    let y = t.find("below").y;
    items.borrow_mut().insert(1, 9);
    t.step(FRAME, &mut ui);
    assert!(t.find("below").y - y < 12.0, "it makes room bit by bit");
    t.settle(&mut ui);
    let row = t.find("below").y - y;
    assert!(row > 30.0 && t.find("row 9").y < t.find("row 2").y);
    items.borrow_mut().remove(0);
    t.step(FRAME, &mut ui);
    t.find("row 1"); // Still sliding out.
    t.settle(&mut ui);
    assert!(t.get("row 1").is_none());
    assert!((t.find("below").y - y).abs() < 0.6);
    items.borrow_mut().clear();
    t.settle(&mut ui);
    t.find("nothing");
    idle(&t);
    // Everything at once, over and over.
    for k in 0..40 {
        *items.borrow_mut() = (0..(k * 7) % 12).map(|i| (i * 5 + k) % 6).collect();
        t.run(0.05, &mut ui);
    }
    t.settle(&mut ui);
    idle(&t);
}

#[test]
fn long_lists_build_only_what_is_visible() {
    let mut t = Harness::new(300.0, 300.0);
    let items: Vec<usize> = (0..10_000).collect();
    let (selected, built) = (Cell::new(Some(0)), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            ui.scroll(|ui| {
                let mut s = selected.get();
                List::new().show(ui, &mut s, &items, |i| *i, |ui, i, _| {
                    built.set(built.get() + 1);
                    ListRow::new(format!("row {i}")).show(ui)
                });
                selected.set(s);
            })
        })
    };
    t.settle(&mut ui);
    built.set(0);
    t.step(FRAME, &mut ui);
    assert!(built.get() < 30, "{}", built.get());
    t.click("row 1", &mut ui);
    t.key(NONE, Key::End, &mut ui);
    t.settle(&mut ui);
    assert_eq!(selected.get(), Some(9_999));
    t.find("row 9999");
    idle(&t);
}

#[test]
fn virtual_list_jumps_and_keeps_its_headings() {
    let mut t = Harness::new(300.0, 300.0);
    let (selected, built, list) = (Cell::new(None), Cell::new(0), Id::new("list"));
    let sections = [VirtualSection::new(50_000, "second"), VirtualSection::new(0, "first"), VirtualSection::new(900_000, "never")];
    let jump = Cell::new(None);
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            if let Some(row) = jump.take() {
                ui.scroll_to_row(list, row);
            }
            let mut s = selected.get();
            let r = VirtualList::new(100_000).id(list).row_height(30.0).sections(&sections).show(ui, &mut s, |ui, i| {
                built.set(built.get() + 1);
                ListRow::new(format!("row {i}")).show(ui)
            });
            assert!(r.first <= r.last && r.last <= 100_000);
            selected.set(s);
        })
    };
    t.settle(&mut ui);
    built.set(0);
    t.step(FRAME, &mut ui);
    assert!((5..25).contains(&built.get()), "{}", built.get());
    t.find("first");
    jump.set(Some(50_002));
    t.settle(&mut ui);
    t.find("row 50002");
    t.find("second");
    t.click("row 50001", &mut ui);
    assert_eq!(selected.get(), Some(50_001));
    t.key(NONE, Key::Down, &mut ui);
    assert_eq!(selected.get(), Some(50_002));
    jump.set(Some(usize::MAX));
    t.settle(&mut ui);
    t.find("row 99999");
    t.key(NONE, Key::Home, &mut ui);
    t.settle(&mut ui);
    assert_eq!(selected.get(), Some(0));
    assert!(t.find("row 0").y >= t.find("first").bottom() - 1.0, "not below the heading");
    idle(&t);
}

#[test]
fn virtual_list_measures_rows() {
    let mut t = Harness::new(300.0, 300.0);
    let (list, jump, count) = (Id::new("list"), Cell::new(None), Cell::new(1000));
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            if let Some(row) = jump.take() {
                ui.scroll_to_row(list, row);
            }
            VirtualList::new(count.get()).id(list).measured(20.0).show(ui, &mut (), |ui, i| {
                ui.canvas(20.0, 20.0 + (i % 5) as f32 * 15.0, Sense::HOVER, |_, _| {});
                ui.label(format!("row {i}"));
            });
        })
    };
    t.settle(&mut ui);
    jump.set(Some(500));
    t.settle(&mut ui);
    let y = t.find("row 500").y;
    assert!((60.0..240.0).contains(&y), "{y}");
    idle(&t);
    // Rows above the view turn out taller than expected: what is visible stays put.
    t.move_to(vec2(150.0, 150.0));
    let mut last = t.find("row 500").y;
    for _ in 0..12 {
        t.event(Event::Wheel(vec2(0.0, 10.0)));
        t.step(FRAME, &mut ui);
        let y = t.find("row 500").y;
        assert!(y >= last - 0.6 && y - last < 14.0, "from {last} to {y}");
        last = y;
    }
    count.set(3);
    t.settle(&mut ui);
    t.find("row 0");
    count.set(0);
    t.settle(&mut ui);
    idle(&t);
}

// --- Table ------------------------------------------------------------------------

#[test]
fn table_sorts_resizes_and_selects() {
    let mut t = Harness::new(640.0, 300.0);
    let items = RefCell::new(vec![(1, "pear"), (2, "apple"), (3, "fig")]);
    let (sort, selected, id) = (Cell::new(None), Cell::new(Some(3)), Id::new("table"));
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            let mut s = selected.get();
            let now = items.borrow().clone();
            let table = Table::new().id(id).column(TableColumn::new("Name").sortable()).column(TableColumn::new("Id").width(100.0).sortable());
            let r = table.sort(sort.get()).show(ui, &mut s, &now, |i| i.0, |ui, i, c| ui.table_text(if c == 0 { i.1.to_string() } else { format!("#{}", i.0) }));
            selected.set(s);
            if let Some(by) = r.sorted {
                sort.set(Some(by));
                items.borrow_mut().sort_by(|a, b| by.order(if by.column == 0 { a.1.cmp(b.1) } else { a.0.cmp(&b.0) }));
            }
        })
    };
    t.settle(&mut ui);
    let y = t.find("pear").y;
    t.click("Name", &mut ui);
    assert_eq!(sort.get(), Some(TableSort::ascending(0)));
    assert!(t.find("apple").y < t.find("fig").y && t.find("fig").y < t.find("pear").y);
    // Rows glide, nothing jumps.
    let p = t.find("Name").center();
    let before = t.find("pear").y;
    hold(&mut t, p, &mut ui);
    t.release();
    t.step(FRAME, &mut ui);
    t.step(FRAME, &mut ui);
    assert!((t.find("pear").y - before).abs() < 25.0);
    t.settle(&mut ui);
    assert_eq!(sort.get(), Some(TableSort { column: 0, descending: true }));
    assert_eq!(t.get("Name").unwrap().value.as_deref(), Some("descending"));
    assert!((t.find("pear").y - y).abs() < 0.6);
    assert_eq!(selected.get(), Some(3), "the selection belongs to the item");
    t.click("apple", &mut ui);
    assert_eq!(selected.get(), Some(2));
    t.key(NONE, Key::Up, &mut ui);
    assert_eq!(selected.get(), Some(3));

    // Drag the edge between the columns, then fit it to the text.
    let edge = t.find("Id");
    let from = vec2(edge.x, edge.center().y);
    t.drag(from, from - vec2(200.0, 0.0), &mut ui);
    assert!((t.find("Id").x - edge.x + 200.0).abs() < 1.5, "{} {}", t.find("Id").x, edge.x);
    assert_eq!(sort.get(), Some(TableSort { column: 0, descending: true }), "dragging does not sort");
    let at = vec2(t.find("Id").x, from.y);
    double_click(&mut t, at, &mut ui);
    assert!(t.find("Id").x < 160.0, "{}", t.find("Id").x);
    idle(&t);
}

#[test]
fn tables_of_every_size() {
    let mut t = Harness::new(400.0, 300.0);
    let many: Vec<usize> = (0..100_000).collect();
    let (cells, count, columns, selected) = (Cell::new(0), Cell::new(100_000), Cell::new(3), RefCell::new(BTreeSet::new()));
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            let wide = [TableColumn::new("").width(f32::NAN), TableColumn::new("Wide").width(900.0), TableColumn::new("Fit").fit().min_width(-5.0)];
            Table::new().columns(wide.into_iter().take(columns.get())).lines().empty(icons::LIST, "no rows", "").show(
                ui,
                &mut *selected.borrow_mut(),
                &many[..count.get()],
                |i| *i,
                |ui, i, c| {
                    cells.set(cells.get() + 1);
                    ui.table_text(format!("{i}/{c}"))
                },
            );
        })
    };
    t.settle(&mut ui);
    cells.set(0);
    t.step(FRAME, &mut ui);
    assert!(cells.get() < 60, "{}", cells.get());
    t.click("2/0", &mut ui);
    assert!(selected.borrow().contains(&2));
    t.key(NONE, Key::End, &mut ui);
    t.settle(&mut ui);
    t.find("99999/0");
    // Too wide, so it scrolls sideways, with the wheel as well.
    for _ in 0..20 {
        t.event(Event::Wheel(vec2(-120.0, 0.0)));
        t.step(FRAME, &mut ui);
    }
    t.settle(&mut ui);
    t.find("99999/2");
    idle(&t);
    count.set(0);
    t.settle(&mut ui);
    t.find("no rows");
    columns.set(0);
    t.settle(&mut ui);
    count.set(5);
    t.settle(&mut ui);
    columns.set(2);
    t.settle(&mut ui);
    t.find("1/0");
    idle(&t);
}

// --- Carousel -----------------------------------------------------------------------

struct Slides {
    index: Cell<usize>,
    count: Cell<usize>,
    endless: bool,
    auto: Option<f32>,
    clicks: Cell<u32>,
}

impl Slides {
    fn new(count: usize) -> Self {
        Slides { index: Cell::new(0), count: Cell::new(count), endless: false, auto: None, clicks: Cell::new(0) }
    }
    fn show(&self, ui: &mut Ui) {
        page(ui, |ui| {
            let mut c = Carousel::new(self.count.get()).card_height(100.0);
            if self.endless {
                c = c.endless();
            }
            if let Some(secs) = self.auto {
                c = c.auto_advance(secs);
            }
            let mut i = self.index.get();
            let r = c.show(ui, &mut i, |ui, i| {
                if ui.button(format!("card {i}")).clicked {
                    self.clicks.set(self.clicks.get() + 1);
                }
            });
            assert!(!r.changed || i != self.index.get() || self.count.get() < 2);
            self.index.set(i);
        })
    }
}

#[test]
fn carousel_follows_the_pointer_and_snaps() {
    let mut t = Harness::new(400.0, 200.0);
    let s = Slides::new(5);
    let mut ui = |ui: &mut Ui| s.show(ui);
    t.settle(&mut ui);
    idle(&t);
    let from = vec2(250.0, 100.0);
    let x = t.find("card 0").center().x;
    hold(&mut t, from, &mut ui);
    for i in 1..=10 {
        t.move_to(from - vec2(8.0 * i as f32, 0.0));
        t.step(FRAME, &mut ui);
    }
    assert!((t.find("card 0").center().x - (x - 80.0)).abs() < 14.0, "it sticks to the pointer");
    t.release();
    t.settle(&mut ui);
    assert_eq!(s.index.get(), 1, "a quick flick goes on by itself");
    // The same press on a button inside a card does not press it.
    let from = t.find("card 1").center();
    t.drag(from, from - vec2(200.0, 0.0), &mut ui);
    assert_eq!((s.index.get(), s.clicks.get()), (2, 0));
    t.click("card 2", &mut ui);
    assert_eq!(s.clicks.get(), 1);
    // It gives only a little at the end.
    s.index.set(4);
    t.settle(&mut ui);
    let x = t.find("card 4").center().x;
    hold(&mut t, vec2(350.0, 100.0), &mut ui);
    for i in 1..=10 {
        t.move_to(vec2(350.0 - 33.0 * i as f32, 100.0));
        t.step(FRAME, &mut ui);
    }
    assert!(x - t.find("card 4").center().x < 130.0);
    t.release();
    t.settle(&mut ui);
    assert_eq!(s.index.get(), 4);
    assert!((t.find("card 4").center().x - x).abs() < 0.6);
    idle(&t);
}

#[test]
fn carousel_keys_dots_and_wheel() {
    let mut t = Harness::new(400.0, 200.0);
    let mut s = Slides::new(4);
    s.endless = true;
    let mut ui = |ui: &mut Ui| s.show(ui);
    t.settle(&mut ui);
    t.key(NONE, Key::Tab, &mut ui);
    t.key(NONE, Key::Left, &mut ui);
    assert_eq!(s.index.get(), 3, "endless");
    t.settle(&mut ui);
    assert!((t.find("card 3").center().x - 200.0).abs() < 120.0);
    t.key(NONE, Key::Right, &mut ui);
    t.key(NONE, Key::Right, &mut ui);
    assert_eq!(s.index.get(), 1);
    t.key(NONE, Key::End, &mut ui);
    assert_eq!(s.index.get(), 3);
    t.key(NONE, Key::Home, &mut ui);
    t.settle(&mut ui);
    // The last dot, below the middle.
    t.click_at(vec2(200.0 + 28.0, 138.0), &mut ui);
    assert_eq!(s.index.get(), 3);
    t.move_to(vec2(200.0, 60.0));
    t.step(FRAME, &mut ui);
    t.event(Event::Wheel(vec2(60.0, 0.0)));
    t.settle(&mut ui);
    assert_eq!(s.index.get(), 2);
    t.click("Next", &mut ui);
    assert_eq!(s.index.get(), 3);
    idle(&t);
}

#[test]
fn carousel_goes_on_by_itself() {
    let mut t = Harness::new(400.0, 200.0);
    let mut s = Slides::new(3);
    s.auto = Some(1.0);
    let mut ui = |ui: &mut Ui| s.show(ui);
    t.run(0.8, &mut ui);
    assert_eq!(s.index.get(), 0);
    idle(&t);
    t.run(0.5, &mut ui);
    assert_eq!(s.index.get(), 1);
    t.move_to(vec2(200.0, 60.0));
    t.run(3.0, &mut ui);
    assert_eq!(s.index.get(), 1, "it waits for the pointer to leave");
    t.event(Event::PointerLeft);
    t.run(2.3, &mut ui);
    assert_eq!(s.index.get(), 0, "starts again after the last");
    t.ui.set_reduced_motion(true);
    t.run(3.0, &mut ui);
    assert_eq!(s.index.get(), 0);
}

#[test]
fn odd_carousels() {
    let mut t = Harness::new(300.0, 200.0);
    let s = Slides::new(0);
    s.index.set(99);
    let mut ui = |ui: &mut Ui| {
        s.show(ui);
        let mut i = 7;
        Carousel::new(30).card_width(f32::NAN).card_gap(-5.0).peek(f32::INFINITY).side_scale(0.0).cover_flow().auto_advance(f32::NAN).show(ui, &mut i, |_, _| {});
    };
    for n in [0, 1, 2, 40, 1] {
        s.count.set(n);
        t.settle(&mut ui);
        t.drag(vec2(250.0, 60.0), vec2(20.0, 60.0), &mut ui);
        assert!(n == 0 || s.index.get() < n);
        idle(&t);
    }
}

#[test]
fn what_drags_inside_a_card_keeps_its_press() {
    let mut t = Harness::new(400.0, 200.0);
    let (index, moved) = (Cell::new(0), Cell::new(0.0));
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            let mut i = index.get();
            Carousel::new(3).card_height(100.0).show(ui, &mut i, |ui, _| {
                let r = ui.canvas(200.0, 60.0, Sense::DRAG, |_, _| {});
                moved.set(moved.get() + r.drag_delta.x);
            });
            index.set(i);
        })
    };
    t.settle(&mut ui);
    t.drag(vec2(150.0, 50.0), vec2(60.0, 50.0), &mut ui);
    assert_eq!(index.get(), 0);
    assert!(moved.get() <= -89.0, "{}", moved.get());
}

// --- What these widgets need from the core ----------------------------------------------

#[test]
fn absolute_children_stay_in_their_parent() {
    let mut t = Harness::new(400.0, 300.0);
    let (outer, inner) = (Id::new("outer"), Id::new("inner"));
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            Container::new(Style::row().size(100.0, 50.0)).id(outer).show(ui, |ui| {
                ui.leaf(Node::new(inner, Style::row().absolute(Some(10.0), Some(0.0), Some(10.0), Some(5.0))));
            });
        })
    };
    t.settle(&mut ui);
    let (o, i) = (t.ui.rect_of(outer).unwrap(), t.ui.rect_of(inner).unwrap());
    assert_eq!((i.x - o.x, i.y - o.y, i.w, i.h), (10.0, 0.0, 80.0, 45.0));
}

#[test]
fn scroll_areas_follow_shrinking_content_at_once() {
    let mut t = Harness::new(300.0, 300.0);
    let (rows, area) = (Cell::new(5000), Id::new("area"));
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().id(area).show(ui, |ui| {
            ui.canvas(10.0, rows.get() as f32 * 20.0, Sense::HOVER, |_, _| {});
        });
    };
    t.settle(&mut ui);
    t.ui.scroll_to(area, vec2(0.0, 90_000.0));
    t.settle(&mut ui);
    idle(&t);
    assert_eq!(t.ui.scroll_offset(area).y, 90_000.0);
    rows.set(20);
    t.run(0.05, &mut ui);
    assert_eq!(t.ui.scroll_offset(area).y, 100.0);
}

// --- Pictures ------------------------------------------------------------------------

/// Frames until pictures from other threads have arrived.
fn load(t: &mut Harness, ui: &mut dyn FnMut(&mut Ui)) {
    for _ in 0..400 {
        t.step(FRAME, ui);
        if !t.animating {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    t.settle(ui);
}

#[test]
fn pictures_load_in_the_background() {
    let mut t = Harness::new(400.0, 600.0);
    let file = Cell::new("dunes.jpg");
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            ImageView::file(format!("{}/assets/wallpapers/{}", env!("CARGO_MANIFEST_DIR"), file.get())).label("photo").show(ui);
            ImageView::file("does/not/exist.png").label("broken").height(80.0).show(ui);
            ImageView::file("").label("empty").size(0.0, 0.0).show(ui);
        })
    };
    t.step(FRAME, &mut ui);
    assert_eq!(t.get("photo").unwrap().value.as_deref(), Some("loading"));
    load(&mut t, &mut ui);
    assert_eq!(t.get("photo").unwrap().value, None);
    assert!(t.get("broken").unwrap().value.is_some_and(|v| v != "loading"));
    let r = t.find("photo");
    assert!(r.w > 300.0 && r.h > 100.0, "{r:?}");
    idle(&t);
    file.set("petals.jpg");
    load(&mut t, &mut ui);
    idle(&t);
}

#[test]
fn pictures_zoom_and_pan() {
    let mut t = Harness::new(440.0, 340.0);
    let image = Image::from_rgba(400, 300, vec![200; 400 * 300 * 4]).unwrap();
    let offset = Cell::new(0.0);
    let area = Id::new("area");
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().id(area).content(|s| s.padding(20.0)).show(ui, |ui| {
            ImageView::new(&image).label("map").zoomable().size(400.0, 300.0).show(ui);
            ui.space(600.0);
        });
        offset.set(ui.scroll_offset(area).y);
    };
    let zoom = |t: &Harness| t.get("map").unwrap().value.unwrap();
    t.settle(&mut ui);
    assert_eq!(zoom(&t), "100%");
    let p = vec2(120.0, 100.0);
    t.move_to(p);
    t.step(FRAME, &mut ui);
    // At its least size the wheel belongs to the page.
    t.event(Event::Wheel(vec2(0.0, -50.0)));
    t.settle(&mut ui);
    assert!(offset.get() > 40.0 && zoom(&t) == "100%");
    t.event(Event::Wheel(vec2(0.0, 50.0)));
    t.step(FRAME, &mut ui);
    t.ui.scroll_to(area, Vec2::ZERO);
    t.settle(&mut ui);
    for _ in 0..3 {
        t.event(Event::Wheel(vec2(0.0, 100.0)));
        t.step(FRAME, &mut ui);
    }
    t.settle(&mut ui);
    assert_ne!(zoom(&t), "100%");
    assert_eq!(offset.get(), 0.0);
    for _ in 0..30 {
        t.event(Event::Wheel(vec2(0.0, 100.0)));
        t.step(FRAME, &mut ui);
    }
    assert_eq!(zoom(&t), "800%");
    t.drag(p, p + vec2(2000.0, 900.0), &mut ui);
    double_click(&mut t, p, &mut ui);
    assert_eq!(zoom(&t), "100%", "a double click goes back");
    t.key(NONE, Key::Char('+'), &mut ui);
    assert_eq!(zoom(&t), "140%");
    t.key(NONE, Key::Char('0'), &mut ui);
    assert_eq!(zoom(&t), "100%");
    t.run(1.5, &mut ui);
    t.settle(&mut ui);
    idle(&t);
}

// --- Together with other widgets -----------------------------------------------------

#[test]
fn tab_gets_past_a_carousel() {
    let mut at = 0usize;
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            ui.button("Before");
            Carousel::new(4).card_height(150.0).label("Places").show(ui, &mut at, |ui, i| ui.label(format!("card {i}")));
            ui.button("After");
        });
    };
    let mut t = Harness::new(700.0, 600.0);
    t.settle(&mut ui);
    for name in ["Before", "Places", "After", "Before"] {
        t.key(NONE, Key::Tab, &mut ui);
        // The arrows of the carousel come and go with the focus.
        t.run(0.6, &mut ui);
        assert_eq!(t.ui.focused(), t.id_of(name), "{name}");
    }
    // They still work with the pointer, and leave the keyboard with the carousel.
    t.move_to(t.find("card 0").center());
    t.settle(&mut ui);
    t.click("Next", &mut ui);
    t.key(NONE, Key::Right, &mut ui);
    t.settle(&mut ui);
    assert_eq!((at, t.ui.focused()), (2, t.id_of("Places")));
}

/// A screen reader hears of the row the arrow keys arrive at.
#[test]
fn collections_tell_which_row_is_current() {
    type Widget<'a> = &'a mut dyn FnMut(&mut Ui);
    let check = |name: &str, rows: [&str; 2], widget: Widget| {
        let mut t = Harness::new(500.0, 500.0);
        let mut ui = |ui: &mut Ui| page(ui, |ui| widget(ui));
        t.settle(&mut ui);
        t.key(NONE, Key::Tab, &mut ui);
        assert_eq!(t.ui.focused(), t.id_of(name), "{name}");
        for row in rows {
            t.key(NONE, Key::Down, &mut ui);
            t.settle(&mut ui);
            let active = t.get(name).unwrap().active.and_then(|a| t.ui.visible_rect(a));
            assert!(active.is_some_and(|a| a.contains(t.find(row).center())), "{name}: {row}, {active:?}");
        }
    };
    let words = ["One", "Two", "Three", "Four"];
    let (mut a, mut b, mut c, mut d) = (None::<&str>, None::<usize>, None::<usize>, None::<&str>);
    check("Numbers", ["Two", "Three"], &mut |ui| {
        List::new().label("Numbers").show(ui, &mut a, &words, |s| *s, |ui, s, _| ListRow::new(*s).show(ui));
    });
    check("Many", ["row 1", "row 2"], &mut |ui| {
        VirtualList::new(500).label("Many").show(ui, &mut b, |ui, i| ListRow::new(format!("row {i}")).show(ui));
    });
    check("Orders", ["Three", "Four"], &mut |ui| {
        let _ = Table::new().label("Orders").column(TableColumn::new("Name")).show(ui, &mut c, &[1usize, 2, 3], |r| *r, |ui, r, _| ui.table_text(words[*r]));
    });
    check("Files", ["Two", "Three"], &mut |ui| {
        Tree::new().label("Files").show(ui, &mut d, |t| words.iter().for_each(|w| {
            t.leaf(TreeItem::new(*w, *w));
        }));
    });
}

#[test]
fn collections_can_be_switched_off() {
    let mut picked = (None::<&str>, None::<usize>, None::<&str>, 0usize);
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            List::new().enabled(false).show(ui, &mut picked.0, &["One", "Two"], |s| *s, |ui, s, _| ListRow::new(*s).show(ui));
            Table::new().enabled(false).column(TableColumn::new("Name")).height(120.0).show(ui, &mut picked.1, &[1usize, 2], |r| *r, |ui, r, _| ui.table_text(format!("row {r}")));
            Tree::new().enabled(false).show(ui, &mut picked.2, |t| {
                t.leaf(TreeItem::new("Leaf", "Leaf"));
            });
            Carousel::new(4).enabled(false).card_height(100.0).show(ui, &mut picked.3, |ui, i| ui.label(format!("card {i}")));
        });
    };
    let mut t = Harness::new(500.0, 600.0);
    t.settle(&mut ui);
    for l in ["One", "row 1", "Leaf"] {
        t.click(l, &mut ui);
    }
    t.move_to(t.find("card 0").center());
    t.settle(&mut ui);
    t.event(Event::Wheel(vec2(-200.0, 0.0)));
    t.key(NONE, Key::Tab, &mut ui);
    t.settle(&mut ui);
    assert_eq!(t.ui.focused(), None);
    assert_eq!(picked, (None, None, None, 0));
}

/// Dragging a slider that sits in a row which can be moved must move the slider, not the row.
#[test]
fn a_slider_in_a_row_that_can_be_moved() {
    let (value, moved) = (Cell::new(0.2f32), Cell::new(false));
    let mut ui = |ui: &mut Ui| {
        page(ui, |ui| {
            let out = List::new().reorderable().show(ui, &mut (), &["One", "Two", "Three"], |s| *s, |ui, s, _| {
                let mut v = if *s == "One" { value.get() } else { 0.5 };
                Slider::new(0.0..=1.0).label(*s).show(ui, &mut v);
                if *s == "One" {
                    value.set(v);
                }
            });
            moved.set(moved.get() | out.moved.is_some());
        });
    };
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    let r = t.find("One");
    t.drag(vec2(r.x + r.w * 0.3, r.center().y), vec2(r.x + r.w * 0.9, r.center().y + 120.0), &mut ui);
    assert!(value.get() > 0.7 && !moved.get());
}

#[test]
fn a_tree_shows_a_detail_whole_or_not_at_all() {
    let mut t = Harness::new(400.0, 200.0);
    let (width, detail) = (Cell::new(0.0), Cell::new(false));
    let mut ui = |ui: &mut Ui| {
        column().width(width.get()).show(ui, |ui| {
            Tree::new().show(ui, &mut None, |t: &mut TreeUi<&'static str>| {
                let item = TreeItem::new("a", "Annual report");
                t.leaf(if detail.get() { item.detail("86 KB") } else { item });
            });
        });
    };
    for (w, shown) in [(300.0, true), (150.0, false)] {
        width.set(w);
        let pictures = [true, false].map(|d| {
            detail.set(d);
            t.run(0.5, &mut ui);
            t.snapshot().pixels().to_vec()
        });
        assert_eq!(pictures[0] != pictures[1], shown, "at {w} pixels");
    }
}

#[test]
fn a_long_list_of_equal_items_starts_at_once() {
    let mut t = Harness::new(300.0, 200.0);
    let items = vec!["the same"; 20_000];
    let start = std::time::Instant::now();
    let mut ui = |ui: &mut Ui| _ = List::new().show(ui, &mut None::<&str>, &items, |i| *i, |ui, i, _| ui.label(*i));
    t.step(FRAME, &mut ui);
    assert!(start.elapsed().as_secs_f32() < 4.0, "{:?}", start.elapsed());
}

#[test]
fn a_list_at_rest_does_not_hash_its_keys() {
    thread_local!(static HASHED: Cell<usize> = const { Cell::new(0) });
    #[derive(Clone, PartialEq)]
    struct Key(usize);
    impl std::hash::Hash for Key {
        fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
            HASHED.set(HASHED.get() + 1);
            self.0.hash(h);
        }
    }
    let mut t = Harness::new(300.0, 200.0);
    let items = RefCell::new((0..1000).collect::<Vec<usize>>());
    let mut ui = |ui: &mut Ui| _ = List::new().show(ui, &mut None::<Key>, &items.borrow(), |i| Key(*i), |ui, i, _| ui.label(format!("row {i}")));
    t.settle(&mut ui);
    HASHED.set(0);
    t.run(0.2, &mut ui);
    assert_eq!(HASHED.get(), 0);
    // It still notices when another item is in the same place.
    items.borrow_mut()[1] = 5000;
    t.settle(&mut ui);
    assert!(HASHED.get() >= 1000 && t.get("row 5000").is_some() && t.get("row 1").is_none());
}

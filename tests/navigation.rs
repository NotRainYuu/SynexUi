//! Tabs, sidebar, dock, title bar and the smaller ways to get around.
use std::cell::{Cell, RefCell};
use synex_ui::input::Event;
use synex_ui::{prelude::*, testing::Harness};

const FRAME: f32 = 1.0 / 60.0;
const PLAIN: Modifiers = Modifiers::NONE;

/// Settle, and make sure that nothing keeps the interface busy afterwards.
fn rests(t: &mut Harness, ui: &mut dyn FnMut(&mut Ui)) {
    t.settle(ui);
    t.move_to(vec2(-50.0, -50.0));
    // Long enough for scroll bars to fade away.
    t.run(2.0, ui);
    for _ in 0..5 {
        t.step(FRAME, ui);
        assert!(!t.animating, "still repainting");
    }
}

fn labels(t: &Harness, role: Role) -> Vec<String> {
    t.semantics().into_iter().filter(|s| s.role == role).map(|s| s.label).collect()
}

/// Labels of a role from left to right (or top to bottom).
fn in_order(t: &Harness, role: Role) -> Vec<String> {
    let mut v: Vec<(f32, String)> = labels(t, role).into_iter().map(|l| (t.find(&l).x + t.find(&l).y * 0.001, l)).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v.into_iter().map(|x| x.1).collect()
}

// --- Tabs --------------------------------------------------------------------

#[test]
fn tabs_react_to_pointer_and_keyboard() {
    let mut t = Harness::new(500.0, 200.0);
    let (at, changes) = (Cell::new(0), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        let mut i = at.get();
        let items = [TabItem::new("A"), TabItem::new("B").enabled(false), TabItem::new("C"), TabItem::new("D")];
        if Tabs::new(items).show(ui, &mut i).changed() {
            changes.set(changes.get() + 1);
        }
        at.set(i);
    };
    t.settle(&mut ui);
    t.click("C", &mut ui);
    assert_eq!((at.get(), changes.get()), (2, 1));
    t.click("B", &mut ui);
    assert_eq!((at.get(), changes.get()), (2, 1), "disabled");
    t.click("C", &mut ui);
    t.key(PLAIN, Key::Right, &mut ui);
    assert_eq!(at.get(), 3);
    t.key(PLAIN, Key::Right, &mut ui);
    assert_eq!(at.get(), 0, "wraps around");
    t.key(PLAIN, Key::Right, &mut ui);
    assert_eq!(at.get(), 2, "skips what is disabled");
    t.key(PLAIN, Key::Home, &mut ui);
    assert_eq!(at.get(), 0);
    t.key(PLAIN, Key::End, &mut ui);
    assert_eq!(at.get(), 3);
    assert!(t.get("D").is_some_and(|s| s.role == Role::Tab && s.toggled == Some(true)));
    assert!(t.get("A").is_some_and(|s| s.toggled == Some(false)));
    assert!(t.get("B").is_some_and(|s| !s.enabled));
    rests(&mut t, &mut ui);
}

#[test]
fn tabs_close_and_keep_a_sensible_selection() {
    let mut t = Harness::new(700.0, 200.0);
    let names = RefCell::new(["A", "B", "C", "D"].map(String::from).to_vec());
    let at = Cell::new(1);
    let mut ui = |ui: &mut Ui| {
        let mut i = at.get();
        let mut n = names.borrow_mut();
        Tabs::new(n.iter().map(|s| TabItem::new(s.as_str()))).closable().show(ui, &mut i).apply(&mut n);
        at.set(i);
    };
    t.settle(&mut ui);
    t.click("Close B", &mut ui);
    assert_eq!(*names.borrow(), ["A", "C", "D"]);
    assert_eq!(at.get(), 1, "the next one takes over");
    t.settle(&mut ui);
    t.click("Close A", &mut ui);
    assert_eq!(at.get(), 0, "still on C");
    t.settle(&mut ui);
    t.click("D", &mut ui);
    t.key(PLAIN, Key::Delete, &mut ui);
    assert_eq!((names.borrow().clone(), at.get()), (vec!["C".to_string()], 0));
    t.settle(&mut ui);
    t.click("Close C", &mut ui);
    assert!(names.borrow().is_empty());
    rests(&mut t, &mut ui);
}

#[test]
fn tabs_reorder_by_dragging_and_the_selection_follows() {
    let mut t = Harness::new(700.0, 200.0);
    let names = RefCell::new(["A1", "B1", "C1", "D1"].map(String::from).to_vec());
    let at = Cell::new(3);
    let mut ui = |ui: &mut Ui| {
        let mut i = at.get();
        let mut n = names.borrow_mut();
        Tabs::new(n.iter().map(|s| TabItem::new(s.as_str()))).reorderable().show(ui, &mut i).apply(&mut n);
        at.set(i);
    };
    t.settle(&mut ui);
    let (from, to) = (t.find("A1").center(), t.find("C1").center());
    t.drag(from, to + vec2(10.0, 0.0), &mut ui);
    assert_eq!(*names.borrow(), ["B1", "C1", "A1", "D1"]);
    assert_eq!(at.get(), 2, "the dragged tab is the current one");
    t.settle(&mut ui);
    assert_eq!(in_order(&t, Role::Tab), ["B1", "C1", "A1", "D1"]);
    let m = Modifiers::COMMAND.with_shift();
    t.key(m, Key::Left, &mut ui);
    assert_eq!(*names.borrow(), ["B1", "A1", "C1", "D1"]);
    assert_eq!(at.get(), 1);
    // The caller moves the selected item; the index goes along.
    names.borrow_mut().reverse();
    at.set(2);
    rests(&mut t, &mut ui);
    assert_eq!(in_order(&t, Role::Tab), ["D1", "C1", "A1", "B1"]);
}

#[test]
fn a_tab_that_is_let_go_in_place_stays() {
    let mut t = Harness::new(700.0, 200.0);
    let moved = Cell::new(false);
    let mut i = 0;
    let mut ui = |ui: &mut Ui| {
        let r = Tabs::new(["One", "Two", "Three"]).reorderable().show(ui, &mut i);
        moved.set(moved.get() | r.moved.is_some());
    };
    t.settle(&mut ui);
    let c = t.find("Two").center();
    t.drag(c, c + vec2(12.0, 0.0), &mut ui);
    assert!(!moved.get());
    rests(&mut t, &mut ui);
}

#[test]
fn many_tabs_scroll_and_only_the_visible_ones_are_built() {
    let mut t = Harness::new(300.0, 120.0);
    let names: Vec<String> = (0..10_000).map(|i| format!("Tab {i}")).collect();
    let at = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        let mut i = at.get();
        Tabs::new(&names).closable().show(ui, &mut i);
        at.set(i);
    };
    t.settle(&mut ui);
    assert!(labels(&t, Role::Tab).len() < 20);
    at.set(7_000);
    t.settle(&mut ui);
    let r = t.find("Tab 7000");
    assert!(r.x >= 0.0 && r.right() <= 300.0, "brought into view: {r:?}");
    t.move_to(vec2(150.0, 20.0));
    t.event(Event::Wheel(vec2(0.0, 400.0)));
    t.settle(&mut ui);
    assert!(t.find("Tab 6997").x >= 0.0, "the wheel scrolls");
    rests(&mut t, &mut ui);
}

#[test]
fn tabs_survive_strange_input() {
    let mut t = Harness::new(240.0, 300.0);
    let long = "very ".repeat(2_000);
    let mut ui = |ui: &mut Ui| {
        let (mut a, mut b, mut c) = (5, usize::MAX, 0);
        Tabs::new(Vec::<String>::new()).show(ui, &mut a);
        assert_eq!(a, 5, "an empty row leaves the index alone");
        Tabs::new([long.as_str(), "", ""]).underline().show(ui, &mut b);
        Tabs::new(["same", "same", "same"]).width(0.0).show(ui, &mut c);
        BottomBar::new(Vec::<String>::new()).show(ui, &mut a);
        BottomBar::new([long.as_str(), ""]).show(ui, &mut b);
        BottomBar::new([long.as_str(), ""]).compact(true).width(0.0).show(ui, &mut b);
    };
    rests(&mut t, &mut ui);
}

/// The places of a bar share the width that the program gives it, also if it is a part of the room.
#[test]
fn a_bottom_bar_takes_the_width_it_is_given() {
    for (wide, want) in [(None, None), (Some(Len::Px(273.0)), Some(273.0)), (Some(Len::FULL), Some(360.0)), (Some(Len::Pct(0.5)), Some(180.0))] {
        let mut t = Harness::new(400.0, 300.0);
        let (place, compact) = (Cell::new(0), Cell::new(false));
        let mut ui = |ui: &mut Ui| {
            column().padding(20.0).show(ui, |ui| {
                let mut bar = BottomBar::new([(icons::HOME, "Home"), (icons::SEARCH, "Search"), (icons::USER, "Me")]).compact(compact.get());
                if let Some(w) = wide {
                    bar = bar.width(w);
                }
                let mut i = place.get();
                bar.show(ui, &mut i);
                place.set(i);
            });
        };
        t.settle(&mut ui);
        let own = t.find("Navigation").w;
        assert!(want.is_none_or(|w| (own - w).abs() < 1.0), "{wide:?}: {own}");
        let places = ["Home", "Search", "Me"].map(|n| t.find(n));
        assert!(places.iter().all(|p| (p.w - (own - 10.0) / 3.0).abs() < 1.0), "{wide:?}: {places:?}");
        t.click("Me", &mut ui);
        t.settle(&mut ui);
        assert_eq!(place.get(), 2);
        // Small and large again it is as before.
        compact.set(true);
        t.settle(&mut ui);
        assert!(t.find("Navigation").w < 60.0);
        compact.set(false);
        t.settle(&mut ui);
        assert!((t.find("Navigation").w - own).abs() < 1.0, "{wide:?}");
        rests(&mut t, &mut ui);
    }
}

/// A part of a box that is only as wide as what is in it.
#[test]
fn a_bottom_bar_does_not_shrink_with_the_box_around_it() {
    for part in [1.0, 0.5] {
        let mut t = Harness::new(900.0, 300.0);
        let (compact, scale, more) = (Cell::new(false), Cell::new(1.0f32), Cell::new(false));
        let mut ui = |ui: &mut Ui| {
            let k = scale.get();
            ui.with_theme(move |t| *t = t.clone().scaled(k), |ui| {
                ui.row(|ui| {
                    ui.column(|ui| {
                        let all = [(icons::HOME, "Home"), (icons::SEARCH, "Search"), (icons::USER, "Me"), (icons::HEART, "Liked")];
                        let bar = BottomBar::new(all.into_iter().take(if more.get() { 4 } else { 3 }));
                        bar.compact(compact.get()).width(Len::Pct(part)).show(ui, &mut 0);
                    })
                })
            })
        };
        let wide = |t: &mut Harness, ui: &mut dyn FnMut(&mut Ui)| {
            t.settle(ui);
            t.step(FRAME, ui);
            assert!(!t.animating);
            t.find("Navigation").w
        };
        let first = wide(&mut t, &mut ui);
        assert!(first > 200.0 * part, "{part}: {first}");
        compact.set(true);
        assert!(wide(&mut t, &mut ui) < 60.0);
        compact.set(false);
        assert_eq!(wide(&mut t, &mut ui), first, "{part}: it opens again");
        scale.set(2.0);
        assert!((wide(&mut t, &mut ui) - first * 2.0).abs() < 1.0, "{part}: it follows the theme");
        scale.set(1.0);
        more.set(true);
        assert!(wide(&mut t, &mut ui) > first * 1.25, "{part}: there is room for one more");
    }
}

// --- Pages -------------------------------------------------------------------

#[test]
fn pages_slide_in_the_direction_of_travel() {
    let mut t = Harness::new(400.0, 300.0);
    let page = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        Container::new(Style::column().padding(80.0)).show(ui, |ui| {
            ui.page_transition(page.get(), |ui| {
                ui.button(format!("Page {}", page.get()));
            })
        })
    };
    t.settle(&mut ui);
    let home = t.find("Page 0").center().x;
    for (to, from_right) in [(1, true), (0, false), (7, true)] {
        page.set(to);
        t.run(0.05, &mut ui);
        let x = t.find(&format!("Page {to}")).center().x;
        assert!(if from_right { x > home + 2.0 } else { x < home - 2.0 }, "{to}: {x}");
        t.settle(&mut ui);
        assert!((t.find(&format!("Page {to}")).center().x - home).abs() < 0.6);
    }
    rests(&mut t, &mut ui);
}

#[test]
fn a_page_on_its_way_out_does_not_react() {
    let mut t = Harness::new(400.0, 300.0);
    let (page, clicks) = (Cell::new(0), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        TabView::new().show_pages(ui, page.get(), |ui, p| {
            if *p == 1 {
                ui.space(100.0);
            }
            if ui.button(format!("On {p}")).clicked() {
                clicks.set(clicks.get() + 1);
            }
        })
    };
    t.settle(&mut ui);
    let old = t.find("On 0").center();
    page.set(1);
    t.step(FRAME, &mut ui);
    t.click_at(old, &mut ui);
    assert_eq!(clicks.get(), 0);
    t.settle(&mut ui);
    assert!(t.get("On 0").is_none(), "gone when it has left");
    t.click("On 1", &mut ui);
    assert_eq!(clicks.get(), 1);
    // Changing again and again before anything settles.
    for i in 0..12 {
        page.set(i % 3);
        t.run(0.04, &mut ui);
    }
    rests(&mut t, &mut ui);
}

#[test]
fn absolute_children_keep_to_their_parent() {
    let mut t = Harness::new(400.0, 300.0);
    let (parent, child) = (Id::new("parent"), Id::new("child"));
    let mut ui = |ui: &mut Ui| {
        ui.space(70.0);
        ui.add(Node::new(parent, Style::column().size(200.0, 100.0)), |ui| {
            ui.leaf(Node::new(child, Style::row().size(8.0, 8.0).absolute(None, None, Some(5.0), Some(6.0))));
        });
    };
    t.settle(&mut ui);
    let (p, c) = (t.ui.rect_of(parent).unwrap_or_default(), t.ui.rect_of(child).unwrap_or_default());
    assert_eq!((c.right(), c.bottom()), (p.right() - 5.0, p.bottom() - 6.0));
}

// --- Bottom bar --------------------------------------------------------------

#[test]
fn the_bottom_bar_is_chosen_from_by_click_drag_and_keys() {
    let mut t = Harness::new(500.0, 200.0);
    let at = Cell::new(0);
    let compact = Cell::new(false);
    let mut ui = |ui: &mut Ui| {
        let mut i = at.get();
        let items = [(icons::HOME, "Home"), (icons::SEARCH, "Find"), (icons::USER, "Me")];
        if BottomBar::new(items).compact(compact.get()).floating().show(ui, &mut i).clicked() && compact.get() {
            compact.set(false);
        }
        at.set(i);
    };
    t.settle(&mut ui);
    t.click("Me", &mut ui);
    assert_eq!(at.get(), 2);
    let (from, to) = (t.find("Me").center(), t.find("Find").center());
    t.drag(from, to, &mut ui);
    assert_eq!(at.get(), 1);
    t.key(PLAIN, Key::Left, &mut ui);
    assert_eq!(at.get(), 0);
    t.key(PLAIN, Key::Left, &mut ui);
    assert_eq!(at.get(), 0);
    compact.set(true);
    t.settle(&mut ui);
    assert_eq!(labels(&t, Role::Tab), ["Home"], "only the current item is left");
    t.click("Home", &mut ui);
    assert!(!compact.get());
    t.settle(&mut ui);
    assert_eq!(labels(&t, Role::Tab).len(), 3);
    rests(&mut t, &mut ui);
}

// --- Sidebar -----------------------------------------------------------------

#[test]
fn a_sidebar_with_keys_of_its_own() {
    #[derive(Clone, PartialEq, Hash, Debug)]
    enum Place {
        Inbox,
        Project(String),
    }
    let mut t = Harness::new(400.0, 500.0);
    let at = RefCell::new(Place::Inbox);
    let order = RefCell::new(vec!["red", "green", "blue"]);
    let mut ui = |ui: &mut Ui| {
        Sidebar::new().show(ui, &mut *at.borrow_mut(), |s| {
            s.entry(Place::Inbox, icons::MAIL, "Inbox").badge("4");
            s.group("Projects");
            for p in order.borrow().iter() {
                s.entry(Place::Project(p.to_string()), icons::FOLDER, *p);
            }
        });
    };
    t.settle(&mut ui);
    assert_eq!(t.get("Inbox").and_then(|s| s.value), Some("4".into()));
    t.click("green", &mut ui);
    assert_eq!(*at.borrow(), Place::Project("green".into()));
    order.borrow_mut().reverse();
    order.borrow_mut().insert(0, "new");
    t.settle(&mut ui);
    assert!(t.get("green").is_some_and(|s| s.toggled == Some(true)), "the selection belongs to the item");
    t.key(PLAIN, Key::Down, &mut ui);
    assert_eq!(*at.borrow(), Place::Project("red".into()));
    t.key(PLAIN, Key::Home, &mut ui);
    assert_eq!(*at.borrow(), Place::Inbox);
    rests(&mut t, &mut ui);
}

#[test]
fn nested_items_fold() {
    let mut t = Harness::new(400.0, 500.0);
    let at = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        let mut i = at.get();
        Sidebar::new().show(ui, &mut i, |s| {
            s.item(icons::FOLDER, "Work");
            s.nested(|s| {
                s.item(icons::FILE, "Plan");
                s.item(icons::FILE, "Notes");
            });
            s.item(icons::TRASH, "Trash");
        });
        at.set(i);
    };
    t.settle(&mut ui);
    assert!(t.get("Work").is_some_and(|s| s.expanded == Some(true)));
    let open = t.find("Trash").y;
    t.click("Notes", &mut ui);
    assert_eq!(at.get(), 2);
    // Left goes to the parent first, and then closes it.
    t.key(PLAIN, Key::Left, &mut ui);
    assert_eq!(at.get(), 0);
    t.key(PLAIN, Key::Left, &mut ui);
    t.settle(&mut ui);
    assert!(t.get("Plan").is_none());
    assert!(t.find("Trash").y < open - 60.0);
    // Down does not stop at what is hidden.
    t.key(PLAIN, Key::Down, &mut ui);
    assert_eq!(at.get(), 3);
    // The chevron unfolds without selecting.
    let r = t.find("Work");
    t.click_at(vec2(r.right() - 14.0, r.center().y), &mut ui);
    t.settle(&mut ui);
    assert!(t.get("Plan").is_some());
    assert_eq!(at.get(), 3);
    rests(&mut t, &mut ui);
}

#[test]
fn a_sidebar_collapses_and_resizes() {
    let mut t = Harness::new(700.0, 400.0);
    let mut collapsed = false;
    let mut at = 0;
    let width = Cell::new(0.0);
    let bar = Id::new("bar");
    let mut ui = |ui: &mut Ui| {
        let s = Sidebar::new().id(bar).width(240.0).resizable(180.0, 320.0).collapsible(&mut collapsed);
        s.show(ui, &mut at, |s| {
            s.item(icons::HOME, "Home");
            s.item(icons::STAR, "Star");
        });
        width.set(ui.rect_of(bar).map_or(0.0, |r| r.w));
    };
    t.settle(&mut ui);
    assert!((width.get() - 240.0).abs() < 0.6);
    t.click("Collapse sidebar", &mut ui);
    t.settle(&mut ui);
    assert!(width.get() < 80.0);
    // The label is still there for screen readers, and as a tooltip.
    t.click("Star", &mut ui);
    assert!(t.get("Star").is_some_and(|s| s.toggled == Some(true)));
    t.click("Expand sidebar", &mut ui);
    t.settle(&mut ui);
    assert!((width.get() - 240.0).abs() < 0.6);
    let edge = t.find("Sidebar width").center();
    t.drag(edge, edge + vec2(45.0, 0.0), &mut ui);
    t.settle(&mut ui);
    assert!((width.get() - 285.0).abs() < 8.0, "{}", width.get());
    let edge = t.find("Sidebar width").center();
    t.drag(edge, edge + vec2(400.0, 0.0), &mut ui);
    t.settle(&mut ui);
    assert!((width.get() - 320.0).abs() < 0.6, "stops at the maximum");
    let edge = t.find("Sidebar width").center();
    t.drag(edge, vec2(40.0, edge.y), &mut ui);
    t.settle(&mut ui);
    assert!(width.get() < 80.0, "snaps shut");
    rests(&mut t, &mut ui);
}

#[test]
fn a_long_sidebar_builds_only_what_is_visible() {
    let mut t = Harness::new(300.0, 400.0);
    let at = Cell::new(9_000);
    let mut ui = |ui: &mut Ui| {
        let mut i = at.get();
        Sidebar::new().height(400.0).show(ui, &mut i, |s| {
            for k in 0..10_000 {
                s.item(icons::FILE, format!("Item {k}"));
            }
        });
        at.set(i);
    };
    t.settle(&mut ui);
    assert!(labels(&t, Role::ListItem).len() < 40);
    let r = t.find("Item 9000");
    assert!(r.y >= 0.0 && r.bottom() <= 400.0);
    rests(&mut t, &mut ui);
}

#[test]
fn a_sidebar_survives_strange_input() {
    let mut t = Harness::new(300.0, 300.0);
    let mut at = 77;
    let mut ui = |ui: &mut Ui| {
        ui.row(|ui| {
            Sidebar::new().width(f32::NAN).resizable(300.0, 100.0).show(ui, &mut at, |_| {});
            Sidebar::new().width(-5.0).resizable(f32::NAN, f32::INFINITY).show(ui, &mut at, |s| {
                s.nested(|s| s.group(""));
                s.item(icons::HOME, "").badge("");
                s.nested(|s| {
                    s.nested(|s| {
                        s.item(icons::HOME, "deep");
                    })
                });
            });
        });
    };
    rests(&mut t, &mut ui);
    assert_eq!(at, 77);
}

// --- Dock --------------------------------------------------------------------

#[test]
fn the_dock_swells_and_tiles_are_clicked() {
    for side in [Side::Bottom, Side::Top, Side::Left, Side::Right] {
        let mut t = Harness::new(700.0, 700.0);
        let hit = RefCell::new(String::new());
        let mut ui = |ui: &mut Ui| {
            Dock::new().side(side).floating().show(ui, |d| {
                for (i, name) in ["One", "Two", "Three", "Four", "Five"].into_iter().enumerate() {
                    if i == 3 {
                        d.separator();
                    }
                    if d.item(icons::HOME, name, Color::hex(0x2F80ED)).clicked() {
                        *hit.borrow_mut() = name.into();
                    }
                }
            });
        };
        t.settle(&mut ui);
        let (rest, first, last) = (t.find("Three"), t.find("One"), t.find("Five"));
        let c = rest.center();
        match side {
            Side::Bottom => assert!(c.y > 620.0),
            Side::Top => assert!(c.y < 80.0),
            Side::Left => assert!(c.x < 80.0),
            Side::Right => assert!(c.x > 620.0),
        }
        t.move_to(c);
        t.run(0.6, &mut ui);
        // The label carries the same text as the tile, so look at the one beside it.
        let big = t.find("Two");
        assert!(big.w > rest.w * 1.4 && big.h > rest.h * 1.4, "{side:?}: {rest:?} {big:?}");
        assert!(t.find("Three").center().y != c.y || matches!(side, Side::Left | Side::Right), "a label shows");
        let gone = (t.find("One").center() - first.center()).length();
        assert!(gone > 5.0 && (t.find("Five").center() - last.center()).length() > 5.0, "{side:?}: pushed aside");
        t.click_at(c, &mut ui);
        assert_eq!(*hit.borrow(), "Three");
        // The keyboard walks along the shelf and skips the line.
        let forth = if matches!(side, Side::Left | Side::Right) { Key::Down } else { Key::Right };
        t.key(PLAIN, forth, &mut ui);
        t.key(PLAIN, Key::Enter, &mut ui);
        assert_eq!(*hit.borrow(), "Four");
        t.run(2.0, &mut ui);
        rests(&mut t, &mut ui);
        assert!((t.find("Three").w - rest.w).abs() < 0.6);
    }
}

#[test]
fn a_launching_tile_bounces_until_it_runs() {
    let mut t = Harness::new(400.0, 300.0);
    let state = Cell::new((false, true));
    let mut ui = |ui: &mut Ui| {
        let (running, launching) = state.get();
        Dock::new().floating().show(ui, |d| {
            d.add(DockItem::new(icons::CODE, "Code", Color::hex(0x333333)).running(running).launching(launching));
        });
    };
    t.run(0.5, &mut ui);
    let mut top = f32::MAX;
    for _ in 0..90 {
        t.step(FRAME, &mut ui);
        assert!(t.animating);
        top = top.min(t.find("Code").y);
    }
    state.set((true, false));
    t.run(2.0, &mut ui);
    assert!(t.find("Code").y > top + 15.0);
    rests(&mut t, &mut ui);
}

#[test]
fn a_dock_survives_strange_input() {
    let mut t = Harness::new(240.0, 200.0);
    let mut ui = |ui: &mut Ui| {
        Dock::new().show(ui, |_| {});
        Dock::new().show(ui, |d| {
            d.separator();
            d.separator();
        });
        Dock::new().tile_size(f32::NAN).magnification(f32::INFINITY).show(ui, |d| {
            for i in 0..400 {
                d.item(icons::HOME, format!("{i}"), Color::BLACK);
            }
        });
    };
    t.settle(&mut ui);
    t.move_to(vec2(120.0, 100.0));
    t.run(0.3, &mut ui);
    rests(&mut t, &mut ui);
}

// --- Speed dial and liquid toolbar -------------------------------------------

#[test]
fn a_speed_dial_opens_picks_and_closes() {
    let mut t = Harness::new(400.0, 400.0);
    let (open, picked, behind) = (Cell::new(false), Cell::new(None), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        if ui.button("Behind").clicked() {
            behind.set(behind.get() + 1);
        }
        ui.spacer();
        ui.row(|ui| {
            ui.spacer();
            let mut o = open.get();
            let d = SpeedDial::new(icons::PLUS, "New").action(icons::EDIT, "Note").action(icons::CAMERA, "Photo");
            if let Some(i) = d.show(ui, &mut o).picked {
                picked.set(Some(i));
            }
            open.set(o);
        });
    };
    t.settle(&mut ui);
    assert!(t.get("Note").is_none());
    t.click("New", &mut ui);
    t.settle(&mut ui);
    assert!(open.get());
    assert!(t.find("Photo").y < t.find("Note").y && t.find("Note").y < t.find("New").y);
    t.click("Photo", &mut ui);
    assert_eq!((open.get(), picked.get()), (false, Some(1)));
    t.settle(&mut ui);
    // By keyboard.
    t.key(PLAIN, Key::Enter, &mut ui);
    t.settle(&mut ui);
    assert!(open.get());
    t.key(PLAIN, Key::Up, &mut ui);
    t.key(PLAIN, Key::Enter, &mut ui);
    assert_eq!((open.get(), picked.get()), (false, Some(0)));
    // Escape and a click elsewhere close it.
    t.settle(&mut ui);
    t.click("New", &mut ui);
    t.settle(&mut ui);
    t.key(PLAIN, Key::Escape, &mut ui);
    assert!(!open.get());
    t.settle(&mut ui);
    t.click("New", &mut ui);
    t.settle(&mut ui);
    t.click("Behind", &mut ui);
    assert!(!open.get());
    rests(&mut t, &mut ui);
}

#[test]
fn a_speed_dial_survives_strange_input() {
    let mut t = Harness::new(120.0, 100.0);
    let mut ui = |ui: &mut Ui| {
        let mut open = true;
        SpeedDial::new(icons::PLUS, "").diameter(f32::NAN).show(ui, &mut open);
        let many = (0..500).fold(SpeedDial::new(icons::EDIT, "many").side(Side::Left), |d, i| d.action(icons::EDIT, format!("{i}")));
        many.show(ui, &mut open);
    };
    rests(&mut t, &mut ui);
}

#[test]
fn a_liquid_toolbar_splits() {
    let mut t = Harness::new(400.0, 200.0);
    let (apart, picked) = (Cell::new(false), Cell::new(None));
    let mut ui = |ui: &mut Ui| {
        LiquidToolbar::new().show(ui);
        let bar = LiquidToolbar::new().item(icons::SHARE, "Share").item(icons::HEART, "Like").item(icons::CHECK, "Done").detached(apart.get()).show(ui);
        picked.set(bar.picked.or(picked.get()));
    };
    t.settle(&mut ui);
    let before = t.find("Done").x;
    apart.set(true);
    t.settle(&mut ui);
    assert!(t.find("Done").x > before + 8.0);
    t.click("Done", &mut ui);
    assert_eq!(picked.get(), Some(2));
    rests(&mut t, &mut ui);
}

// --- Title bar ---------------------------------------------------------------

#[test]
fn a_title_bar_controls_the_window() {
    for buttons in [TitleBarButtons::Windows, TitleBarButtons::Mac] {
        let mut t = Harness::new(600.0, 200.0);
        t.window.frameless = true;
        let mut ui = |ui: &mut Ui| {
            TitleBar::new("Notes").icon(icons::FILE).buttons(buttons).show(ui);
        };
        t.settle(&mut ui);
        t.commands.clear();
        t.click("Minimize", &mut ui);
        t.click("Maximize", &mut ui);
        t.click("Close", &mut ui);
        assert_eq!(t.commands, [WindowCommand::Minimize, WindowCommand::ToggleMaximize, WindowCommand::Close]);
        t.commands.clear();
        // Drag and double click anywhere else.
        t.drag(vec2(200.0, 20.0), vec2(260.0, 60.0), &mut ui);
        assert_eq!(t.commands, [WindowCommand::StartDrag]);
        t.commands.clear();
        t.run(1.0, &mut ui);
        t.click_at(vec2(200.0, 20.0), &mut ui);
        t.click_at(vec2(200.0, 20.0), &mut ui);
        assert_eq!(t.commands, [WindowCommand::ToggleMaximize]);
        t.window.maximized = true;
        t.settle(&mut ui);
        assert!(t.get("Restore").is_some() && t.get("Maximize").is_none());
        t.window.focused = !t.window.focused;
        rests(&mut t, &mut ui);
    }
}

#[test]
fn a_title_bar_hides_what_the_system_draws() {
    let mut t = Harness::new(600.0, 200.0);
    let mut ui = |ui: &mut Ui| {
        TitleBar::new("Plain").show(ui);
        TitleBar::new("With search").end(|ui| {
            ui.button("Search");
        })
        .show(ui);
    };
    t.settle(&mut ui);
    assert!(t.get("Plain").is_none() && t.get("Close").is_none());
    t.click("Search", &mut ui);
    assert!(t.find("Search").y < 40.0, "the first bar takes no room");
    t.drag(vec2(200.0, 20.0), vec2(260.0, 60.0), &mut ui);
    assert!(t.commands.is_empty());
}

#[test]
fn a_manual_title_bar_only_reports() {
    let mut t = Harness::new(600.0, 200.0);
    let asked = RefCell::new(Vec::new());
    let mut ui = |ui: &mut Ui| {
        let w = WindowState { frameless: true, focused: true, ..Default::default() };
        let bar = TitleBar::new("x".repeat(500)).window(w).manual().buttons(TitleBarButtons::Windows).middle(|ui| {
            ui.button("Middle");
        });
        asked.borrow_mut().extend(bar.show(ui).command);
    };
    t.settle(&mut ui);
    t.click("Close", &mut ui);
    assert_eq!(*asked.borrow(), [WindowCommand::Close]);
    assert!(t.commands.is_empty());
    assert!(t.find("Close").right() <= 600.5, "a long title gives way");
}

#[test]
fn a_pin_keeps_the_window_on_top() {
    for buttons in [TitleBarButtons::Windows, TitleBarButtons::Mac, TitleBarButtons::Hidden] {
        let mut t = Harness::new(600.0, 200.0);
        t.window.frameless = true;
        let mut ui = |ui: &mut Ui| {
            TitleBar::new("Notes").buttons(buttons).pin_button().end(|ui| _ = ui.button("Search")).show(ui);
        };
        t.settle(&mut ui);
        t.commands.clear();
        let pushed = |t: &Harness| (t.ui.is_always_on_top(), t.get("Keep on top").unwrap().toggled);
        assert_eq!(pushed(&t), (false, Some(false)));
        let pin = t.find("Keep on top");
        assert!(pin.x >= t.find("Search").right() && pin.right() <= 600.0, "at the end: {pin:?}");
        if buttons == TitleBarButtons::Windows {
            assert!((pin.right() - t.find("Minimize").x).abs() < 0.6, "one of the row");
        }
        t.move_to(pin.center());
        t.run(1.5, &mut ui);
        assert_eq!(labels(&t, Role::Tooltip), ["Keep on top"]);
        t.move_to(vec2(200.0, 150.0));
        t.settle(&mut ui);
        t.click("Keep on top", &mut ui);
        assert_eq!(pushed(&t), (true, Some(true)));
        // The keyboard reaches it as well.
        t.key(PLAIN, Key::Tab, &mut ui);
        t.key(PLAIN, Key::Tab, &mut ui);
        t.key(PLAIN, Key::Space, &mut ui);
        assert_eq!(pushed(&t), (false, Some(false)));
        t.key(PLAIN, Key::Enter, &mut ui);
        assert_eq!(pushed(&t), (true, Some(true)));
        // A double click is two clicks, and does not maximise the window. Nor does the pin move it.
        t.move_to(pin.center());
        for _ in 0..2 {
            t.press();
            t.step(FRAME, &mut ui);
            t.release();
            t.step(FRAME, &mut ui);
        }
        t.drag(pin.center(), vec2(200.0, 100.0), &mut ui);
        assert_eq!(pushed(&t), (true, Some(true)));
        // Not only the button decides.
        t.ui.set_always_on_top(false);
        t.settle(&mut ui);
        assert_eq!(pushed(&t), (false, Some(false)));
        assert!(t.commands.is_empty(), "{:?}", t.commands);
        rests(&mut t, &mut ui);
        t.ui.set_locale(Locale::CHINESE);
        t.settle(&mut ui);
        assert!(t.get("窗口置顶").is_some() && t.get("Keep on top").is_none());
    }
}

#[test]
fn a_pin_is_left_out_with_the_other_buttons() {
    let mut t = Harness::new(600.0, 200.0);
    let mut ui = |ui: &mut Ui| {
        TitleBar::new("Notes").pin_button().end(|ui| _ = ui.button("Search")).show(ui);
        ui.space(20.0);
        // Another way to do the same.
        let mut on = ui.is_always_on_top();
        if Switch::new("Stay above").show(ui, &mut on).changed() {
            ui.set_always_on_top(on);
        }
    };
    t.settle(&mut ui);
    assert!(t.get("Keep on top").is_none(), "the system draws the title bar");
    t.click("Stay above", &mut ui);
    assert!(t.ui.is_always_on_top());
    rests(&mut t, &mut ui);
}

// --- Toolbar -----------------------------------------------------------------

#[test]
fn a_toolbar_puts_what_does_not_fit_into_a_list() {
    let mut t = Harness::new(600.0, 400.0);
    let on = Cell::new(false);
    let hits = RefCell::new(Vec::new());
    let mut ui = |ui: &mut Ui| {
        Toolbar::new().show(ui, |t| {
            for l in ["Undo", "Redo", "Cut", "Copy"] {
                if t.button(icons::COPY, l).clicked() {
                    hits.borrow_mut().push(l);
                }
            }
            t.separator();
            t.group(|t| {
                let mut b = on.get();
                t.toggle(icons::BOLD, "Bold", &mut b);
                on.set(b);
            });
            t.disabled(true, |t| {
                t.button(icons::LOCK, "Locked");
            });
        });
    };
    t.settle(&mut ui);
    assert!(t.get("More").is_none() && t.get("Bold").is_some());
    t.click("Bold", &mut ui);
    assert!(on.get());
    for w in (60..600).step_by(7) {
        t.resize(w as f32, 400.0);
        t.settle(&mut ui);
        assert!(!t.animating, "settles at {w}");
        for s in t.semantics() {
            assert!(t.find(&s.label).right() <= w as f32 + 0.5, "{} at {w}", s.label);
        }
    }
    t.resize(170.0, 400.0);
    t.settle(&mut ui);
    assert!(t.get("Bold").is_none());
    t.click("More", &mut ui);
    t.settle(&mut ui);
    assert!(t.get("Locked").is_none(), "what cannot be used is not offered");
    t.click("Bold", &mut ui);
    t.settle(&mut ui);
    assert!(!on.get());
    assert!(t.get("Bold").is_none(), "the list is closed again");
    t.click("Undo", &mut ui);
    assert_eq!(*hits.borrow(), ["Undo"]);
    t.key(PLAIN, Key::Right, &mut ui);
    t.key(PLAIN, Key::Enter, &mut ui);
    assert_eq!(*hits.borrow(), ["Undo", "Redo"]);
    rests(&mut t, &mut ui);
}

// --- Breadcrumb, pagination, steps, dots, link -------------------------------

#[test]
fn a_breadcrumb_folds_its_middle() {
    let mut t = Harness::new(800.0, 400.0);
    let picked = Cell::new(None);
    let path = ["Home", "Documents", "Projects", "Design system", "Glass"];
    let mut ui = |ui: &mut Ui| {
        let r = Breadcrumb::new(path).show(ui);
        picked.set(r.picked.or(picked.get()));
    };
    t.settle(&mut ui);
    assert_eq!(labels(&t, Role::Link), path);
    t.click("Projects", &mut ui);
    assert_eq!(picked.get(), Some(2));
    t.resize(240.0, 400.0);
    t.settle(&mut ui);
    assert!(t.get("Home").is_some() && t.get("Glass").is_some() && t.get("Projects").is_none());
    assert!(t.find("Glass").right() <= 240.5);
    t.click("…", &mut ui);
    t.settle(&mut ui);
    t.click("Documents", &mut ui);
    assert_eq!(picked.get(), Some(1));
    t.resize(30.0, 400.0);
    rests(&mut t, &mut ui);
}

#[test]
fn pagination_moves_and_stays_in_range() {
    let mut t = Harness::new(700.0, 200.0);
    let at = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        let mut p = at.get();
        ui.pagination(50, &mut p);
        at.set(p);
    };
    t.settle(&mut ui);
    assert!(t.get("Previous page").is_some_and(|s| !s.enabled));
    t.click("Next page", &mut ui);
    assert_eq!(at.get(), 1);
    t.settle(&mut ui);
    t.click("50", &mut ui);
    assert_eq!(at.get(), 49);
    t.settle(&mut ui);
    assert!(t.get("50").is_some_and(|s| s.toggled == Some(true)));
    t.key(PLAIN, Key::Left, &mut ui);
    assert_eq!(at.get(), 48);
    t.key(PLAIN, Key::Home, &mut ui);
    assert_eq!(at.get(), 0);
    at.set(usize::MAX);
    rests(&mut t, &mut ui);
    for w in [400.0, 240.0, 100.0, 20.0] {
        t.resize(w, 200.0);
        rests(&mut t, &mut ui);
        if w >= 240.0 {
            assert!(t.find("Next page").right() <= w + 0.5, "fits into {w}");
        }
    }
}

#[test]
fn pagination_survives_strange_input() {
    let mut t = Harness::new(700.0, 200.0);
    let mut ui = |ui: &mut Ui| {
        for (pages, siblings) in [(0, 1), (1, 0), (2, 9), (usize::MAX, 3), (10_000, usize::MAX)] {
            let mut p = usize::MAX;
            Pagination::new(pages).siblings(siblings).show(ui, &mut p);
        }
    };
    rests(&mut t, &mut ui);
}

#[test]
fn steps_tell_their_state() {
    let mut t = Harness::new(700.0, 400.0);
    let at = Cell::new(1);
    let vertical = Cell::new(false);
    let mut ui = |ui: &mut Ui| {
        let mut i = at.get();
        let mut s = Steps::new([("Cart", "3 items"), ("Address", ""), ("Pay", "")]).clickable();
        if vertical.get() {
            s = s.vertical();
        }
        s.show(ui, &mut i);
        at.set(i);
    };
    for v in [false, true] {
        vertical.set(v);
        at.set(1);
        t.settle(&mut ui);
        let state = |t: &Harness, l: &str| t.get(l).and_then(|s| s.value).unwrap_or_default();
        assert!(state(&t, "Cart").contains("done"));
        assert!(state(&t, "Address").contains("current"));
        assert!(state(&t, "Pay").contains("upcoming"));
        t.click("Cart", &mut ui);
        assert_eq!(at.get(), 0);
        at.set(3);
        t.settle(&mut ui);
        assert!(state(&t, "Pay").contains("done"), "all done");
        rests(&mut t, &mut ui);
    }
}

#[test]
fn steps_and_dots_survive_strange_input() {
    let mut t = Harness::new(240.0, 400.0);
    let many: Vec<String> = (0..10_000).map(|i| format!("Step {i}")).collect();
    let mut ui = |ui: &mut Ui| {
        let mut i = usize::MAX;
        Steps::new(Vec::<String>::new()).show(ui, &mut i);
        Steps::new(Vec::<String>::new()).vertical().show(ui, &mut i);
        Steps::new(&many).show(ui, &mut i);
        ui.page_dots(0, &mut i);
        ui.page_dots(1, &mut i);
        ui.page_dots(10_000, &mut i);
        Breadcrumb::new(Vec::<String>::new()).show(ui);
        Breadcrumb::new(&many).show(ui);
        ui.link("");
    };
    rests(&mut t, &mut ui);
    let mut t = Harness::new(240.0, 400.0);
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().show(ui, |ui| {
            Steps::new(&many).vertical().show(ui, &mut 5_000);
        });
    };
    rests(&mut t, &mut ui);
}

#[test]
fn page_dots_react_to_everything() {
    let mut t = Harness::new(300.0, 100.0);
    let at = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        let mut i = at.get();
        ui.page_dots(5, &mut i);
        at.set(i);
    };
    t.settle(&mut ui);
    let r = t.find("Page");
    t.click_at(vec2(r.right() - 10.0, r.center().y), &mut ui);
    assert_eq!(at.get(), 4);
    assert_eq!(t.get("Page").and_then(|s| s.value), Some("5 / 5".into()));
    t.key(PLAIN, Key::Left, &mut ui);
    assert_eq!(at.get(), 3);
    let c = r.center();
    t.drag(vec2(r.right() - 10.0, c.y), vec2(r.x + 6.0, c.y), &mut ui);
    assert_eq!(at.get(), 0);
    rests(&mut t, &mut ui);
}

#[test]
fn a_link_is_clicked_by_pointer_and_keyboard() {
    let mut t = Harness::new(300.0, 100.0);
    let n = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        if ui.link("Read more").clicked() {
            n.set(n.get() + 1);
        }
    };
    t.settle(&mut ui);
    t.click("Read more", &mut ui);
    t.key(PLAIN, Key::Enter, &mut ui);
    assert_eq!(n.get(), 2);
    assert!(t.get("Read more").is_some_and(|s| s.role == Role::Link));
    rests(&mut t, &mut ui);
}

#[test]
fn everything_works_without_motion() {
    let mut t = Harness::new(700.0, 700.0);
    let at = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        ui.set_reduced_motion(true);
        let mut i = at.get();
        ui.tabs(["A", "B", "C"], &mut i);
        BottomBar::new([(icons::HOME, "Home"), (icons::USER, "Me")]).compact(i == 1).show(ui, &mut 0);
        TabView::new().show_pages(ui, i, |ui, p| ui.label(format!("Page {p}")));
        ui.pagination(9, &mut i);
        ui.page_dots(3, &mut i);
        Dock::new().show(ui, |d| {
            d.item(icons::HOME, "Go", Color::hex(0x2F80ED));
        });
        at.set(i);
    };
    t.settle(&mut ui);
    t.click("B", &mut ui);
    t.click("Go", &mut ui);
    assert_eq!(at.get(), 1);
    rests(&mut t, &mut ui);
}

/// Text right on the wallpaper goes by the wallpaper, not by the scheme.
#[test]
fn a_title_bar_can_be_read_on_any_wallpaper() {
    for (wall, scheme) in [(0x05070C, Scheme::Light), (0xF4F6FA, Scheme::Dark), (0x05070C, Scheme::Dark), (0xF4F6FA, Scheme::Light)] {
        let mut t = Harness::new(600.0, 200.0);
        t.window.frameless = true;
        t.window.focused = true;
        t.background(Background::color(Color::hex(wall)));
        let seen = Cell::new((Color::BLACK, Color::BLACK));
        let mut ui = |ui: &mut Ui| {
            ui.set_scheme(scheme);
            TitleBar::new("Notes").end(|ui| seen.set((ui.theme().text, Color::BLACK))).show(ui);
            seen.set((seen.get().0, ui.theme().text));
        };
        t.settle(&mut ui);
        let (bar, rest) = seen.get();
        assert_eq!(bar.luminance() > 0.5, wall == 0x05070C, "{wall:x} {scheme:?}");
        assert_eq!(rest.luminance() > 0.5, scheme == Scheme::Dark, "the rest keeps the scheme");
    }
}

// --- Pages that scroll ---------------------------------------------------------------

#[path = "../examples/gallery/app.rs"]
mod gallery;

/// The gallery is what people copy from: every page that is longer than the window scrolls.
#[test]
fn the_pages_of_the_gallery_scroll() {
    for page in 0..10 {
        let mut g = gallery::Gallery::default();
        g.page = page;
        let mut t = Harness::new(1280.0, 840.0);
        t.window.frameless = true;
        let mut ui = |ui: &mut Ui| {
            ui.set_reduced_motion(true);
            g.show(ui)
        };
        t.run(0.5, &mut ui);
        let shown = |t: &Harness| -> Vec<Id> {
            let ids = t.semantics().iter().filter_map(|s| t.id_of(&s.label)).collect::<Vec<_>>();
            ids.into_iter().filter(|i| t.ui.visible_rect(*i).is_some_and(|r| !r.is_empty())).collect()
        };
        // How far down the page goes.
        let end = t.semantics().iter().filter_map(|s| t.ui.rect_of(t.id_of(&s.label)?)).map(|r| r.bottom()).fold(0.0, f32::max);
        let before = shown(&t);
        t.move_to(vec2(1240.0, 400.0));
        t.step(FRAME, &mut ui);
        t.event(Event::Wheel(vec2(0.0, -300.0)));
        t.run(1.0, &mut ui);
        let after = shown(&t);
        let new = after.iter().filter(|a| !before.contains(a)).count();
        assert!(end < 860.0 || new > 0, "page {page} is {end} px long and does not move");
    }
}

/// The button in the title bar of the gallery goes to light and back, on any wallpaper.
#[test]
fn the_gallery_switches_between_light_and_dark() {
    for wall in ["dusk-lake", "dunes"] {
        let mut g = gallery::Gallery::default();
        let mut t = Harness::new(1280.0, 840.0);
        t.window.frameless = true;
        t.background(Background::file(gallery::wallpaper(wall)));
        let mut ui = |ui: &mut Ui| g.show(ui);
        t.settle(&mut ui);
        let first = t.ui.is_dark();
        assert_eq!(first, wall == "dusk-lake");
        for want in [!first, first, !first] {
            t.click("外观", &mut ui);
            t.settle(&mut ui);
            assert_eq!(t.ui.is_dark(), want, "{wall}");
        }
    }
}

#[test]
fn a_scroll_area_in_a_growing_tab_view_scrolls() {
    let area = Id::new("area");
    let mut ui = |ui: &mut Ui| {
        TabView::new().grow(1.0).show_pages(ui, 0, |ui, _| {
            ScrollArea::vertical().id(area).fill().show(ui, |ui| (0..100).for_each(|i| ui.label(format!("line {i}"))));
        });
    };
    let mut t = Harness::new(400.0, 300.0);
    t.settle(&mut ui);
    assert_eq!(t.ui.rect_of(area).unwrap().h, 300.0);
    t.move_to(vec2(200.0, 100.0));
    t.event(Event::Wheel(vec2(0.0, -200.0)));
    t.settle(&mut ui);
    assert_eq!(t.ui.scroll_offset(area).y, 200.0);
}

#[test]
fn ways_to_get_around_can_be_switched_off() {
    let hits = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        let (mut a, mut b, mut c) = (0, 0, 1);
        ui.column(|ui| {
            let n = Tabs::new(["One", "Two"]).enabled(false).show(ui, &mut a).changed() as u32
                + Pagination::new(4).enabled(false).show(ui, &mut b).changed as u32
                + Steps::new(["Cart", "Pay"]).clickable().enabled(false).show(ui, &mut c).changed as u32
                + Link::new("Help").enabled(false).show(ui).clicked as u32;
            hits.set(hits.get() + n);
        });
    };
    let mut t = Harness::new(500.0, 400.0);
    t.settle(&mut ui);
    for l in ["Two", "3", "Cart", "Help"] {
        assert!(!t.get(l).unwrap().enabled, "{l}");
        t.click(l, &mut ui);
    }
    t.key(PLAIN, Key::Tab, &mut ui);
    assert_eq!((hits.get(), t.ui.focused()), (0, None));
}

/// Mean difference of two pictures, 0 to 255.
fn apart(a: &Image, b: &Image) -> f32 {
    a.pixels().iter().zip(b.pixels()).map(|(a, b)| a.abs_diff(*b) as f32).sum::<f32>() / a.pixels().len() as f32
}

#[test]
fn a_page_change_never_shows_the_bare_wallpaper() {
    let mut t = Harness::new(500.0, 300.0);
    t.background(Background::color(Color::hex(0x7060A0)));
    t.ui.set_scheme(Scheme::Dark);
    let page = Cell::new(9);
    let mut ui = |ui: &mut Ui| {
        column().padding(24.0).size(500.0, 300.0).align(Align::Stretch).show(ui, |ui| {
            TabView::new().show_pages(ui, page.get(), |ui, p| {
                if *p < 9 {
                    Panel::new().height(230.0).show(ui, |ui| ui.heading(["One", "Two"][*p]));
                }
            });
        });
    };
    t.run(1.0, &mut ui);
    let bare = t.snapshot();
    page.set(0);
    t.run(2.0, &mut ui);
    let rest = apart(&t.snapshot(), &bare);
    page.set(1);
    let mut least = 1.0f32;
    for _ in 0..30 {
        t.step(FRAME, &mut ui);
        least = least.min(apart(&t.snapshot(), &bare) / rest);
    }
    assert!(least > 0.6, "only {:.0} % of the panel is left in the middle of the change", least * 100.0);
}

#[test]
fn the_current_place_of_a_bottom_bar_can_be_read() {
    let mut low = Vec::new();
    for wall in ["dusk-lake", "petals", "night-city", "dunes"] {
        for scheme in [Scheme::Dark, Scheme::Light] {
            let mut t = Harness::new(400.0, 160.0);
            t.background(Background::file(format!("{}/assets/wallpapers/{wall}.jpg", env!("CARGO_MANIFEST_DIR"))));
            t.ui.set_scheme(scheme);
            let mut place = 0;
            t.run(0.8, &mut |ui| {
                column().padding(40.0).show(ui, |ui| BottomBar::new([(icons::HOME, "Home"), (icons::SEARCH, "Search")]).show(ui, &mut place));
            });
            let (r, shot) = (t.find("Home"), t.snapshot());
            let pixel = |x: i32, y: i32| {
                let p = &shot.pixels()[(y * shot.width() as i32 + x) as usize * 4..];
                Color::hex(u32::from_be_bytes([0, p[0], p[1], p[2]]))
            };
            // The word lies in the lower half; beside it there is only glass.
            let (x, y) = (r.x as i32, r.center().y as i32);
            let glass = pixel(x + 9, y + 14);
            let best = (x + 12..r.right() as i32 - 12).flat_map(|x| (y + 8..y + 20).map(move |y| (x, y))).map(|(x, y)| pixel(x, y).contrast(glass)).fold(1.0, f32::max);
            if best < 3.8 {
                low.push(format!("{wall} {scheme:?} {best:.2}"));
            }
        }
    }
    assert!(low.is_empty(), "{low:?}");
}

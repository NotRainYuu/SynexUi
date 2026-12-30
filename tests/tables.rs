//! What tables can do beyond showing rows: editing, columns that stay or move, rows that unfold.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use synex_ui::{prelude::*, testing::Harness};

const DT: f32 = 1.0 / 60.0;
type Show<'a> = &'a mut dyn FnMut(&mut Ui);

#[derive(Clone, Debug, PartialEq)]
struct Part {
    id: u32,
    name: String,
    price: u32,
    parts: Vec<Part>,
}
fn part(id: u32, name: &str, price: u32) -> Part {
    Part { id, name: name.into(), price, parts: Vec::new() }
}
fn some() -> Vec<Part> {
    vec![part(1, "Bolt", 5), part(2, "Nut", 3), part(3, "Gear", 120)]
}

fn double_click(t: &mut Harness, p: Vec2, ui: Show) {
    t.move_to(p);
    t.step(DT, ui);
    for _ in 0..2 {
        t.press();
        t.step(DT, ui);
        t.release();
        t.step(DT, ui);
    }
    t.settle(ui);
}
fn field(t: &Harness) -> Option<(String, String)> {
    let f = t.semantics().into_iter().find(|s| s.role == Role::TextField)?;
    Some((f.label, f.value.unwrap_or_default()))
}
fn is(t: &Harness, title: &str, text: &str) {
    assert_eq!(field(t), Some((title.into(), text.into())));
}

#[test]
fn cells_are_edited() {
    let items = RefCell::new(some());
    let picked = Cell::new(None);
    let log = RefCell::new(Vec::new());
    let mut ui = |ui: &mut Ui| {
        let mut sel = picked.get();
        let now = items.borrow().clone();
        let out = Table::new()
            .id(Id::new("t"))
            .column(TableColumn::new("Id").width(60.0))
            .column(TableColumn::new("Name").editable())
            .column(TableColumn::new("Price").width(120.0).align_end().editable())
            .height(260.0)
            .show(ui, &mut sel, &now, |p| p.id, |ui, p, c| match c {
                0 => ui.table_text(p.id.to_string()),
                1 => ui.table_text(&*p.name),
                _ => {
                    ui.table_text(format!("¥{}.00", p.price));
                    ui.table_value(p.price.to_string());
                }
            });
        picked.set(sel);
        if let Some(e) = out.edited {
            log.borrow_mut().push((e.row, e.column, e.text.clone()));
            let p = &mut items.borrow_mut()[e.row];
            match e.column {
                1 => p.name = e.text,
                _ => p.price = e.text.parse().unwrap_or(p.price),
            }
        }
        if let Some(i) = out.activated {
            log.borrow_mut().push((i, 99, "open".into()));
        }
        ui.label("elsewhere");
    };
    let mut t = Harness::new(560.0, 340.0);
    t.settle(&mut ui);
    // A cell that cannot be edited opens the row, one that can is edited.
    let p = t.find("1").center();
    double_click(&mut t, p, &mut ui);
    assert_eq!(log.take(), [(0, 99, "open".into())]);
    t.run(0.6, &mut ui);
    let p = t.find("Nut").center();
    double_click(&mut t, p, &mut ui);
    is(&t, "Name", "Nut");
    assert_eq!(picked.get(), Some(2));
    // Everything is selected, so typing replaces it. Enter finishes.
    t.type_text("Washer", &mut ui);
    is(&t, "Name", "Washer");
    assert!(log.borrow().is_empty());
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    t.settle(&mut ui);
    assert_eq!(log.take(), [(1, 1, "Washer".into())]);
    assert!(field(&t).is_none() && t.get("Washer").is_some());
    // The keyboard is with the table again; F2 goes back to the cell. Escape gives up.
    t.key(Modifiers::NONE, Key::Down, &mut ui);
    assert_eq!(picked.get(), Some(3));
    t.key(Modifiers::NONE, Key::F(2), &mut ui);
    t.settle(&mut ui);
    is(&t, "Name", "Gear");
    t.type_text("x", &mut ui);
    t.key(Modifiers::NONE, Key::Escape, &mut ui);
    t.settle(&mut ui);
    assert!(field(&t).is_none() && log.borrow().is_empty() && t.get("Gear").is_some());
    // Tab goes on to the next cell, also in the next row, and back with Shift.
    t.key(Modifiers::NONE, Key::Up, &mut ui);
    t.key(Modifiers::NONE, Key::F(2), &mut ui);
    t.settle(&mut ui);
    t.type_text("Ring", &mut ui);
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    t.settle(&mut ui);
    assert_eq!(log.take(), [(1, 1, "Ring".into())]);
    // The value is what is edited, not the text.
    is(&t, "Price", "3");
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    t.settle(&mut ui);
    is(&t, "Name", "Gear");
    assert_eq!(picked.get(), Some(3));
    t.key(Modifiers::SHIFT, Key::Tab, &mut ui);
    t.settle(&mut ui);
    is(&t, "Price", "3");
    assert!(log.borrow().is_empty(), "nothing was changed");
    // A click elsewhere finishes as well, also one on another cell.
    t.type_text("40", &mut ui);
    let p = t.find("elsewhere").center();
    t.click_at(p, &mut ui);
    assert_eq!(log.take(), [(1, 2, "40".into())]);
    assert!(t.get("¥40.00").is_some() && field(&t).is_none());
    let p = t.find("Bolt").center();
    double_click(&mut t, p, &mut ui);
    t.type_text("Pin", &mut ui);
    t.run(0.6, &mut ui);
    let p = t.find("¥120.00").center();
    double_click(&mut t, p, &mut ui);
    assert_eq!(log.take(), [(0, 1, "Pin".into())]);
    is(&t, "Price", "120");
    // The last cell has no next one.
    t.type_text("7", &mut ui);
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    t.settle(&mut ui);
    assert_eq!(log.take(), [(2, 2, "7".into())]);
    assert!(field(&t).is_none());
}

#[test]
fn an_edited_row_may_move_or_go() {
    let items = RefCell::new((0..200).map(|i| part(i, &format!("Part {i}"), i)).collect::<Vec<_>>());
    let log = RefCell::new(Vec::new());
    let id = Id::new("t");
    let mut ui = |ui: &mut Ui| {
        let now = items.borrow().clone();
        let out = Table::new().id(id).column(TableColumn::new("Name").editable()).height(300.0).show(ui, &mut (), &now, |p| p.id, |ui, p, _| ui.table_text(&*p.name));
        if let Some(e) = out.edited {
            log.borrow_mut().push((now[e.row].id, e.text));
        }
    };
    let mut t = Harness::new(400.0, 320.0);
    t.settle(&mut ui);
    let p = t.find("Part 2").center();
    double_click(&mut t, p, &mut ui);
    t.type_text("two", &mut ui);
    // Another row before it: the same item is still being edited.
    items.borrow_mut().remove(0);
    t.settle(&mut ui);
    is(&t, "Name", "two");
    // Scrolled away: what was typed is not lost.
    t.ui.scroll_to(id, vec2(0.0, 3000.0));
    t.settle(&mut ui);
    assert_eq!(log.take(), [(2, "two".into())]);
    t.ui.scroll_to(id, vec2(0.0, 0.0));
    t.settle(&mut ui);
    let p = t.find("Part 3").center();
    double_click(&mut t, p, &mut ui);
    t.type_text("three", &mut ui);
    items.borrow_mut().retain(|p| p.id != 3);
    t.settle(&mut ui);
    assert!(field(&t).is_none() && log.borrow().is_empty());
}

fn wide(ui: &mut Ui, f: impl FnOnce(Table) -> Table) -> TableResponse {
    let items: Vec<usize> = (0..40).collect();
    let cols = (0..8).map(|c| TableColumn::new(format!("Col {c}")).width(120.0).sortable());
    f(Table::new().id(Id::new("t")).columns(cols)).height(300.0).show(ui, &mut (), &items, |i| *i, |ui, i, c| ui.table_text(format!("{i}/{c}")))
}

#[test]
fn frozen_columns_stay() {
    let frozen = Cell::new(2);
    let mut ui = |ui: &mut Ui| {
        wide(ui, |t| t.freeze(frozen.get()));
    };
    let mut t = Harness::new(500.0, 320.0);
    t.settle(&mut ui);
    let at = |t: &Harness, s: &str| t.id_of(s).and_then(|i| t.ui.rect_of(i)).map(|r| r.x);
    let before = [at(&t, "0/0"), at(&t, "0/1"), at(&t, "0/2")];
    let head = t.find("Col 1");
    assert_eq!(before, [Some(12.0), Some(132.0), Some(252.0)]);
    t.ui.scroll_to(Id::new("t"), vec2(130.0, 80.0));
    t.settle(&mut ui);
    assert_eq!([at(&t, "3/0"), at(&t, "3/1"), at(&t, "3/3")], [Some(12.0), Some(132.0), Some(242.0)]);
    assert_eq!(t.find("Col 1"), head);
    // What scrolls is cut off at the edge and cannot be clicked below what stays.
    let id = t.id_of("Col 3").unwrap();
    assert!((t.find("Col 3").x - 240.0).abs() < 0.6 && t.ui.rect_of(id).unwrap().x < 235.0);
    // Too narrow for two: less stays, so that the rest can be read at all.
    t.resize(300.0, 320.0);
    t.settle(&mut ui);
    assert!(at(&t, "3/0") == Some(12.0) && at(&t, "3/1").is_none_or(|x| x < 100.0));
    t.resize(180.0, 320.0);
    t.settle(&mut ui);
    assert!(at(&t, "3/0").is_none_or(|x| x < 0.0));
    // More than there are.
    frozen.set(50);
    t.resize(2000.0, 320.0);
    t.settle(&mut ui);
    assert!(at(&t, "3/7").is_some());
}

#[test]
fn a_wide_table_moves_with_the_arrow_keys_and_shows_edited_cells() {
    let items = [0usize, 1, 2];
    let mut ui = |ui: &mut Ui| {
        let cols = (0..8).map(|c| TableColumn::new(format!("Col {c}")).width(120.0).editable());
        Table::new().id(Id::new("t")).columns(cols).freeze(1).height(300.0).show(ui, &mut (), &items, |i| *i, |ui, i, c| ui.table_text(format!("{i}/{c}")));
    };
    let mut t = Harness::new(500.0, 320.0);
    t.settle(&mut ui);
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    for _ in 0..3 {
        t.key(Modifiers::NONE, Key::Right, &mut ui);
    }
    t.settle(&mut ui);
    assert_eq!(t.ui.scroll_offset(Id::new("t")).x, 180.0);
    // Tab from the one that stays to the next, which is below it.
    t.key(Modifiers::NONE, Key::F(2), &mut ui);
    t.settle(&mut ui);
    is(&t, "Col 0", "0/0");
    for c in 1..8 {
        t.key(Modifiers::NONE, Key::Tab, &mut ui);
        t.settle(&mut ui);
        is(&t, &format!("Col {c}"), &format!("0/{c}"));
        let r = t.ui.rect_of(t.ui.focused().unwrap()).unwrap();
        assert!(r.x >= 119.0 && r.right() <= 500.0, "{c}: {r:?}");
    }
}

#[test]
fn columns_are_moved() {
    let out = RefCell::new(Vec::new());
    let given: RefCell<Option<Vec<usize>>> = RefCell::new(None);
    let mut ui = |ui: &mut Ui| {
        let r = wide(ui, |t| {
            let t = t.reorderable();
            if let Some(o) = &*given.borrow() { t.column_order(o) } else { t }
        });
        if let Some(o) = r.reordered {
            out.borrow_mut().push(o);
        }
        if let Some(s) = r.sorted {
            out.borrow_mut().push(vec![100 + s.column]);
        }
    };
    let mut t = Harness::new(1000.0, 320.0);
    t.settle(&mut ui);
    let order = |t: &Harness| {
        let mut all: Vec<(i32, usize)> = (0..8).map(|c| (t.find(&format!("Col {c}")).x as i32, c)).collect();
        all.sort();
        // Cells are where their headings are.
        for (x, c) in &all {
            assert_eq!(t.ui.rect_of(t.id_of(&format!("1/{c}")).unwrap()).unwrap().x as i32, x + 12, "{c}");
        }
        all.into_iter().map(|a| a.1).collect::<Vec<_>>()
    };
    assert_eq!(order(&t), [0, 1, 2, 3, 4, 5, 6, 7]);
    let (from, to) = (t.find("Col 1").center(), t.find("Col 4").center());
    t.move_to(from);
    t.step(DT, &mut ui);
    t.press();
    t.step(DT, &mut ui);
    for i in 1..=10 {
        t.move_to(from.lerp(to, i as f32 / 10.0));
        t.step(DT, &mut ui);
        t.draw();
    }
    // It is under the pointer while the others make room.
    t.settle(&mut ui);
    assert!((t.find("Col 1").center().x - to.x).abs() < 2.0);
    assert!(out.borrow().is_empty());
    t.release();
    t.settle(&mut ui);
    assert_eq!(out.take(), [vec![0, 2, 3, 4, 1, 5, 6, 7]]);
    assert_eq!(order(&t), [0, 2, 3, 4, 1, 5, 6, 7]);
    // A click still sorts, and tells the number the column always had.
    t.click("Col 1", &mut ui);
    assert_eq!(out.take(), [vec![101]]);
    // Escape takes it back.
    let (from, to) = (t.find("Col 0").center(), t.find("Col 7").center());
    t.move_to(from);
    t.step(DT, &mut ui);
    t.press();
    t.step(DT, &mut ui);
    t.move_to(to);
    t.run(0.5, &mut ui);
    t.key(Modifiers::NONE, Key::Escape, &mut ui);
    t.release();
    t.settle(&mut ui);
    assert_eq!(order(&t), [0, 2, 3, 4, 1, 5, 6, 7]);
    assert!(out.borrow().is_empty());
    // With the keyboard.
    t.click("Col 0", &mut ui);
    out.take();
    t.key(Modifiers::ALT, Key::Right, &mut ui);
    t.settle(&mut ui);
    assert_eq!(out.take(), [vec![2, 0, 3, 4, 1, 5, 6, 7]]);
    // The app decides, once. Numbers that make no sense are left out.
    *given.borrow_mut() = Some(vec![7, 7, 3, 90]);
    t.settle(&mut ui);
    assert_eq!(order(&t), [7, 3, 0, 1, 2, 4, 5, 6]);
    t.click("Col 7", &mut ui);
    out.take();
    t.key(Modifiers::ALT, Key::Right, &mut ui);
    t.settle(&mut ui);
    assert_eq!(order(&t), [3, 7, 0, 1, 2, 4, 5, 6]);
    // Widths belong to the column, not to the place.
    let e = t.find("Col 7").right();
    t.drag(vec2(e, 18.0), vec2(e + 60.0, 18.0), &mut ui);
    assert!((t.find("Col 7").w - 180.0).abs() < 1.0 && (t.find("Col 3").w - 120.0).abs() < 1.0);
}

#[test]
fn a_column_is_dragged_past_the_edge() {
    let out = RefCell::new(None);
    let mut ui = |ui: &mut Ui| {
        if let Some(o) = wide(ui, |t| t.reorderable().freeze(1)).reordered {
            *out.borrow_mut() = Some(o);
        }
    };
    let mut t = Harness::new(500.0, 320.0);
    t.settle(&mut ui);
    let from = t.find("Col 1").center();
    t.move_to(from);
    t.step(DT, &mut ui);
    t.press();
    t.step(DT, &mut ui);
    t.move_to(vec2(490.0, from.y));
    t.run(3.0, &mut ui);
    t.release();
    t.settle(&mut ui);
    assert_eq!(out.take(), Some(vec![0, 2, 3, 4, 5, 6, 7, 1]));
    // And back into the part that stays.
    let from = t.find("Col 1").center();
    t.move_to(from);
    t.step(DT, &mut ui);
    t.press();
    t.step(DT, &mut ui);
    t.move_to(vec2(30.0, from.y));
    t.run(3.0, &mut ui);
    t.release();
    t.settle(&mut ui);
    assert_eq!(out.take(), Some(vec![1, 0, 2, 3, 4, 5, 6, 7]));
    assert_eq!(t.find("Col 1").x, 0.0);
}

fn machine() -> Vec<Part> {
    let mut engine = part(1, "Engine", 900);
    let mut pump = part(2, "Pump", 200);
    pump.parts = vec![part(3, "Seal", 4), part(4, "Rotor", 80)];
    engine.parts = vec![pump, part(5, "Belt", 30)];
    vec![engine, part(6, "Frame", 300)]
}

#[test]
fn rows_unfold() {
    let parts = RefCell::new(machine());
    let open = RefCell::new(HashSet::new());
    let picked = Cell::new(None);
    let log = RefCell::new(Vec::new());
    let menu = Cell::new(None);
    let mut ui = |ui: &mut Ui| {
        let mut sel = picked.get();
        let now = parts.borrow().clone();
        let out = Table::new()
            .column(TableColumn::new("Part").share(2.0))
            .column(TableColumn::new("Price").width(90.0).align_end().editable())
            .height(360.0)
            .show_tree(ui, &mut sel, &mut open.borrow_mut(), &now, |p| p.id, |p| &p.parts, |ui, p, c| if c == 0 { ui.table_text(&*p.name) } else { ui.table_text(p.price.to_string()) });
        picked.set(sel);
        if let Some(k) = out.activated {
            log.borrow_mut().push(format!("open {k}"));
        }
        if let Some((k, on)) = out.toggled {
            log.borrow_mut().push(format!("{k} {on}"));
        }
        if let Some(e) = &out.edited {
            log.borrow_mut().push(format!("{} {} {}", e.row, e.column, e.text));
        }
        out.context_menu(ui, |m, k| {
            if m.item("Take").clicked() {
                menu.set(Some(*k));
            }
        });
    };
    let mut t = Harness::new(500.0, 400.0);
    t.settle(&mut ui);
    let shown = |t: &Harness| {
        let names = ["Engine", "Pump", "Seal", "Rotor", "Belt", "Frame"];
        let mut all: Vec<(i32, &str)> = names.into_iter().filter(|n| t.get(n).is_some()).map(|n| (t.find(n).y as i32, n)).collect();
        all.sort();
        all.into_iter().map(|a| a.1).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(shown(&t), "Engine Frame");
    let row = |t: &Harness, n: usize| t.get(&format!("Row {n}")).unwrap();
    assert_eq!((row(&t, 1).role, row(&t, 1).expanded, row(&t, 2).expanded), (Role::TreeItem, Some(false), None));
    // The arrow before the name.
    let r = t.find("Engine");
    t.click_at(vec2(r.x - 14.0, r.center().y), &mut ui);
    t.settle(&mut ui);
    assert_eq!(shown(&t), "Engine Pump Belt Frame");
    assert_eq!((log.take(), picked.get()), (vec!["1 true".to_string()], None));
    assert_eq!(row(&t, 1).expanded, Some(true));
    assert!(t.find("Pump").x > t.find("Engine").x + 15.0 && t.find("Frame").x == t.find("Engine").x);
    // The keyboard: right unfolds and goes in, left goes out and folds.
    t.click("Engine", &mut ui);
    let press = |t: &mut Harness, k: Key, ui: Show| {
        t.key(Modifiers::NONE, k, ui);
        t.settle(ui);
    };
    press(&mut t, Key::Right, &mut ui);
    assert_eq!(picked.get(), Some(2));
    press(&mut t, Key::Right, &mut ui);
    assert_eq!((shown(&t).as_str(), picked.get()), ("Engine Pump Seal Rotor Belt Frame", Some(2)));
    press(&mut t, Key::Right, &mut ui);
    press(&mut t, Key::Down, &mut ui);
    press(&mut t, Key::Right, &mut ui);
    assert_eq!(picked.get(), Some(4));
    press(&mut t, Key::Left, &mut ui);
    assert_eq!(picked.get(), Some(2));
    press(&mut t, Key::Left, &mut ui);
    assert_eq!((shown(&t).as_str(), picked.get()), ("Engine Pump Belt Frame", Some(2)));
    press(&mut t, Key::Enter, &mut ui);
    assert!(shown(&t).contains("Seal"));
    assert_eq!(log.take(), ["2 true", "2 false", "2 true"]);
    // One without children is opened instead.
    press(&mut t, Key::Down, &mut ui);
    press(&mut t, Key::Enter, &mut ui);
    assert_eq!(log.take(), ["open 3"]);
    // Everything else works with keys.
    let p = t.find("80").center();
    double_click(&mut t, p, &mut ui);
    is(&t, "Price", "80");
    t.type_text("85", &mut ui);
    press(&mut t, Key::Enter, &mut ui);
    assert_eq!(log.take(), ["4 1 85"]);
    let p = t.find("Belt").center();
    t.right_click_at(p, &mut ui);
    t.settle(&mut ui);
    t.click("Take", &mut ui);
    assert_eq!(menu.get(), Some(5));
    // Folding the outer one keeps the inner one as it was.
    t.settle(&mut ui);
    t.click("Engine", &mut ui);
    press(&mut t, Key::Left, &mut ui);
    assert_eq!(shown(&t), "Engine Frame");
    press(&mut t, Key::Right, &mut ui);
    assert_eq!(shown(&t), "Engine Pump Seal Rotor Belt Frame");
}

#[test]
fn everything_at_once_is_drawn() {
    let parts: Vec<Part> = (0..300)
        .map(|i| {
            let mut p = part(i * 10, &format!("Part {i}"), i);
            p.parts = (1..4).map(|k| part(i * 10 + k, &format!("Piece {i}.{k}"), k)).collect();
            p
        })
        .collect();
    let mut open: HashSet<u32> = (0..300).step_by(2).map(|i| i * 10).collect();
    let mut sel: HashSet<u32> = HashSet::new();
    let mut ui = |ui: &mut Ui| {
        let cols = (0..9).map(|c| if c % 3 == 0 { TableColumn::new(format!("Col {c}")).fit().editable() } else { TableColumn::new(format!("Col {c}")).width(110.0).sortable() });
        Table::new().id(Id::new("t")).columns(cols).freeze(2).reorderable().zebra().show_tree(ui, &mut sel, &mut open, &parts, |p| p.id, |p| &p.parts, |ui, p, c| ui.table_text(format!("{} {c}", p.name)));
    };
    let mut t = Harness::with_scale(700.0, 420.0, 1.25);
    t.settle(&mut ui);
    let mut seed = 3u32;
    let mut next = |n: u32| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) % n
    };
    for _ in 0..500 {
        match next(9) {
            0 | 1 => t.move_to(vec2(next(700) as f32, next(420) as f32)),
            2 | 3 => t.press(),
            4 => t.release(),
            5 => t.event(Event::Wheel(vec2(next(200) as f32 - 100.0, next(400) as f32 - 200.0))),
            6 => {
                let k = [Key::Left, Key::Right, Key::Down, Key::Up, Key::Tab, Key::Enter, Key::Escape, Key::F(2), Key::End][next(9) as usize];
                t.key(if next(5) == 0 { Modifiers::ALT } else { Modifiers::NONE }, k, &mut ui);
            }
            7 => t.resize(200.0 + next(700) as f32, 420.0),
            _ => t.type_text("a", &mut ui),
        }
        t.step(DT * (1 + next(4)) as f32, &mut ui);
        if next(10) == 0 {
            t.draw();
        }
    }
}

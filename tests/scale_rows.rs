//! Lists, tables, trees, side bars and toolbars in a scaled theme, rows that cannot be chosen,
//! and the layout of small widgets.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashSet};
use synex_ui::input::{Event, TouchPhase};
use synex_ui::{prelude::*, testing::Harness};

const FRAME: f32 = 1.0 / 60.0;
const NONE: Modifiers = Modifiers::NONE;
const SHIFT: Modifiers = Modifiers::SHIFT;
const CTRL: Modifiers = Modifiers::COMMAND;
type Build<'a> = &'a mut dyn FnMut(&mut Ui);

fn close(a: f32, b: f32, by: f32) -> bool {
    (a - b).abs() <= by
}
fn scaled<R>(ui: &mut Ui, k: f32, f: impl FnOnce(&mut Ui) -> R) -> R {
    ui.with_theme(move |t| *t = t.clone().scaled(k), f)
}
fn row_no(t: &Harness, i: usize) -> Rect {
    t.find(&format!("Row {}", i + 1))
}
fn double_click(t: &mut Harness, at: Vec2, ui: Build) {
    t.move_to(at);
    for _ in 0..2 {
        t.press();
        t.step(FRAME, ui);
        t.release();
        t.step(FRAME, ui);
    }
    t.settle(ui);
}
fn click_with(t: &mut Harness, m: Modifiers, at: Vec2, ui: Build) {
    t.event(Event::Modifiers(m));
    t.click_at(at, ui);
    t.event(Event::Modifiers(NONE));
    t.step(FRAME, ui);
}

// --- Scale ----------------------------------------------------------------------

#[derive(Clone)]
struct Part {
    name: &'static str,
    parts: Vec<Part>,
}
fn parts() -> Vec<Part> {
    let leaf = |name| Part { name, parts: Vec::new() };
    vec![Part { name: "Motor 发动机", parts: vec![leaf("Bolt"), leaf("Nut 螺母")] }, leaf("Wheel"), leaf("Door 车门")]
}

/// One of everything whose size comes from the design. Lengths that a program would set are
/// multiplied by `k`.
fn scene(ui: &mut Ui, which: usize, k: f32) {
    let sections = [VirtualSection::new(0, "Today 今天"), VirtualSection::new(3, "Earlier")];
    let own = |v: f32| v * k;
    Container::new(Style::row().fill().padding(own(16.0)).gap(own(16.0)).align(Align::Stretch)).show(ui, |ui| match which {
        0 => {
            ui.add(Node::new(Id::new("left"), Style::column().width(own(280.0))), |ui| {
                List::new().separators(own(12.0)).show(ui, &mut Some(1usize), &[0usize, 1, 2, 3], |i| *i, |ui, i, _| match i {
                    0 => ListRow::new("Plain 普通").show(ui),
                    1 => ListRow::new("Mail 邮件").detail("Second line 第二行").icon(icons::MAIL).value("Value 值").show(ui),
                    2 => ListRow::new("Tile").icon_tile(icons::BLUETOOTH, Color::hex(0x0A84FF)).chevron().show(ui),
                    _ => ListRow::new("Grip").grip().show(ui),
                });
                List::new().empty(icons::MAIL, "No mail 没有邮件", "A hint").show(ui, &mut (), &[] as &[usize], |i| *i, |_, _, _| ());
            });
            VirtualList::new(40).sections(&sections).separators(own(12.0)).show(ui, &mut Some(1), |ui, i| {
                if i % 2 == 0 {
                    ListRow::new(format!("v{i} 行")).icon(icons::MAIL).value("at the end").show(ui);
                } else {
                    ui.label(format!("l{i} 行"));
                }
            });
        }
        1 => {
            ui.add(Node::new(Id::new("left"), Style::column().width(own(300.0)).gap(own(16.0))), |ui| {
                let table = Table::new().column(TableColumn::new("Name 名称").sortable().share(2.0)).column(TableColumn::new("Fit 宽").fit().sortable());
                table.sort(Some(TableSort::ascending(0))).show(ui, &mut Some("Wheel"), &parts(), |p| p.name, |ui, p, c| ui.table_text(if c == 0 { p.name } else { "fits 合适" }));
                let table = Table::new().lines().column(TableColumn::new("Part").sortable()).column(TableColumn::new("End").align_end().sortable());
                table.show_tree(ui, &mut None, &mut HashSet::from(["Motor 发动机"]), &parts(), |p| p.name, |p| &p.parts, |ui, p, c| ui.table_text(if c == 0 { format!("t {}", p.name) } else { "x".into() }));
            });
            ui.add(Node::new(Id::new("right"), Style::column().width(own(260.0)).gap(own(16.0))), |ui| {
                Tree::new().show(ui, &mut Some(2), |t| {
                    t.branch(TreeItem::new(0, "src 源").start_open(), |t| {
                        t.leaf(TreeItem::new(1, "main.rs").detail("4 KB"));
                        t.branch(TreeItem::new(2, "ui 界面").start_open(), |t| t.leaf(TreeItem::new(3, "button.rs").trailing(|ui| ui.label("end"))));
                    });
                });
                Table::new().column(TableColumn::new("Empty")).empty(icons::LIST, "No rows 没有行", "Another hint").show(ui, &mut (), &[] as &[usize], |i| *i, |_, _, _| ());
            });
        }
        _ => {
            for (id, folded) in [("wide", false), ("rail", true)] {
                let mut folded = folded;
                let card = |ui: &mut Ui, open: f32| ui.sidebar_card(open, "Ada 阿达", "Account 账户", |ui| ui.canvas(20.0, 20.0, Sense::HOVER, |_, _| {}).ignore());
                Sidebar::new().id(Id::new(id)).collapsible(&mut folded).footer(card).show(ui, &mut 1, |s| {
                    s.group("Top 顶部");
                    s.item(icons::HOME, "Home 主页");
                    s.item(icons::MAIL, "Inbox 收件箱").badge("128");
                    s.nested(|s| _ = s.item(icons::FILE, "Nested 子项").badge(""));
                    s.group("");
                    s.item(icons::STAR, "Last 最后");
                });
            }
            ui.add(Node::new(Id::new("bars"), Style::column().width(own(210.0)).gap(own(16.0)).align(Align::Start)), |ui| {
                for (id, n) in [("few", 2), ("many", 9)] {
                    let bar = Toolbar::new().id(Id::new(id));
                    if n == 2 { bar } else { bar.flat() }.show(ui, |t| {
                        for i in 0..n {
                            t.button(icons::STAR, format!("{id} {i}"));
                        }
                        t.separator();
                        t.group(|t| _ = t.button(icons::LINK, format!("{id} link")));
                    });
                }
            });
        }
    });
}
trait Ignore {
    fn ignore(&self) {}
}
impl Ignore for Response {}

#[test]
fn a_scaled_theme_scales_rows_like_a_dense_screen() {
    for which in 0..3 {
        for k in [0.75, 1.5, 2.0] {
            // The same pixels in both: here the screen is denser, there the theme is larger.
            let mut dense = Harness::with_scale(660.0, 560.0, k);
            let mut large = Harness::new(660.0 * k, 560.0 * k);
            dense.settle(&mut |ui| scene(ui, which, 1.0));
            large.settle(&mut |ui| scaled(ui, k, |ui| scene(ui, which, k)));
            let (a, b) = (dense.semantics(), large.semantics());
            assert_eq!(a.iter().map(|s| &s.label).collect::<Vec<_>>(), b.iter().map(|s| &s.label).collect::<Vec<_>>(), "{which} {k}");
            assert!(a.len() > 12);
            let place = |t: &Harness, label: &str| t.ui.rect_of(t.id_of(label)?);
            for s in a.iter().filter(|s| !s.label.is_empty()) {
                let (Some(d), Some(l)) = (place(&dense, &s.label), place(&large, &s.label)) else { continue };
                for (d, l) in [(d.x, l.x), (d.y, l.y), (d.right(), l.right()), (d.bottom(), l.bottom())] {
                    assert!(close(d * k, l, 2.6), "{which} {k} {}: {} and {l}", s.label, d * k);
                }
            }
            assert!(!large.animating);
        }
    }
}

/// Height of a row in a list, a virtual list, a table, of the headings above it, and in a tree.
fn heights(k: f32, given: Option<f32>) -> [f32; 5] {
    let mut t = Harness::new(900.0, 400.0);
    let ids = ["list", "virtual", "table", "tree"].map(Id::new);
    t.settle(&mut |ui| {
        ui.with_theme(move |t| t.scale = k, |ui| {
            Container::new(Style::row().fill().align(Align::Stretch)).show(ui, |ui| {
                ui.add(Node::new(Id::new("one"), Style::column().width(200.0)), |ui| {
                    let list = List::new().id(ids[0]);
                    let list = if let Some(h) = given { list.row_height(h) } else { list };
                    list.show(ui, &mut (), &[1], |i| *i, |_, _, _| ());
                });
                let list = VirtualList::new(3).id(ids[1]);
                if let Some(h) = given { list.row_height(h) } else { list }.show(ui, &mut (), |_, _| ());
                let table = Table::new().id(ids[2]).column(TableColumn::new("A"));
                if let Some(h) = given { table.row_height(h) } else { table }.show(ui, &mut (), &[1], |i| *i, |_, _, _| ());
                ui.add(Node::new(Id::new("two"), Style::column().width(200.0)), |ui| {
                    let tree = Tree::new().id(ids[3]);
                    if let Some(h) = given { tree.row_height(h) } else { tree }.show(ui, &mut None, |t| t.leaf(TreeItem::new(1, "leaf")));
                });
            });
        });
    });
    let at = |id: Id| t.ui.rect_of(id).expect("shown");
    let row = at(ids[2].with("body").with(1));
    [at(ids[0]).h, at(ids[1].with("rows").with(0usize)).h, row.h, row.y - at(ids[2]).y, at(ids[3]).h]
}

#[test]
fn default_heights_follow_the_theme_and_given_ones_stay() {
    for (k, by) in [(1.0, 1.0), (0.75, 0.75), (1.5, 1.5), (f32::NAN, 1.0), (f32::INFINITY, 1.0)] {
        let is = |given: Option<f32>, wanted: [f32; 5]| {
            let h = heights(k, given);
            assert!(h.iter().zip(wanted).all(|(a, b)| close(*a, b, 0.51)), "{k} {given:?}: {h:?} and {wanted:?}");
        };
        let design = [44.0, 36.0, 40.0, 36.0, 30.0].map(|h| h * by);
        is(None, design);
        // Those that make no sense are not taken.
        is(Some(f32::NAN), design);
        is(Some(50.0), [50.0, 50.0, 50.0, 36.0 * by, 50.0]);
    }
    // Nothing gets lost at sizes nobody asks for.
    for k in [0.0, -3.0, 1.0e9] {
        assert!(heights(k, None).iter().all(|h| h.is_finite() && *h > 0.0), "{k}");
    }
}

#[test]
fn given_widths_stay_in_a_scaled_theme() {
    for k in [0.75, 1.0, 1.5] {
        let mut t = Harness::new(900.0, 400.0);
        t.settle(&mut |ui| {
            scaled(ui, k, |ui| {
                Container::new(Style::row().fill().align(Align::Stretch)).show(ui, |ui| {
                    Sidebar::new().id(Id::new("own")).width(210.0).show(ui, &mut 0, |s| _ = s.item(icons::HOME, "Home"));
                    Sidebar::new().id(Id::new("usual")).show(ui, &mut 0, |s| _ = s.item(icons::HOME, "Start"));
                    let table = Table::new().column(TableColumn::new("A").width(90.0)).column(TableColumn::new("B").width(40.0).min_width(40.0)).column(TableColumn::new("C").width(10.0));
                    table.column(TableColumn::new("D")).show(ui, &mut (), &[1], |i| *i, |_, _, _| ());
                });
            });
        });
        let w = |label: &str| t.find(label).w;
        assert_eq!((w("A"), w("B")), (90.0, 40.0), "{k}");
        // Narrower than the design allows, but a given width does not grow with the theme.
        assert_eq!(w("C"), 56.0 * k.min(1.0), "{k}");
        assert_eq!(t.ui.rect_of(Id::new("own")).unwrap().w, 210.0, "{k}");
        assert_eq!(t.ui.rect_of(Id::new("usual")).unwrap().w, 240.0 * k, "{k}");
        // The least width that comes from the design follows it, and no given one gets wider.
        let mut t = Harness::new(100.0, 400.0);
        t.settle(&mut |ui| {
            let table = Table::new().column(TableColumn::new("Own").width(60.0)).column(TableColumn::new("Share")).column(TableColumn::new("Least").min_width(40.0));
            scaled(ui, k, |ui| _ = table.show(ui, &mut (), &[1], |i| *i, |_, _, _| ()));
        });
        let w = |label: &str| t.ui.rect_of(t.id_of(label).unwrap()).unwrap().w;
        assert_eq!((w("Own"), w("Share"), w("Least")), (60.0, 56.0 * k, 40.0), "{k}");
    }
}

#[test]
fn the_scale_can_change_while_a_list_is_scrolled() {
    let k = Cell::new(1.0);
    let mut t = Harness::new(900.0, 400.0);
    let (long, wide) = (Id::new("long"), Id::new("wide"));
    let items: Vec<u32> = (0..200).collect();
    let mut ui = |ui: &mut Ui| {
        scaled(ui, k.get(), |ui| {
            Container::new(Style::row().fill().align(Align::Stretch)).show(ui, |ui| {
                ScrollArea::vertical().id(long).grow(1.0).show(ui, |ui| _ = List::new().show(ui, &mut (), &items, |i| *i, |ui, i, _| ListRow::new(format!("a{i}")).show(ui)));
                VirtualList::new(200).measured(36.0).id(Id::new("measured")).show(ui, &mut (), |ui, i| ListRow::new(format!("b{i}")).detail("two lines").show(ui));
                let table = Table::new().id(wide).column(TableColumn::new("Fit").fit());
                table.show(ui, &mut (), &items, |i| *i, |ui, i, _| ui.table_text(format!("a wide cell {i}")));
            });
        });
    };
    t.settle(&mut ui);
    let (h, w) = (t.ui.content_size_of(long).y, t.find("Fit").w);
    k.set(1.5);
    // Rows that nobody has seen again are known at once.
    t.step(FRAME, &mut ui);
    t.settle(&mut ui);
    assert!(close(t.ui.content_size_of(long).y, h * 1.5, 1.0));
    k.set(1.0);
    t.settle(&mut ui);
    assert!(close(t.ui.content_size_of(long).y, h, 1.0));
    // A column that was wider once gets narrower with its text.
    assert!(close(t.find("Fit").w, w, 2.0), "{} {w}", t.find("Fit").w);
    assert!(!t.animating);
}

#[test]
fn the_light_takes_the_same_way_in_a_scaled_theme() {
    // Where the light is while it glides down eleven rows, in rows.
    let way = |k: f32| {
        let mut t = Harness::new(240.0 * k, 480.0 * k);
        t.background(Background::color(Color::hex(0x1A1F2B)));
        let sel = Cell::new(Some(0));
        let mut ui = |ui: &mut Ui| scaled(ui, k, |ui| _ = VirtualList::new(13).show(ui, &mut sel.get(), |_, _| ()));
        t.settle(&mut ui);
        sel.set(Some(11));
        let mut tops = Vec::new();
        for _ in 0..8 {
            t.step(FRAME, &mut ui);
            let (image, x) = (t.snapshot(), (200.0 * k) as usize);
            let blue = |y: usize| image.pixels()[(y * image.width() as usize + x) * 4 + 2];
            let top = (0..image.height() as usize).find(|y| blue(*y) > 90).unwrap();
            tops.push(top as f32 / (36.0 * k));
        }
        tops
    };
    let usual = way(1.0);
    assert!(usual[0] < 2.0 && usual[7] > 4.0, "{usual:?}");
    for k in [0.75, 1.5, 2.0] {
        let own = way(k);
        assert!(own.iter().zip(&usual).all(|(a, b)| close(*a, *b, 0.1)), "{k}: {own:?} and {usual:?}");
    }
}

#[test]
fn everything_changes_its_size_at_once() {
    for (from, to) in [(1.0, 1.5), (1.5, 1.0), (1.0, 2.0), (0.75, 1.0)] {
        let k = Cell::new(from);
        let mut t = Harness::new(900.0, 500.0);
        let ids = ["table", "bar", "narrow"].map(Id::new);
        let mut ui = |ui: &mut Ui| {
            scaled(ui, k.get(), |ui| {
                Container::new(Style::column().fill()).show(ui, |ui| {
                    for (id, wide) in [(ids[1], 900.0), (ids[2], 200.0)] {
                        ui.add(Node::new(id.with("box"), Style::row().width(wide)), |ui| {
                            Toolbar::new().id(id).show(ui, |t| {
                                for i in 0..6 {
                                    t.button(icons::STAR, format!("{wide} {i}"));
                                }
                                t.group(|t| _ = t.button(icons::LINK, format!("{wide} link")));
                                t.custom(|ui| _ = ui.button("Own"));
                            });
                        });
                    }
                    let table = Table::new().id(ids[0]).column(TableColumn::new("Fit").fit()).column(TableColumn::new("Rest"));
                    table.show(ui, &mut (), &[0, 1, 2, 3], |i| *i, |ui, i, _| ui.table_text(format!("cell {i}")));
                });
            });
        };
        t.settle(&mut ui);
        k.set(to);
        // Rows and columns do not glide, and no button spills because the bar was smaller before.
        for i in 0..5 {
            t.step(FRAME, &mut ui);
            let tools = t.semantics().iter().filter(|s| s.label.starts_with("900")).count();
            assert_eq!(tools, 7, "{from} {to} frame {i}");
            let (top, rest) = (row_no(&t, 0).y, t.find("Rest").x);
            assert!((0..4).all(|r| close(row_no(&t, r).y, top + 40.0 * to * r as f32, 0.6)), "{from} {to} frame {i}");
            t.settle(&mut ui);
            assert!(close(t.find("Rest").x, rest, 2.0), "{from} {to} frame {i}: {rest} and {}", t.find("Rest").x);
        }
        // What does not fit is still in the list.
        assert_eq!(t.semantics().iter().filter(|s| s.label == "More").count(), 1);
        assert!(t.ui.rect_of(ids[2]).unwrap().w <= 200.0 && !t.animating);
    }
}

// --- Rows that cannot be chosen ------------------------------------------------------

/// Twelve rows as a list, a virtual list or a table.
struct Rows {
    kind: usize,
    off: RefCell<Vec<usize>>,
    sel: RefCell<BTreeSet<usize>>,
    /// Activated, clicked and clicked with the right button.
    seen: RefCell<[Vec<usize>; 3]>,
    order: RefCell<Vec<usize>>,
    moves: Cell<usize>,
}

impl Rows {
    fn new(kind: usize, off: &[usize]) -> Self {
        let (sel, seen, order) = (RefCell::default(), RefCell::default(), RefCell::new((0..12).collect()));
        Rows { kind, off: RefCell::new(off.to_vec()), sel, seen, order, moves: Cell::new(0) }
    }
    fn show(&self, ui: &mut Ui) {
        let (off, items) = (self.off.borrow().clone(), self.order.borrow().clone());
        let mut sel = self.sel.borrow_mut();
        let text = |ui: &mut Ui, i: usize| ui.label(format!("n{i}"));
        let menu = |m: &mut MenuUi, i: usize| m.header(format!("About {i}"));
        let note = |a: Option<usize>, c: Option<usize>, s: Option<usize>| {
            for (list, i) in self.seen.borrow_mut().iter_mut().zip([a, c, s]) {
                list.extend(i);
            }
        };
        ui.add(Node::new(Id::new("box"), Style::column().size(400.0, 560.0).padding(10.0)), |ui| match self.kind {
            0 => {
                let r = List::new().reorderable().disabled_rows(off).show(ui, &mut *sel, &items, |i| *i, |ui, i, _| text(ui, *i));
                note(r.activated, r.clicked, r.secondary_clicked);
                if let Some(m) = r.moved {
                    m.apply(&mut self.order.borrow_mut());
                    self.moves.set(self.moves.get() + 1);
                }
                r.context_menu(ui, menu);
            }
            1 => {
                let r = VirtualList::new(12).disabled_rows(off).show(ui, &mut *sel, text);
                note(r.activated, r.clicked, r.secondary_clicked);
                r.context_menu(ui, menu);
            }
            _ => {
                let table = Table::new().column(TableColumn::new("A"));
                let r = table.disabled_rows(off).show(ui, &mut *sel, &items, |i| *i, |ui, i, _| text(ui, *i));
                note(r.activated, r.clicked, r.secondary_clicked);
                r.context_menu(ui, menu);
            }
        });
    }
    fn select(&self, rows: &[usize]) {
        *self.sel.borrow_mut() = rows.iter().copied().collect();
    }
    #[track_caller]
    fn chosen(&self, rows: &[usize]) {
        assert_eq!(self.sel.borrow().iter().copied().collect::<Vec<_>>(), rows, "kind {}", self.kind);
    }
    #[track_caller]
    fn nothing_happened(&self) {
        assert_eq!(*self.seen.borrow(), [vec![], vec![], vec![]], "kind {}", self.kind);
    }
}

#[test]
fn keys_pass_over_disabled_rows() {
    for kind in 0..3 {
        let rows = Rows::new(kind, &[4, 0, 3, 8, 11, 3]);
        let mut t = Harness::new(420.0, 600.0);
        let mut ui = |ui: &mut Ui| rows.show(ui);
        t.settle(&mut ui);
        t.key(NONE, Key::Tab, &mut ui);
        rows.chosen(&[]);
        // The keyboard starts at the first row that can be chosen, which is 1.
        for (key, to) in [
            (Key::Down, 2),
            (Key::Down, 5),
            (Key::Up, 2),
            (Key::Up, 1),
            (Key::Up, 1),
            (Key::End, 10),
            (Key::Down, 10),
            (Key::Up, 9),
            (Key::Up, 7),
            (Key::Home, 1),
            (Key::PageDown, 10),
            (Key::PageDown, 10),
            (Key::PageUp, 1),
        ] {
            t.key(NONE, key, &mut ui);
            rows.chosen(&[to]);
        }
        // Ranges leave them out.
        t.key(SHIFT, Key::Down, &mut ui);
        t.key(SHIFT, Key::Down, &mut ui);
        rows.chosen(&[1, 2, 5]);
        t.key(SHIFT, Key::End, &mut ui);
        rows.chosen(&[1, 2, 5, 6, 7, 9, 10]);
        t.key(NONE, Key::Home, &mut ui);
        t.key(CTRL, Key::Char('a'), &mut ui);
        rows.chosen(&[1, 2, 5, 6, 7, 9, 10]);
        // Moving without selecting, then adding a row.
        t.key(NONE, Key::Home, &mut ui);
        t.key(CTRL, Key::Down, &mut ui);
        t.key(CTRL, Key::Down, &mut ui);
        t.key(CTRL, Key::Space, &mut ui);
        rows.chosen(&[1, 5]);
        t.key(NONE, Key::Enter, &mut ui);
        assert_eq!(rows.seen.borrow()[0], [5]);
        t.settle(&mut ui);
        assert!(!t.animating);
    }
}

#[test]
fn a_disabled_row_ignores_the_pointer() {
    for kind in 0..3 {
        let rows = Rows::new(kind, &[3, 4]);
        let mut t = Harness::new(420.0, 600.0);
        let mut ui = |ui: &mut Ui| rows.show(ui);
        t.settle(&mut ui);
        let at = |t: &Harness, i: usize| row_no(t, i).center();
        assert!(!t.get("Row 4").unwrap().enabled && t.get("Row 3").unwrap().enabled);
        t.move_to(vec2(410.0, 590.0));
        t.settle(&mut ui);
        let calm = t.snapshot();
        t.move_to(at(&t, 3));
        t.settle(&mut ui);
        assert!(t.snapshot().pixels() == calm.pixels(), "a highlight, kind {kind}");
        let p = at(&t, 3);
        t.click_at(p, &mut ui);
        double_click(&mut t, p, &mut ui);
        t.right_click_at(p, &mut ui);
        rows.nothing_happened();
        assert!(t.get("About 3").is_none());
        t.click_at(at(&t, 2), &mut ui);
        rows.chosen(&[2]);
        for m in [NONE, CTRL, SHIFT] {
            click_with(&mut t, m, p, &mut ui);
            rows.chosen(&[2]);
        }
        let six = at(&t, 6);
        click_with(&mut t, SHIFT, six, &mut ui);
        rows.chosen(&[2, 5, 6]);
        assert_eq!(rows.seen.borrow()[1], [2, 6]);
        // The other rows still have their menu.
        t.right_click_at(at(&t, 5), &mut ui);
        assert!(t.get("About 5").is_some(), "kind {kind}");
        t.key(NONE, Key::Escape, &mut ui);
        t.settle(&mut ui);
        // A finger that rests on it opens none either.
        for (i, opens) in [(4, false), (7, true)] {
            let at = at(&t, i);
            t.event(Event::Touch { phase: TouchPhase::Started, at });
            t.run(1.0, &mut ui);
            t.event(Event::Touch { phase: TouchPhase::Ended, at });
            t.settle(&mut ui);
            assert_eq!(t.get(&format!("About {i}")).is_some(), opens, "kind {kind}");
        }
    }
}

#[test]
fn a_disabled_row_stays_selected_and_cannot_be_opened() {
    for kind in 0..3 {
        let rows = Rows::new(kind, &[3, 4]);
        rows.select(&[3]);
        let mut t = Harness::new(420.0, 600.0);
        let mut ui = |ui: &mut Ui| rows.show(ui);
        t.settle(&mut ui);
        // The keyboard starts at what is selected.
        t.key(NONE, Key::Tab, &mut ui);
        for (m, key) in [(NONE, Key::Enter), (NONE, Key::Space), (CTRL, Key::Space), (NONE, Key::ContextMenu), (SHIFT, Key::F(10)), (Modifiers::ALT, Key::Down)] {
            t.key(m, key, &mut ui);
            t.settle(&mut ui);
            rows.chosen(&[3]);
            assert!(t.get("About 3").is_none(), "{key:?}");
        }
        rows.nothing_happened();
        assert_eq!(rows.moves.get(), 0);
        t.key(CTRL, Key::Char('a'), &mut ui);
        rows.chosen(&[0, 1, 2, 3, 5, 6, 7, 8, 9, 10, 11]);
        rows.select(&[3]);
        t.settle(&mut ui);
        t.key(NONE, Key::Down, &mut ui);
        rows.chosen(&[5]);
        // It is faint, and so is the light behind it.
        rows.select(&[3]);
        t.settle(&mut ui);
        t.move_to(vec2(410.0, 590.0));
        t.settle(&mut ui);
        let (spot, faint) = (row_no(&t, 3).center() + vec2(60.0, 0.0), t.snapshot());
        rows.off.borrow_mut().clear();
        t.settle(&mut ui);
        let full = t.snapshot();
        rows.select(&[]);
        t.settle(&mut ui);
        let none = t.snapshot();
        let blue = |i: &Image| i.pixels()[(spot.y as usize * i.width() as usize + spot.x as usize) * 4 + 2] as i32;
        assert!(blue(&faint) - blue(&none) > 4 && blue(&full) - blue(&faint) > 4, "{} {} {}", blue(&none), blue(&faint), blue(&full));
        // It does not flash when the light goes away.
        rows.off.borrow_mut().push(3);
        rows.select(&[3]);
        t.settle(&mut ui);
        rows.select(&[]);
        for _ in 0..12 {
            t.step(FRAME, &mut ui);
            let now = t.snapshot();
            assert!(blue(&now) <= blue(&faint) + 2, "kind {kind}: {} and {}", blue(&now), blue(&faint));
        }
        t.settle(&mut ui);
        assert!(!t.animating);
    }
}

#[test]
fn a_disabled_row_cannot_be_dragged_but_passed() {
    let rows = Rows::new(0, &[2]);
    let mut t = Harness::new(420.0, 600.0);
    let mut ui = |ui: &mut Ui| rows.show(ui);
    t.settle(&mut ui);
    let step = vec2(0.0, 44.0);
    let at = |t: &Harness, i: usize| row_no(t, i).center();
    t.drag(at(&t, 2), at(&t, 2) + step * 2.0, &mut ui);
    t.settle(&mut ui);
    assert_eq!((rows.moves.get(), &rows.order.borrow()[..4]), (0, &[0, 1, 2, 3][..]));
    t.drag(at(&t, 0), at(&t, 0) + step * 3.0, &mut ui);
    t.settle(&mut ui);
    assert_eq!((rows.moves.get(), &rows.order.borrow()[..4]), (1, &[1, 2, 3, 0][..]));
    // It ends when the row in the hand is switched off. Now 3 is the one that is.
    let from = at(&t, 0);
    t.move_to(from);
    t.step(FRAME, &mut ui);
    t.press();
    t.step(FRAME, &mut ui);
    t.move_to(from + step * 2.0);
    t.run(0.2, &mut ui);
    *rows.off.borrow_mut() = vec![0];
    t.run(0.2, &mut ui);
    t.release();
    t.settle(&mut ui);
    assert_eq!(rows.moves.get(), 1);
    assert!(!t.animating);
}

#[test]
fn any_rows_can_be_disabled() {
    for kind in 0..3 {
        // All of them, some that do not exist, and more than once.
        let rows = Rows::new(kind, &(0..12).chain([5, 99, usize::MAX]).collect::<Vec<_>>());
        let mut t = Harness::new(420.0, 600.0);
        let mut ui = |ui: &mut Ui| rows.show(ui);
        t.settle(&mut ui);
        t.key(NONE, Key::Tab, &mut ui);
        for key in [Key::Down, Key::Up, Key::PageDown, Key::PageUp, Key::Home, Key::End, Key::Space, Key::Enter, Key::ContextMenu] {
            for m in [NONE, SHIFT, CTRL] {
                t.key(m, key, &mut ui);
            }
        }
        t.key(CTRL, Key::Char('a'), &mut ui);
        rows.chosen(&[]);
        rows.nothing_happened();
        t.settle(&mut ui);
        assert!(!t.animating);
        // The one the keyboard is at goes away or is switched off.
        *rows.off.borrow_mut() = vec![];
        t.settle(&mut ui);
        t.key(NONE, Key::End, &mut ui);
        rows.chosen(&[11]);
        *rows.off.borrow_mut() = vec![11, 10];
        t.settle(&mut ui);
        rows.chosen(&[11]);
        t.key(NONE, Key::Down, &mut ui);
        rows.chosen(&[11]);
        t.key(NONE, Key::Up, &mut ui);
        rows.chosen(&[9]);
        rows.order.borrow_mut().clear();
        t.settle(&mut ui);
        t.key(NONE, Key::Down, &mut ui);
        assert!(!t.animating);
    }
}

#[test]
fn a_long_list_with_disabled_rows_stays_quick() {
    let n = 1_000_000;
    let mut sel = Some(500_000);
    let mut t = Harness::new(400.0, 500.0);
    let mut ui = |ui: &mut Ui| _ = VirtualList::new(n).disabled_rows([0, 1, n - 1, 500_001]).show(ui, &mut sel, |ui, i| ui.label(format!("n{i}")));
    t.settle(&mut ui);
    t.key(NONE, Key::Tab, &mut ui);
    let began = std::time::Instant::now();
    for _ in 0..200 {
        t.key(NONE, Key::Down, &mut ui);
    }
    t.key(NONE, Key::End, &mut ui);
    t.settle(&mut ui);
    assert!(t.get(&format!("Row {}", n - 1)).is_some());
    t.key(NONE, Key::Home, &mut ui);
    t.settle(&mut ui);
    assert!(began.elapsed().as_secs_f32() < 5.0, "{:?}", began.elapsed());
    assert_eq!(sel, Some(2));

    // With all of them off, the keys find nothing, and looking for a row does not slow it down.
    let (n, mut sel) = (200_000, None);
    let off: Vec<usize> = (0..n).collect();
    let mut t = Harness::new(400.0, 500.0);
    let mut ui = |ui: &mut Ui| _ = VirtualList::new(n).disabled_rows(off.iter().copied()).show(ui, &mut sel, |ui, i| ui.label(format!("n{i}")));
    t.settle(&mut ui);
    let time = |t: &mut Harness, ui: Build| {
        let began = std::time::Instant::now();
        (0..60).for_each(|_| t.step(FRAME, ui));
        began.elapsed().as_secs_f32()
    };
    let before = time(&mut t, &mut ui);
    t.key(NONE, Key::Tab, &mut ui);
    t.key(NONE, Key::Down, &mut ui);
    let after = time(&mut t, &mut ui);
    assert!(after < before * 4.0, "{after} and {before}");
    assert!(!t.animating && sel.is_none());
}

#[test]
fn a_whole_list_that_is_disabled_fades_its_rows_once() {
    let picture = |some: bool| {
        let mut t = Harness::new(300.0, 200.0);
        t.settle(&mut |ui| {
            let list = List::new().enabled(false);
            let list = if some { list.disabled_rows([0, 1]) } else { list };
            list.show(ui, &mut Some(1), &[1, 2, 3], |i| *i, |ui, i, _| ui.label(format!("n{i}")));
        });
        t.snapshot().pixels().to_vec()
    };
    assert!(picture(true) == picture(false));
}

#[test]
fn cells_of_disabled_rows_cannot_be_edited() {
    let edits = RefCell::new(Vec::new());
    let (mut sel, off) = (Some(1usize), RefCell::new(vec![1, 2]));
    let mut t = Harness::new(420.0, 400.0);
    let mut ui = |ui: &mut Ui| {
        let table = Table::new().column(TableColumn::new("A").editable()).column(TableColumn::new("B").editable()).disabled_rows(off.borrow().iter().copied());
        let out = table.show(ui, &mut sel, &[0usize, 1, 2, 3, 4], |i| *i, |ui, i, c| ui.table_text(format!("{c}{i}")));
        edits.borrow_mut().extend(out.edited);
    };
    t.settle(&mut ui);
    let cell = |t: &Harness, i: usize| row_no(t, i).center() + vec2(-80.0, 0.0);
    let typing = |t: &Harness| t.semantics().iter().any(|s| s.role == Role::TextField);
    let at = cell(&t, 1);
    double_click(&mut t, at, &mut ui);
    assert!(!typing(&t));
    t.key(NONE, Key::Tab, &mut ui);
    t.key(NONE, Key::F(2), &mut ui);
    t.settle(&mut ui);
    assert!(!typing(&t));
    // Tab goes on in the next row that can be edited, and back.
    let at = cell(&t, 0);
    double_click(&mut t, at, &mut ui);
    assert!(typing(&t));
    for (m, text) in [(NONE, "x"), (NONE, "y"), (SHIFT, "z"), (NONE, "w")] {
        t.type_text(text, &mut ui);
        t.key(m, Key::Tab, &mut ui);
        t.settle(&mut ui);
    }
    let said: Vec<_> = edits.borrow().iter().map(|e| (e.row, e.column, e.text.clone())).collect();
    let is = |r, c, s: &str| (r, c, s.to_string());
    assert_eq!(said, [is(0, 0, "x"), is(0, 1, "y"), is(3, 0, "z"), is(0, 1, "w")]);
    // The row that is being edited is switched off.
    assert!(typing(&t));
    t.type_text("never", &mut ui);
    *off.borrow_mut() = vec![3];
    t.settle(&mut ui);
    assert!(!typing(&t) && edits.borrow().len() == 4 && !t.animating);
}

#[test]
fn a_table_that_unfolds_passes_over_disabled_rows() {
    // Unfolded: 0 Motor, 1 Bolt, 2 Nut, 3 Wheel, 4 Door.
    let (sel, open) = (RefCell::new(Some("Motor 发动机")), RefCell::new(HashSet::from(["Motor 发动机"])));
    let off = RefCell::new(vec![1, 3]);
    let mut t = Harness::new(420.0, 400.0);
    let items = parts();
    let mut ui = |ui: &mut Ui| {
        let table = Table::new().column(TableColumn::new("Part")).disabled_rows(off.borrow().iter().copied());
        table.show_tree(ui, &mut *sel.borrow_mut(), &mut open.borrow_mut(), &items, |p| p.name, |p| &p.parts, |ui, p, _| ui.table_text(p.name));
    };
    t.settle(&mut ui);
    t.key(NONE, Key::Tab, &mut ui);
    t.key(NONE, Key::Right, &mut ui);
    assert_eq!(*sel.borrow(), Some("Nut 螺母"));
    t.key(NONE, Key::Down, &mut ui);
    assert_eq!(*sel.borrow(), Some("Door 车门"));
    t.key(NONE, Key::Up, &mut ui);
    t.key(NONE, Key::Left, &mut ui);
    assert_eq!(*sel.borrow(), Some("Motor 发动机"));
    // There is nothing around it that could be chosen, but its arrow still works.
    *off.borrow_mut() = vec![0];
    *sel.borrow_mut() = Some("Bolt");
    t.settle(&mut ui);
    t.key(NONE, Key::Down, &mut ui);
    t.key(NONE, Key::Left, &mut ui);
    assert_eq!(*sel.borrow(), Some("Bolt"));
    let arrow = row_no(&t, 0);
    t.click_at(vec2(arrow.x + 16.0, arrow.center().y), &mut ui);
    t.settle(&mut ui);
    assert!(open.borrow().is_empty());
    assert_eq!(*sel.borrow(), Some("Bolt"));
    assert!(!t.animating);
}

#[test]
fn items_of_a_tree_can_be_disabled() {
    let sel = RefCell::new(None);
    let (off, seen) = (RefCell::new(vec!["a", "lib", "docs"]), RefCell::new(Vec::new()));
    let toggles = Cell::new(false);
    let mut t = Harness::new(400.0, 400.0);
    let mut ui = |ui: &mut Ui| {
        let on = |k: &str| !off.borrow().contains(&k);
        let item = |k: &'static str| TreeItem::new(k, k).enabled(on(k));
        let tree = Tree::new().id(Id::new("tree"));
        let r = if toggles.get() { tree.click_toggles() } else { tree }.show(ui, &mut *sel.borrow_mut(), |t| {
            t.leaf(item("a"));
            t.branch(item("src").start_open(), |t| {
                t.leaf(item("lib"));
                t.leaf(item("main"));
            });
            t.branch(item("docs").start_open(), |t| {
                t.leaf(item("intro"));
                t.leaf(item("last"));
            });
        });
        seen.borrow_mut().extend(r.activated.into_iter().chain(r.secondary_clicked));
        r.context_menu(ui, |m, k| m.header(format!("About {k}")));
    };
    t.settle(&mut ui);
    assert!(!t.get("lib").unwrap().enabled && t.get("main").unwrap().enabled);
    // By keyboard: the first one, over the disabled ones, in and out.
    t.key(NONE, Key::Tab, &mut ui);
    t.settle(&mut ui);
    assert_eq!(*sel.borrow(), Some("src"));
    for (key, to) in [
        (Key::Right, "main"),
        (Key::Down, "intro"),
        (Key::Left, "intro"),
        (Key::Down, "last"),
        (Key::Down, "last"),
        (Key::Home, "src"),
        (Key::Up, "src"),
        (Key::End, "last"),
        (Key::PageUp, "src"),
        (Key::Down, "main"),
        (Key::Left, "src"),
    ] {
        t.key(NONE, key, &mut ui);
        t.settle(&mut ui);
        assert_eq!(*sel.borrow(), Some(to), "{key:?}");
    }
    let p = t.find("lib").center();
    t.click_at(p, &mut ui);
    double_click(&mut t, p, &mut ui);
    t.right_click_at(p, &mut ui);
    assert_eq!(*sel.borrow(), Some("src"));
    // Typing finds others only.
    t.type_text("l", &mut ui);
    assert_eq!(*sel.borrow(), Some("last"));
    assert!(seen.borrow().is_empty());
    // One that the program has selected stays so, and is not opened.
    *sel.borrow_mut() = Some("lib");
    t.settle(&mut ui);
    for key in [Key::Enter, Key::ContextMenu] {
        t.key(NONE, key, &mut ui);
        t.settle(&mut ui);
        assert_eq!(*sel.borrow(), Some("lib"));
    }
    assert!(seen.borrow().is_empty() && t.get("About lib").is_none());
    t.key(NONE, Key::Down, &mut ui);
    assert_eq!(*sel.borrow(), Some("main"));
    t.key(NONE, Key::ContextMenu, &mut ui);
    assert!(t.get("About main").is_some());
    t.key(NONE, Key::Escape, &mut ui);
    // Its arrow folds a disabled one, but not a click on it.
    *sel.borrow_mut() = Some("intro");
    toggles.set(true);
    t.settle(&mut ui);
    let r = t.find("docs");
    t.click_at(r.center(), &mut ui);
    t.settle(&mut ui);
    assert!(t.get("intro").is_some());
    let left = t.ui.rect_of(Id::new("tree")).unwrap().x;
    t.click_at(vec2(left + 16.0, r.center().y), &mut ui);
    t.settle(&mut ui);
    assert!(t.get("intro").is_none());
    assert_eq!(*sel.borrow(), Some("intro"));
    assert!(!t.animating);
    // Nothing that could be chosen is left.
    *off.borrow_mut() = vec!["a", "src", "lib", "main", "docs", "intro", "last"];
    for key in [Key::Down, Key::Up, Key::Home, Key::End, Key::Left, Key::Right, Key::Enter] {
        t.key(NONE, key, &mut ui);
    }
    t.type_text("m", &mut ui);
    t.settle(&mut ui);
    assert_eq!(*sel.borrow(), Some("intro"));
}

#[test]
fn right_goes_into_a_branch_past_disabled_ones() {
    let sel = RefCell::new(Some("root"));
    let mut t = Harness::new(300.0, 300.0);
    let mut ui = |ui: &mut Ui| {
        Tree::new().show(ui, &mut *sel.borrow_mut(), |t| {
            t.branch(TreeItem::new("root", "root").start_open(), |t| {
                t.branch(TreeItem::new("off", "off").enabled(false).start_open(), |t| t.leaf(TreeItem::new("deep", "deep")));
            });
            t.branch(TreeItem::new("other", "other").start_open(), |t| t.leaf(TreeItem::new("no", "no").enabled(false)));
            t.leaf(TreeItem::new("last", "last"));
        });
    };
    t.settle(&mut ui);
    t.key(NONE, Key::Tab, &mut ui);
    t.key(NONE, Key::Right, &mut ui);
    assert_eq!(*sel.borrow(), Some("deep"));
    t.key(NONE, Key::Left, &mut ui);
    assert_eq!(*sel.borrow(), Some("root"));
    // There is nothing to choose in this one, and it does not go on below it.
    *sel.borrow_mut() = Some("other");
    t.settle(&mut ui);
    t.key(NONE, Key::Right, &mut ui);
    assert_eq!(*sel.borrow(), Some("other"));
}

// --- Layout of small widgets -----------------------------------------------------

#[test]
fn status_widgets_take_a_layout_style() {
    let mut t = Harness::new(600.0, 600.0);
    let ids = ["banner", "fact", "count", "ring", "dots", "gauge", "face", "badge"].map(Id::new);
    let mut ui = |ui: &mut Ui| {
        Container::new(Style::column().size(500.0, 580.0).align(Align::Start)).show(ui, |ui| {
            Banner::info("Hello 你好").id(ids[0]).width(300.0).margin((10.0, 20.0, 0.0, 30.0)).show(ui, &mut true);
            KeyValue::new("Name", "Ada").id(ids[1]).width(200.0).margin((5.0, 0.0)).show(ui);
            ui.add(Node::new(Id::new("line"), Style::row().width(Len::FULL)), |ui| {
                CountUp::new(12.0).from(12.0).id(ids[2]).grow(1.0).padding((7.0, 3.0, 9.0, 4.0)).show(ui);
                Kbd::new("Ctrl+K").margin((0.0, 0.0, 40.0, 0.0)).show(ui);
            });
            ProgressRing::new(0.5).size(40.0).id(ids[3]).align_self(Align::End).show(ui);
            Spinner::new().size(20.0).id(ids[4]).margin((11.0, 0.0)).show(ui);
            LiquidGauge::new(0.5).size(50.0).id(ids[5]).margin((12.0, 0.0)).show(ui);
            Avatar::new("Ada").size(30.0).id(ids[6]).margin((13.0, 0.0)).show(ui);
            Badge::text("NEW").id(ids[7]).margin((14.0, 0.0)).show(ui);
        });
    };
    t.run(2.0, &mut ui);
    let r = ids.map(|id| t.ui.rect_of(id).expect("shown"));
    assert_eq!((r[0].x, r[0].y, r[0].w), (10.0, 20.0, 300.0));
    assert_eq!((r[1].x, r[1].y, r[1].w), (5.0, r[0].bottom() + 30.0, 200.0));
    let keys = t.find("Ctrl+K");
    assert!(close(keys.right(), 460.0, 0.1) && r[2].x == 0.0 && r[2].right() <= keys.x && r[2].w > 300.0);
    assert_eq!((r[3].right(), r[3].w), (500.0, 40.0));
    assert_eq!([4, 5, 6, 7].map(|i| r[i].x), [11.0, 12.0, 13.0, 14.0]);
    assert_eq!([4, 5, 6].map(|i| r[i].w), [20.0, 50.0, 30.0]);
}

#[test]
fn a_padded_number_keeps_its_size() {
    let picture = |pad: f32| {
        let mut t = Harness::new(200.0, 100.0);
        t.settle(&mut |ui| {
            let at = Style::row().absolute(Some(20.0 - pad), Some(20.0 - pad), None, None);
            ui.add(Node::new(Id::new("at"), at), |ui| CountUp::new(1234.0).from(1234.0).padding(pad).show(ui));
        });
        t.snapshot().pixels().to_vec()
    };
    assert!(picture(0.0) == picture(15.0));
}

#[test]
fn a_banner_with_a_layout_opens_and_closes_without_a_jump() {
    for style in [Style::column().margin(20.0), Style::column().padding(12.0).min_height(200.0), Style::column().height(120.0).margin((0.0, 30.0))] {
        let open = Cell::new(true);
        let mut t = Harness::new(500.0, 500.0);
        let mut ui = |ui: &mut Ui| {
            Container::new(Style::column().size(500.0, 500.0).gap(10.0)).show(ui, |ui| {
                let mut o = open.get();
                let style = style.clone().shrink(0.0);
                Banner::warning("Careful").text("Something").styled(|_| style).show(ui, &mut o);
                ui.add(Node::new(Id::new("below"), Style::row().height(20.0)), |_| ());
            });
        };
        t.settle(&mut ui);
        let below = |t: &Harness| t.ui.rect_of(Id::new("below")).unwrap().y;
        let full = below(&t);
        assert!(full > 60.0);
        for on in [false, true] {
            open.set(on);
            let mut last = below(&t);
            for _ in 0..60 {
                t.step(FRAME, &mut ui);
                assert!((below(&t) - last).abs() < full * 0.2, "{on}: from {last} to {}", below(&t));
                last = below(&t);
            }
            t.settle(&mut ui);
            assert!(close(below(&t), if on { full } else { 0.0 }, 0.1) && !t.animating);
        }
    }
}

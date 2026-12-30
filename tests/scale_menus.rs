//! Everything that opens as a list in a theme that was made larger or smaller.
use std::cell::{Cell, RefCell};
use synex_ui::{prelude::*, testing::Harness};

const NONE: Modifiers = Modifiers::NONE;
const SCALES: [f32; 5] = [0.6, 0.75, 1.0, 1.5, 2.0];

fn scaled(ui: &mut Ui, k: f32, f: impl FnOnce(&mut Ui)) {
    ui.with_theme(move |t| *t = t.clone().scaled(k), f);
}
/// A place for a widget whose menu has room on all sides.
fn page(ui: &mut Ui, k: f32, at: Vec2, f: impl FnOnce(&mut Ui)) {
    Container::new(Style::column().padding((at.x, at.y)).gap(12.0).align(Align::Start)).show(ui, |ui| scaled(ui, k, f));
}
fn key(t: &mut Harness, key: Key, ui: &mut dyn FnMut(&mut Ui)) {
    t.key(NONE, key, ui);
    t.settle(ui);
}
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.0
}
/// The rows that are visible, from top to bottom. None may be cut off at the sides.
fn rows(t: &Harness) -> Vec<(String, Rect)> {
    let mut v = Vec::new();
    for s in t.semantics().into_iter().filter(|s| matches!(s.role, Role::MenuItem | Role::ListItem)) {
        let id = t.id_of(&s.label).unwrap();
        if let (Some(seen), Some(whole)) = (t.ui.visible_rect(id).filter(|r| !r.is_empty()), t.ui.rect_of(id)) {
            v.push((s.label, seen, whole));
        }
    }
    for (name, seen, whole) in &v {
        assert!(near(seen.x, whole.x) && near(seen.w, whole.w), "{name}: {seen:?} of {whole:?}");
    }
    v.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
    v.into_iter().map(|(name, r, _)| (name, r)).collect()
}
fn save(t: &mut Harness, name: &str) {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("scale_menus");
    _ = std::fs::create_dir_all(&dir);
    t.save_png(dir.join(name));
}
/// Width of a text in the font that `font` picks from the scaled theme.
fn text_width(t: &mut Harness, k: f32, text: &str, font: fn(&Theme) -> &TextStyle) -> f32 {
    let theme = Theme::clone(&t.ui.theme()).scaled(k);
    t.ui.layout_text(&TextSpec::new(text, font(&theme).clone()), None).size.x
}

/// Flat surfaces and a dark highlight, so that only the letters are bright.
fn flat(t: &mut Harness) {
    t.ui.set_material(Color::hex(0x15171C));
    t.ui.set_accent(Some(Color::hex(0x202226)));
    t.ui.customize_theme(|t| t.on_accent = Color::WHITE);
}
/// How bright a pixel is, 0 on such a surface.
fn light(i: &Image, x: i32, y: i32) -> i32 {
    let at = (y * i.width() as i32 + x) as usize * 4;
    (i.pixels()[at..at + 3].iter().map(|c| *c as i32).sum::<i32>() - 180).max(0)
}

// --- Menus ---------------------------------------------------------------------------

const LONG: &str = "复制到剪贴板并保留格式 gjpqy";

fn full_menu(m: &mut MenuUi, hit: &RefCell<String>, grid: &mut bool) {
    let item = |i: MenuItem, name: &str| {
        if i.clicked() {
            *hit.borrow_mut() = name.into();
        }
    };
    m.header("Edit");
    item(m.item("Copy").icon(icons::COPY).shortcut("Ctrl+C"), "Copy");
    item(m.item(LONG).icon(icons::EDIT).shortcut("Ctrl+Shift+V"), LONG);
    item(m.item("Tall").description("第二行文字，比上面一行更长一些 gjpqy"), "Tall");
    m.separator();
    m.toggle("Grid", grid);
    m.submenu("Share", |m| {
        for n in ["Mail", "链接", "Print"] {
            if m.item(n).icon(icons::EDIT).clicked() {
                *hit.borrow_mut() = n.into();
            }
        }
    });
    m.item("Delete").icon(icons::TRASH).danger();
}

#[test]
fn menus_keep_their_proportions() {
    for k in SCALES {
        let mut t = Harness::new(1200.0, 800.0);
        let (hit, mut grid) = (RefCell::new(String::new()), true);
        let mut ui = |ui: &mut Ui| page(ui, k, vec2(40.0, 30.0), |ui| _ = MenuButton::new("Menu").show(ui, |m| full_menu(m, &hit, &mut grid)));
        t.settle(&mut ui);
        t.click("Menu", &mut ui);
        let copy = t.find("Copy");
        t.move_to(copy.center());
        t.settle(&mut ui);
        t.click("Share", &mut ui);
        assert!(!t.animating, "{k}: an open menu rests");
        save(&mut t, &format!("menu-{k}.png"));
        assert_eq!(rows(&t).len(), 9, "{k}: all of them have room");
        for (name, h) in [("Edit", 28.0), ("Copy", 32.0), (LONG, 32.0), ("Tall", 48.0), ("Grid", 32.0), ("Share", 32.0), ("Mail", 32.0)] {
            assert!(near(t.find(name).h, h * k), "{k} {name}: {:?}", t.find(name));
        }
        // One row follows the other; a line lies between the groups.
        let r = |n: &str| t.find(n);
        assert!(near(r("Copy").y, r("Edit").bottom()) && near(r(LONG).y, r("Copy").bottom()) && near(r("Tall").y, r(LONG).bottom()));
        assert!(near(r("Grid").y - r("Tall").bottom(), 9.0 * k));
        // The gap below the button, and the space around the rows.
        assert!(near(r("Edit").y - r("Menu").bottom(), 12.0 * k), "{k}");
        // The submenu lies over the edge, and its first row beside the one it belongs to.
        assert!(near(r("Mail").y, r("Share").y) && near(r("Mail").x - r("Share").right(), (6.0 - 5.0 + 6.0) * k), "{k}: {:?} {:?}", r("Mail"), r("Share"));
        // Marks and icons take their part of the row, and what is left has room for the texts.
        let columns = (22.0 + 26.0) * k;
        let (label, keys) = (text_width(&mut t, k, LONG, |t| &t.body), text_width(&mut t, k * 12.5 / 14.0, "Ctrl+Shift+V", |t| &t.body));
        assert!(t.find(LONG).w + 1.0 >= 20.0 * k + columns.min(26.0 * k) + label + 14.0 * k + keys, "{k}");
        let note = text_width(&mut t, k, "第二行文字，比上面一行更长一些 gjpqy", |t| &t.caption);
        assert!(t.find("Tall").w + 1.0 >= 20.0 * k + 26.0 * k + note, "{k}");
    }
}

#[test]
fn a_menu_is_as_wide_as_the_theme_is_large() {
    let long = "A very long name that would go on and on if it was allowed to, and then some more";
    for k in SCALES {
        let mut t = Harness::new(900.0, 700.0);
        let mut ui = |ui: &mut Ui| {
            page(ui, k, vec2(20.0, 20.0), |ui| {
                MenuButton::new("Short").show(ui, |m| _ = m.item("One").clicked());
                MenuButton::new("Long").show(ui, |m| _ = m.item(long).clicked());
                MenuButton::new("Own").menu_width(300.0).show(ui, |m| _ = m.item("Two").clicked());
            })
        };
        t.settle(&mut ui);
        t.click("Short", &mut ui);
        assert!(near(t.find("One").w, (180.0 - 12.0) * k), "{k}: {:?}", t.find("One"));
        key(&mut t, Key::Escape, &mut ui);
        t.click("Long", &mut ui);
        assert!(near(t.find(long).w, (340.0 - 12.0) * k), "{k}: {:?}", t.find(long));
        key(&mut t, Key::Escape, &mut ui);
        t.click("Own", &mut ui);
        assert!(near(t.find("Two").w, 300.0 - 12.0 * k), "a width of your own is kept: {:?}", t.find("Two"));
    }
}

#[test]
fn a_menu_takes_on_a_new_scale() {
    let k = Cell::new(2.0);
    let mut t = Harness::new(900.0, 700.0);
    let mut ui = |ui: &mut Ui| {
        page(ui, k.get(), vec2(20.0, 20.0), |ui| {
            MenuButton::new("Menu").show(ui, |m| {
                m.item("One with a name").icon(icons::COPY);
                m.item("Two");
            });
        })
    };
    t.settle(&mut ui);
    t.click("Menu", &mut ui);
    let large = t.find("Two");
    // While it is open, and from one time to the next.
    k.set(0.75);
    t.settle(&mut ui);
    let small = t.find("Two");
    assert!(near(large.h, 64.0) && near(small.h, 24.0) && near(small.w, 168.0 * 0.75), "{large:?} {small:?}");
    key(&mut t, Key::Escape, &mut ui);
    k.set(1.0);
    t.click("Menu", &mut ui);
    assert_eq!((t.find("Two").w, t.find("Two").h), (168.0, 32.0));
    assert!(!t.animating);
}

#[test]
fn labels_stay_beside_their_icons_while_the_scale_changes() {
    // While the menu is open, and when one of its items is what changes the scale.
    for chosen in [false, true] {
        let k = Cell::new(1.0);
        let mut t = Harness::new(500.0, 400.0);
        flat(&mut t);
        let mut ui = |ui: &mut Ui| {
            page(ui, k.get(), vec2(20.0, 20.0), |ui| {
                MenuButton::new("Menu").show(ui, |m| {
                    m.toggle("Normal", &mut true).icon(icons::COPY);
                    if m.item("A larger one").icon(icons::EDIT).clicked() {
                        k.set(1.1);
                    }
                });
            })
        };
        t.settle(&mut ui);
        t.click("Menu", &mut ui);
        let (id, w) = (t.id_of("A larger one").unwrap(), text_width(&mut t, 1.1, "A larger one", |t| &t.body));
        if chosen {
            let p = t.find("A larger one").center();
            t.move_to(p);
            t.press();
            t.step(0.016, &mut ui);
            t.release();
            for _ in 0..20 {
                if k.get() == 1.0 {
                    t.step(0.016, &mut ui);
                }
            }
            assert_eq!(k.get(), 1.1);
        } else {
            k.set(1.1);
        }
        for i in 0..3 {
            t.step(0.016, &mut ui);
            let r = t.ui.rect_of(id).unwrap();
            // The last letters lie where nothing would be if the columns had no width.
            let end = rect(r.x + (10.0 + 22.0 + 26.0) * 1.1 + w - 14.0, r.y + 6.0, 14.0, r.h - 12.0);
            let image = t.snapshot();
            let bright = (end.y as i32..end.bottom() as i32).flat_map(|y| (end.x as i32..end.right() as i32).map(move |x| (x, y)));
            assert!(bright.map(|(x, y)| light(&image, x, y)).sum::<i32>() > 200, "{chosen} {i}: {r:?} {end:?}");
        }
        t.settle(&mut ui);
        assert!(!t.animating);
    }
}

#[test]
fn the_pointer_and_the_keys_find_the_right_item() {
    for k in SCALES {
        let mut t = Harness::new(900.0, 800.0);
        let (hit, mut grid) = (RefCell::new(String::new()), true);
        let mut ui = |ui: &mut Ui| page(ui, k, vec2(40.0, 30.0), |ui| _ = MenuButton::new("Menu").show(ui, |m| full_menu(m, &hit, &mut grid)));
        t.settle(&mut ui);
        // At the first and the last pixel of a row.
        for name in ["Copy", LONG, "Tall"] {
            for end in [0, 1] {
                t.click("Menu", &mut ui);
                let r = t.find(name);
                hit.borrow_mut().clear();
                t.click_at(vec2(r.center().x, if end == 0 { r.y + 1.0 } else { r.bottom() - 1.0 }), &mut ui);
                assert_eq!(*hit.borrow(), name, "{k}");
                assert!(t.get("Copy").is_none(), "{k}: closed");
            }
        }
        // On into the submenu.
        t.click("Menu", &mut ui);
        t.click("Share", &mut ui);
        let r = t.find("链接");
        t.click_at(vec2(r.x + 2.0, r.bottom() - 1.0), &mut ui);
        assert_eq!(*hit.borrow(), "链接", "{k}");
        // The same with the keyboard: up to the last but one, right, down, down.
        key(&mut t, Key::Tab, &mut ui);
        key(&mut t, Key::Enter, &mut ui);
        for step in [Key::Up, Key::Up, Key::Right, Key::Down, Key::Down, Key::Enter] {
            key(&mut t, step, &mut ui);
        }
        assert_eq!(*hit.borrow(), "Print", "{k}");
        assert!(!t.animating);
    }
}

#[test]
fn a_long_menu_scrolls_to_where_the_keyboard_is() {
    for k in SCALES {
        let mut t = Harness::new(500.0, 420.0);
        let hit = Cell::new(0);
        let mut ui = |ui: &mut Ui| {
            page(ui, k, vec2(20.0, 20.0), |ui| {
                MenuButton::new("Menu").show(ui, |m| {
                    for i in 0..500 {
                        if i % 50 == 0 {
                            m.header(format!("Part {i}"));
                        }
                        if m.item(format!("Item {i}")).clicked() {
                            hit.set(i);
                        }
                    }
                });
            })
        };
        t.settle(&mut ui);
        t.click("Menu", &mut ui);
        let top = t.find("Item 0").y;
        for (keys, want) in [(vec![Key::Down], 0), (vec![Key::End], 499), (vec![Key::Up, Key::Up, Key::Up], 496), (vec![Key::Home], 0)] {
            for i in keys {
                key(&mut t, i, &mut ui);
            }
            let r = t.find(&format!("Item {want}"));
            assert!(near(r.h, 32.0 * k) && r.y + 1.0 >= top - 34.0 * k && r.bottom() <= 412.0, "{k} {want}: {r:?}");
        }
        // Page by page, never past what was seen.
        key(&mut t, Key::PageDown, &mut ui);
        key(&mut t, Key::Enter, &mut ui);
        let page = 420.0 / (32.0 * k);
        assert!(hit.get() as f32 > page * 0.4 && (hit.get() as f32) < page, "{k}: {}", hit.get());
    }
}

#[test]
fn a_menu_bar_and_a_context_menu_follow() {
    for k in SCALES {
        let mut t = Harness::new(900.0, 500.0);
        let hit = RefCell::new(String::new());
        let mut ui = |ui: &mut Ui| {
            page(ui, k, vec2(30.0, 30.0), |ui| {
                MenuBar::new().show(ui, |b| {
                    for n in ["文件(F)", "Edit"] {
                        b.menu(n, |m| {
                            for i in 0..4 {
                                if m.item(format!("{n} {i}")).clicked() {
                                    *hit.borrow_mut() = format!("{n} {i}");
                                }
                            }
                        });
                    }
                });
                ui.button("Photo").context_menu(ui, |m| {
                    for n in ["Open", "Close"] {
                        if m.item(n).clicked() {
                            *hit.borrow_mut() = n.into();
                        }
                    }
                });
            })
        };
        t.settle(&mut ui);
        assert!(near(t.find("Menu bar").h, 32.0 * k) && near(t.find("Edit").h, 32.0 * k), "{k}");
        t.click("Edit", &mut ui);
        save(&mut t, &format!("bar-{k}.png"));
        assert!(near(t.find("Edit 0").y - t.find("Edit").bottom(), 11.0 * k) && near(t.find("Edit 0").w, 188.0 * k), "{k}");
        let r = t.find("Edit 3");
        t.click_at(vec2(r.x + 3.0, r.bottom() - 1.0), &mut ui);
        assert_eq!(*hit.borrow(), "Edit 3", "{k}");
        let p = t.find("Photo").center();
        t.right_click_at(p, &mut ui);
        assert!(near(t.find("Open").h, 32.0 * k) && near(t.find("Open").y - p.y, 6.0 * k), "{k}");
        t.click("Close", &mut ui);
        assert_eq!(*hit.borrow(), "Close", "{k}");
    }
}

// --- Selects -------------------------------------------------------------------------

fn fonts() -> Vec<SelectOption> {
    vec![
        SelectOption::new("Inter").icon(icons::EDIT).description("Neutral and clear").group("Sans"),
        SelectOption::new("思源黑体").icon(icons::MOON).description("中文字体，适合正文 gjpqy").group("Sans"),
        SelectOption::new("Georgia").icon(icons::COPY).group("Serif"),
        SelectOption::new("Times").enabled(false).group("Serif"),
        SelectOption::new("Loose").icon(icons::SORT),
    ]
}

/// How far the letters in `r`, in device pixels, have moved from one picture to the other.
fn moved(a: &Image, b: &Image, r: Rect) -> (i32, i32) {
    let near = (-2..=2).flat_map(|y| (-2..=2).map(move |x| (x, y)));
    near.min_by_key(|(dx, dy)| {
        let row = |y: i32| (r.x as i32..r.right() as i32).map(|x| (light(a, x, y) - light(b, x + dx, y + dy)).abs()).sum::<i32>();
        (r.y as i32..r.bottom() as i32).map(row).sum::<i32>()
    })
    .unwrap()
}

#[test]
fn the_chosen_label_lies_exactly_over_the_control() {
    let plain = [SelectOption::new("Haus gjpq"), SelectOption::new("上海市 Hg")];
    let notes = plain.clone().map(|o| o.icon(icons::EDIT).description("Hg"));
    for (k, sf) in SCALES.into_iter().flat_map(|k| [(k, 1.0), (k, 1.25), (k, 2.0)]) {
        for (at, items) in [&plain, &notes].into_iter().enumerate() {
            let mut t = Harness::with_scale(500.0, 500.0, sf);
            flat(&mut t);
            // On whole pixels, and between them.
            let place = [vec2(100.0, 201.0), vec2(100.3, 200.6)][at];
            let mut ui = |ui: &mut Ui| page(ui, k, place, |ui| _ = Select::new(items).hidden_label("Word").show(ui, &mut { at }));
            t.settle(&mut ui);
            let c = t.find("Word");
            let before = t.snapshot();
            t.click("Word", &mut ui);
            let row = t.find(plain[at].label());
            assert!(row.x < c.x && row.right() > c.right(), "{k}: {row:?} {c:?}");
            let left = if at == 0 { 10.0 } else { 36.0 } * k;
            let label = rect((c.x + left) * sf, (c.y + 5.0 * k) * sf, 60.0 * k * sf, (c.h - 10.0 * k) * sf);
            assert_eq!(moved(&before, &t.snapshot(), label), (0, 0), "{k} at {sf}: {row:?} {c:?}");
        }
    }
}

#[test]
fn a_select_with_everything_follows_the_scale() {
    for k in SCALES {
        for start in 0..5usize {
            if start == 3 {
                continue;
            }
            let mut t = Harness::new(800.0, 1200.0);
            let (value, items) = (Cell::new(start), fonts());
            let mut ui = |ui: &mut Ui| {
                page(ui, k, vec2(100.0, 560.0), |ui| {
                    let mut v = value.get();
                    Select::new(&items).hidden_label("Font").show(ui, &mut v);
                    value.set(v);
                })
            };
            t.settle(&mut ui);
            let control = t.find("Font");
            t.click("Font", &mut ui);
            assert!(!t.animating);
            assert_eq!(rows(&t).len(), 5, "{k}: all of them have room");
            if start == 1 {
                save(&mut t, &format!("select-{k}.png"));
            }
            for (name, h) in [("Sans", 28.0), ("Inter", 48.0), ("思源黑体", 48.0), ("Serif", 28.0), ("Georgia", 32.0), ("Times", 32.0), ("Loose", 32.0)] {
                assert!(near(t.find(name).h, h * k), "{k} {name}: {:?}", t.find(name));
            }
            assert!(near(t.find("Loose").y - t.find("Times").bottom(), 9.0 * k), "a line above what has no group");
            if start == 2 || start == 4 {
                let row = t.find(items_label(start));
                assert!(near(row.center().y, control.center().y), "{k}: {row:?} {control:?}");
            }
            // The rows reach over both ends of the control, and the texts have room.
            let r = t.find("思源黑体");
            assert!(r.x < control.x && r.right() > control.right() - 6.0 * k);
            let note = text_width(&mut t, k, "中文字体，适合正文 gjpqy", |t| &t.caption);
            assert!(r.w >= (20.0 + 22.0 + 26.0) * k + note - 1.0, "{k}: {r:?} {note}");
            // The last pixel of the row above the one that is asked for.
            t.click_at(vec2(r.center().x, r.bottom() - 1.0), &mut ui);
            assert_eq!(value.get(), 1, "{k}");
            t.click("Font", &mut ui);
            key(&mut t, Key::Down, &mut ui);
            key(&mut t, Key::Down, &mut ui);
            key(&mut t, Key::Enter, &mut ui);
            assert_eq!(value.get(), 4, "{k}: over the disabled one");
        }
    }
}
fn items_label(i: usize) -> &'static str {
    ["Inter", "思源黑体", "Georgia", "Times", "Loose"][i]
}

#[test]
fn long_scaled_lists_open_at_the_choice_and_stay_inside() {
    let items: Vec<String> = (0..10_000).map(|i| format!("Row {i}")).collect();
    for k in [0.6, 0.75, 1.1, 1.5, 2.0] {
        for start in [0, 3, 5_000, 9_998] {
            let mut t = Harness::new(500.0, 700.0);
            let value = Cell::new(start);
            let mut ui = |ui: &mut Ui| {
                page(ui, k, vec2(60.0, 320.0), |ui| {
                    let mut v = value.get();
                    Select::new(&items).hidden_label("Many").show(ui, &mut v);
                    value.set(v);
                })
            };
            t.settle(&mut ui);
            let c = t.find("Many");
            t.click("Many", &mut ui);
            let row = t.find(&format!("Row {start}"));
            assert!(near(row.center().y, c.center().y), "{k} {start}: {row:?} {c:?}");
            let all = rows(&t);
            assert!(all.len() > 4 && all.windows(2).all(|w| near(w[0].1.bottom(), w[1].1.y)), "{k}: {all:?}");
            for (name, r) in all {
                assert!(r.y >= 9.0 && r.bottom() <= 691.0 && r.x >= 9.0 && r.right() <= 491.0, "{k} {name}: {r:?}");
            }
            key(&mut t, Key::Up, &mut ui);
            key(&mut t, Key::Enter, &mut ui);
            assert_eq!(value.get(), if start == 0 { 9_999 } else { start - 1 }, "{k}");
        }
    }
}

#[test]
fn a_searched_list_follows_the_scale() {
    for k in SCALES {
        let mut t = Harness::new(700.0, 800.0);
        let (value, items) = (Cell::new(None), fonts());
        let mut ui = |ui: &mut Ui| {
            page(ui, k, vec2(60.0, 60.0), |ui| {
                let mut v = value.get();
                Select::new(&items).label("Font").searchable().empty_text("nothing").show(ui, &mut v);
                value.set(v);
            })
        };
        t.settle(&mut ui);
        t.click("Font", &mut ui);
        save(&mut t, &format!("search-{k}.png"));
        let c = t.find("Font");
        // The gap, the search field with the space around it, and the first heading.
        assert!(near(t.find("Sans").y - c.bottom(), (6.0 + 40.0 + 6.0) * k), "{k}: {:?} {c:?}", t.find("Sans"));
        assert!(t.ime.is_some_and(|r| near(r.h, 22.0 * k)), "{k}: {:?}", t.ime);
        t.type_text("e", &mut ui);
        t.settle(&mut ui);
        assert!(t.get("思源黑体").is_none());
        let r = t.find("Georgia");
        t.click_at(vec2(r.center().x, r.y + 1.0), &mut ui);
        assert_eq!(value.get(), Some(2), "{k}");
        t.click("Font", &mut ui);
        t.type_text("oo", &mut ui);
        key(&mut t, Key::Enter, &mut ui);
        assert_eq!(value.get(), Some(4), "{k}");
        t.click("Font", &mut ui);
        t.type_text("zzz", &mut ui);
        t.run(0.4, &mut ui);
        save(&mut t, &format!("nothing-{k}.png"));
        key(&mut t, Key::Escape, &mut ui);
        key(&mut t, Key::Escape, &mut ui);
        t.settle(&mut ui);
        assert!(!t.animating);
    }
}

#[test]
fn several_options_in_a_scaled_list() {
    for k in SCALES {
        let mut t = Harness::new(700.0, 800.0);
        let (chosen, items) = (RefCell::new(vec![0usize]), fonts());
        let mut ui = |ui: &mut Ui| {
            page(ui, k, vec2(60.0, 60.0), |ui| _ = MultiSelect::new(&items).label("Fonts").select_all("全部 All").max_rows(3).show(ui, &mut *chosen.borrow_mut()));
        };
        t.settle(&mut ui);
        t.click("Fonts", &mut ui);
        save(&mut t, &format!("multi-{k}.png"));
        // All of them, a line, two headings and three options: that is what fits.
        let (first, c) = (t.find("全部 All"), t.find("Fonts"));
        assert!(near(first.y - c.bottom(), 12.0 * k) && near(first.h, 32.0 * k));
        t.click("Georgia", &mut ui);
        assert_eq!(*chosen.borrow(), [0, 2], "{k}");
        key(&mut t, Key::End, &mut ui);
        key(&mut t, Key::Space, &mut ui);
        assert_eq!(*chosen.borrow(), [0, 2, 4], "{k}");
        let last = t.find("Loose");
        assert!(near(last.h, 32.0 * k), "scrolled into view: {last:?}");
        assert!(last.bottom() - first.y <= (32.0 + 9.0 + 28.0 * 2.0 + 48.0 * 2.0 + 32.0) * k + 2.0, "{k}: {last:?}");
    }
}

// --- Combo box, chips, palette, key caps -------------------------------------------------

const CITIES: [&str; 12] = ["Oslo", "上海 Shanghai gjpqy", "Paris", "Hamburg", "Hong Kong", "Berlin", "Bern", "Rome", "Madrid", "Lima", "Quito", "Cairo"];

#[test]
fn a_combo_box_follows_the_scale() {
    for k in SCALES {
        let mut t = Harness::new(700.0, 700.0);
        let text = RefCell::new("Oslo".to_string());
        let mut ui = |ui: &mut Ui| {
            page(ui, k, vec2(60.0, 40.0), |ui| _ = ComboBox::new(&CITIES).label("City").width(260.0 * k).show(ui, &mut text.borrow_mut()));
        };
        t.settle(&mut ui);
        t.click("City", &mut ui);
        t.settle(&mut ui);
        save(&mut t, &format!("combo-{k}.png"));
        let (c, first) = (t.find("City"), t.find("Oslo"));
        assert!(near(first.h, 34.0 * k) && near(first.y - c.bottom(), 11.0 * k) && near(first.x - c.x, 5.0 * k), "{k}: {first:?} {c:?}");
        for (i, name) in CITIES.iter().enumerate().take(6) {
            assert!(near(t.find(name).y, first.y + 34.0 * k * i as f32), "{k} {name}");
        }
        for name in ["Paris", "Hong Kong"] {
            for end in [0, 1] {
                if t.get(name).is_none() {
                    t.click("City", &mut ui);
                    t.settle(&mut ui);
                }
                let r = t.find(name);
                let before = t.semantics().iter().filter(|s| s.role == Role::ListItem).count();
                assert!(before >= 6);
                t.click_at(vec2(r.center().x, if end == 0 { r.y + 1.0 } else { r.bottom() - 1.0 }), &mut ui);
                assert_eq!(*text.borrow(), name, "{k}");
            }
        }
        // The keyboard brings the last one into view, and it lies inside the sheet.
        t.click("City", &mut ui);
        for _ in 0..5 {
            key(&mut t, Key::Up, &mut ui);
        }
        let (last, c) = (t.find("Cairo"), t.find("City"));
        assert!(near(last.bottom(), c.bottom() + (6.0 + 5.0 + 34.0 * 7.0) * k), "{k}: {last:?} {c:?}");
        key(&mut t, Key::Enter, &mut ui);
        assert_eq!(*text.borrow(), "Cairo", "{k}");
        t.run(2.0, &mut ui);
    }
}

#[test]
fn chips_follow_the_scale() {
    for k in SCALES {
        let mut t = Harness::new(900.0, 400.0);
        let tags = RefCell::new(vec!["one".to_string(), "标签 gjpqy".to_string(), "a longer tag".to_string(), "last".to_string()]);
        let mut ui = |ui: &mut Ui| {
            page(ui, k, vec2(40.0, 40.0), |ui| _ = TokenField::new().label("Tags").icon(icons::EDIT).width(260.0 * k).show(ui, &mut tags.borrow_mut()));
        };
        t.settle(&mut ui);
        save(&mut t, &format!("chips-{k}.png"));
        let (field, one, two) = (t.find("Tags"), t.find("one"), t.find("标签 gjpqy"));
        assert!(near(one.h, 26.0 * k) && near(one.y - field.y, 5.0 * k) && near(two.x - one.right(), 5.0 * k), "{k}: {one:?} {two:?}");
        let words = text_width(&mut t, k * 13.0 / 14.0, "标签 gjpqy", |t| &t.body);
        assert!(two.w + 1.5 >= (7.0 + 14.0 + 5.0 * 2.0 + 18.0 + 4.0) * k + words, "{k}: {two:?} {words}");
        assert!(field.bottom() >= t.find("last").bottom() + 4.0 * k);
        t.click("Remove one", &mut ui);
        assert_eq!(tags.borrow().len(), 3, "{k}");
        t.click("Tags", &mut ui);
        t.type_text("new,", &mut ui);
        t.settle(&mut ui);
        assert!(near(t.find("new").h, 26.0 * k), "{k}");
    }
}

#[test]
fn a_command_palette_follows_the_scale() {
    let list: Vec<Command> = (0..12)
        .map(|i| {
            let c = Command::new(format!("id{i}"), format!("命令 gjpqy {i}")).icon(icons::MOON).shortcut("Ctrl+Shift+N").subtitle("安静的说明");
            if i < 11 { c.group(["File", "视图"][i / 6]) } else { c }
        })
        .collect();
    for k in SCALES {
        let mut t = Harness::new(1400.0, 1000.0);
        let (open, chosen) = (Cell::new(true), Cell::new(None));
        let mut ui = |ui: &mut Ui| {
            scaled(ui, k, |ui| {
                let mut o = open.get();
                if let Some(i) = CommandPalette::new(&list).show(ui, &mut o) {
                    chosen.set(Some(i));
                }
                open.set(o);
            })
        };
        t.settle(&mut ui);
        t.run(1.0, &mut ui);
        save(&mut t, &format!("palette-{k}.png"));
        let name = |i: usize| format!("命令 gjpqy {i}");
        let first = t.find(&name(0));
        assert!(near(first.w, (620.0 - 16.0) * k) && near(first.h, 44.0 * k) && near(t.find("File").h, 30.0 * k), "{k}: {first:?}");
        assert!(near(t.find("File").y - 170.0, 68.0 * k), "{k}: {:?}", t.find("File"));
        for (i, end) in [(1, 0), (2, 1), (5, 0)] {
            open.set(true);
            t.settle(&mut ui);
            t.run(1.0, &mut ui);
            let r = t.find(&name(i));
            t.click_at(vec2(r.center().x, if end == 0 { r.y + 1.0 } else { r.bottom() - 1.0 }), &mut ui);
            assert_eq!((chosen.take(), open.get()), (Some(i), false), "{k}");
            t.move_to(vec2(1.0, 1.0));
            t.settle(&mut ui);
        }
        // Around the start to the end, which has to be scrolled to.
        open.set(true);
        t.settle(&mut ui);
        key(&mut t, Key::Up, &mut ui);
        let last = t.find(&name(11));
        let most = (1000.0 - 170.0 - 60.0 * k - 28.0f32).min(420.0 * k);
        assert!(near(last.h, 44.0 * k) && near(last.bottom(), 170.0 + 60.0 * k + most - 8.0 * k), "{k}: {last:?}");
        assert!(near(last.y - t.find(&name(10)).bottom(), 8.0 * k), "a gap before what has no group");
        key(&mut t, Key::Enter, &mut ui);
        assert_eq!(chosen.take(), Some(11), "{k}");
        t.settle(&mut ui);
        assert!(!t.animating);
    }
}

#[test]
fn key_caps_and_wheels_follow_the_scale() {
    let show = |k: f32| {
        let mut t = Harness::new(900.0, 900.0);
        let mut v = 3;
        t.settle(&mut |ui: &mut Ui| {
            page(ui, k, vec2(20.0, 20.0), |ui| {
                Kbd::new("Ctrl+K").show(ui);
                Kbd::new("Shift+N").small().show(ui);
                WheelPicker::new(&["One", "Two", "Three", "Four", "第五个"]).label("Wheel").unit("min").show(ui, &mut v);
            })
        });
        save(&mut t, &format!("small-{k}.png"));
        ["Ctrl+K", "Shift+N", "Wheel"].map(|n| t.find(n))
    };
    let normal = show(1.0);
    for k in SCALES {
        for (a, b) in show(k).into_iter().zip(normal) {
            // The wheel rounds its width to steps of eight.
            assert!(near(a.h, b.h * k) && (a.w - b.w * k).abs() < 9.0, "{k}: {a:?} {b:?}");
        }
    }
}

#[test]
fn strange_scales_do_no_harm() {
    for k in [0.0, -1.0, f32::NAN, f32::INFINITY, 1.0e-6, 1.0e6] {
        let mut t = Harness::new(500.0, 500.0);
        let (items, open, mut grid) = (fonts(), Cell::new(false), false);
        let list = [Command::new("a", "Alpha").group("File"), Command::new("b", "Beta")];
        let (hit, mut text, mut tags) = (RefCell::new(String::new()), String::new(), vec!["tag".to_string()]);
        let ids = [0, 1, 2, 3, 4].map(Id::new);
        let mut ui = |ui: &mut Ui| {
            ui.with_theme(move |t| t.scale = k, |ui| {
                MenuButton::new("Menu").id(ids[0]).show(ui, |m| full_menu(m, &hit, &mut grid));
                Select::new(&items).id(ids[1]).searchable().show(ui, &mut 1usize);
                Select::new(&items).id(ids[2]).max_rows(2).show(ui, &mut 1usize);
                MultiSelect::new(&items).id(ids[3]).select_all("All").show(ui, &mut vec![1usize]);
                ComboBox::new(&CITIES).id(ids[4]).show(ui, &mut text);
                TokenField::new().show(ui, &mut tags);
                ui.kbd("Ctrl+K");
                WheelPicker::new(&["One", "Two"]).show(ui, &mut 0);
                let mut o = open.get();
                CommandPalette::new(&list).show(ui, &mut o);
                open.set(o);
            });
        };
        t.run(0.2, &mut ui);
        for id in ids {
            t.ui.focus(id);
            for key in [Key::Enter, Key::Down, Key::End, Key::PageUp, Key::Right, Key::Escape, Key::Escape] {
                t.key(NONE, key, &mut ui);
                t.move_to(vec2(60.0, 60.0));
                t.run(0.1, &mut ui);
            }
        }
        open.set(true);
        t.run(0.2, &mut ui);
        t.key(NONE, Key::Up, &mut ui);
        t.type_text("a", &mut ui);
        t.run(0.2, &mut ui);
        // It comes to rest again.
        t.key(NONE, Key::Escape, &mut ui);
        t.key(NONE, Key::Escape, &mut ui);
        t.ui.focus(ids[0]);
        t.key(NONE, Key::Enter, &mut ui);
        t.run(3.0, &mut ui);
        assert!(!open.get() && !t.animating, "{k}");
    }
}

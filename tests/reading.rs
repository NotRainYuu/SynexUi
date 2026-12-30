//! Text to read: selecting and copying it, links, Markdown.

use std::cell::{Cell, RefCell};
use synex_ui::input::TouchPhase;
use synex_ui::{prelude::*, testing::Harness};

fn copied(t: &mut Harness) -> String {
    t.ui.clipboard_text().unwrap_or_default()
}
/// The addresses that were opened in the browser.
fn opened(t: &Harness) -> Vec<String> {
    t.commands.iter().filter_map(|c| if let WindowCommand::OpenUrl(u) = c { Some(u.clone()) } else { None }).collect()
}
/// Drag from one point to another in steps, as a hand does.
fn drag(t: &mut Harness, from: Vec2, to: Vec2, ui: &mut dyn FnMut(&mut Ui)) {
    t.move_to(from);
    t.step(1.0 / 60.0, ui);
    t.press();
    t.step(1.0 / 60.0, ui);
    for i in 1..=8 {
        t.move_to(from + (to - from) * (i as f32 / 8.0));
        t.step(1.0 / 60.0, ui);
    }
    t.release();
    t.step(1.0 / 60.0, ui);
}
fn copy(t: &mut Harness, ui: &mut dyn FnMut(&mut Ui)) -> String {
    t.ui.copy_text("nothing");
    t.key(Modifiers::COMMAND, Key::Char('c'), ui);
    copied(t)
}

#[test]
fn a_label_is_selected_with_the_mouse() {
    let mut ui = |ui: &mut Ui| {
        Label::new("Hello brave new world").selectable().id(Id::new("l")).show(ui);
        ui.label("Not this");
    };
    let mut t = Harness::new(400.0, 200.0);
    t.settle(&mut ui);
    assert_eq!(copy(&mut t, &mut ui), "nothing");
    let r = t.find("Hello brave new world");
    // From the very beginning far past the end.
    drag(&mut t, vec2(r.x + 1.0, r.center().y), vec2(390.0, r.center().y), &mut ui);
    assert_eq!(t.ui.selected_text().as_deref(), Some("Hello brave new world"));
    assert_eq!(copy(&mut t, &mut ui), "Hello brave new world");
    // A click takes the selection away, and so does one anywhere else.
    t.run(0.6, &mut ui);
    t.click_at(r.center(), &mut ui);
    assert_eq!(t.ui.selected_text(), None);
    t.run(0.6, &mut ui);
    // Twice takes a word, three times all of it.
    let p = vec2(r.x + 60.0, r.center().y);
    t.click_at(p, &mut ui);
    t.click_at(p, &mut ui);
    assert_eq!(copy(&mut t, &mut ui), "brave");
    t.click_at(p, &mut ui);
    assert_eq!(copy(&mut t, &mut ui), "Hello brave new world");
    t.click_at(vec2(200.0, 180.0), &mut ui);
    assert_eq!(t.ui.selected_text(), None);
    assert_eq!(copy(&mut t, &mut ui), "nothing");
}

#[test]
fn a_selection_goes_across_texts() {
    let clicks = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        ui.label("Before");
        Selectable::new().id(Id::new("area")).show(ui, |ui| {
            ui.heading("第一段");
            ui.row(|ui| {
                ui.label("Left");
                ui.label("Right");
            });
            if ui.button("Press").clicked() {
                clicks.set(clicks.get() + 1);
            }
            ui.label("The last one");
        });
        ui.label("After");
    };
    let mut t = Harness::new(500.0, 400.0);
    t.settle(&mut ui);
    let (a, b, l, r) = (t.find("第一段"), t.find("The last one"), t.find("Left"), t.find("Right"));
    assert!(l.y < r.bottom() && r.x > l.right());
    drag(&mut t, vec2(a.x + 1.0, a.center().y), vec2(b.x + 400.0, b.center().y), &mut ui);
    assert_eq!(copy(&mut t, &mut ui), "第一段\nLeft\tRight\nThe last one");
    // Upwards it is the same.
    drag(&mut t, vec2(b.x + 400.0, b.center().y), vec2(a.x - 5.0, a.y - 5.0), &mut ui);
    assert_eq!(copy(&mut t, &mut ui), "第一段\nLeft\tRight\nThe last one");
    // A button inside works and takes the selection away as anything else does.
    t.click("Press", &mut ui);
    assert_eq!(clicks.get(), 1);
    // Everything, with the keyboard after a click, and from the menu.
    t.run(0.6, &mut ui);
    t.click_at(l.center(), &mut ui);
    t.key(Modifiers::COMMAND, Key::Char('a'), &mut ui);
    assert_eq!(copy(&mut t, &mut ui), "第一段\nLeft\tRight\nThe last one");
    t.click_at(vec2(480.0, 390.0), &mut ui);
    assert_eq!(t.ui.selected_text(), None);
    t.right_click_at(l.center(), &mut ui);
    t.settle(&mut ui);
    assert!(!t.get("Copy").unwrap().enabled);
    t.click("Select all", &mut ui);
    t.settle(&mut ui);
    assert_eq!(t.ui.selected_text().as_deref(), Some("第一段\nLeft\tRight\nThe last one"));
    t.right_click_at(l.center(), &mut ui);
    t.settle(&mut ui);
    // The menu does not take away what it is about.
    t.ui.copy_text("nothing");
    t.click("Copy", &mut ui);
    assert_eq!(copied(&mut t), "第一段\nLeft\tRight\nThe last one");
    // Shift goes on from where it began.
    t.run(0.6, &mut ui);
    t.click_at(vec2(l.x + 1.0, l.center().y), &mut ui);
    t.event(Event::Modifiers(Modifiers::SHIFT));
    t.click_at(vec2(r.right() - 1.0, r.center().y), &mut ui);
    t.event(Event::Modifiers(Modifiers::NONE));
    assert_eq!(copy(&mut t, &mut ui), "Left\tRight");
}

#[test]
fn only_one_place_has_a_selection() {
    let mut text = String::from("field");
    let mut ui = |ui: &mut Ui| {
        Label::new("One text").selectable().show(ui);
        Label::new("Two text").selectable().show(ui);
        TextField::new().label("Field").show(ui, &mut text);
    };
    let mut t = Harness::new(400.0, 300.0);
    t.settle(&mut ui);
    let (a, b) = (t.find("One text"), t.find("Two text"));
    drag(&mut t, vec2(a.x, a.center().y), vec2(390.0, a.center().y), &mut ui);
    assert_eq!(t.ui.selected_text().as_deref(), Some("One text"));
    drag(&mut t, vec2(b.x, b.center().y), vec2(390.0, b.center().y), &mut ui);
    assert_eq!(copy(&mut t, &mut ui), "Two text");
    // Inside of a text field, copying is about the field.
    t.click("Field", &mut ui);
    t.key(Modifiers::COMMAND, Key::Char('a'), &mut ui);
    assert_eq!(copy(&mut t, &mut ui), "field");
    assert_eq!(t.ui.selected_text(), None);
}

#[test]
fn dragging_past_the_edge_scrolls() {
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().height(200.0).id(Id::new("s")).show(ui, |ui| {
            ui.selectable(|ui| (0..60).for_each(|i| ui.label(format!("Line {i}"))));
        });
        ui.label("Below");
    };
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    let r = t.find("Line 2");
    t.move_to(vec2(r.x, r.center().y));
    t.step(1.0 / 60.0, &mut ui);
    t.press();
    t.step(1.0 / 60.0, &mut ui);
    t.move_to(vec2(200.0, 260.0));
    t.run(3.0, &mut ui);
    let s = t.ui.selected_text().unwrap();
    assert!(s.starts_with("Line 2\nLine 3\n") && s.lines().count() > 30, "{s}");
    t.release();
    t.run(0.5, &mut ui);
    assert_eq!(t.ui.selected_text().unwrap().lines().count(), s.lines().count());
    // The wheel moves the text, not the selection.
    t.event(Event::Wheel(vec2(0.0, 300.0)));
    t.run(1.0, &mut ui);
    assert_eq!(t.ui.selected_text().unwrap(), s);
}

#[test]
fn a_finger_scrolls_and_selects_after_a_rest() {
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().height(200.0).id(Id::new("s")).show(ui, |ui| {
            ui.selectable(|ui| (0..60).for_each(|i| ui.label(format!("Line number {i}"))));
        });
    };
    let mut t = Harness::new(400.0, 300.0);
    t.settle(&mut ui);
    let p = t.find("Line number 5").center();
    let touch = |t: &mut Harness, phase, at| t.event(Event::Touch { phase, at });
    touch(&mut t, TouchPhase::Started, p);
    t.step(1.0 / 60.0, &mut ui);
    for i in 1..10 {
        touch(&mut t, TouchPhase::Moved, p - vec2(0.0, 10.0 * i as f32));
        t.step(1.0 / 60.0, &mut ui);
    }
    touch(&mut t, TouchPhase::Ended, p - vec2(0.0, 90.0));
    t.run(2.0, &mut ui);
    assert!(t.ui.scroll_offset(Id::new("s")).y > 60.0);
    assert_eq!(t.ui.selected_text(), None);
    let r = t.find("Line number 12");
    let p = vec2(r.x + 5.0, r.center().y);
    touch(&mut t, TouchPhase::Started, p);
    t.run(1.0, &mut ui);
    assert_eq!(t.ui.selected_text().as_deref(), Some("Line"));
    touch(&mut t, TouchPhase::Ended, p);
    t.run(0.3, &mut ui);
    assert_eq!(t.ui.selected_text().as_deref(), Some("Line"));
}

#[test]
fn links_inside_of_a_text() {
    let hit = RefCell::new(Vec::new());
    let words = "Please read the terms and the very long privacy statement of this app before you go on.";
    let at = |s: &str| words.find(s).map(|i| i..i + s.len()).unwrap();
    let mut ui = |ui: &mut Ui| {
        let l = Label::new(words).link(at("terms"), "page:terms").link(at("very long privacy statement of this"), "page:privacy").width(200.0);
        if let Some(u) = l.show_links(ui) {
            hit.borrow_mut().push(u.to_string());
        }
        Label::new("Web").link(0..3, "https://example.com/a").show(ui);
        Label::new("Bad").link(0..3, "file:///c:/windows").show(ui);
    };
    let mut t = Harness::new(400.0, 300.0);
    t.settle(&mut ui);
    let s = t.get("terms").unwrap();
    assert_eq!((s.role, s.value.as_deref()), (Role::Link, Some("page:terms")));
    t.click("terms", &mut ui);
    assert_eq!(hit.take(), ["page:terms"]);
    // The long one is on several lines, and each part of it can be clicked. The text beside
    // it cannot.
    let (all, first) = (t.find(words), t.find("very long privacy statement of this"));
    assert!(all.h > first.h * 3.0);
    t.click_at(vec2(all.x + 10.0, first.bottom() + first.h * 0.5), &mut ui);
    assert_eq!(hit.take(), ["page:privacy"]);
    t.click_at(vec2(all.x + 5.0, all.y + 5.0), &mut ui);
    assert!(hit.take().is_empty());
    // With the keyboard, each once.
    for want in ["page:terms", "page:privacy"] {
        t.key(Modifiers::NONE, Key::Tab, &mut ui);
        t.key(Modifiers::NONE, Key::Enter, &mut ui);
        assert_eq!(hit.take(), [want]);
    }
    // Only web addresses are opened.
    t.click("Bad", &mut ui);
    t.click("Web", &mut ui);
    assert_eq!(opened(&t), ["https://example.com/a"]);
}

const PAGE: &str = "# 更新说明

第二版带来了**更快**的启动，见[设置](page:settings)或 https://example.com/x。

- 第一项
  1. 里面 *一*
  2. 里面 `two`
- [x] 做好了

> 引用的话

| 名称 | 数量 |
|:-----|-----:|
| 苹果 | 12   |
| 梨   | 7    |

```rust
fn main() {
    println!(\"你好\"); // a very long comment that goes on and on and on, far past the right edge of the block of code
}
```

---

![图表](chart.png)
";

#[test]
fn markdown_is_shown_and_copied() {
    let hit = RefCell::new(Vec::new());
    let mut ui = |ui: &mut Ui| {
        ui.scroll(|ui| {
            if let Some(u) = Markdown::new(PAGE).id(Id::new("md")).show(ui) {
                hit.borrow_mut().push(u.to_string());
            }
        });
    };
    let mut t = Harness::new(560.0, 1300.0);
    t.settle(&mut ui);
    assert_eq!(t.get("更新说明").unwrap().role, Role::Heading);
    // Marks are gone, texts are there.
    for s in ["第二版带来了更快的启动，见设置或 https://example.com/x。", "第一项", "里面 two", "引用的话", "苹果", "12", "图表"] {
        assert!(t.get(s).is_some(), "{s}");
    }
    // Columns line up, numbers at the right.
    let (a, b) = (t.find("苹果"), t.find("梨"));
    assert_eq!(a.x, b.x);
    let (a, b) = (t.find("12"), t.find("7"));
    assert!((a.right() - b.right()).abs() < 0.6);
    t.click("设置", &mut ui);
    t.click("图表", &mut ui);
    assert_eq!(hit.take(), ["page:settings", "chart.png"]);
    t.click("https://example.com/x", &mut ui);
    assert!(hit.take().is_empty());
    assert_eq!(opened(&t), ["https://example.com/x"]);
    // The button of the code.
    t.click("Copy", &mut ui);
    assert!(copied(&mut t).starts_with("fn main() {\n    println!(\"你好\");"));
    assert!(t.get("Copied").is_some());
    t.run(2.0, &mut ui);
    assert!(t.get("Copied").is_none());
    // All of it as text, with the marks of lists and tabs between cells.
    t.click("更新说明", &mut ui);
    t.key(Modifiers::COMMAND, Key::Char('a'), &mut ui);
    let all = copy(&mut t, &mut ui);
    for s in ["更新说明\n第二版带来了更快的启动", "- 第一项\n  1. 里面 一\n  2. 里面 two\n- [x] 做好了\n引用的话\n", "名称\t数量\n苹果\t12\n梨\t7\nfn main() {"] {
        assert!(all.contains(s), "{s}\nin\n{all}");
    }
    assert!(!all.contains("rust"));
    // The wheel moves the page also over code that goes on to the right.
    t.resize(560.0, 220.0);
    t.settle(&mut ui);
    let top = |t: &Harness| t.ui.rect_of(t.id_of("更新说明").unwrap()).unwrap().y;
    let before = top(&t);
    t.move_to(vec2(200.0, 110.0));
    for _ in 0..12 {
        t.event(Event::Wheel(vec2(0.0, -60.0)));
        t.run(0.2, &mut ui);
    }
    assert!(top(&t) < before - 200.0);
}

#[test]
fn markdown_grows_while_it_is_written() {
    let shown = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        ui.scroll(|ui| {
            Markdown::new(&PAGE[..shown.get()]).id(Id::new("md")).line_breaks().show(ui);
        });
    };
    let mut t = Harness::new(420.0, 600.0);
    let mut high = 0.0f32;
    for i in (0..PAGE.len()).filter(|i| PAGE.is_char_boundary(*i)).step_by(3) {
        shown.set(i);
        t.step(1.0 / 60.0, &mut ui);
        let h = t.ui.rect_of(Id::new("md")).unwrap().h;
        // It may give back a line when a mark is understood, but does not jump about.
        assert!(h > high - 70.0, "{i}: {h} after {high}");
        high = high.max(h);
    }
}

#[test]
fn markdown_of_any_width() {
    // Wide tables and long words stay inside, whatever the room.
    let page = "| a | b | c | d | e | f | g | h |\n|-|-|-|-|-|-|-|-|\n| some words here | some words here | some words here | some words here | some words here | some words here | some words here | x |\n\nhttps://example.com/averylongaddresswithoutanyspacesinitthatneverendsandgoesonandon\n\n- Donaudampfschifffahrtselektrizitätenhauptbetriebswerkbauunterbeamtengesellschaft\n\n```\nxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\n```";
    for w in [900.0, 420.0, 200.0, 90.0] {
        let mut ui = |ui: &mut Ui| {
            ui.scroll(|ui| {
                Markdown::new(page).id(Id::new("md")).show(ui);
            });
        };
        let mut t = Harness::new(w, 600.0);
        t.settle(&mut ui);
        t.settle(&mut ui);
        let r = t.ui.rect_of(Id::new("md")).unwrap();
        assert!(r.right() <= w + 0.5, "{w}: {r:?}");
        t.draw();
    }
}

#[test]
fn pictures_only_come_from_where_they_may() {
    let dir = std::env::temp_dir().join(format!("synex-md-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("in")).unwrap();
    image::RgbaImage::from_pixel(40, 20, image::Rgba([200, 30, 30, 255])).save(dir.join("in/a.png")).unwrap();
    image::RgbaImage::from_pixel(40, 20, image::Rgba([200, 30, 30, 255])).save(dir.join("b.png")).unwrap();
    let known = Image::from_rgba(60, 30, vec![255; 60 * 30 * 4]).unwrap();
    let folder = dir.join("in");
    let mut ui = |ui: &mut Ui| {
        Markdown::new("![one](a.png)\n\n![two](../b.png)\n\n![three](known)\n\n![four](https://x.y/z.png)")
            .folder(&folder)
            .images(|u| (u == "known").then(|| known.clone()))
            .open_links(false)
            .show(ui);
    };
    let mut t = Harness::new(400.0, 600.0);
    // It is loaded on another thread, which takes longer on a busy computer.
    for i in 0..2000 {
        t.run(0.05, &mut ui);
        std::thread::sleep(std::time::Duration::from_millis(5));
        if i > 100 && t.find("one").w < 50.0 && t.find("one").h < 20.5 {
            break;
        }
    }
    let role = |s: &str| t.get(s).map(|s| s.role);
    // `two` is outside of the folder.
    assert_eq!([role("one"), role("two"), role("three"), role("four")], [Some(Role::Image), Some(Role::Link), Some(Role::Image), Some(Role::Link)]);
    // Small ones are not blown up.
    assert!(t.find("one").size().distance(vec2(40.0, 20.0)) < 1.0, "{:?}", t.find("one"));
    assert!(t.find("three").size().distance(vec2(60.0, 30.0)) < 1.0, "{:?}", t.find("three"));
    std::fs::remove_dir_all(dir).unwrap();
}

/// Where the labels are that begin with this.
fn blocks(t: &Harness, name: &str) -> Vec<Rect> {
    let all = t.semantics().into_iter().filter(|s| s.label.starts_with(name));
    all.filter_map(|s| t.ui.rect_of(t.id_of(&s.label)?)).collect()
}
/// Paragraphs of different heights, each with its number.
fn long_page() -> String {
    (0..400).map(|i| format!("Block {i}. {}\n\n", "words that make it longer ".repeat(i * 7 % 23))).collect()
}

#[test]
fn a_long_text_builds_only_what_is_in_view() {
    let page = long_page();
    let id = Id::new("md");
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().id(Id::new("s")).show(ui, |ui| Markdown::new(page.as_str()).id(id).show(ui));
    };
    let mut t = Harness::new(500.0, 400.0);
    t.settle(&mut ui);
    assert!(blocks(&t, "Block ").len() < 60);
    let high = t.ui.rect_of(id).unwrap().h;
    // As high as when all of it is built.
    let whole: f32 = {
        let mut t = Harness::new(500.0, 400.0);
        let half = |a: usize| page.split_inclusive("\n\n").skip(a).take(39).collect::<String>();
        let parts: Vec<String> = (0..11).map(|i| half(i * 39)).collect();
        let mut ui = |ui: &mut Ui| {
            ui.scroll(|ui| parts.iter().enumerate().for_each(|(i, p)| _ = Markdown::new(p.as_str()).id(Id::new(i)).show(ui)));
        };
        t.settle(&mut ui);
        (0..11usize).map(|i| t.ui.rect_of(Id::new(i)).unwrap().h).sum::<f32>() + 10.0 * 11.0
    };
    assert!((high - whole).abs() < 12.0, "{high} {whole}");
    // Every block is where it belongs, wherever one looks, also after a jump.
    for y in [0.0, 3000.0, 9000.0, 1.0e9, 5000.0] {
        t.ui.scroll_to(Id::new("s"), vec2(0.0, y));
        for _ in 0..200 {
            t.step(1.0 / 60.0, &mut ui);
            let mut shown: Vec<Rect> = blocks(&t, "Block ");
            shown.retain(|r| r.bottom() > 0.0 && r.y < 400.0);
            // No hole, not even in the middle of the way.
            assert!(shown.first().is_some_and(|r| r.y <= 11.5) && shown.last().is_some_and(|r| r.bottom() >= 388.0), "{y}: {shown:?}");
            assert!(shown.windows(2).all(|w| (w[1].y - w[0].bottom() - 11.0).abs() < 0.6), "{y}: {shown:?}");
        }
    }
    // All of it is copied, also what is not built.
    t.ui.scroll_to(Id::new("s"), vec2(0.0, 0.0));
    t.settle(&mut ui);
    t.click_at(vec2(20.0, 10.0), &mut ui);
    t.key(Modifiers::COMMAND, Key::Char('a'), &mut ui);
    let all = copy(&mut t, &mut ui);
    let want: Vec<String> = page.split("\n\n").map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
    assert_eq!(all.lines().count(), 400);
    assert_eq!(all, want.join("\n"));
}

#[test]
fn a_long_text_stays_where_it_is_while_it_is_measured() {
    let page = long_page();
    let wide = Cell::new(500.0);
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().id(Id::new("s")).width(wide.get()).show(ui, |ui| Markdown::new(page.as_str()).id(Id::new("md")).show(ui));
    };
    let mut t = Harness::new(600.0, 400.0);
    // Not everything is known yet when somebody goes to the end.
    t.step(1.0 / 60.0, &mut ui);
    t.ui.scroll_to(Id::new("s"), vec2(0.0, 1.0e9));
    t.settle(&mut ui);
    let last = |t: &Harness| blocks(t, "Block 399").pop().map(|r| r.bottom());
    assert!((last(&t).unwrap() - 400.0).abs() < 1.5, "{:?}", last(&t));
    // Another width changes every height above. What is at the end stays in view.
    wide.set(420.0);
    t.settle(&mut ui);
    assert!(last(&t).is_some_and(|b| b > 150.0 && b < 900.0), "{:?}", last(&t));
}

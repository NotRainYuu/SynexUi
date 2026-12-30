//! Popovers and tooltips.
use std::cell::Cell;
use synex_ui::{prelude::*, testing::Harness};

#[test]
fn popover_opens_and_closes_in_every_way() {
    let mut t = Harness::new(400.0, 400.0);
    let (open, hit) = (Cell::new(false), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        ui.row(|ui| {
            let b = ui.button("Options");
            let mut o = open.get();
            if b.clicked() {
                o = !o;
            }
            Popover::new(&b).show(ui, &mut o, |ui| {
                if ui.button("Inside").clicked() {
                    hit.set(hit.get() + 1);
                }
            });
            open.set(o);
        })
    };
    t.settle(&mut ui);
    assert!(t.get("Inside").is_none());
    t.click("Options", &mut ui);
    assert!(open.get());
    assert!(t.find("Inside").y > t.find("Options").bottom());
    t.click("Inside", &mut ui);
    assert!(open.get() && hit.get() == 1);
    // The anchor toggles; it must not close and open again in one click.
    t.click("Options", &mut ui);
    assert!(!open.get());
    assert!(t.get("Inside").is_none(), "gone after the animation");
    t.click("Options", &mut ui);
    t.click_at(vec2(380.0, 380.0), &mut ui);
    assert!(!open.get());
    t.click("Options", &mut ui);
    t.key(Modifiers::NONE, Key::Escape, &mut ui);
    assert!(!open.get());
}

#[test]
fn a_closing_popover_cannot_be_clicked() {
    let mut t = Harness::new(400.0, 400.0);
    let (open, hit) = (Cell::new(true), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        ui.row(|ui| {
            let b = ui.button("Options");
            let mut o = open.get();
            Popover::new(&b).show(ui, &mut o, |ui| {
                if ui.button("Inside").clicked() {
                    hit.set(hit.get() + 1);
                }
            });
        })
    };
    t.settle(&mut ui);
    let at = t.find("Inside").center();
    open.set(false);
    t.move_to(at);
    t.step(1.0 / 60.0, &mut ui);
    t.press();
    t.release();
    t.step(1.0 / 60.0, &mut ui);
    t.step(1.0 / 60.0, &mut ui);
    assert_eq!(hit.get(), 0);
}

#[test]
fn popover_flips_when_there_is_no_room() {
    let mut t = Harness::new(400.0, 300.0);
    let mut ui = |ui: &mut Ui| {
        ui.spacer();
        let b = ui.button("Bottom");
        Popover::new(&b).show(ui, &mut true, |ui| {
            ui.space(100.0);
            ui.button("Inside");
        });
    };
    t.settle(&mut ui);
    let (b, i) = (t.find("Bottom"), t.find("Inside"));
    assert!(i.bottom() < b.y, "{i:?} {b:?}");
}

#[test]
fn tooltip_waits_then_shows_then_leaves() {
    let mut t = Harness::new(400.0, 300.0);
    let mut ui = |ui: &mut Ui| {
        ui.space(100.0);
        ui.row(|ui| {
            ui.button("A").tooltip(ui, "tip A");
            ui.button("B").tooltip(ui, "tip B");
        })
    };
    t.settle(&mut ui);
    let (a, b) = (t.find("A").center(), t.find("B").center());
    t.move_to(a);
    t.run(0.3, &mut ui);
    assert!(t.get("tip A").is_none());
    t.run(0.4, &mut ui);
    assert!(t.get("tip A").is_some());
    // The next one appears without waiting.
    t.move_to(b);
    t.run(0.1, &mut ui);
    assert!(t.get("tip B").is_some());
    t.move_to(vec2(390.0, 290.0));
    t.run(1.0, &mut ui);
    assert!(t.get("tip A").is_none() && t.get("tip B").is_none());
}

#[test]
fn a_tooltip_explains_a_disabled_button() {
    let mut ui = |ui: &mut Ui| {
        ui.space(100.0);
        Button::new("Publish").enabled(false).show(ui).tooltip(ui, "Fill in a title first");
    };
    let mut t = Harness::new(400.0, 300.0);
    t.settle(&mut ui);
    t.move_to(t.find("Publish").center());
    t.run(1.0, &mut ui);
    assert!(t.get("Fill in a title first").is_some());
    t.move_to(vec2(390.0, 290.0));
    t.run(1.0, &mut ui);
    assert!(t.get("Fill in a title first").is_none());
}

#[test]
fn a_long_tooltip_has_several_lines() {
    let long = "A page without a title cannot be found again later, so fill in a title before you publish it";
    let show = |tip: &'static str| {
        let mut ui = |ui: &mut Ui| {
            ui.space(100.0);
            ui.button("Publish").tooltip(ui, tip);
        };
        let mut t = Harness::new(700.0, 300.0);
        t.settle(&mut ui);
        t.move_to(t.find("Publish").center());
        t.run(1.0, &mut ui);
        t.find(tip)
    };
    let (short, long) = (show("Not yet"), show(long));
    assert!(long.w <= 320.0 && long.h > short.h * 1.4, "{short:?} {long:?}");
}

#[test]
fn a_popover_gives_the_focus_back() {
    let mut t = Harness::new(500.0, 400.0);
    let (open, text) = (Cell::new(false), std::cell::RefCell::new(String::new()));
    let mut ui = |ui: &mut Ui| {
        ui.row(|ui| {
            let b = ui.button("Options");
            let mut o = open.get() ^ b.clicked();
            Popover::new(&b).show(ui, &mut o, |ui| {
                ui.button("Inside");
            });
            open.set(o);
            TextField::new().label("Name").show(ui, &mut text.borrow_mut());
        })
    };
    let key = |t: &mut Harness, k: Key, ui: &mut dyn FnMut(&mut Ui)| {
        t.key(Modifiers::NONE, k, ui);
        t.settle(ui);
    };
    t.settle(&mut ui);
    for k in [Key::Tab, Key::Enter, Key::Tab] {
        key(&mut t, k, &mut ui);
    }
    assert!(open.get() && t.ui.focused().is_some() && t.ui.focused() != t.id_of("Options"));
    key(&mut t, Key::Escape, &mut ui);
    assert!(!open.get());
    assert_eq!(t.ui.focused(), t.id_of("Options"));
    // Unless the user went on to something else.
    t.click("Options", &mut ui);
    assert!(open.get());
    let name = t.find("Name").center();
    t.click_at(name, &mut ui);
    assert!(!open.get());
    t.click_at(name, &mut ui);
    t.type_text("ab", &mut ui);
    assert_eq!(*text.borrow(), "ab");
}

#[test]
fn a_popover_goes_when_its_widget_does() {
    let (open, off) = (Cell::new(false), Cell::new(false));
    let area = Id::new("area");
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().id(area).height(200.0).show(ui, |ui| {
            ui.disabled(off.get(), |ui| {
                let b = ui.button("Options");
                let mut o = open.get() || b.clicked();
                Popover::new(&b).show(ui, &mut o, |ui| ui.label("Inside"));
                open.set(o);
            });
            (0..60).for_each(|i| ui.label(format!("line {i}")));
        });
    };
    let mut t = Harness::new(500.0, 500.0);
    t.settle(&mut ui);
    t.click("Options", &mut ui);
    assert!(t.get("Inside").is_some());
    t.ui.scroll_to(area, vec2(0.0, 10.0));
    t.settle(&mut ui);
    assert!(open.get(), "still to be seen");
    t.ui.scroll_to(area, vec2(0.0, 300.0));
    t.settle(&mut ui);
    assert!(!open.get() && t.get("Inside").is_none(), "scrolled away");
    t.ui.scroll_to(area, Vec2::ZERO);
    t.settle(&mut ui);
    t.click("Options", &mut ui);
    assert!(open.get());
    off.set(true);
    t.settle(&mut ui);
    assert!(!open.get() && t.get("Inside").is_none(), "disabled");
}

#[test]
fn a_popover_that_is_too_wide_adapts_to_the_window() {
    let mut ui = |ui: &mut Ui| {
        let b = ui.button("Options");
        Popover::new(&b).show(ui, &mut true, |ui| {
            Container::new(Style::column().width(294.0).max_width(Len::FULL)).show(ui, |ui| {
                let id = Id::new("wide");
                ui.describe(id, Semantics::new(Role::Group, "Wide"));
                ui.leaf(Node::new(id, Style::row().height(40.0).align_self(Align::Stretch)));
            });
        });
    };
    let mut t = Harness::new(600.0, 300.0);
    t.settle(&mut ui);
    assert_eq!(t.find("Wide").w, 294.0);
    t.resize(240.0, 300.0);
    t.settle(&mut ui);
    let r = t.ui.rect_of(Id::new("wide")).unwrap();
    assert!(r.x >= 8.0 && r.right() <= 232.0 && r.w > 150.0, "{r:?}");
}

#[test]
fn a_popover_that_is_too_high_scrolls() {
    let n = Cell::new(3);
    let mut ui = |ui: &mut Ui| {
        let b = ui.button("Options");
        Popover::new(&b).show(ui, &mut true, |ui| {
            for i in 0..n.get() {
                ui.button(format!("Entry {i}"));
            }
        });
    };
    let mut t = Harness::new(400.0, 260.0);
    t.settle(&mut ui);
    let first = t.id_of("Entry 0");
    n.set(12);
    t.settle(&mut ui);
    assert_eq!(t.id_of("Entry 0"), first, "still the same widgets");
    for i in 0..12 {
        while t.ui.focused() != t.id_of(&format!("Entry {i}")) {
            t.key(Modifiers::NONE, Key::Tab, &mut ui);
        }
        t.settle(&mut ui);
        let r = t.ui.visible_rect(t.ui.focused().unwrap()).unwrap();
        assert!(r.h > 30.0, "{i}: {r:?}");
    }
    // It fits again.
    t.resize(400.0, 900.0);
    t.settle(&mut ui);
    let (a, z) = (t.find("Entry 0"), t.find("Entry 11"));
    assert!(z.bottom() - a.y > 480.0 && z.bottom() < 890.0, "{a:?} {z:?}");
}

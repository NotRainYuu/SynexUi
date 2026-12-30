//! The behaviour every widget relies on.
use std::cell::RefCell;
use synex_ui::input::{Event, PointerButton, TouchPhase};
use synex_ui::{prelude::*, testing::Harness};

const FRAME: f32 = 1.0 / 60.0;

#[test]
fn click_fires_once_on_release_inside() {
    let mut t = Harness::new(300.0, 200.0);
    let n = RefCell::new(0);
    let mut ui = |ui: &mut Ui| {
        ui.row(|ui| {
            if ui.button("A").clicked() {
                *n.borrow_mut() += 1;
            }
        })
    };
    t.settle(&mut ui);
    t.click("A", &mut ui);
    assert_eq!(*n.borrow(), 1);
    // Leaving before the release cancels.
    let c = t.find("A").center();
    t.drag(c, c + vec2(0.0, 120.0), &mut ui);
    assert_eq!(*n.borrow(), 1);
}

#[test]
fn press_and_release_within_one_frame_still_clicks() {
    let mut t = Harness::new(300.0, 200.0);
    let n = RefCell::new(0);
    let mut ui = |ui: &mut Ui| {
        ui.row(|ui| {
            if ui.button("A").clicked() {
                *n.borrow_mut() += 1;
            }
        })
    };
    t.settle(&mut ui);
    let c = t.find("A").center();
    t.move_to(c);
    t.press();
    t.release();
    t.step(FRAME, &mut ui);
    t.step(FRAME, &mut ui);
    assert_eq!(*n.borrow(), 1);
}

#[test]
fn disabled_buttons_ignore_everything() {
    let mut t = Harness::new(300.0, 200.0);
    let n = RefCell::new(0);
    let mut ui = |ui: &mut Ui| {
        ui.row(|ui| {
            if Button::new("A").enabled(false).show(ui).clicked() {
                *n.borrow_mut() += 1;
            }
            ui.button("B");
        })
    };
    t.settle(&mut ui);
    t.click("A", &mut ui);
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    assert_eq!(*n.borrow(), 0);
}

#[test]
fn tab_moves_focus_and_space_and_enter_press() {
    let mut t = Harness::new(400.0, 200.0);
    let log = RefCell::new(Vec::new());
    let mut ui = |ui: &mut Ui| {
        ui.row(|ui| {
            for l in ["A", "B", "C"] {
                let r = ui.button(l);
                if r.clicked() {
                    log.borrow_mut().push(l);
                }
            }
        })
    };
    t.settle(&mut ui);
    for key in [Key::Tab, Key::Enter, Key::Tab, Key::Space] {
        t.key(Modifiers::NONE, key, &mut ui);
    }
    t.key(Modifiers::SHIFT, Key::Tab, &mut ui);
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    // Going back from the first wraps to the last.
    t.key(Modifiers::SHIFT, Key::Tab, &mut ui);
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    assert_eq!(*log.borrow(), ["A", "B", "A", "C"]);
}

#[test]
fn an_idle_interface_stops_asking_for_frames() {
    let mut t = Harness::new(400.0, 300.0);
    let mut ui = |ui: &mut Ui| {
        ui.panel(|ui| {
            ui.button("A");
            ui.scroll(|ui| {
                for i in 0..40 {
                    ui.label(format!("{i}"));
                }
            });
        })
    };
    t.move_to(vec2(60.0, 60.0));
    t.run(4.0, &mut ui);
    assert!(!t.animating);
}

#[test]
fn wheel_scrolls_and_stops_at_both_ends() {
    let mut t = Harness::new(300.0, 200.0);
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().height(200.0).show(ui, |ui| {
            for i in 0..30 {
                ui.push_id(i, |ui| ui.button(format!("b{i}")));
            }
        })
    };
    t.settle(&mut ui);
    let top = t.find("b0").y;
    t.move_to(vec2(100.0, 100.0));
    t.event(Event::Wheel(vec2(0.0, -120.0)));
    t.settle(&mut ui);
    assert!((top - 120.0 - t.ui.rect_of(t.id_of("b0").unwrap()).unwrap().y).abs() < 1.0);
    for _ in 0..60 {
        t.event(Event::Wheel(vec2(0.0, -120.0)));
        t.step(FRAME, &mut ui);
    }
    t.settle(&mut ui);
    let last = t.find("b29");
    assert!((last.bottom() - 200.0).abs() < 1.0, "{last:?}");
    for _ in 0..60 {
        t.event(Event::Wheel(vec2(0.0, 120.0)));
        t.step(FRAME, &mut ui);
    }
    t.settle(&mut ui);
    assert!((t.find("b0").y - top).abs() < 1.0);
}

#[test]
fn inner_scroll_area_hands_over_at_its_end() {
    let mut t = Harness::new(300.0, 300.0);
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().height(300.0).show(ui, |ui| {
            ui.button("outer");
            ScrollArea::vertical().height(120.0).shrink(0.0).show(ui, |ui| {
                for i in 0..10 {
                    ui.push_id(i, |ui| ui.button(format!("in{i}")));
                }
            });
            ui.space(600.0);
        })
    };
    t.settle(&mut ui);
    let outer = t.find("outer").y;
    let inside = t.find("in0").center();
    t.move_to(inside);
    t.event(Event::Wheel(vec2(0.0, -60.0)));
    t.settle(&mut ui);
    assert!((t.find("outer").y - outer).abs() < 0.5, "the outer area must not move yet");
    for _ in 0..12 {
        t.event(Event::Wheel(vec2(0.0, -60.0)));
        t.step(FRAME, &mut ui);
    }
    t.settle(&mut ui);
    let y = t.ui.rect_of(t.id_of("outer").unwrap()).unwrap().y;
    assert!(y < outer - 30.0, "the outer area takes over: {y}");
}

#[test]
fn clipped_widgets_cannot_be_clicked() {
    let mut t = Harness::new(300.0, 300.0);
    let n = RefCell::new(0);
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().height(100.0).grow(0.0).show(ui, |ui| {
            for i in 0..10 {
                if ui.push_id(i, |ui| ui.button(format!("b{i}"))).clicked() {
                    *n.borrow_mut() += 1;
                }
            }
        })
    };
    t.settle(&mut ui);
    t.click_at(vec2(20.0, 170.0), &mut ui);
    assert_eq!(*n.borrow(), 0);
}

#[test]
fn labels_shrink_to_fit_and_wrap() {
    let mut t = Harness::new(200.0, 300.0);
    let mut ui = |ui: &mut Ui| {
        ui.panel(|ui| ui.label("a long sentence that cannot fit on a single line of this panel"));
    };
    t.settle(&mut ui);
    let r = t.find("a long sentence that cannot fit on a single line of this panel");
    assert!(r.right() <= 200.0 && r.h > 30.0, "{r:?}");
}

#[test]
fn reduced_motion_jumps() {
    let mut t = Harness::new(200.0, 200.0);
    t.ui.set_reduced_motion(true);
    let on = RefCell::new(false);
    let seen = RefCell::new(0.0);
    let mut ui = |ui: &mut Ui| *seen.borrow_mut() = ui.animate_bool(Id::new("x"), *on.borrow(), Spring::BOUNCY);
    t.step(FRAME, &mut ui);
    *on.borrow_mut() = true;
    t.step(FRAME, &mut ui);
    assert_eq!(*seen.borrow(), 1.0);
}

#[test]
fn glass_overlay_blocks_what_is_below() {
    let mut t = Harness::new(300.0, 300.0);
    let log = RefCell::new(Vec::new());
    let mut ui = |ui: &mut Ui| {
        if ui.button("below").clicked() {
            log.borrow_mut().push("below");
        }
        let id = Id::new("over");
        let g = ui.theme().glass_overlay;
        ui.add(Node::new(id, Style::column().size(200.0, 100.0)).glass(g, 12.0, GlassState::default()).overlay(Placement::At(vec2(0.0, 0.0))), |ui| {
            ui.space(40.0);
            if ui.button("above").clicked() {
                log.borrow_mut().push("above");
            }
        });
    };
    t.settle(&mut ui);
    t.click_at(vec2(20.0, 10.0), &mut ui);
    assert!(log.borrow().is_empty());
    t.click("above", &mut ui);
    assert_eq!(*log.borrow(), ["above"]);
}

#[test]
fn tabbing_scrolls_the_focused_widget_into_view() {
    let mut t = Harness::new(300.0, 200.0);
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().height(200.0).show(ui, |ui| {
            for i in 0..20 {
                ui.push_id(i, |ui| ui.button(format!("b{i}")));
            }
        })
    };
    t.settle(&mut ui);
    for _ in 0..10 {
        t.key(Modifiers::NONE, Key::Tab, &mut ui);
    }
    t.settle(&mut ui);
    let r = t.ui.rect_of(t.id_of("b9").unwrap()).unwrap();
    assert!(r.y >= 0.0 && r.bottom() <= 200.0, "{r:?}");
}

#[test]
fn growing_boxes_inside_a_fitting_box_keep_their_content() {
    let mut t = Harness::new(300.0, 400.0);
    let mut ui = |ui: &mut Ui| {
        ui.column(|ui| Panel::card().grow(1.0).show(ui, |ui| ui.button("x")));
    };
    t.settle(&mut ui);
    assert!(t.find("x").h > 30.0);
}

#[test]
fn ids_inside_a_widget_do_not_meet_those_around_it() {
    let mut t = Harness::new(300.0, 200.0);
    let id = Id::new("widget");
    let mut inner = None;
    let mut ui = |ui: &mut Ui| {
        ui.add(Node::new(id, Style::column()), |ui| {
            ui.leaf(Node::new(id.with("text"), Style::row().size(10.0, 10.0)));
            inner = Some(ui.with_scope(id, |ui| ui.make_id("text")));
        });
    };
    t.settle(&mut ui);
    assert!(!t.animating);
    drop(ui);
    assert_ne!(inner, Some(id.with("text")));
}

/// Children that span columns, and narrow windows, must not push a grid out of the window.
#[test]
fn an_adaptive_grid_keeps_inside() {
    for (width, wide, narrow) in [(1000.0, 1000.0, 320.0), (660.0, 660.0, 320.0), (500.0, 500.0, 500.0), (200.0, 200.0, 200.0)] {
        let mut t = Harness::new(width, 600.0);
        let mut ui = |ui: &mut Ui| {
            ui.add(Node::new(Id::new("grid"), Style::grid_fit(300.0).gap(20.0)), |ui| {
                ui.leaf(Node::new(Id::new("wide"), Style::row().height(50.0).col_span(3)));
                for i in 0..3 {
                    ui.leaf(Node::new(Id::new(("one", i)), Style::row().height(50.0)));
                }
            });
        };
        t.settle(&mut ui);
        let w = |id: Id| t.ui.rect_of(id).unwrap();
        assert_eq!(w(Id::new("wide")).w, wide, "{width}");
        let one = w(Id::new(("one", 2)));
        assert!((one.w - narrow).abs() <= 1.0 && one.right() <= width + 0.5, "{width}: {one:?}");
    }
}

fn press(k: Key, pressed: bool) -> Event {
    Event::Key { key: k, pressed, repeat: false }
}

/// Password managers and bar code scanners send everything at once, and a slow frame collects
/// what was typed meanwhile.
#[test]
fn input_of_one_frame_keeps_its_order() {
    let mut t = Harness::new(400.0, 300.0);
    let (user, pass) = (RefCell::new(String::new()), RefCell::new(String::new()));
    let (sent, ids) = (RefCell::new(Vec::new()), (Id::new("user"), Id::new("pass")));
    let mut ui = |ui: &mut Ui| {
        ui.panel(|ui| {
            TextField::new().id(ids.0).show(ui, &mut user.borrow_mut());
            if TextField::new().id(ids.1).show(ui, &mut pass.borrow_mut()).submitted {
                sent.borrow_mut().push(pass.take());
            }
        })
    };
    t.settle(&mut ui);
    let at = |t: &Harness, id| t.ui.rect_of(id).unwrap().center();
    let c = at(&t, ids.0);
    t.click_at(c, &mut ui);
    for e in [Event::Text("anna".into()), press(Key::Tab, true), press(Key::Tab, false), Event::Text("secret".into())] {
        t.event(e);
    }
    t.settle(&mut ui);
    assert_eq!((user.borrow().as_str(), pass.borrow().as_str()), ("anna", "secret"));

    // What follows Enter is not part of what was sent.
    for e in [press(Key::Enter, true), press(Key::Enter, false), Event::Text("next".into())] {
        t.event(e);
    }
    t.settle(&mut ui);
    assert_eq!((sent.borrow().as_slice(), pass.borrow().as_str()), (&["secret".to_string()][..], "next"));

    // Text before a click belongs to the field that had the focus.
    t.event(Event::Text("!".into()));
    let c = at(&t, ids.0);
    t.move_to(c);
    t.press();
    t.release();
    t.event(Event::Text("?".into()));
    t.settle(&mut ui);
    assert_eq!(pass.borrow().as_str(), "next!");
    assert!(user.borrow().contains('?'));
}

/// A key that is held while frames are slow must not pile up.
#[test]
fn a_held_key_does_not_fall_behind() {
    let mut t = Harness::new(400.0, 300.0);
    let mut ui = |ui: &mut Ui| {
        ui.row(|ui| {
            for l in ["A", "B", "C", "D"] {
                ui.button(l);
            }
        })
    };
    t.settle(&mut ui);
    t.event(press(Key::Tab, true));
    for _ in 0..5 {
        t.event(Event::Key { key: Key::Tab, pressed: true, repeat: true });
    }
    t.step(FRAME, &mut ui);
    // Six steps through four buttons.
    assert_eq!(t.ui.focused(), t.id_of("B"));
}

#[test]
fn a_quick_tap_on_the_space_bar_clicks_and_lets_go() {
    let mut t = Harness::new(400.0, 300.0);
    let (n, held) = (RefCell::new(0), RefCell::new(false));
    let mut ui = |ui: &mut Ui| {
        ui.panel(|ui| {
            let r = ui.button("A");
            *held.borrow_mut() = r.pressed;
            *n.borrow_mut() += r.clicked() as i32;
        })
    };
    t.settle(&mut ui);
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    t.event(press(Key::Space, true));
    t.event(press(Key::Space, false));
    t.settle(&mut ui);
    assert_eq!((*n.borrow(), *held.borrow()), (1, false));
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    assert_eq!(*n.borrow(), 2, "the keyboard still works");
    // The window loses the focus in the same frame: the release never comes.
    t.event(press(Key::Space, true));
    t.event(Event::WindowFocus(false));
    t.settle(&mut ui);
    assert_eq!((*n.borrow(), *held.borrow()), (2, false));
}

#[test]
fn every_click_of_a_slow_frame_counts() {
    let mut t = Harness::new(400.0, 300.0);
    let log = RefCell::new(String::new());
    let mut ui = |ui: &mut Ui| {
        ui.panel(|ui| {
            for l in ["A", "B"] {
                let r = ui.button(l);
                if r.clicked() {
                    *log.borrow_mut() += l;
                }
                if r.double_clicked() {
                    *log.borrow_mut() += "2";
                }
            }
        })
    };
    t.settle(&mut ui);
    for l in ["A", "B", "B"] {
        let c = t.find(l).center();
        t.move_to(c);
        t.press();
        t.release();
    }
    t.settle(&mut ui);
    assert_eq!(*log.borrow(), "ABB2");
}

#[test]
fn the_focus_waits_for_a_widget_that_comes_with_the_next_frame() {
    let mut t = Harness::new(400.0, 300.0);
    let (v, on) = (RefCell::new(String::new()), RefCell::new(false));
    let id = Id::new("rename");
    let mut ui = |ui: &mut Ui| {
        ui.panel(|ui| {
            if *on.borrow() {
                TextField::new().id(id).show(ui, &mut v.borrow_mut());
            }
            if ui.button("Rename").clicked() {
                *on.borrow_mut() = true;
                ui.focus(id);
            }
            if ui.button("Nothing").clicked() {
                ui.focus(Id::new("never shown"));
            }
        })
    };
    t.settle(&mut ui);
    t.click("Rename", &mut ui);
    t.type_text("x", &mut ui);
    assert_eq!(v.borrow().as_str(), "x");
    t.click("Nothing", &mut ui);
    t.run(0.1, &mut ui);
    assert_eq!(t.ui.focused(), None);
}

#[test]
fn mistakes_do_not_keep_the_window_busy() {
    let twice = |ui: &mut Ui| {
        for l in ["A", "B"] {
            Button::new(l).id(Id::new("row")).show(ui);
        }
    };
    let endless = |ui: &mut Ui| {
        Button::new("A").width(f32::INFINITY).show(ui);
        for v in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -20.0] {
            let id = ui.make_id("n");
            ui.leaf(Node::new(id, Style::row().height(v).max_width(v)).content_size(vec2(v, v)));
            ui.add(Node::new(id.with("pad"), Style::row().padding(v)), |ui| ui.space(v));
        }
        ui.leaf(Node::new(Id::new("m"), Style::row().margin(f32::NAN)));
    };
    for build in [&twice as &dyn Fn(&mut Ui), &endless] {
        let mut t = Harness::new(400.0, 300.0);
        t.run(6.0, &mut |ui: &mut Ui| {
            ui.panel(build);
        });
        assert!(!t.animating);
        let a = t.find("A");
        assert!(a.w > 20.0 && a.h > 20.0 && a.right() <= 400.0, "{a:?}");
    }
}

/// A share of nothing is 0 / 0.
#[test]
fn motion_recovers_from_nan() {
    let mut t = Harness::new(400.0, 300.0);
    let seen = RefCell::new([0.0; 4]);
    let mut ui = |ui: &mut Ui| {
        let v = if ui.time() < 1.0 { f32::NAN } else { 1.0 };
        let id = Id::new("v");
        if ui.time() < 1.0 {
            ui.set_animation(id.with(3), f32::NAN);
        }
        *seen.borrow_mut() = [
            ui.tween(id.with(0), v, 0.2, Easing::Linear),
            ui.tween_from(id.with(1), f32::NAN, 1.0, 0.2, Easing::Linear),
            ui.animate_from(id.with(2), f32::NAN, 1.0, Spring::SMOOTH),
            ui.tween(id.with(3), 1.0, 0.2, Easing::Linear),
        ];
    };
    t.run(4.0, &mut ui);
    assert_eq!((*seen.borrow(), t.animating), ([1.0; 4], false));
}

#[test]
fn the_same_wallpaper_in_every_frame_comes_to_rest() {
    for b in [Background::color(Color::hex(0x203040)), Background::file("no/such/picture.jpg")] {
        let mut t = Harness::new(400.0, 300.0);
        let mut ui = |ui: &mut Ui| ui.set_background(b.clone());
        t.step(FRAME, &mut ui);
        std::thread::sleep(std::time::Duration::from_millis(100));
        let mut started = 0;
        for i in 0..120 {
            t.step(FRAME, &mut ui);
            started += (i > 0 && t.ui.background_loading()) as i32;
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!((started, t.animating), (0, false));
        assert_eq!(t.ui.background_error().is_some(), b.path().is_some());
        // Chosen again later, it is tried again: the file may be there now.
        t.run(0.1, &mut |_: &mut Ui| {});
        t.step(FRAME, &mut ui);
        assert_eq!(t.ui.background_loading(), b.path().is_some());
    }
}

#[test]
fn another_thread_can_wake_the_window() {
    let mut t = Harness::new(300.0, 200.0);
    let (send, news) = std::sync::mpsc::channel();
    let text = RefCell::new(String::from("Loading"));
    let mut ui = |ui: &mut Ui| {
        if let Ok(s) = news.try_recv() {
            *text.borrow_mut() = s;
        }
        ui.label(text.borrow().as_str());
    };
    t.settle(&mut ui);
    let (before, waker) = (t.wakes(), t.ui.waker());
    std::thread::spawn(move || {
        send.send(String::from("Ready")).unwrap();
        waker.wake();
    })
    .join()
    .unwrap();
    assert_eq!(t.wakes(), before + 1);
    t.settle(&mut ui);
    assert!(t.get("Ready").is_some());
}

#[test]
fn the_app_can_refuse_to_close() {
    let mut t = Harness::new(600.0, 200.0);
    t.window.frameless = true;
    let (unsaved, ask) = (RefCell::new(true), RefCell::new(false));
    let mut ui = |ui: &mut Ui| {
        TitleBar::new("Notes").buttons(TitleBarButtons::Windows).show(ui);
        if ui.close_requested() && *unsaved.borrow() {
            ui.keep_open();
            *ask.borrow_mut() = true;
        }
        if *ask.borrow() && ui.button("Discard").clicked() {
            ui.window_command(WindowCommand::Close);
        }
    };
    t.settle(&mut ui);
    t.click("Close", &mut ui);
    assert!(t.commands.is_empty(), "refused");
    t.click("Discard", &mut ui);
    assert_eq!(t.commands, [WindowCommand::Close]);
    t.commands.clear();
    *unsaved.borrow_mut() = false;
    // What the window does for its own close button and Alt+F4.
    t.ui.request_close();
    t.step(FRAME, &mut ui);
    assert_eq!(t.commands, [WindowCommand::Close]);
}

/// Thousands of equal labels, as in a log, must not take time by the square of their number.
#[test]
fn equal_keys_are_cheap_and_get_the_same_ids_as_before() {
    let mut t = Harness::new(300.0, 200.0);
    let mut ids = Vec::new();
    let start = std::time::Instant::now();
    t.step(FRAME, &mut |ui: &mut Ui| {
        ids.clear();
        ids.extend((0..40_000).map(|_| ui.make_id("label")));
    });
    assert!(start.elapsed().as_secs_f32() < 2.0, "{:?}", start.elapsed());
    assert_eq!(ids[..3], [Id::ROOT.with("label"), Id::ROOT.with("label").with(1u32), Id::ROOT.with("label").with(2u32)]);
    assert_eq!(ids.iter().collect::<std::collections::HashSet<_>>().len(), ids.len());
}

fn finger(t: &mut Harness, phase: TouchPhase, at: Vec2, ui: &mut dyn FnMut(&mut Ui)) {
    t.event(Event::Touch { phase, at });
    t.step(FRAME, ui);
}

#[test]
fn a_finger_scrolls_and_the_content_glides_on() {
    let mut t = Harness::new(400.0, 300.0);
    let (id, log, v) = (Id::new("list"), RefCell::new(String::new()), RefCell::new(0.5f32));
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().id(id).show(ui, |ui| {
            Slider::new(0.0..=1.0).show(ui, &mut v.borrow_mut());
            for i in 0..60 {
                if ui.push_id(i, |ui| ui.button(format!("b{i}"))).clicked() {
                    *log.borrow_mut() += &format!("b{i} ");
                }
            }
        })
    };
    t.settle(&mut ui);
    let from = t.find("b5").center();
    finger(&mut t, TouchPhase::Started, from, &mut ui);
    for i in 1..=10 {
        finger(&mut t, TouchPhase::Moved, from - vec2(0.0, 12.0 * i as f32), &mut ui);
    }
    // The content stays below the finger.
    let y = t.find("b5").center().y;
    assert!((from.y - 120.0 - y).abs() < 14.0, "{y} {from:?}");
    finger(&mut t, TouchPhase::Ended, from - vec2(0.0, 120.0), &mut ui);
    t.settle(&mut ui);
    let end = t.ui.scroll_offset(id).y;
    assert!(end > 240.0 && !t.animating, "thrown at 720 pixels per second: {end}");
    assert!(log.borrow().is_empty() && t.ui.pointer().is_none());

    // A finger that rests before it is lifted leaves the content where it is.
    finger(&mut t, TouchPhase::Started, vec2(200.0, 100.0), &mut ui);
    finger(&mut t, TouchPhase::Moved, vec2(200.0, 160.0), &mut ui);
    t.run(0.3, &mut ui);
    finger(&mut t, TouchPhase::Ended, vec2(200.0, 160.0), &mut ui);
    t.settle(&mut ui);
    assert!((t.ui.scroll_offset(id).y - (end - 60.0)).abs() < 1.0);
}

#[test]
fn a_scroll_area_without_room_rests() {
    // A window that starts in the tray has no size yet, but its content does.
    let mut t = Harness::new(0.0, 0.0);
    let id = Id::new("list");
    let mut ui = |ui: &mut Ui| {
        column().fill().padding(20.0).show(ui, |ui| {
            ScrollArea::vertical().id(id).show(ui, |ui| (0..60).for_each(|i| ui.label(format!("line {i}"))));
        })
    };
    t.window.hidden = true;
    // Something else asks for a few frames, so the size of the content is known by then.
    t.run(0.5, &mut ui);
    assert_eq!(t.ui.rect_of(id).unwrap().size(), Vec2::ZERO);
    assert_eq!(t.idle(60.0, &mut ui), 0, "nobody sees the bars");

    // As soon as there is room the bar shows how much more there is, and goes again.
    t.window.hidden = false;
    t.resize(400.0, 300.0);
    t.step(FRAME, &mut ui);
    assert!(t.idle(5.0, &mut ui) > 2, "the bar fades away");
    assert_eq!(t.idle(60.0, &mut ui), 0);

    // Without room for a while it keeps its place.
    t.ui.scroll_to(id, vec2(0.0, 200.0));
    t.settle(&mut ui);
    t.resize(0.0, 0.0);
    t.run(0.5, &mut ui);
    assert_eq!(t.idle(60.0, &mut ui), 0);
    t.resize(400.0, 300.0);
    t.step(FRAME, &mut ui);
    t.idle(5.0, &mut ui);
    assert!((t.ui.scroll_offset(id).y - 200.0).abs() < 0.5);
}

#[test]
fn a_finger_taps_drags_sliders_and_can_be_taken_away() {
    let mut t = Harness::new(400.0, 300.0);
    let (id, n, v) = (Id::new("list"), RefCell::new(0), RefCell::new(0.5f32));
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().id(id).show(ui, |ui| {
            Slider::new(0.0..=1.0).label("Volume").show(ui, &mut v.borrow_mut());
            *n.borrow_mut() += ui.button("Tap").clicked() as i32;
            ui.space(900.0);
        })
    };
    t.settle(&mut ui);
    let at = t.find("Tap").center();
    finger(&mut t, TouchPhase::Started, at, &mut ui);
    finger(&mut t, TouchPhase::Moved, at + vec2(3.0, 3.0), &mut ui);
    finger(&mut t, TouchPhase::Ended, at + vec2(3.0, 3.0), &mut ui);
    t.settle(&mut ui);
    assert_eq!(*n.borrow(), 1);
    // The system takes the finger over: no click.
    finger(&mut t, TouchPhase::Started, at, &mut ui);
    finger(&mut t, TouchPhase::Cancelled, at, &mut ui);
    t.settle(&mut ui);
    assert_eq!((*n.borrow(), t.ui.is_pointer_down()), (1, false));
    // Sideways there is nothing to scroll, and the slider keeps the finger.
    let s = t.find("Volume").center();
    finger(&mut t, TouchPhase::Started, s, &mut ui);
    for i in 1..=10 {
        finger(&mut t, TouchPhase::Moved, s + vec2(10.0, 4.0) * i as f32, &mut ui);
    }
    finger(&mut t, TouchPhase::Ended, s + vec2(100.0, 40.0), &mut ui);
    t.settle(&mut ui);
    assert!(*v.borrow() > 0.6 && t.ui.scroll_offset(id).y == 0.0 && !t.animating);
}

#[test]
fn no_character_stays_missing_when_the_atlas_is_full() {
    // Pages of a reader, each with other characters. A window draws only as long as it is asked to.
    let mut t = Harness::new(1600.0, 1000.0);
    let page = RefCell::new(0u32);
    let mut ui = |ui: &mut Ui| {
        let s: String = (0..220).filter_map(|i| char::from_u32(0x4e00 + *page.borrow() * 220 + i)).collect();
        ui.panel(|ui| Label::new(s).text_size(72.0).show(ui));
    };
    t.settle(&mut ui);
    let mut again = 0;
    for p in 1..32 {
        *page.borrow_mut() = p;
        t.step(1.0 / 60.0, &mut ui);
        again += t.animating as u32;
        for _ in 0..5 {
            t.step(1.0 / 60.0, &mut ui);
        }
        assert!(!t.animating, "page {p}");
    }
    // Mostly it is emptied before it is full, and then no frame has to be repeated.
    assert!(again < 10, "{again}");
}

#[test]
fn text_that_never_fits_the_atlas_does_not_keep_the_window_busy() {
    let mut t = Harness::with_scale(8000.0, 6000.0, 1.0);
    let s: String = (0..2600).filter_map(|i| char::from_u32(0x4e00 + i)).collect();
    let mut ui = |ui: &mut Ui| {
        ui.panel(|ui| Label::new(s.clone()).text_size(110.0).show(ui));
    };
    t.run(0.2, &mut ui);
    assert!(!t.animating);
}

// --- Keys that several widgets want ------------------------------------------------

fn press_key(t: &mut Harness, key: Key, ui: &mut dyn FnMut(&mut Ui)) {
    t.key(Modifiers::NONE, key, ui);
    t.settle(ui);
}

#[test]
fn keys_go_to_the_focus_before_the_scroll_area_under_the_pointer() {
    let text = RefCell::new(String::from("hello"));
    let area = Id::new("messages");
    let mut ui = |ui: &mut Ui| {
        ui.column(|ui| {
            ScrollArea::vertical().id(area).height(200.0).show(ui, |ui| (0..60).for_each(|i| ui.label(format!("message {i}"))));
            TextField::new().label("Message").show(ui, &mut text.borrow_mut());
        });
    };
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    t.click("Message", &mut ui);
    t.move_to(vec2(200.0, 100.0));
    t.settle(&mut ui);
    press_key(&mut t, Key::Home, &mut ui);
    t.type_text("X", &mut ui);
    assert_eq!(*text.borrow(), "Xhello");
    // What the field has no use for still scrolls.
    press_key(&mut t, Key::PageDown, &mut ui);
    assert!(t.ui.scroll_offset(area).y > 100.0);
}

#[test]
fn a_page_of_text_scrolls_with_the_keyboard() {
    let area = Id::new("licence");
    let buttons = std::cell::Cell::new(false);
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().id(area).label("Licence").fill().show(ui, |ui| {
            (0..100).for_each(|i| ui.label(format!("paragraph {i}")));
            if buttons.get() {
                ui.button("Accept");
            }
        });
    };
    let mut t = Harness::new(400.0, 300.0);
    t.settle(&mut ui);
    // Without the focus: there is only one area these keys can mean.
    press_key(&mut t, Key::PageDown, &mut ui);
    let page = t.ui.scroll_offset(area).y;
    assert!(page > 150.0 && page < 300.0, "{page}");
    press_key(&mut t, Key::Down, &mut ui);
    assert_eq!(t.ui.scroll_offset(area).y, page, "an arrow key needs the focus");
    press_key(&mut t, Key::Tab, &mut ui);
    assert_eq!(t.ui.focused(), t.id_of("Licence"));
    press_key(&mut t, Key::Down, &mut ui);
    let line = t.ui.scroll_offset(area).y;
    assert!(line > page);
    press_key(&mut t, Key::Space, &mut ui);
    assert!(t.ui.scroll_offset(area).y > line + 150.0);
    press_key(&mut t, Key::End, &mut ui);
    assert!(t.find("paragraph 99").bottom() <= 300.0);
    press_key(&mut t, Key::Home, &mut ui);
    assert_eq!(t.ui.scroll_offset(area).y, 0.0);
    // With something to go to inside, the area is no stop of its own.
    buttons.set(true);
    t.ui.clear_focus();
    t.settle(&mut ui);
    press_key(&mut t, Key::Tab, &mut ui);
    assert_eq!(t.ui.focused(), t.id_of("Accept"));
}

/// "Save" goes grey once it was pressed. Tab must go on from there, not from the start.
#[test]
fn tab_goes_on_from_a_button_that_was_disabled() {
    let saved = RefCell::new(false);
    let mut ui = |ui: &mut Ui| {
        ui.button("First");
        ui.button("Second");
        let save = Button::new("Save").enabled(!*saved.borrow()).show(ui).clicked();
        *saved.borrow_mut() |= save;
        ui.button("Next");
    };
    for (key, to) in [(Modifiers::NONE, "Next"), (Modifiers::SHIFT, "Second")] {
        *saved.borrow_mut() = false;
        let mut t = Harness::new(400.0, 400.0);
        t.settle(&mut ui);
        (0..3).for_each(|_| press_key(&mut t, Key::Tab, &mut ui));
        press_key(&mut t, Key::Enter, &mut ui);
        assert!(*saved.borrow());
        t.key(key, Key::Tab, &mut ui);
        assert_eq!(t.ui.focused(), t.id_of(to));
}
}

/// What the eye sees: contrast on the bundled wallpapers, and movements without jolts.
mod looks {
    use super::*;
    use std::{cell::Cell, rc::Rc};

    const WALLS: [&str; 4] = ["dusk-lake", "petals", "night-city", "dunes"];

    fn on(wall: &str, w: f32, h: f32, scheme: Scheme) -> Harness {
        let mut t = Harness::new(w, h);
        t.background(Background::file(format!("{}/assets/wallpapers/{wall}.jpg", env!("CARGO_MANIFEST_DIR"))));
        t.ui.set_scheme(scheme);
        t
    }

    /// Mean colour of a rectangle.
    fn mean(i: &Image, r: Rect) -> Color {
        let (mut c, mut n) = ([0.0f32; 3], 0.0);
        for y in r.y as usize..r.bottom() as usize {
            for x in r.x as usize..r.right() as usize {
                let p = &i.pixels()[(y * i.width() as usize + x) * 4..];
                (0..3).for_each(|k| c[k] += p[k] as f32 / 255.0);
                n += 1.0;
            }
        }
        Color::rgb(c[0] / n, c[1] / n, c[2] / n)
    }

    /// Contrast of a colour, which may be see-through, on the colour behind it.
    fn contrast(c: Color, b: Color) -> f32 {
        Color::rgb(b.r + (c.r - b.r) * c.a, b.g + (c.g - b.g) * c.a, b.b + (c.b - b.b) * c.a).contrast(b)
    }

    /// Mean and largest difference of two pictures, 0 to 255.
    fn change(a: &Image, b: &Image) -> (f32, u8) {
        let d = || a.pixels().iter().zip(b.pixels()).map(|(a, b)| a.abs_diff(*b));
        (d().map(|d| d as f32).sum::<f32>() / a.pixels().len() as f32, d().max().unwrap_or(0))
    }

    #[test]
    fn quiet_and_coloured_words_can_be_read_on_a_panel() {
        let mut low = Vec::new();
        let cases = WALLS.iter().flat_map(|w| [(w, Scheme::Dark), (w, Scheme::Light)]).flat_map(|c| [(c, true), (c, false)]);
        for ((wall, scheme), panel) in cases {
            let mut t = on(wall, 700.0, 500.0, scheme);
            t.run(0.6, &mut |ui| {
                column().padding(20.0).size(700.0, 500.0).show(ui, |ui| {
                    // A card that lies right on the wallpaper has to do as well.
                    let p = if panel { Panel::new() } else { Panel::card() };
                    p.grow(1.0).show(ui, |ui| ui.label("Hello"))
                })
            });
            let (shot, c) = (t.snapshot(), t.ui.theme());
            let mut inks = vec![("quiet", c.text_secondary)];
            inks.extend([("danger", c.danger), ("success", c.success), ("warning", c.warning), ("accent", c.accent)].map(|(n, k)| (n, c.ink(k))));
            for (name, ink) in inks {
                let places = (90..450).step_by(40).flat_map(|y| (50..600).step_by(50).map(move |x| rect(x as f32, y as f32, 80.0, 16.0)));
                let worst = places.map(|r| contrast(ink, mean(&shot, r))).fold(21.0, f32::min);
                if worst < if name == "quiet" { 4.5 } else { 4.0 } {
                    low.push(format!("{wall} {scheme:?} panel {panel} {name} {worst:.2}"));
                }
            }
        }
        assert!(low.is_empty(), "{low:?}");
    }

    #[test]
    fn a_banner_can_be_read_right_on_the_wallpaper() {
        let mut low = Vec::new();
        for (wall, scheme) in WALLS.iter().flat_map(|w| [(w, Scheme::Dark), (w, Scheme::Light)]) {
            let kinds: [fn(&str) -> Banner; 4] = [|t| Banner::info(t), |t| Banner::success(t), |t| Banner::warning(t), |t| Banner::danger(t)];
            for (k, kind) in kinds.into_iter().enumerate() {
                let mut t = on(wall, 700.0, 100.0, scheme);
                t.run(1.0, &mut |ui| {
                    column().padding(20.0).size(700.0, 100.0).show(ui, |ui| kind("Hello").text("Quiet words").show(ui, &mut true));
                });
                let (shot, ink) = (t.snapshot(), t.ui.theme().text_secondary);
                let worst = (200..600).step_by(50).map(|x| contrast(ink, mean(&shot, rect(x as f32, 40.0, 50.0, 16.0)))).fold(21.0, f32::min);
                if worst < 4.5 {
                    low.push(format!("{wall} {scheme:?} {k} {worst:.2}"));
                }
            }
        }
        assert!(low.is_empty(), "{low:?}");
    }

    #[test]
    fn a_primary_button_can_be_read() {
        let mut low = Vec::new();
        for (wall, scheme) in WALLS.iter().flat_map(|w| [(w, Scheme::Dark), (w, Scheme::Light)]) {
            for own in [false, true] {
                let mut t = on(wall, 320.0, 160.0, scheme);
                if own {
                    t.ui.set_accent(None);
                }
                t.run(0.6, &mut |ui| {
                    column().padding(24.0).size(320.0, 160.0).show(ui, |ui| Panel::new().show(ui, |ui| ui.primary_button("Save the file")));
                });
                let r = t.find("Save the file");
                // Beside the words, at their height.
                let c = contrast(t.ui.theme().accent.on_color(), mean(&t.snapshot(), rect(r.x + 9.0, r.center().y - 5.0, 5.0, 10.0)));
                if c < 4.5 {
                    low.push(format!("{wall} {scheme:?} {own} {c:.2}"));
                }
            }
        }
        assert!(low.is_empty(), "{low:?}");
    }

    #[test]
    fn the_title_bar_can_be_read_on_every_wallpaper() {
        let mut low = Vec::new();
        for (wall, scheme) in WALLS.iter().flat_map(|w| [(w, Scheme::Dark), (w, Scheme::Light)]) {
            let mut t = on(wall, 900.0, 200.0, scheme);
            t.window.frameless = true;
            // The bar goes by the wallpaper behind it, not by the scheme.
            let ink = std::cell::Cell::new(Color::BLACK);
            t.run(0.6, &mut |ui| {
                column().size(900.0, 200.0).show(ui, |ui| TitleBar::new("Documents").end(|ui| ink.set(ui.theme().text)).show(ui));
            });
            let c = contrast(ink.get(), mean(&t.snapshot(), rect(110.0, 12.0, 60.0, 16.0)));
            if c < 4.5 {
                low.push(format!("{wall} {scheme:?} {c:.2}"));
            }
        }
        assert!(low.is_empty(), "{low:?}");
    }

    /// The glass of the bar goes by the wallpaper like its text, whatever the window does.
    #[test]
    fn the_frost_of_the_title_bar_does_not_turn_grey() {
        for wall in ["dusk-lake", "dunes"] {
            let bar = [Scheme::Dark, Scheme::Light].map(|scheme| {
                let mut t = on(wall, 900.0, 200.0, scheme);
                t.window.frameless = true;
                t.run(0.6, &mut |ui| _ = TitleBar::new("Documents").show(ui));
                t.settle(&mut |ui| _ = TitleBar::new("Documents").show(ui));
                mean(&t.snapshot(), rect(300.0, 4.0, 300.0, 24.0))
            });
            let far = [bar[0].r - bar[1].r, bar[0].g - bar[1].g, bar[0].b - bar[1].b].into_iter().fold(0.0, |a: f32, d| a.max(d.abs()));
            assert!(far < 0.01, "{wall}: {bar:?}");
        }
    }

    /// The theme in a title bar goes by the wallpaper, so a switch there asks the window.
    #[test]
    fn a_switch_in_the_title_bar_goes_both_ways() {
        for wall in ["dusk-lake", "dunes"] {
            let mut t = on(wall, 900.0, 200.0, Scheme::Auto);
            t.window.frameless = true;
            let mut ui = |ui: &mut Ui| {
                TitleBar::new("Documents")
                    .end(|ui| {
                        let dark = ui.is_dark();
                        if ui.button("Switch").clicked() {
                            ui.set_scheme(if dark { Scheme::Light } else { Scheme::Dark });
                        }
                    })
                    .show(ui);
            };
            t.settle(&mut ui);
            let mut was = t.ui.is_dark();
            for _ in 0..3 {
                t.click("Switch", &mut ui);
                t.settle(&mut ui);
                assert!(t.ui.is_dark() != was && t.ui.theme().is_dark() != was, "{wall}");
                was = !was;
            }
        }
    }

    #[test]
    fn text_stays_readable_while_the_theme_changes() {
        let mut t = on("dusk-lake", 420.0, 200.0, Scheme::Dark);
        let (hide, shown) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(Color::WHITE)));
        let (h, s) = (hide.clone(), shown.clone());
        t.ui.customize_theme(move |t| {
            s.set(t.text);
            if h.get() {
                t.text.a = 0.0;
            }
        });
        let mut ui = |ui: &mut Ui| {
            column().padding(24.0).size(420.0, 200.0).show(ui, |ui| Panel::new().grow(1.0).show(ui, |ui| ui.heading("Good evening")));
        };
        t.run(0.6, &mut ui);
        t.ui.set_scheme(Scheme::Light);
        let mut low = 0;
        for _ in 0..30 {
            t.step(FRAME, &mut ui);
            // The same moment once more without the words.
            hide.set(true);
            t.step(1.0e-5, &mut ui);
            let behind = mean(&t.snapshot(), rect(50.0, 50.0, 140.0, 24.0));
            hide.set(false);
            t.step(1.0e-5, &mut ui);
            low += (contrast(shown.get(), behind) < 3.0) as i32;
        }
        assert!(low <= 1, "below 3:1 for {low} frames");
    }

    #[test]
    fn a_movement_ends_without_a_jolt() {
        for sf in [1.0, 1.25, 2.0] {
            let mut t = Harness::with_scale(500.0, 200.0, sf);
            t.background(Background::color(Color::hex(0x202040)));
            let there = Cell::new(false);
            let mut ui = |ui: &mut Ui| {
                let id = Id::new("moving");
                let v = ui.animate_bool(id, there.get(), Spring::new(0.42, 0.86));
                // Slides and grows, as a page or a dialog does.
                ui.add(Node::new(id, Style::column().padding(20.3).gap(7.0)).offset(vec2(30.0, 20.0) * (1.0 - v)).scale(0.95 + 0.05 * v), |ui| {
                    ui.label("Small text comes to rest");
                    ui.icon(icons::HEART, 21.0);
                });
            };
            t.run(0.5, &mut ui);
            there.set(true);
            t.run(0.3, &mut ui);
            let (mut before, mut last) = (t.snapshot(), (0.0, 0));
            for _ in 0..90 {
                t.step(FRAME, &mut ui);
                let now = t.snapshot();
                let c = change(&now, &before);
                if c.1 > 0 {
                    last = c;
                }
                before = now;
            }
            assert!(!t.animating);
            assert!(last.1 < 40, "scale {sf}: the last frame changes a pixel by {}", last.1);
        }
    }

    #[test]
    fn a_shadow_is_not_cut_below_short_content() {
        let mut t = on("dunes", 500.0, 400.0, Scheme::Dark);
        t.run(0.6, &mut |ui| {
            column().size(500.0, 400.0).align(Align::Stretch).show(ui, |ui| {
                // A page that scrolls, in a window larger than this one needs.
                TabView::new().show_pages(ui, 0, |ui, _| {
                    ScrollArea::vertical().fill().show(ui, |ui| {
                        column().padding(28.0).width(Len::FULL).align(Align::Stretch).show(ui, |ui| Panel::new().height(120.0).show(ui, |ui| ui.label("Short")));
                    });
                });
            });
        });
        let shot = t.snapshot();
        let luma = |y: i32| mean(&shot, rect(100.0, y as f32, 300.0, 1.0)).luminance().sqrt() * 255.0;
        let step = (155..260).map(|y| luma(y + 1) - luma(y)).fold(0.0, f32::max);
        assert!(step < 3.0, "{step} levels from one row to the next");
    }

    #[test]
    fn a_moving_wallpaper_stands_still_with_reduced_motion() {
        let drift = Background::file(format!("{}/assets/wallpapers/petals.jpg", env!("CARGO_MANIFEST_DIR"))).drift(true);
        for b in [drift, Background::scene(Scene::Silk), Background::scene(Scene::Mesh)] {
            let mut t = Harness::new(320.0, 200.0);
            t.background(b);
            t.ui.set_scheme(Scheme::Dark);
            let mut ui = |ui: &mut Ui| ui.column(|ui| ui.label("Still"));
            t.run(0.5, &mut ui);
            let moving = t.snapshot();
            t.step(4.0, &mut ui);
            assert!(change(&t.snapshot(), &moving).0 > 0.5, "it moves otherwise");
            t.ui.set_reduced_motion(true);
            t.run(0.5, &mut ui);
            let before = t.snapshot();
            // Something else needs a frame four seconds later.
            t.move_to(vec2(200.0, 100.0));
            t.step(4.0, &mut ui);
            assert!(change(&t.snapshot(), &before).0 < 0.2);
        }
    }
}

#[test]
fn many_widgets_with_the_same_key_do_not_slow_each_other_down() {
    let mut t = Harness::new(300.0, 200.0);
    let start = std::time::Instant::now();
    let mut ids = Vec::new();
    t.step(1.0 / 60.0, &mut |ui| ids = (0..20_000).map(|_| ui.make_id("label")).collect());
    // This took a quarter of a minute when every one started to count from 1.
    assert!(start.elapsed().as_secs_f32() < 4.0, "{:?}", start.elapsed());
    let base = Id::ROOT.with("label");
    assert_eq!(ids[..3], [base, base.with(1u32), base.with(2u32)]);
    let different: std::collections::HashSet<_> = ids.iter().collect();
    assert_eq!(different.len(), ids.len());
}

#[test]
fn a_wheel_counts_where_it_turned() {
    let mut t = Harness::new(400.0, 300.0);
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().height(250.0).show(ui, |ui| {
            for i in 0..50 {
                ui.label(format!("Row {i}"));
            }
        });
    };
    t.settle(&mut ui);
    // A height means that height, though there is more room.
    assert_eq!(t.find("Row 8").bottom(), 250.0, "cut off at the end");
    let y = t.find("Row 5").y;
    // In a slow frame, the pointer comes, turns the wheel and is gone again.
    for e in [Event::PointerMoved(vec2(100.0, 100.0)), Event::Wheel(vec2(0.0, -60.0)), Event::PointerLeft] {
        t.event(e);
    }
    t.settle(&mut ui);
    assert_eq!(t.find("Row 5").y, y - 60.0);
    for e in [Event::PointerMoved(vec2(100.0, 290.0)), Event::Wheel(vec2(0.0, -60.0)), Event::PointerMoved(vec2(100.0, 100.0))] {
        t.event(e);
    }
    t.settle(&mut ui);
    assert_eq!(t.find("Row 5").y, y - 60.0);
}

// --- Shortcuts of the app --------------------------------------------------------

mod shortcuts {
    use super::*;
    use std::cell::{Cell, RefCell};

    /// A player: Space plays, Ctrl+S saves, Ctrl+C copies the song.
    #[derive(Default)]
    struct App {
        plays: Cell<u32>,
        saves: Cell<u32>,
        copies: Cell<u32>,
        next: Cell<u32>,
        inside: Cell<u32>,
        open: Cell<bool>,
        text: RefCell<String>,
    }

    fn up(c: &Cell<u32>, yes: bool) {
        c.set(c.get() + yes as u32);
    }

    impl App {
        fn show(&self, ui: &mut Ui) {
            up(&self.plays, ui.shortcut(Modifiers::NONE, Key::Space));
            up(&self.saves, ui.shortcut(Modifiers::COMMAND, Key::Char('s')));
            up(&self.copies, ui.shortcut(Modifiers::COMMAND, Key::Char('c')));
            up(&self.next, ui.button("Next").clicked());
            TextField::new().label("Search").show(ui, &mut self.text.borrow_mut());
            let mut open = self.open.get();
            Dialog::new("About").show(ui, &mut open, |ui| {
                up(&self.inside, ui.shortcut(Modifiers::NONE, Key::Space));
                ui.button("Fine");
            });
            self.open.set(open);
        }
        fn counts(&self) -> [u32; 5] {
            [&self.plays, &self.saves, &self.copies, &self.next, &self.inside].map(Cell::get)
        }
    }

    #[test]
    fn come_before_buttons_but_never_disturb_typing_or_a_dialog() {
        let app = App::default();
        let mut t = Harness::new(500.0, 400.0);
        let mut ui = |ui: &mut Ui| app.show(ui);
        t.settle(&mut ui);
        t.key(Modifiers::NONE, Key::Space, &mut ui);
        assert_eq!(app.counts(), [1, 0, 0, 0, 0]);
        // The button has the keyboard after a click, and would take Space.
        t.click("Next", &mut ui);
        t.key(Modifiers::NONE, Key::Space, &mut ui);
        assert_eq!(app.counts(), [2, 0, 0, 1, 0]);
        // Held down it counts once, and nobody else gets the rest.
        t.event(Event::Key { key: Key::Space, pressed: true, repeat: true });
        t.settle(&mut ui);
        assert_eq!(app.counts(), [2, 0, 0, 1, 0]);

        t.click("Search", &mut ui);
        assert!(t.ui.is_typing() && !t.ui.is_modal_open());
        t.event(Event::Key { key: Key::Space, pressed: true, repeat: false });
        t.event(Event::Text(" ".into()));
        t.settle(&mut ui);
        t.key(Modifiers::COMMAND, Key::Char('c'), &mut ui);
        assert_eq!((app.counts(), &**app.text.borrow()), ([2, 0, 0, 1, 0], " "));
        t.key(Modifiers::COMMAND, Key::Char('s'), &mut ui);
        assert_eq!(app.counts(), [2, 1, 0, 1, 0]);

        app.open.set(true);
        t.settle(&mut ui);
        assert!(t.ui.is_modal_open() && !t.ui.is_typing());
        t.key(Modifiers::COMMAND, Key::Char('s'), &mut ui);
        t.key(Modifiers::NONE, Key::Space, &mut ui);
        assert_eq!(app.counts(), [2, 1, 0, 1, 1]);
        t.key(Modifiers::NONE, Key::Escape, &mut ui);
        t.settle(&mut ui);
        assert!(!t.ui.is_modal_open());
        // The field has the keyboard again.
        t.key(Modifiers::COMMAND, Key::Char('s'), &mut ui);
        assert_eq!(app.counts(), [2, 2, 0, 1, 1]);
    }
    /// Press the key of a character and type it, as the system reports it.
    fn typed(t: &mut Harness, c: char, ui: &mut dyn FnMut(&mut Ui)) {
        t.event(Event::Key { key: Key::Char(c), pressed: true, repeat: false });
        t.event(Event::Text(c.to_string()));
        t.settle(ui);
    }

    #[test]
    fn stay_out_of_every_kind_of_field() {
        let (n, mut v, mut p, mut pin, mut key, mut pick) = (Cell::new(0), 5.0, String::new(), String::new(), "key-123".to_string(), 0);
        let mut ui = |ui: &mut Ui| {
            up(&n, ui.shortcut(Modifiers::NONE, Key::Char('7')));
            up(&n, ui.shortcut(Modifiers::COMMAND, Key::Char('c')));
            NumberField::new().label("Number").show(ui, &mut v);
            TextField::new().label("Password").password().show(ui, &mut p);
            TextField::new().label("Key").read_only(true).show(ui, &mut key);
            PinField::new(4).label("Pin").show(ui, &mut pin);
            Select::new(&["Red", "Green"]).label("Colour").searchable().show(ui, &mut pick);
        };
        let mut t = Harness::new(400.0, 500.0);
        t.settle(&mut ui);
        for f in ["Number", "Password", "Key", "Pin", "Colour"] {
            t.click(f, &mut ui);
            t.settle(&mut ui);
            assert!(t.ui.is_typing(), "{f}");
            typed(&mut t, '7', &mut ui);
            assert_eq!(n.get(), 0, "{f}");
        }
        // Once for what was typed and once for the list.
        for _ in 0..2 {
            t.key(Modifiers::NONE, Key::Escape, &mut ui);
            t.settle(&mut ui);
        }
        t.click("Key", &mut ui);
        t.key(Modifiers::COMMAND, Key::Char('a'), &mut ui);
        t.key(Modifiers::COMMAND, Key::Char('c'), &mut ui);
        assert_eq!((t.ui.clipboard_text().as_deref(), n.get()), (Some("key-123"), 0));
        // Without a field they work.
        t.click_at(vec2(395.0, 495.0), &mut ui);
        assert!(!t.ui.is_typing());
        typed(&mut t, '7', &mut ui);
        assert_eq!(n.get(), 1);
    }

    /// The key only does what it is a shortcut for, and is not typed as well.
    #[test]
    fn use_up_the_character_too() {
        let (field, mut text) = (Id::new("search"), String::new());
        let mut ui = |ui: &mut Ui| {
            if ui.shortcut(Modifiers::NONE, Key::Char('/')) {
                ui.focus(field);
            }
            TextField::new().label("Search").id(field).show(ui, &mut text);
        };
        let mut t = Harness::new(400.0, 300.0);
        t.settle(&mut ui);
        typed(&mut t, '/', &mut ui);
        typed(&mut t, 'a', &mut ui);
        typed(&mut t, '/', &mut ui);
        assert_eq!(text, "a/");
    }

    #[test]
    fn end_with_the_dialog_they_belong_to() {
        let (open, n) = (Cell::new(true), Cell::new(0));
        let mut ui = |ui: &mut Ui| {
            let (mut o, mut yes) = (open.get(), false);
            Dialog::new("Delete it?").show(ui, &mut o, |ui| yes = ui.shortcut(Modifiers::NONE, Key::Char('y')));
            up(&n, yes);
            open.set(o && !yes);
        };
        let mut t = Harness::new(500.0, 400.0);
        t.settle(&mut ui);
        t.key(Modifiers::NONE, Key::Char('y'), &mut ui);
        t.key(Modifiers::NONE, Key::Char('y'), &mut ui);
        assert_eq!(n.get(), 1);
    }

    /// Escape closes what is open first; only then the app gets it.
    #[test]
    fn leave_escape_to_what_is_open() {
        let (open, n) = (Cell::new(false), Cell::new(0));
        let mut ui = |ui: &mut Ui| {
            up(&n, ui.shortcut(Modifiers::NONE, Key::Escape));
            let b = ui.button("Open");
            let mut o = open.get() ^ b.clicked();
            Popover::new(&b).show(ui, &mut o, |ui| ui.label("Hello"));
            open.set(o);
        };
        let mut t = Harness::new(500.0, 400.0);
        t.settle(&mut ui);
        t.click("Open", &mut ui);
        t.settle(&mut ui);
        t.key(Modifiers::NONE, Key::Escape, &mut ui);
        t.settle(&mut ui);
        assert_eq!((open.get(), n.get()), (false, 0));
        t.key(Modifiers::NONE, Key::Escape, &mut ui);
        assert_eq!(n.get(), 1);
    }

    /// Everything can happen in one slow frame: the field has the keyboard at once.
    #[test]
    fn know_a_field_as_soon_as_it_is_reached() {
        for click in [false, true] {
            let (n, mut text) = (Cell::new(0), String::new());
            let mut ui = |ui: &mut Ui| {
                up(&n, ui.shortcut(Modifiers::NONE, Key::Char('s')));
                TextField::new().label("Name").show(ui, &mut text);
            };
            let mut t = Harness::new(400.0, 300.0);
            t.settle(&mut ui);
            if click {
                let at = t.find("Name").center();
                t.move_to(at);
                for pressed in [true, false] {
                    t.event(Event::PointerButton { button: PointerButton::Primary, pressed });
                }
            } else {
                t.event(Event::Key { key: Key::Tab, pressed: true, repeat: false });
            }
            typed(&mut t, 's', &mut ui);
            assert_eq!((n.get(), &*text), (0, "s"), "click {click}");
        }
    }
}

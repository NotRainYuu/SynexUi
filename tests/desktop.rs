//! What floats on the desktop, above other programs.

use synex_ui::input::Event;
use synex_ui::prelude::*;
use synex_ui::testing::Harness;

/// A small panel at a place of the desktop.
fn panel(ui: &mut Ui, at: Vec2, open: bool, inside: impl FnOnce(&mut Ui)) {
    let id = Id::new("panel");
    if let Some(s) = ui.presence(id, open, Spring::SNAPPY) {
        let glass = ui.theme().glass_overlay;
        let node = Node::new(id, Style::row().gap(8.0).align(Align::Center).padding(12.0)).overlay(Placement::At(at));
        ui.add(node.glass(glass, 16.0, GlassState::default()).opacity(s), inside);
    }
}

fn desk() -> Image {
    let stripes = (0..800 * 600u32).flat_map(|i| if (i % 800 / 8) % 2 == 0 { [30, 90, 220, 255] } else { [240, 200, 40, 255] });
    Image::from_rgba(800, 600, stripes.collect()).unwrap()
}

fn pixel(i: &Image, x: u32, y: u32) -> [u8; 4] {
    let k = ((y * i.width() + x) * 4) as usize;
    i.pixels()[k..k + 4].try_into().unwrap()
}

#[test]
fn it_floats_there_and_not_in_the_window() {
    let (mut open, mut clicks) = (true, 0);
    let mut t = Harness::new(300.0, 200.0).with_desktop(800.0, 600.0);
    let mut show = |t: &mut Harness, open: bool, click: bool| {
        let mut ui = |ui: &mut Ui| {
            ui.label("In the window");
            assert!(ui.has_desktop());
            ui.on_desktop("tool", |ui| {
                assert_eq!(ui.window_size(), vec2(800.0, 600.0));
                panel(ui, vec2(500.0, 300.0), open, |ui| clicks += ui.button("Go").clicked() as i32);
            });
        };
        t.settle(&mut ui);
        if click {
            t.click_on_layer("tool", "Go", &mut ui);
        }
    };
    show(&mut t, open, true);
    let r = t.layer("tool").expect("there is something on it");
    assert!(r.contains(vec2(510.0, 310.0)) && r.w < 400.0 && r.h < 400.0, "{r:?}");
    assert!(t.get("Go").is_none() && t.get("In the window").is_some());
    open = false;
    show(&mut t, open, false);
    assert_eq!(t.layer("tool"), None, "an empty layer takes nothing of the desktop");
    assert!(t.layer_snapshot("tool", None).is_none());
    assert_eq!(clicks, 1);
}

#[test]
fn elsewhere_it_is_part_of_the_window() {
    let mut clicks = 0;
    let mut t = Harness::new(400.0, 300.0);
    let mut ui = |ui: &mut Ui| {
        assert!(!ui.has_desktop());
        let got = ui.on_desktop("tool", |ui| {
            panel(ui, vec2(100.0, 100.0), true, |ui| clicks += ui.button("Go").clicked() as i32);
            7
        });
        assert_eq!(got, 7);
    };
    t.settle(&mut ui);
    t.click("Go", &mut ui);
    assert_eq!(clicks, 1);
}

#[test]
fn only_what_is_there_catches_the_pointer() {
    let mut hovered = false;
    let mut t = Harness::new(300.0, 200.0).with_desktop(800.0, 600.0);
    let mut ui = |ui: &mut Ui| {
        ui.on_desktop("tool", |ui| {
            panel(ui, vec2(300.0, 200.0), true, |ui| hovered = ui.button("Go").hovered);
        });
    };
    t.settle(&mut ui);
    let go = t.find_on_layer("tool", "Go");
    t.layer_event("tool", Event::PointerMoved(go.center()));
    t.run(0.1, &mut ui);
    let state = |t: &mut Harness, p: Vec2| {
        t.layer_event("tool", Event::PointerMoved(p));
        let mut inside = false;
        t.run(0.1, &mut |ui: &mut Ui| {
            ui.on_desktop("tool", |ui| {
                inside = ui.pointer().is_some();
                panel(ui, vec2(300.0, 200.0), true, |ui| _ = ui.button("Go"));
            });
        });
        inside
    };
    assert!(state(&mut t, go.center()));
    // In the empty part of the panel it is still the panel's, in its shadow it is not.
    assert!(state(&mut t, vec2(304.0, 210.0)));
    let shadow = vec2(go.center().x, go.bottom() + 24.0);
    assert!(t.layer("tool").unwrap().contains(shadow), "the shadow is part of the picture");
    assert!(!state(&mut t, shadow));
    assert!(hovered);
}

#[test]
fn the_picture_is_right_on_any_desktop() {
    let desk = desk();
    for (m, live) in [(Material::LIQUID, false), (Material::LIQUID, true), (Material::BLACK, true), (Material::CLEAN, false), (Material::solid(Color::hex(0x2244AA)), false)] {
        let mut t = Harness::new(300.0, 200.0).with_desktop(800.0, 600.0);
        let mut ui = |ui: &mut Ui| {
            ui.set_material(m);
            DesktopLayer::new("tool").live_glass(live).show(ui, |ui| {
                panel(ui, vec2(300.0, 200.0), true, |ui| ui.add(Node::new(Id::new("space"), Style::row().size(160.0, 60.0)), |_| {}));
            });
        };
        t.settle(&mut ui);
        let r = t.layer("tool").unwrap();
        let on = t.layer_snapshot("tool", Some(&desk)).unwrap();
        // Beside of it the desktop is as it was, to the last bit.
        for (x, y) in [(0, 0), (on.width() - 1, 0), (0, on.height() - 1)] {
            assert_eq!(pixel(&on, x, y), pixel(&desk, r.x as u32 + x, r.y as u32 + y), "{m:?} {live}");
        }
        // Glass that sees shows blurred stripes: neither of the two colours, but some of both. The
        // others cover them.
        let (cx, cy) = (on.width() / 2, on.height() / 2 - 10);
        let row: Vec<[u8; 4]> = (cx - 30..cx + 30).map(|x| pixel(&on, x, cy)).collect();
        let spread = (0..3).map(|c| row.iter().map(|p| p[c]).max().unwrap() - row.iter().map(|p| p[c]).min().unwrap()).max().unwrap();
        assert!(spread < 70, "{m:?} {live}: the stripes are still {spread} apart");
        let alone = t.layer_snapshot("tool", None).unwrap();
        assert_eq!(pixel(&alone, 0, 0)[3], 0);
        let a = pixel(&alone, cx, cy)[3];
        if live || m == Material::solid(Color::hex(0x2244AA)) {
            assert_eq!(a, 255, "{m:?} {live}");
        } else {
            assert!(a > 200, "{m:?} {live} {a}");
        }
    }
}

#[test]
fn moving_does_not_change_the_size_of_its_window() {
    let mut t = Harness::new(300.0, 200.0).with_desktop(800.0, 600.0);
    let step = |t: &mut Harness, x: f32| {
        let mut ui = |ui: &mut Ui| ui.on_desktop("tool", |ui| panel(ui, vec2(x, 250.0), true, |ui| ui.label("Hello")));
        t.settle(&mut ui);
        t.layer("tool").unwrap()
    };
    let first = step(&mut t, 200.0);
    for x in [201.0, 230.0, 333.0, 150.0] {
        let now = step(&mut t, x);
        assert_eq!((now.x - first.x, now.y, now.w, now.h), (x - 200.0, first.y, first.w, first.h));
    }
}

#[test]
fn it_shares_what_belongs_to_the_program() {
    let mut t = Harness::new(400.0, 300.0).with_desktop(800.0, 600.0);
    let mut text = String::from("copied");
    let mut ui = |ui: &mut Ui| {
        ui.on_desktop("tool", |ui| {
            panel(ui, vec2(300.0, 200.0), true, |ui| {
                if ui.button("Tell").clicked() {
                    ui.toast("Done");
                    ui.copy_text("from the layer");
                    ui.set_scheme(Scheme::Light);
                    ui.set_accent(Some(Color::hex(0xFF3366)));
                    ui.set_material(Material::solid(Color::hex(0xF0F0F4)));
                    ui.set_background(Background::color(Color::hex(0x335577)));
                    ui.window_command(WindowCommand::Show);
                }
                assert!(!ui.theme().text.a.is_nan());
            });
        });
        text = ui.clipboard_text().unwrap_or_default();
    };
    t.settle(&mut ui);
    t.click_on_layer("tool", "Tell", &mut ui);
    assert_eq!(text, "from the layer");
    assert!(t.semantics().iter().any(|s| s.label.contains("Done")), "the toast is shown in the window");
    assert_eq!((t.ui.scheme(), t.ui.accent()), (Scheme::Light, Some(Color::hex(0xFF3366))));
    assert_eq!(t.ui.material(), Material::solid(Color::hex(0xF0F0F4)));
    assert_eq!(*t.ui.background(), Background::color(Color::hex(0x335577)));
    assert!(t.commands.contains(&WindowCommand::Show));
}

#[test]
fn layers_come_and_go() {
    let mut t = Harness::new(300.0, 200.0).with_desktop(800.0, 600.0);
    let show = |t: &mut Harness, n: i32| {
        t.run(0.5, &mut |ui: &mut Ui| {
            for i in 0..n {
                ui.on_desktop(i, |ui| panel(ui, vec2(60.0 + 160.0 * i as f32, 100.0), true, |ui| _ = ui.button(format!("B{i}"))));
            }
        });
    };
    show(&mut t, 4);
    let all: Vec<_> = (0..4).map(|i| t.layer(i).unwrap()).collect();
    assert!(all.windows(2).all(|w| w[0].x < w[1].x));
    for i in 0..4 {
        assert!(t.layer_snapshot(i, None).is_some());
    }
    show(&mut t, 2);
    assert!(t.layer(1).is_some() && t.layer(2).is_none() && t.layer(3).is_none());
    show(&mut t, 4);
    assert!(t.layer(3).is_some());
}

#[test]
fn it_reaches_the_edges_but_not_beyond_the_screen() {
    let mut t = Harness::with_scale(300.0, 200.0, 1.5).with_desktop(800.0, 600.0);
    let mut ui = |ui: &mut Ui| {
        ui.on_desktop("tool", |ui| {
            let node = Node::new(Id::new("wide"), Style::row()).overlay(Placement::Fill);
            ui.add(node.paint(|p, r| p.rect(r, 0.0, Color::hex(0x112233))), |_| {});
        });
    };
    t.settle(&mut ui);
    let r = t.layer("tool").unwrap();
    assert!(r.x <= 0.0 && r.right() >= 800.0 && r.w <= 800.0 + 64.0, "{r:?}");
    let shot = t.layer_snapshot("tool", None).unwrap();
    assert_eq!(pixel(&shot, shot.width() / 2, shot.height() / 2), [0x11, 0x22, 0x33, 255]);
}

#[test]
fn a_layer_asks_the_window_before_it_closes_the_program() {
    let mut t = Harness::new(300.0, 200.0).with_desktop(800.0, 600.0);
    let (mut asked, mut keep) = (0, true);
    let mut ui = |ui: &mut Ui| {
        ui.on_desktop("tool", |ui| {
            panel(ui, vec2(300.0, 200.0), true, |ui| {
                if ui.button("Quit").clicked() {
                    ui.request_close();
                }
            });
        });
        if ui.close_requested() {
            asked += 1;
            if std::mem::take(&mut keep) {
                ui.keep_open();
            }
        }
    };
    t.settle(&mut ui);
    t.click_on_layer("tool", "Quit", &mut ui);
    assert!(!t.commands.contains(&WindowCommand::Close), "somebody wanted to stay");
    t.click_on_layer("tool", "Quit", &mut ui);
    assert!(t.commands.contains(&WindowCommand::Close));
    assert_eq!(asked, 2);
}

#[test]
fn a_layer_knows_where_it_was_made() {
    let mut t = Harness::new(300.0, 200.0).with_desktop(800.0, 600.0);
    let mut keys = vec![1, 2, 3];
    let show = |t: &mut Harness, keys: &[i32]| {
        t.settle(&mut |ui: &mut Ui| {
            for k in keys {
                ui.push_id(k, |ui| ui.on_desktop("note", |ui| panel(ui, vec2(100.0 * *k as f32, 100.0), true, |ui| ui.label(format!("Note {k}")))));
            }
            // The same twice in one place still are two.
            for x in [100.0, 300.0] {
                ui.on_desktop("twin", |ui| panel(ui, vec2(x, 400.0), true, |ui| ui.label("Twin")));
            }
        });
        assert!(t.layer("note").is_some() && t.layer("twin").is_some());
        assert_eq!(t.layers(), keys.len() + 2);
    };
    show(&mut t, &keys);
    keys.remove(0);
    show(&mut t, &keys);
}

#[test]
fn a_layer_goes_with_what_is_around_it() {
    let mut t = Harness::new(300.0, 200.0).with_desktop(800.0, 600.0);
    let mut clicks = 0;
    t.run(1.0, &mut |_| {});
    let mut ui = |ui: &mut Ui| {
        let (now, id) = (ui.time(), ui.make_id("mine"));
        ui.on_desktop("clock", |ui| {
            assert_eq!(ui.time(), now, "there is one clock");
            assert_ne!(ui.make_id("mine"), id);
        });
        ui.disabled(true, |ui| {
            ui.on_desktop("tool", |ui| {
                assert!(!ui.is_enabled());
                panel(ui, vec2(300.0, 200.0), true, |ui| clicks += ui.button("Go").clicked() as i32);
            });
        });
        ui.on_desktop("speed", |ui| ui.set_motion_speed(3.0));
    };
    t.settle(&mut ui);
    t.click_on_layer("tool", "Go", &mut ui);
    assert_eq!(clicks, 0);
    assert_eq!(t.ui.motion_speed(), 3.0);
}

#[test]
fn what_is_open_closes_when_the_user_goes_elsewhere() {
    let mut t = Harness::new(300.0, 200.0).with_desktop(800.0, 600.0);
    let mut open = true;
    let mut ui = |ui: &mut Ui| {
        ui.on_desktop("tool", |ui| {
            panel(ui, vec2(300.0, 200.0), true, |ui| {
                let more = ui.button("More");
                Popover::new(&more).show(ui, &mut open, |ui| ui.label("Inside"));
            });
        });
    };
    t.settle(&mut ui);
    assert!(t.wants_keyboard("tool"), "Escape and the arrow keys belong to it");
    t.layer_event("tool", Event::WindowFocus(true));
    t.settle(&mut ui);
    t.layer_event("tool", Event::WindowFocus(false));
    t.settle(&mut ui);
    assert!(!t.wants_keyboard("tool"));
    drop(ui);
    assert!(!open);
}

#[test]
fn passwords_get_the_keyboard_too() {
    let mut t = Harness::new(300.0, 200.0).with_desktop(800.0, 600.0);
    let mut text = String::new();
    let mut ui = |ui: &mut Ui| {
        ui.on_desktop("tool", |ui| panel(ui, vec2(300.0, 200.0), true, |ui| _ = TextField::new().label("Password").password().width(200.0).show(ui, &mut text)));
    };
    t.settle(&mut ui);
    assert!(!t.wants_keyboard("tool"));
    t.click_on_layer("tool", "Password", &mut ui);
    assert!(t.wants_keyboard("tool"));
}

#[test]
fn a_layer_never_shows_glass_with_nothing_behind_it() {
    let mut t = Harness::new(300.0, 200.0).with_desktop(800.0, 600.0);
    for reduced in [false, true] {
        t.ui.set_reduced_motion(reduced);
        for m in [Material::LIQUID, Material::BLACK, Material::FROSTED, Material::solid(Color::hex(0x204060)), Material::LIQUID] {
            for frame in 0..40 {
                t.step(1.0 / 60.0, &mut |ui: &mut Ui| {
                    if frame == 3 {
                        ui.set_material(m);
                    }
                    ui.on_desktop("tool", |ui| {
                        let t = ui.theme();
                        assert!([t.glass_panel, t.glass_overlay, t.glass_control, t.glass_card].iter().all(Glass::is_fill), "{m:?} {frame}");
                        panel(ui, vec2(300.0, 200.0), true, |ui| _ = ui.button("Go"));
                    });
                });
            }
        }
    }
}

#[test]
fn a_panic_on_a_layer_leaves_the_window_alone() {
    let mut t = Harness::new(300.0, 200.0).with_desktop(800.0, 600.0);
    let mut bad = false;
    let show = |t: &mut Harness, bad: bool| {
        t.settle(&mut |ui: &mut Ui| {
            ui.copy_text("kept");
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                ui.on_desktop("tool", |ui| {
                    ui.label("Before");
                    assert!(!bad, "on purpose");
                })
            }));
            assert_eq!(r.is_err(), bad);
            ui.button("In the window");
            assert_eq!(ui.clipboard_text().as_deref(), Some("kept"));
        });
        t.find("In the window").w
    };
    let w = show(&mut t, bad);
    bad = true;
    assert_eq!(show(&mut t, bad), w, "it still has its fonts");
    assert_eq!(show(&mut t, false), w);
}

#[test]
fn floating_widgets_go_to_the_desktop() {
    let (tools, help, voice) = (Id::new("tools"), Id::new("help"), Id::new("voice"));
    let (mut clicks, mut picked, mut open, mut at) = (0, None, true, Rect::ZERO);
    let mut t = Harness::new(300.0, 200.0).with_desktop(1000.0, 700.0);
    let mut ui = |ui: &mut Ui| {
        let r = FloatingPanel::new("Tools").id(tools).on_desktop(true).material(Material::BLACK).show(ui, &mut open, |ui| {
            clicks += ui.button("Go").clicked() as i32;
            assert_eq!(ui.material(), Material::BLACK);
        });
        at = r.rect;
        let b = FloatingButton::new(icons::CHAT, "Help").id(help).on_desktop(true).action(icons::EDIT, "Write").show(ui);
        picked = b.picked.or(picked);
        Capsule::text("Recording").id(voice).on_desktop(true).material(Material::CLEAN).show(ui, true);
    };
    t.settle(&mut ui);
    assert_eq!(t.layers(), 3, "each has a window of its own");
    t.click_on_layer(tools, "Go", &mut ui);
    assert!(!t.wants_keyboard(tools), "a click leaves the keyboard to the program below");
    t.click_on_layer(help, "Help", &mut ui);
    t.settle(&mut ui);
    t.click_on_layer(help, "Write", &mut ui);
    let (panel, pill) = (t.layer(tools).unwrap(), t.layer(voice).unwrap());
    let c = pill.center();
    assert!((c.x - 500.0).abs() < 20.0 && c.y > 600.0, "{pill:?}");
    assert!(t.get("Go").is_none() && t.get("Help").is_none());
    let _ = ui;
    assert_eq!((clicks, picked), (1, Some(0)));
    assert!(at.x > 600.0 && panel.contains(at.center()), "in the corner of the screen: {at:?} {panel:?}");
}

#[test]
fn a_message_on_the_desktop_leaves_by_itself() {
    let mut said = false;
    let mut t = Harness::new(300.0, 200.0).with_desktop(1000.0, 700.0);
    let mut ui = |ui: &mut Ui| {
        ui.label("In the window");
        if !std::mem::replace(&mut said, true) {
            ui.show_capsule(Capsule::text("Copied").icon(icons::CHECK).on_desktop(true).duration(0.5));
        }
    };
    t.run(0.4, &mut ui);
    assert_eq!(t.layers(), 1);
    assert!(t.get("Copied").is_none());
    t.run(1.5, &mut ui);
    assert_eq!(t.layers(), 0, "nothing of it is left");
    t.settle(&mut ui);
}

#[test]
fn a_message_in_the_window_leaves_by_itself() {
    let mut said = false;
    let mut t = Harness::new(300.0, 200.0);
    let mut ui = |ui: &mut Ui| {
        if !std::mem::replace(&mut said, true) {
            ui.show_capsule(Capsule::text("Copied").duration(0.5));
        }
    };
    t.run(0.4, &mut ui);
    assert!(t.get("Copied").is_some());
    t.run(1.5, &mut ui);
    assert!(t.get("Copied").is_none());
    t.settle(&mut ui);
}

/// What is about the program and not about one window works from both.
#[test]
fn a_layer_speaks_for_the_window() {
    let mut said = false;
    let mut t = Harness::new(300.0, 200.0).with_desktop(800.0, 600.0);
    let mut ui = |ui: &mut Ui| {
        ui.label("In the window");
        ui.on_desktop("tool", |ui| {
            if !std::mem::replace(&mut said, true) {
                ui.set_always_on_top(true);
                ui.set_background_release(BackgroundRelease::Keep);
                ui.release_memory();
            }
            panel(ui, vec2(300.0, 200.0), true, |ui| _ = ui.label("Text"));
        });
    };
    t.settle(&mut ui);
    assert!(t.ui.is_always_on_top());
    let (before, on_it) = (t.snapshot(), t.layer_snapshot("tool", None).unwrap());
    t.settle(&mut ui);
    // Letters were let go of and are there again.
    assert!(before.pixels() == t.snapshot().pixels());
    assert!(on_it.pixels() == t.layer_snapshot("tool", None).unwrap().pixels());
}

#[test]
fn a_key_is_down_until_it_is_let_go() {
    let mut t = Harness::new(300.0, 200.0);
    let down = std::cell::Cell::new(false);
    let mut ui = |ui: &mut Ui| down.set(ui.is_key_down(Key::Space));
    let key = |pressed, repeat| Event::Key { key: Key::Space, pressed, repeat };
    for (e, expected) in [
        (key(true, false), true),
        (key(true, true), true),
        (Event::PointerMoved(vec2(5.0, 5.0)), true),
        (key(false, false), false),
        (key(true, false), true),
        (Event::WindowFocus(false), false),
    ] {
        t.event(e.clone());
        t.step(1.0 / 60.0, &mut ui);
        assert_eq!(down.get(), expected, "{e:?}");
    }
}

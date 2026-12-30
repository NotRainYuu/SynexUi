//! The options of widgets: sizes, corners, states, speed.

use synex_ui::input::PointerButton;
use synex_ui::prelude::*;
use synex_ui::testing::Harness;

const DT: f32 = 1.0 / 60.0;

fn harness() -> Harness {
    Harness::new(520.0, 420.0)
}

/// Pixels in a rectangle that differ.
fn differ(a: &Image, b: &Image, r: Rect) -> usize {
    let w = a.width() as usize;
    let at = |i: &Image, x: usize, y: usize| <[u8; 4]>::try_from(&i.pixels()[(y * w + x) * 4..][..4]).unwrap();
    let (xs, ys) = (r.x.max(0.0) as usize..(r.right() as usize).min(w), r.y.max(0.0) as usize..(r.bottom() as usize).min(a.height() as usize));
    ys.flat_map(|y| xs.clone().map(move |x| (x, y))).filter(|(x, y)| at(a, *x, *y) != at(b, *x, *y)).count()
}

/// Two pictures of the same thing, each at rest.
fn pictures(mut a: impl FnMut(&mut Ui), mut b: impl FnMut(&mut Ui)) -> (Image, Image) {
    let (mut s, mut t) = (harness(), harness());
    s.settle(&mut a);
    t.settle(&mut b);
    (s.snapshot(), t.snapshot())
}

#[test]
fn a_busy_button_keeps_its_size_and_ignores_clicks() {
    let mut t = harness();
    let (mut busy, mut clicks) = (false, 0);
    let mut show = |t: &mut Harness, busy: bool| {
        t.run(0.6, &mut |ui: &mut Ui| {
            clicks += Button::new("Save the document").icon(icons::CHECK).prominent().loading(busy).show(ui).clicked() as i32;
        });
    };
    show(&mut t, busy);
    let (before, quiet) = (t.find("Save the document"), t.snapshot());
    busy = true;
    show(&mut t, busy);
    assert_eq!(t.find("Save the document"), before);
    let s = t.get("Save the document").unwrap();
    assert!(!s.enabled && s.value.as_deref() == Some("Loading"));
    assert!(differ(&quiet, &t.snapshot(), before) > 200, "the words give way to a spinner");
    let mut count = 0;
    t.click("Save the document", &mut |ui: &mut Ui| count += Button::new("Save the document").icon(icons::CHECK).prominent().loading(true).show(ui).clicked() as i32);
    assert_eq!(count, 0);
    t.run(0.6, &mut |ui: &mut Ui| _ = Button::new("Save the document").icon(icons::CHECK).prominent().show(ui));
    t.click("Save the document", &mut |ui: &mut Ui| count += Button::new("Save the document").icon(icons::CHECK).prominent().show(ui).clicked() as i32);
    assert_eq!((count, clicks), (1, 0));
}

#[test]
fn buttons_can_have_any_height() {
    let mut t = harness();
    t.run(3.0 * DT, &mut |ui: &mut Ui| {
        Button::new("Normal").show(ui);
        Button::new("Tall").control_height(60.0).show(ui);
        Button::icon_only(icons::PLAY, "Play").control_height(58.0).show(ui);
        Button::new("Odd").control_height(f32::NAN).show(ui);
    });
    let play = t.find("Play");
    assert_eq!((t.find("Normal").h, t.find("Tall").h, play.w, play.h, t.find("Odd").h), (36.0, 60.0, 58.0, 58.0, 36.0));
}

#[test]
fn buttons_can_be_of_anything() {
    let mut t = harness();
    let own = Glass::solid(Color::hex(0xF4D35E));
    t.settle(&mut |ui: &mut Ui| {
        ui.set_scheme(Scheme::Dark);
        ui.column(|ui| {
            Button::new("Yellow").glass(own).radius(6.0).show(ui);
            MenuButton::new("Menu").glass(Color::hex(0xF4D35E)).radius(6.0).show(ui, |_| {});
            SplitButton::new("Split").glass(own).radius(6.0).show(ui, |_| {});
        });
    });
    let shot = t.snapshot();
    let at = |p: Vec2| {
        let k = ((p.y as u32 * shot.width() + p.x as u32) * 4) as usize;
        shot.pixels()[k..k + 3].to_vec()
    };
    for name in ["Yellow", "Menu", "Split"] {
        let r = t.find(name);
        // Yellow down to 4 pixels from the corner, which a round one would not be.
        let c = at(vec2(r.x + 4.0, r.y + 4.0));
        assert!(c[0] > 200 && c[1] > 170 && c[2] < 140, "{name}: {c:?}");
        // Dark words on it, although the rest is dark with light words.
        let words = (r.x as u32 + 8..r.right() as u32 - 8).any(|x| at(vec2(x as f32, r.center().y))[0] < 90);
        assert!(words, "{name}");
    }
}

#[test]
fn danger_is_red_everywhere() {
    let (a, b) = pictures(
        |ui| {
            MenuButton::new("Delete").danger().show(ui, |_| {});
            SplitButton::new("Remove").danger().show(ui, |_| {});
        },
        |ui| {
            let red = ui.theme().danger;
            MenuButton::new("Delete").tinted(red).show(ui, |_| {});
            SplitButton::new("Remove").tinted(red).show(ui, |_| {});
        },
    );
    assert_eq!(differ(&a, &b, rect(0.0, 0.0, 520.0, 420.0)), 0);
    let (plain, glass) = pictures(|ui| _ = SplitButton::new("Remove").plain().show(ui, |_| {}), |ui| _ = SplitButton::new("Remove").show(ui, |_| {}));
    assert!(differ(&plain, &glass, rect(0.0, 0.0, 520.0, 420.0)) > 500);
}

/// Some of each kind of control.
fn controls(ui: &mut Ui, on: &mut bool, at: &mut usize) {
    ui.column(|ui| {
        ui.button("Button");
        ToggleButton::new("Toggle").show(ui, on);
        Segmented::new(["One", "Two"]).show(ui, at);
        Select::new(&["Red", "Green"]).show(ui, at);
        ToggleGroup::new().show(ui, |bar| _ = bar.toggle(icons::STAR, "Star", on));
    });
}

#[test]
fn all_controls_can_get_corners() {
    let (mut on, mut at) = (true, 0);
    let mut shot = |change: Option<f32>| {
        let mut t = harness();
        t.settle(&mut |ui: &mut Ui| match change {
            None => controls(ui, &mut on, &mut at),
            Some(r) => ui.with_theme(move |t| t.control_radius = Some(r), |ui| controls(ui, &mut on, &mut at)),
        });
        (t.find("Button"), t.snapshot())
    };
    let ((r, round), (_, large), (_, square)) = (shot(None), shot(Some(500.0)), shot(Some(4.0)));
    let all = rect(0.0, 0.0, 520.0, 420.0);
    assert_eq!(differ(&round, &large, all), 0, "more than half of the height is fully round");
    for i in 0..5 {
        let corner = rect(r.x, r.y + i as f32 * (r.h + 8.0), 8.0, r.h);
        assert!(differ(&round, &square, corner) > 10, "control {i}");
    }
}

/// The smaller ones, each in a line of its own.
fn small_controls(ui: &mut Ui, on: &mut bool, n: &mut i32) {
    ui.column(|ui| {
        Chip::new("Chip").show(ui);
        Stepper::new(0..=99).hidden_label("Count").show(ui, n);
        Checkbox::new("Check").show(ui, on);
        Pagination::new(5).show(ui, &mut 1);
        Tabs::new(["First", "Second"]).show(ui, &mut 0);
    });
}

#[test]
fn small_controls_follow_corners_and_scale() {
    let (mut on, mut n) = (true, 3);
    let mut shot = |change: fn(&mut Theme)| {
        let mut t = harness();
        t.settle(&mut |ui: &mut Ui| {
            ui.with_theme(change, |ui| small_controls(ui, &mut on, &mut n));
        });
        t
    };
    let (mut round, mut square, large) = (shot(|_| ()), shot(|t| t.control_radius = Some(3.0)), shot(|t| *t = t.clone().scaled(1.5)));
    let (a, b) = (round.snapshot(), square.snapshot());
    for name in ["Chip", "Count", "Check", "1", "First"] {
        let r = round.find(name);
        assert_eq!(square.find(name), r, "{name} stays where it is");
        assert!(differ(&a, &b, r.expand(4.0)) > 8, "{name} has other corners");
    }
    for (name, least) in [("Chip", 1.45), ("Count", 1.45), ("1", 1.45)] {
        let (small, large) = (round.find(name), large.find(name));
        assert!((large.h / small.h - least).abs() < 0.07, "{name}: {small:?} {large:?}");
    }
}

#[test]
fn disabled_things_fade_as_the_theme_says() {
    let show = |v: f32| {
        let mut t = harness();
        t.settle(&mut |ui: &mut Ui| {
            ui.customize_theme(move |t| t.disabled_opacity = v);
            ui.disabled(true, |ui| ui.button("Off"));
        });
        (t.find("Off"), t.snapshot())
    };
    let ((r, gone), (_, half), (_, full)) = (show(0.0), show(0.45), show(1.0));
    assert!(differ(&gone, &half, r) > 300 && differ(&half, &full, r) > 300);
    let mut t = harness();
    t.settle(&mut |ui: &mut Ui| _ = ui.disabled(true, |ui| ui.button("Off")));
    assert_eq!(differ(&t.snapshot(), &half, r), 0, "0.45 unless set");
}

#[test]
fn everything_can_move_faster_or_slower() {
    let way = |speed: Option<f32>, inside: bool| {
        let mut t = harness();
        let mut x = 0.0;
        for i in 0..8 {
            t.run(DT, &mut |ui: &mut Ui| {
                let target = if i == 0 { 0.0 } else { 100.0 };
                let mut step = |ui: &mut Ui| x = ui.animate(Id::new("x"), target, Spring::SMOOTH);
                match speed {
                    Some(s) if inside => ui.with_motion_speed(s, step),
                    Some(s) => {
                        ui.set_motion_speed(s);
                        step(ui);
                    }
                    None => step(ui),
                }
                assert_eq!(ui.motion_speed(), if inside { 1.0 } else { speed.unwrap_or(1.0) });
            });
        }
        x
    };
    let normal = way(None, false);
    assert_eq!(way(Some(1.0), false), normal);
    assert_eq!(way(Some(f32::NAN), true), normal);
    let (slow, fast) = (way(Some(0.25), false), way(Some(3.0), false));
    assert!(slow < normal * 0.4 && fast > normal * 1.2 && fast <= 100.0, "{slow} {normal} {fast}");
    assert_eq!((way(Some(0.25), true), way(Some(3.0), true)), (slow, fast));
}

#[test]
fn single_options_can_be_disabled() {
    let mut t = harness();
    let (mut view, mut kind) = (0, 0);
    let mut ui = |ui: &mut Ui| {
        ui.column(|ui| {
            Segmented::new(["Day", "Week", "Month"]).disabled_options([1]).show(ui, &mut view);
            RadioGroup::new(["Low", "Medium", "High"]).disabled_options([0, 1]).show(ui, &mut kind);
        });
    };
    t.settle(&mut ui);
    assert!(!t.get("Week").unwrap().enabled && t.get("Month").unwrap().enabled);
    assert!(!t.get("Medium").unwrap().enabled && t.get("High").unwrap().enabled);
    t.click("Week", &mut ui);
    t.click("Medium", &mut ui);
    t.settle(&mut ui);
    let toggled = |t: &Harness, n: &str| t.get(n).unwrap().toggled == Some(true);
    assert!(toggled(&t, "Day") && toggled(&t, "Low"), "clicks on them do nothing");
    // The arrow key passes over it.
    t.click("Day", &mut ui);
    t.key(Modifiers::NONE, Key::Right, &mut ui);
    assert!(toggled(&t, "Month"));
    t.key(Modifiers::NONE, Key::Left, &mut ui);
    assert!(toggled(&t, "Day"));
    t.click("High", &mut ui);
    t.key(Modifiers::NONE, Key::Down, &mut ui);
    assert!(toggled(&t, "High"), "the only one there is");
    // With none left it is as if the whole control were disabled.
    let mut none = 0;
    let mut ui = |ui: &mut Ui| _ = Segmented::new(["A", "B"]).disabled_options([0, 1]).show(ui, &mut none);
    let mut t = harness();
    t.settle(&mut ui);
    t.click("B", &mut ui);
    assert_eq!(none, 0);
}

#[test]
fn a_choice_can_be_taken_away() {
    let mut t = harness();
    let (mut one, mut fixed, mut many) = (Some(1), 1, vec![0, 2]);
    let mut changed = 0;
    let items = ["Red", "Green", "Blue"];
    let mut ui = |ui: &mut Ui| {
        ui.column(|ui| {
            changed += Select::new(&items).hidden_label("One").id(Id::new("one")).clearable(true).show(ui, &mut one).changed as i32;
            changed += Select::new(&items).hidden_label("Fixed").id(Id::new("fixed")).clearable(true).show(ui, &mut fixed).changed as i32;
            changed += MultiSelect::new(&items).hidden_label("Many").id(Id::new("many")).clearable(true).show(ui, &mut many).changed as i32;
        });
    };
    t.settle(&mut ui);
    assert_eq!(t.semantics().iter().filter(|s| s.label == "Clear").count(), 2, "a number always chooses something");
    for name in ["one", "many"] {
        let cross = t.ui.rect_of(Id::new(name).with("clear-button")).unwrap();
        t.click_at(cross.center(), &mut ui);
        t.settle(&mut ui);
    }
    assert_eq!(t.semantics().iter().filter(|s| s.label == "Clear").count(), 0);
    drop(ui);
    assert_eq!((one, fixed, changed), (None, 1, 2));
    assert!(many.is_empty());
}

#[test]
fn help_and_errors_leave_the_control_where_it_is() {
    let mut t = harness();
    let (mut at, mut day) = (0usize, None::<Date>);
    let mut error: Option<&str> = None;
    let mut help = false;
    let mut find = |t: &mut Harness, help: bool, error: Option<&'static str>| {
        t.settle(&mut |ui: &mut Ui| {
            ui.column(|ui| {
                let mut s = Select::new(&["Red", "Green"]).hidden_label("Colour").width(200.0).error(error);
                let mut d = DatePicker::new("Day").width(200.0).error(error);
                if help {
                    (s, d) = (s.help("Of the car"), d.help("Of the trip"));
                }
                s.show(ui, &mut at);
                ui.space(30.0);
                d.show(ui, &mut day);
            });
        });
        (t.find("Colour"), t.find("Day"))
    };
    let (a, b) = find(&mut t, help, error);
    assert_eq!((a.w, a.h, b.w, b.h), (200.0, 36.0, 200.0, 36.0));
    help = true;
    let (c, d) = find(&mut t, help, error);
    assert_eq!((c, d.w, d.h), (a, b.w, b.h));
    assert!(d.y > b.y + 10.0, "the help takes room");
    error = Some("Not today");
    let (e, f) = find(&mut t, help, error);
    assert_eq!((e, f), (c, d));
    assert_eq!(t.semantics().iter().filter(|s| s.role == Role::Alert && s.label == "Not today").count(), 2);
    let (g, h) = find(&mut t, false, None);
    assert_eq!((g, h), (a, b), "and gives it back");
}

#[test]
fn selects_have_the_sizes_of_other_controls() {
    let mut t = harness();
    let mut at = 0usize;
    let mut day = None::<Date>;
    let mut ui = |ui: &mut Ui| {
        ui.column(|ui| {
            Select::new(&["Red"]).hidden_label("S").small().show(ui, &mut at);
            Select::new(&["Red"]).hidden_label("M").show(ui, &mut at);
            Select::new(&["Red"]).hidden_label("L").large().show(ui, &mut at);
            DatePicker::new("DS").small().show(ui, &mut day);
            DatePicker::new("DL").large().show(ui, &mut day);
        });
    };
    t.settle(&mut ui);
    assert_eq!(["S", "M", "L", "DS", "DL"].map(|n| t.find(n).h), [28.0, 36.0, 46.0, 28.0, 46.0]);
}

#[test]
fn lists_can_be_kept_short() {
    let items: Vec<String> = (0..40).map(|i| format!("Item {i}")).collect();
    let tall = |rows: Option<usize>| {
        let mut t = Harness::new(520.0, 800.0);
        let mut at = 0usize;
        let mut ui = |ui: &mut Ui| {
            let mut s = Select::new(&items).id(Id::new("items")).hidden_label("Items").searchable();
            if let Some(n) = rows {
                s = s.max_rows(n);
            }
            s.show(ui, &mut at);
        };
        t.settle(&mut ui);
        t.click("Items", &mut ui);
        t.settle(&mut ui);
        t.ui.rect_of(Id::new("items").with("menu").with("sheet")).unwrap().h
    };
    let (few, usual) = (tall(Some(4)), tall(None));
    // The field for the search, four rows and what is around them.
    assert!((150.0..=200.0).contains(&few) && usual == 400.0, "{few} {usual}");
}

#[test]
fn fields_can_have_other_corners() {
    let mut text = String::from("Text");
    let mut shot = |r: Option<f32>| {
        let mut t = harness();
        t.settle(&mut |ui: &mut Ui| {
            let f = TextField::new().label("Name").width(200.0);
            if let Some(r) = r { f.radius(r) } else { f }.show(ui, &mut text);
        });
        (t.find("Name"), t.snapshot())
    };
    let ((r, usual), (_, square), (_, round)) = (shot(None), shot(Some(0.0)), shot(Some(99.0)));
    assert!(differ(&usual, &square, r) > 3 && differ(&usual, &round, r) > 10);
    assert!(differ(&usual, &square, rect(r.center().x - 60.0, r.y, 120.0, r.h)) == 0, "only the corners change");
}

#[test]
fn rows_and_drop_zones() {
    let mut dropped = 0;
    let mut t = harness();
    let mut ui = |ui: &mut Ui| {
        ui.column(|ui| {
            ui.row(|ui| ListRow::new("Delete account").icon(icons::TRASH).tone(Tone::Danger).show(ui));
            dropped += DropZone::new().title("Here").enabled(false).show(ui).files.len();
        });
    };
    t.settle(&mut ui);
    let s = t.get("Here").unwrap();
    assert!(!s.enabled);
    t.event(Event::FileDropped("a.txt".into()));
    t.settle(&mut ui);
    assert_eq!(dropped, 0);
    let (red, plain) = pictures(
        |ui| ui.row(|ui| ListRow::new("Delete account").icon(icons::TRASH).tone(Tone::Danger).show(ui)),
        |ui| ui.row(|ui| ListRow::new("Delete account").icon(icons::TRASH).show(ui)),
    );
    assert!(differ(&red, &plain, rect(0.0, 0.0, 520.0, 60.0)) > 100);
}

#[test]
fn a_dialog_can_leave_the_rest_alone() {
    let shot = |k: Option<f32>| {
        let mut t = harness();
        t.settle(&mut |ui: &mut Ui| {
            if let Some(k) = k {
                ui.customize_theme(move |t| t.backdrop = k);
            }
            ui.button("Behind");
            Dialog::new("Title").show(ui, &mut true, |ui| ui.label("Text"));
        });
        (t.find("Behind"), t.snapshot())
    };
    let ((r, usual), (_, one), (_, none), (_, much)) = (shot(None), shot(Some(1.0)), shot(Some(0.0)), shot(Some(2.0)));
    let mut t = harness();
    t.settle(&mut |ui: &mut Ui| _ = ui.button("Behind"));
    let alone = t.snapshot();
    assert_eq!(differ(&usual, &one, rect(0.0, 0.0, 520.0, 420.0)), 0);
    assert_eq!(differ(&none, &alone, r), 0, "with 0 nothing is changed behind it");
    let light = |i: &Image| i.pixels().chunks(4).take(520 * 40).map(|p| p[0] as u64).sum::<u64>();
    assert!(light(&much) < light(&usual) && light(&usual) < light(&none));
}

#[test]
fn knobs_can_be_of_another_material() {
    let shot = |own: bool| {
        let mut t = harness();
        let mut on = false;
        t.settle(&mut |ui: &mut Ui| {
            if own {
                ui.customize_theme(|t| t.glass_knob = Some(Glass::solid(Color::hex(0xFF0000))));
            }
            Switch::new("Wifi").show(ui, &mut on);
        });
        (t.find("Wifi"), t.snapshot())
    };
    let ((r, white), (_, red)) = (shot(false), shot(true));
    let count = |i: &Image| {
        let w = i.width() as usize;
        (r.y as usize..r.bottom() as usize).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|(x, y)| matches!(i.pixels()[(y * w + x) * 4..][..3], [200..=255, 0..=40, 0..=40])).count()
    };
    assert!(count(&red) > 200 && count(&white) == 0);
}

/// Something to look at and to click.
fn page(ui: &mut Ui, clicks: &mut i32) {
    ui.panel(|ui| {
        ui.title("Title");
        *clicks += ui.button("Add").clicked() as i32;
        ui.switch("On", &mut true);
    });
}

#[test]
fn a_zoomed_window_looks_like_one_on_a_sharper_screen() {
    let mut clicks = 0;
    let (mut a, mut b) = (harness(), Harness::with_scale(260.0, 210.0, 2.0));
    a.ui.set_zoom(2.0);
    a.settle(&mut |ui| page(ui, &mut clicks));
    b.settle(&mut |ui| page(ui, &mut clicks));
    assert_eq!((a.ui.window_size(), a.ui.scale_factor()), (vec2(260.0, 210.0), 2.0));
    assert_eq!(a.find("Add"), b.find("Add"));
    let (x, y) = (a.snapshot(), b.snapshot());
    assert_eq!((x.width(), x.height()), (520, 420));
    assert_eq!(differ(&x, &y, rect(0.0, 0.0, 520.0, 420.0)), 0);
    a.click("Add", &mut |ui| page(ui, &mut clicks));
    assert_eq!(clicks, 1);
}

#[test]
fn zooming_keeps_the_pointer_where_it_is() {
    let (mut t, mut clicks) = (harness(), 0);
    let mut build = |ui: &mut Ui| page(ui, &mut clicks);
    t.settle(&mut build);
    let spot = t.find("Add").center();
    t.event(Event::PointerMoved(spot));
    t.step(DT, &mut build);
    t.ui.set_zoom(1.25);
    t.step(DT, &mut build);
    assert!(t.ui.pointer().unwrap().distance(spot / 1.25) < 0.01);
    for (odd, is) in [(f32::NAN, 1.0), (0.0, 0.5), (99.0, 4.0), (1.0, 1.0)] {
        t.ui.set_zoom(odd);
        assert_eq!(t.ui.zoom(), is);
        t.step(DT, &mut build);
    }
    assert!(t.ui.pointer().unwrap().distance(spot) < 0.01);
}

#[test]
fn a_speed_stays_with_what_it_was_given_to() {
    let mut t = harness();
    t.run(6.0 * DT, &mut |ui: &mut Ui| {
        assert_eq!(ui.motion_speed(), 1.0);
        ui.with_motion_speed(5.0, |ui| {
            ui.add(Node::new(Id::new("slides"), Style::row()).glide(Spring::SNAPPY), |ui| ui.label("Quick"));
            assert_eq!(ui.motion_speed(), 5.0);
        });
        assert_eq!(ui.motion_speed(), 1.0);
    });
    // Charts and wheels have springs of their own.
    let mut widths = [1.0, 6.0].map(|speed| {
        let mut t = harness();
        t.ui.set_motion_speed(speed);
        let show = |t: &mut Harness, frames: i32, v: f64| t.run(frames as f32 * DT, &mut |ui: &mut Ui| _ = BarChart::new().series(ChartSeries::new("A", [v, 10.0])).height(200.0).show(ui));
        show(&mut t, 90, 2.0);
        let (from, _) = (t.snapshot(), show(&mut t, 4, 9.0));
        let way = t.snapshot();
        show(&mut t, 120, 9.0);
        let all = rect(0.0, 0.0, 520.0, 420.0);
        differ(&way, &t.snapshot(), all) as f32 / differ(&from, &t.snapshot(), all).max(1) as f32
    });
    widths.reverse();
    assert!(widths[0] < widths[1] * 0.7, "a quick one is nearly there: {widths:?}");
}

#[test]
fn a_button_that_is_busy_gives_up_a_press() {
    let mut t = harness();
    let mut clicks = 0;
    let mut show = |t: &mut Harness, busy: bool, e: Option<Event>| {
        e.into_iter().for_each(|e| t.event(e));
        t.step(DT, &mut |ui: &mut Ui| clicks += Button::new("Save").loading(busy).show(ui).clicked() as i32);
    };
    show(&mut t, false, None);
    show(&mut t, false, None);
    let id = t.id_of("Save").unwrap();
    t.ui.focus(id);
    show(&mut t, false, Some(Event::Key { key: Key::Space, pressed: true, repeat: false }));
    show(&mut t, true, Some(Event::Key { key: Key::Space, pressed: false, repeat: false }));
    show(&mut t, true, None);
    assert_eq!(clicks, 0);
    // The word that says so is in the language of the program.
    let mut t = harness();
    t.ui.set_locale(Locale::CHINESE);
    t.settle(&mut |ui: &mut Ui| _ = Button::new("保存").loading(true).show(ui));
    assert_eq!(t.get("保存").unwrap().value.as_deref(), Some("正在加载"));
}

#[test]
fn the_rows_of_a_list_are_counted_as_they_are() {
    let options: Vec<_> = (0..6).map(|i| SelectOption::new(format!("Option {i}")).description("With more words below")).collect();
    let height = |rows: usize| {
        let mut t = Harness::new(520.0, 700.0);
        let mut at = 0;
        // In the middle, so that there is room on both sides.
        let mut ui = |ui: &mut Ui| {
            ui.space(320.0);
            Select::new(&options).hidden_label("Many").id(Id::new("many")).max_rows(rows).show(ui, &mut at);
        };
        t.settle(&mut ui);
        t.click("Many", &mut ui);
        t.settle(&mut ui);
        t.ui.rect_of(Id::new("many").with("menu").with("sheet")).unwrap().h
    };
    let (three, four, all) = (height(3), height(4), height(20));
    assert!((four - three - 48.0).abs() < 1.0, "a row with a description is higher: {three} {four}");
    assert!((all - three - 3.0 * 48.0).abs() < 1.0, "{all}");
}

#[test]
fn a_press_on_a_disabled_option_goes_nowhere() {
    let mut t = harness();
    let mut at = 0;
    let mut ui = |ui: &mut Ui| _ = Segmented::new(["One", "Two", "Three"]).disabled_options([1]).show(ui, &mut at);
    t.settle(&mut ui);
    let p = t.find("Two").center();
    t.event(Event::PointerMoved(p));
    t.event(Event::PointerButton { button: PointerButton::Primary, pressed: true });
    t.step(DT, &mut ui);
    for i in 1..8 {
        t.event(Event::PointerMoved(p + vec2(i as f32 * 2.0, 0.0)));
        t.step(DT, &mut ui);
    }
    t.event(Event::PointerButton { button: PointerButton::Primary, pressed: false });
    t.settle(&mut ui);
    drop(ui);
    assert_eq!(at, 0);
    // All of them disabled look like the whole control disabled.
    let (mut i, mut j) = (0, 0);
    let (a, b) = pictures(
        |ui| _ = Segmented::new(["One", "Two"]).disabled_options([0, 1]).show(ui, &mut i),
        |ui| _ = Segmented::new(["One", "Two"]).enabled(false).show(ui, &mut j),
    );
    assert_eq!(differ(&a, &b, rect(0.0, 0.0, 520.0, 420.0)), 0);
}

#[test]
fn words_below_a_moving_highlight_can_be_read_with_own_knobs() {
    let red = Glass::solid(Color::hex(0xFF0000));
    let mut t = harness();
    t.ui.customize_theme(move |t| t.glass_knob = Some(red));
    let mut at = 0;
    let ui = |ui: &mut Ui, at: &mut usize| _ = Segmented::new(["One", "Two"]).show(ui, at);
    t.settle(&mut |u| ui(u, &mut at));
    at = 1;
    t.run(8.0 * DT, &mut |u| ui(u, &mut at));
    let shot = t.snapshot();
    let reds = shot.pixels().chunks(4).filter(|p| p[0] > 230 && p[1] < 40 && p[2] < 40).count();
    assert_eq!(reds, 0, "the drop of a choice is no knob");
}

#[test]
fn the_buttons_of_an_alert_fit_in_a_larger_theme() {
    let row = |scale: f32, own: bool| {
        let mut t = Harness::new(700.0, 600.0);
        t.ui.customize_theme(move |t| *t = t.clone().scaled(scale));
        let mut open = true;
        let alert = || Alert::new("Close?").buttons(["Do not save", "Save all"]);
        t.settle(&mut |ui: &mut Ui| _ = if own { alert().width(320.0) } else { alert() }.show(ui, &mut open));
        (t.find("Do not save"), t.find("Save all"))
    };
    for scale in [1.0, 1.5] {
        let (a, b) = row(scale, false);
        assert_eq!(a.y, b.y, "side by side");
    }
    // A width of the program does not grow with the theme.
    let (a, b) = row(1.5, true);
    assert!(a.y != b.y && a.w > 200.0, "one below the other: {a:?} {b:?}");
}

#[test]
fn the_first_error_slides_open() {
    let mut t = harness();
    let mut at = 0usize;
    let mut top = |t: &mut Harness, error: Option<&'static str>| {
        t.step(DT, &mut |ui: &mut Ui| {
            Select::new(&["Red", "Green"]).hidden_label("Colour").error(error).show(ui, &mut at);
            ui.label("Below");
        });
        t.find("Below").y
    };
    for _ in 0..10 {
        top(&mut t, None);
    }
    let start = top(&mut t, None);
    let way: Vec<f32> = (0..60).map(|_| top(&mut t, Some("Not this one")) - start).collect();
    let end = *way.last().unwrap();
    assert!(end > 15.0 && way[1] < end * 0.5, "{way:?}");
}

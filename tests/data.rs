//! Charts, progress bars, spinners, skeletons and loading states.
use std::cell::{Cell, RefCell};
use synex_ui::{input::Event, prelude::*, testing::Harness};

const NONE: Modifiers = Modifiers::NONE;

fn week() -> [ChartSeries; 2] {
    [ChartSeries::new("Visits", [10, 20, 30, 40, 50]), ChartSeries::new("Sales", [5, 4, 3, 2, 1])]
}
const DAYS: [&str; 5] = ["Mon", "Tue", "Wed", "Thu", "Fri"];

fn value(t: &Harness, label: &str) -> String {
    t.get(label).and_then(|s| s.value).unwrap_or_default()
}

/// Every chart with the same numbers.
fn all_charts(ui: &mut Ui, v: &[f64]) {
    let v = || v.iter().copied();
    let names = |n: usize| (0..n).map(|i| format!("Name {i}"));
    LineChart::new().series(ChartSeries::new("a", v())).series(ChartSeries::new("b", v().rev())).area().points().height(120.0).show(ui);
    LineChart::new().series(ChartSeries::xy("a", v().map(|x| (x, x)))).straight().height(120.0).show(ui);
    LineChart::new().series(ChartSeries::new("a", v()).dashed()).labels(names(3)).rule(3.0, "Limit").height(120.0).show(ui);
    AreaChart::new().series(ChartSeries::new("a", v())).series(ChartSeries::new("b", v())).total("Sum").height(120.0).show(ui);
    BarChart::new().series(ChartSeries::new("a", v())).series(ChartSeries::new("b", v().rev())).values().labels(names(v().count().min(500))).height(120.0).show(ui);
    BarChart::new().name("stacked").series(ChartSeries::new("a", v())).series(ChartSeries::new("b", v())).stacked().values().height(120.0).show(ui);
    BarChart::new().name("lying").series(ChartSeries::new("a", v())).horizontal().values().labels(names(2)).height(120.0).show(ui);
    CandleChart::new(v().map(|x| ChartCandle::new(x, x + 1.0, x - 1.0, x + 0.5))).height(120.0).show(ui);
    DonutChart::new().slices(v().enumerate().map(|(i, v)| (format!("s{i}"), v))).height(120.0).show(ui);
    DonutChart::pie().slices(v().take(20).map(|v| ("same", v))).fold(5, "Other").height(120.0).show(ui);
    RadarChart::new().series(ChartSeries::new("a", v().take(200))).labels(names(4)).height(120.0).show(ui);
    Heatmap::new(v()).scale("less", "more").row_labels(["x", "", "y"]).column_labels([(0, "Jan"), (900, "Feb")]).show(ui);
    Sparkline::new(v()).area().show(ui);
    Sparkline::new(v()).name("bars").bars().show(ui);
    let first = v().next().unwrap_or(f64::NAN);
    Gauge::new(first, 0.0..=10.0).show(ui);
    Gauge::new(first, 5.0..=5.0).name("odd").zones([(f64::NAN, Color::WHITE), (3.0, Color::BLACK)]).needle().show(ui);
}

#[test]
fn odd_numbers_and_sizes_are_fine() {
    let long: Vec<f64> = (0..10_000).map(|i| (i as f64 * 0.01).sin() * 100.0).collect();
    let cases: Vec<Vec<f64>> = vec![
        vec![],
        vec![7.0],
        vec![0.0; 4],
        vec![-3.0, -8.0, -1.0],
        vec![f64::NAN; 3],
        vec![f64::NAN, 2.0, f64::NAN, 4.0, 5.0, f64::NAN],
        vec![f64::INFINITY, 1.0, f64::NEG_INFINITY],
        vec![f64::MAX, f64::MIN, 0.0],
        vec![1.0e-300, 2.0e-300],
        vec![1.0e15, 1.0e15 + 1.0],
        long,
    ];
    for width in [0.0, 1.0, 40.0, 240.0, 700.0] {
        let case = Cell::new(0);
        let mut ui = |ui: &mut Ui| {
            Container::new(Style::column().width(width).gap(4.0)).show(ui, |ui| all_charts(ui, &cases[case.get()]));
        };
        let mut t = Harness::new(720.0, 2400.0);
        // One after the other in the same window: the data also changes under way.
        for i in 0..cases.len() {
            case.set(i);
            t.move_to(vec2(width * 0.5, 60.0 + 190.0 * i as f32));
            for _ in 0..4 {
                t.step(1.0 / 20.0, &mut ui);
                t.draw();
            }
            t.settle(&mut ui);
            t.draw();
            assert!(!t.animating, "case {i} at {width} px does not come to rest");
        }
    }
}

#[test]
fn names_that_repeat_and_empty_names_are_fine() {
    let mut t = Harness::new(400.0, 400.0);
    let mut ui = |ui: &mut Ui| {
        LineChart::new().series(ChartSeries::new("", [1, 2])).series(ChartSeries::new("", [2, 1])).series(ChartSeries::new("x", [3, 3])).series(ChartSeries::new("x", [4, 4])).labels(["", ""]).show(ui);
        BarChart::new().labels(["same", "same", "same"]).series(ChartSeries::new("a very long name that does not fit anywhere at all, not even in two lines", [1, 2, 3])).horizontal().show(ui);
    };
    t.settle(&mut ui);
    t.draw();
    assert!(!t.animating);
}

#[test]
fn pointing_reads_all_series_and_leaving_goes_back() {
    let mut t = Harness::new(560.0, 320.0);
    let hit = RefCell::new((None, None));
    let mut ui = |ui: &mut Ui| {
        let r = LineChart::new().name("Week").labels(DAYS).all_series(week()).show(ui);
        *hit.borrow_mut() = (r.hovered, r.clicked);
    };
    t.settle(&mut ui);
    assert_eq!(hit.borrow().0, None);
    let r = t.find("Week");
    t.move_to(r.at(0.54, 0.05));
    t.settle(&mut ui);
    // Close to the upper line, in the middle of the week.
    assert_eq!(hit.borrow().0, Some(ChartHit { series: 0, index: 2 }));
    let said = value(&t, "Week");
    assert!(said.contains("Wed") && said.contains("30") && said.contains('3'), "{said}");
    assert!(!t.animating, "a tooltip that stands still needs no frames");
    t.move_to(r.at(0.54, 0.92));
    t.settle(&mut ui);
    assert_eq!(hit.borrow().0, Some(ChartHit { series: 1, index: 2 }));
    t.press();
    t.step(1.0 / 60.0, &mut ui);
    t.release();
    t.step(1.0 / 60.0, &mut ui);
    assert_eq!(hit.borrow().1, Some(ChartHit { series: 1, index: 2 }));
    t.event(Event::PointerLeft);
    t.settle(&mut ui);
    assert_eq!(hit.borrow().0, None);
    assert!(!t.animating);
}

#[test]
fn arrow_keys_walk_through_a_chart() {
    let mut t = Harness::new(560.0, 320.0);
    let mut ui = |ui: &mut Ui| {
        BarChart::new().name("Week").labels(DAYS).series(ChartSeries::new("Visits", [10, 20, 30, 40, 50])).legend(ChartLegend::Hidden).show(ui);
        ui.button("After");
    };
    t.settle(&mut ui);
    t.key(NONE, Key::Tab, &mut ui);
    t.key(NONE, Key::Home, &mut ui);
    assert!(value(&t, "Week").contains("Mon"), "{}", value(&t, "Week"));
    t.key(NONE, Key::Right, &mut ui);
    t.key(NONE, Key::Right, &mut ui);
    assert!(value(&t, "Week").contains("Wed"), "{}", value(&t, "Week"));
    t.key(NONE, Key::Left, &mut ui);
    assert!(value(&t, "Week").contains("Tue"));
    t.key(NONE, Key::End, &mut ui);
    t.key(NONE, Key::Right, &mut ui);
    assert!(value(&t, "Week").contains("Fri"), "stays at the end");
    t.key(NONE, Key::Escape, &mut ui);
    t.settle(&mut ui);
    assert!(!value(&t, "Week").contains("Fri"), "{}", value(&t, "Week"));
}

#[test]
fn every_chart_can_be_read_with_the_keyboard() {
    let mut t = Harness::new(400.0, 1500.0);
    let mut ui = |ui: &mut Ui| {
        let one = || ChartSeries::new("One", [11, 22, 33]);
        AreaChart::new().series(one()).labels(["a", "b", "c"]).show(ui);
        CandleChart::new([ChartCandle::new(1.0, 4.0, 0.5, 2.0), ChartCandle::new(2.0, 3.0, 1.0, 1.5)]).labels(["a", "b"]).show(ui);
        DonutChart::new().slices([("x", 11.0), ("y", 22.0)]).show(ui);
        RadarChart::new().series(one()).labels(["a", "b", "c"]).show(ui);
        Heatmap::new([1.0, 2.0, 33.0]).cell_name(|i| format!("Day {i}")).show(ui);
    };
    t.settle(&mut ui);
    for (name, wanted) in [("Area chart", "33"), ("Price chart", "b: Open 2"), ("Donut chart", "22"), ("Radar chart", "33"), ("Heatmap", "Day 2")] {
        let before = value(&t, name);
        let found = (0..30).any(|_| {
            t.key(NONE, Key::Tab, &mut ui);
            t.key(NONE, Key::End, &mut ui);
            value(&t, name).contains(wanted) && value(&t, name) != before
        });
        assert!(found, "{name}: {before:?} -> {:?}", value(&t, name));
    }
}

#[test]
fn the_legend_hides_and_isolates_series() {
    let mut t = Harness::new(560.0, 320.0);
    let turned = Cell::new(false);
    let mut ui = |ui: &mut Ui| {
        let mut s = week().to_vec();
        if turned.get() {
            s.reverse();
        }
        LineChart::new().name("Week").labels(DAYS).all_series(s).show(ui);
    };
    let on = |t: &Harness, n: &str| t.get(n).and_then(|s| s.toggled);
    t.settle(&mut ui);
    assert_eq!((on(&t, "Visits"), on(&t, "Sales")), (Some(true), Some(true)));
    t.click("Visits", &mut ui);
    assert_eq!((on(&t, "Visits"), on(&t, "Sales")), (Some(false), Some(true)));
    // It belongs to the name, not to the position.
    turned.set(true);
    t.settle(&mut ui);
    assert_eq!((on(&t, "Visits"), on(&t, "Sales")), (Some(false), Some(true)));
    let r = t.find("Week");
    t.move_to(r.at(0.54, 0.5));
    t.settle(&mut ui);
    assert!(!value(&t, "Week").contains("30"), "{}", value(&t, "Week"));
    t.run(1.0, &mut ui);
    t.click("Visits", &mut ui);
    assert_eq!(on(&t, "Visits"), Some(true));

    // A double click shows one series alone, another one all of them.
    let double = |t: &mut Harness, ui: &mut dyn FnMut(&mut Ui)| {
        t.run(1.0, ui);
        t.move_to(t.find("Sales").center());
        t.step(1.0 / 60.0, ui);
        for _ in 0..2 {
            t.press();
            t.step(1.0 / 60.0, ui);
            t.release();
            t.step(1.0 / 60.0, ui);
        }
        t.settle(ui);
    };
    double(&mut t, &mut ui);
    assert_eq!((on(&t, "Visits"), on(&t, "Sales")), (Some(false), Some(true)));
    double(&mut t, &mut ui);
    assert_eq!((on(&t, "Visits"), on(&t, "Sales")), (Some(true), Some(true)));
}

#[test]
fn legends_work_with_the_keyboard() {
    let mut t = Harness::new(560.0, 320.0);
    let mut ui = |ui: &mut Ui| {
        BarChart::new().labels(DAYS).all_series(week()).show(ui);
    };
    t.settle(&mut ui);
    t.key(NONE, Key::Tab, &mut ui);
    t.key(NONE, Key::Space, &mut ui);
    t.settle(&mut ui);
    assert_eq!(t.get("Visits").and_then(|s| s.toggled), Some(false));
}

#[test]
fn bars_report_what_is_under_the_pointer() {
    for (stacked, sideways) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut t = Harness::new(560.0, 340.0);
        let hit = Cell::new(None);
        let mut ui = |ui: &mut Ui| {
            let mut c = BarChart::new().name("Bars").labels(["a", "b"]).series(ChartSeries::new("low", [10, 10])).series(ChartSeries::new("high", [10, 10])).max(20.0);
            if stacked {
                c = c.stacked();
            }
            if sideways {
                c = c.horizontal();
            }
            hit.set(c.show(ui).hovered);
        };
        t.settle(&mut ui);
        let r = t.find("Bars");
        // The second series of the second category lies on top, or further along.
        let at = match (stacked, sideways) {
            (true, false) => r.at(0.77, 0.25),
            (true, true) => r.at(0.8, 0.70),
            (false, false) => r.at(0.79, 0.7),
            (false, true) => r.at(0.2, 0.76),
        };
        t.move_to(at);
        t.settle(&mut ui);
        assert_eq!(hit.get(), Some(ChartHit { series: 1, index: 1 }), "stacked {stacked} sideways {sideways}");
    }
}

#[test]
fn small_slices_are_summed_up() {
    let mut t = Harness::new(420.0, 260.0);
    let hit = Cell::new(None);
    let mut ui = |ui: &mut Ui| {
        let r = DonutChart::new().name("Disk").slices([("tiny", 1.0), ("big", 50.0), ("small", 2.0), ("large", 40.0), ("bad", -4.0)]).fold(3, "Other").center("Used").show(ui);
        hit.set(r.hovered);
    };
    t.settle(&mut ui);
    assert!(t.get("tiny").is_none() && t.get("Other").is_some());
    let said: Vec<_> = ["big", "large", "Other"].map(|n| value(&t, n)).to_vec();
    assert_eq!(said, ["54%", "43%", "3%"]);
    // Positions are those of the list that was passed in.
    t.move_to(t.find("Disk").center() + vec2(80.0, 0.0));
    t.settle(&mut ui);
    assert_eq!(hit.get(), Some(ChartHit { series: 1, index: 0 }));
}

#[test]
fn a_narrow_heatmap_shows_the_latest_columns() {
    let mut t = Harness::new(200.0, 300.0);
    let hit = Cell::new(None);
    let mut ui = |ui: &mut Ui| hit.set(Heatmap::new((0..365).map(f64::from)).name("Year").show(ui).hovered);
    t.settle(&mut ui);
    let r = t.find("Year");
    assert!(r.right() <= 200.0);
    t.move_to(vec2(r.x + 2.0, r.y + 2.0));
    t.settle(&mut ui);
    let first = hit.get().expect("a cell").index;
    assert!(first > 150 && first % 7 == 0, "{first}");
}

#[test]
fn charts_come_to_rest_and_skip_what_is_out_of_sight() {
    let mut t = Harness::new(300.0, 300.0);
    let mut ui = |ui: &mut Ui| {
        ui.scroll(|ui| {
            LineChart::new().all_series(week()).show(ui);
            ui.space(2000.0);
            ProgressBar::indeterminate().show(ui);
            ProgressRing::indeterminate().show(ui);
            for look in [SpinnerStyle::Arc, SpinnerStyle::Dots, SpinnerStyle::Bars] {
                Spinner::new().look(look).show(ui);
            }
            Skeleton::card().show(ui);
            LiquidGauge::new(0.5).flowing().show(ui);
        });
    };
    t.settle(&mut ui);
    assert!(!t.animating, "nothing that moves can be seen");
}

#[test]
fn progress_says_how_far_it_is() {
    let mut t = Harness::new(400.0, 500.0);
    let v = Cell::new(0.25);
    let mut ui = |ui: &mut Ui| {
        ProgressBar::new(v.get()).label("Copy").percent().show(ui);
        ProgressBar::new(v.get()).label("Text").value_text("1 of 4").show(ui);
        ProgressRing::new(v.get()).label("Ring").check_when_done().show(ui);
        LiquidGauge::new(v.get()).label("Level").show(ui);
        ui.progress(0.5);
    };
    t.settle(&mut ui);
    assert!(!t.animating);
    for (set, said) in [(0.25, "25%"), (0.999, "99%"), (1.0, "100%"), (7.0, "100%"), (-1.0, "0%"), (f32::NAN, "0%"), (f32::INFINITY, "0%")] {
        v.set(set);
        t.run(0.1, &mut ui);
        t.draw();
        for name in ["Copy", "Ring", "Level"] {
            assert_eq!(value(&t, name), said, "{name} at {set}");
        }
        assert_eq!(value(&t, "Text"), "1 of 4");
        t.settle(&mut ui);
        assert!(!t.animating, "at rest with {set}");
    }
}

#[test]
fn progress_of_unknown_length_can_become_known() {
    let mut t = Harness::new(300.0, 200.0);
    let v = Cell::new(None);
    let mut ui = |ui: &mut Ui| {
        match v.get() {
            Some(v) => ProgressBar::new(v).label("Load"),
            None => ProgressBar::indeterminate().label("Load"),
        }
        .show(ui);
    };
    t.run(0.5, &mut ui);
    assert!(t.animating && t.get("Load").is_some_and(|s| s.value.is_none()));
    v.set(Some(0.4));
    t.settle(&mut ui);
    assert!(!t.animating);
    assert_eq!(value(&t, "Load"), "40%");
}

#[test]
fn reduced_motion_stands_still() {
    let mut t = Harness::new(400.0, 900.0);
    t.ui.set_reduced_motion(true);
    let mut ui = |ui: &mut Ui| {
        ui.spinner();
        Spinner::new().look(SpinnerStyle::Dots).show(ui);
        ProgressBar::indeterminate().show(ui);
        ui.skeleton(3);
        LiquidGauge::new(0.4).flowing().show(ui);
        LineChart::new().all_series(week()).show(ui);
        DonutChart::new().slice("a", 1).show(ui);
    };
    t.run(0.1, &mut ui);
    t.draw();
    assert!(!t.animating);
}

#[test]
fn odd_sizes_of_progress_widgets_are_fine() {
    for s in [f32::NAN, f32::INFINITY, -5.0, 0.0, 1.0, 9.0, 400.0] {
        let width = Cell::new(300.0);
        let mut t = Harness::new(420.0, 900.0);
        for w in [300.0, 6.0, 0.0] {
            width.set(w);
            let mut ui = |ui: &mut Ui| {
                Container::new(Style::column().width(width.get())).show(ui, |ui| {
                    ProgressBar::new(0.4).thickness(s).label("a very long label in a narrow place").percent().show(ui);
                    ProgressBar::indeterminate().thickness(s).show(ui);
                    let size = s.min(400.0);
                    ProgressRing::new(0.4).size(size).thickness(s).show(ui);
                    LiquidGauge::new(0.4).size(size).show(ui);
                    Spinner::new().look(SpinnerStyle::Dots).size(size).show(ui);
                    Skeleton::circle(size).show(ui);
                    Skeleton::block(size).radius(s).show(ui);
                    Skeleton::text(0).show(ui);
                    Skeleton::text(100_000).show(ui);
                });
            };
            t.run(0.2, &mut ui);
            t.draw();
        }
    }
}

#[test]
fn a_loading_overlay_blocks_its_content() {
    let mut t = Harness::new(400.0, 300.0);
    let (busy, hits, kept) = (Cell::new(false), Cell::new(0), Cell::new(0));
    let mut ui = |ui: &mut Ui| {
        LoadingOverlay::new(busy.get()).label("Syncing").show(ui, |ui| {
            ui.panel(|ui| {
                if ui.button("Go").clicked() {
                    hits.set(hits.get() + 1);
                }
                // State inside must survive the overlay coming and going.
                let id = ui.make_id("count");
                kept.set(ui.with_state(id, |n: &mut i32| {
                    *n += 1;
                    *n
                }));
            });
        });
    };
    t.settle(&mut ui);
    t.click("Go", &mut ui);
    assert_eq!(hits.get(), 1);
    assert!(t.get("Syncing").is_none());
    let at = t.find("Go").center();
    let before = kept.get();
    busy.set(true);
    t.run(0.5, &mut ui);
    assert!(t.get("Syncing").is_some());
    t.move_to(at);
    t.step(1.0 / 60.0, &mut ui);
    t.press();
    t.step(1.0 / 60.0, &mut ui);
    t.release();
    t.step(1.0 / 60.0, &mut ui);
    t.key(NONE, Key::Tab, &mut ui);
    t.key(NONE, Key::Enter, &mut ui);
    assert_eq!(hits.get(), 1, "neither the pointer nor the keyboard gets through");
    t.draw();
    busy.set(false);
    t.settle(&mut ui);
    assert!(!t.animating && t.get("Syncing").is_none(), "gone after the animation");
    assert!(kept.get() > before);
    t.click("Go", &mut ui);
    assert_eq!(hits.get(), 2);
}

#[test]
fn data_that_slides_and_changes_settles_again() {
    let mut t = Harness::new(500.0, 700.0);
    let step = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        let s = step.get();
        let v: Vec<f64> = (s..s + 20 + s % 3).map(|i| (i as f64).sin() * (1.0 + s as f64)).collect();
        let l: Vec<String> = (s..s + v.len()).map(|i| i.to_string()).collect();
        LineChart::new().series(ChartSeries::new("a", v.clone())).labels(l.clone()).show(ui);
        let mut b = BarChart::new().series(ChartSeries::new("a", v)).labels(l);
        if s.is_multiple_of(2) {
            b = b.stacked();
        }
        if s.is_multiple_of(3) {
            b = b.horizontal();
        }
        b.show(ui);
    };
    for i in 0..8 {
        step.set(i);
        // Interrupted in the middle of the motion every time.
        t.run(0.12, &mut ui);
        t.draw();
    }
    t.settle(&mut ui);
    assert!(!t.animating);
}

#[test]
fn two_charts_of_a_kind_do_not_share_state() {
    let mut t = Harness::new(500.0, 700.0);
    let mut ui = |ui: &mut Ui| {
        for i in 0..2 {
            LineChart::new().name(format!("Chart {i}")).labels(DAYS).all_series(week()).show(ui);
        }
    };
    t.settle(&mut ui);
    t.click("Visits", &mut ui);
    let on: Vec<_> = t.semantics().iter().filter(|s| s.label == "Visits").map(|s| s.toggled).collect();
    assert_eq!(on.iter().filter(|o| **o == Some(true)).count(), 1, "{on:?}");
}

#[test]
fn numbers_are_written_for_people() {
    assert_eq!(chart_number(1234567.0), "1,234,567");
    assert_eq!(chart_number_compact(12_000.0), "12K");
    assert_eq!(chart_number(f64::NAN), "–");
}

#[test]
fn a_loading_overlay_covers_deep_glass() {
    let mut t = Harness::new(520.0, 330.0);
    t.ui.set_reduced_motion(true);
    let word = Cell::new("Week");
    let mut pick = 1usize;
    let mut ui = |ui: &mut Ui| {
        column().padding(24.0).size(520.0, 330.0).show(ui, |ui| {
            LoadingOverlay::new(true).show(ui, |ui| {
                Panel::new().show(ui, |ui| {
                    Panel::card().show(ui, |ui| {
                        Panel::card().show(ui, |ui| Segmented::new(["Day", word.get(), "Month"]).show(ui, &mut pick));
                    });
                });
            });
        });
    };
    t.run(1.0, &mut ui);
    let before = t.snapshot();
    word.set("Wxxk");
    t.run(1.0, &mut ui);
    let most = before.pixels().iter().zip(t.snapshot().pixels()).map(|(a, b)| a.abs_diff(*b)).max();
    assert!(most < Some(60), "a word is as sharp through the frosted glass as without it: {most:?}");
}

#[test]
fn a_tooltip_leaves_what_it_describes_in_sight() {
    let mut t = Harness::new(700.0, 360.0);
    let pie = Cell::new(false);
    let mut ui = |ui: &mut Ui| {
        // There is free room to the right of the chart.
        column().padding(24.0).size(420.0, 360.0).align(Align::Stretch).show(ui, |ui| {
            if pie.get() {
                DonutChart::pie().slices([("Photos", 30.0), ("Apps", 45.0), ("Other", 25.0)]).legend(ChartLegend::Hidden).name("chart").height(300.0).show(ui);
            } else {
                let radar = RadarChart::new().labels(["Speed", "Battery", "Screen", "Camera", "Weight", "Price"]).legend(ChartLegend::Hidden).name("chart").height(300.0);
                radar.series(ChartSeries::new("A", [90, 40, 50, 80, 85, 95])).series(ChartSeries::new("B", [70, 60, 80, 95, 55, 65])).show(ui);
            }
        });
    };
    for on in [false, true] {
        pie.set(on);
        t.run(2.0, &mut ui);
        let r = t.find("chart");
        for i in 0..6 {
            let turn = std::f32::consts::TAU * (i as f32 / 6.0 - 0.25) + if on { 0.2 } else { 0.0 };
            // On the slice, or on the name of the axis.
            let at = r.center() + Vec2::from_angle(turn) * if on { r.h * 0.33 } else { r.h * 0.5 - 15.0 };
            t.move_to(at);
            t.run(1.0, &mut ui);
            let tip = t.semantics().into_iter().find(|s| s.role == Role::Tooltip).map(|s| t.find(&s.label)).expect("a tooltip");
            // The name of an axis stands outside of the wheel, about 40 pixels wide.
            let name = at + vec2(if on || i % 3 == 0 { 0.0 } else if i < 3 { 18.0 } else { -18.0 }, 0.0);
            assert!(!tip.contains(name), "pie {on}, place {i}: {tip:?} covers {name:?}");
            assert!(!tip.contains(r.center()), "pie {on}, place {i}: {tip:?} covers the middle");
        }
        t.event(Event::PointerLeft);
        t.run(1.0, &mut ui);
    }
}

#[test]
fn a_legend_beside_a_ring_has_room_for_its_names() {
    let mut t = Harness::new(400.0, 300.0);
    let (place, need) = (Cell::new(ChartLegend::Auto), Cell::new(0.0));
    let mut ui = |ui: &mut Ui| {
        column().padding(10.0).size(322.0, 280.0).align(Align::Stretch).show(ui, |ui| {
            DonutChart::pie().slices([("Photos", 30.0), ("Documents", 45.0), ("Other", 25.0)]).legend(place.get()).height(240.0).show(ui);
        });
        let font = TextStyle { size: 12.5, ..ui.theme().caption.clone() };
        need.set(ui.layout_text(&TextSpec::new("Documents", font.clone()), None).size.x + ui.layout_text(&TextSpec::new("45%", font), None).size.x);
    };
    for l in [ChartLegend::Auto, ChartLegend::Right] {
        place.set(l);
        t.run(0.5, &mut ui);
        // Padding, mark and gaps take 49 pixels.
        let w = t.find("Documents").w;
        assert!(w >= need.get() + 48.0, "{l:?}: {w} pixels for {}", need.get());
    }
}

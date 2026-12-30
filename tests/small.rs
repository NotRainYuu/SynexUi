//! Small things: names of rules in charts, sums behind bars, margins of toasts, steppers.
use std::cell::Cell;
use synex_ui::{prelude::*, testing::Harness};

/// No theme has this colour. What a chart writes in the colour of the text can be found by it.
const MARK: Color = Color::rgb(1.0, 0.0, 1.0);

fn marked(w: f32, h: f32) -> Harness {
    let mut t = Harness::new(w, h);
    t.background(Background::color(Color::WHITE));
    t.ui.set_scheme(Scheme::Light);
    t.ui.customize_theme(|t| t.text = MARK);
    t
}

/// The pixels in the colour of the text, as (x, y).
fn marks(t: &mut Harness) -> Vec<(u32, u32)> {
    let img = t.snapshot();
    let strong = |p: &[u8]| p[0] > 180 && p[1] < 140 && p[2] > 180;
    img.pixels().chunks(4).enumerate().filter(|(_, p)| strong(p)).map(|(i, _)| (i as u32 % img.width(), i as u32 / img.width())).collect()
}

/// Where a list of numbers has no gaps: first and last of each piece.
fn pieces(numbers: impl Iterator<Item = u32>) -> Vec<(u32, u32)> {
    let mut all: Vec<u32> = numbers.collect();
    all.sort();
    all.dedup();
    let mut out: Vec<(u32, u32)> = Vec::new();
    for n in all {
        match out.last_mut() {
            Some(p) if p.1 + 1 == n => p.1 = n,
            _ => out.push((n, n)),
        }
    }
    out
}

const DAYS: [&str; 5] = ["Mon", "Tue", "Wed", "Thu", "Fri"];
const KINDS: [&str; 5] = ["line", "area", "bars", "candles", "lying bars"];

fn visits() -> ChartSeries {
    ChartSeries::new("Visits", [40, 59, 70, 66, 50])
}

fn chart_with_rules(ui: &mut Ui, kind: &str, id: Id, rules: &[(f64, &str)]) {
    macro_rules! put {
        ($c:expr) => {{ rules.iter().fold($c, |c, r| c.rule(r.0, r.1)).id(id).height(180.0).show(ui); }};
    }
    match kind {
        "line" => put!(LineChart::new().labels(DAYS).series(visits())),
        "area" => put!(AreaChart::new().labels(DAYS).series(visits())),
        "bars" => put!(BarChart::new().labels(DAYS).series(visits())),
        "candles" => put!(CandleChart::new([40.0, 59.0, 70.0, 66.0, 50.0].map(|v| ChartCandle::new(v, v + 5.0, v - 9.0, v - 4.0))).labels(DAYS)),
        _ => put!(BarChart::new().labels(DAYS).series(visits()).horizontal()),
    }
}

/// Every kind of chart with these sets of rules. For each it tells the names that can be seen:
/// where they begin and end, below each other or, above lying bars, beside each other. None may
/// be outside of its chart.
fn names(width: f32, sets: &[&[(f64, &str)]], check: impl Fn(&str, &[(f64, &str)], &[(u32, u32)])) {
    let (w, h) = (width + 20.0, 200.0);
    let mut t = marked(w * sets.len() as f32, h * KINDS.len() as f32);
    let id = |k: usize, i: usize| Id::new((k, i));
    let mut ui = |ui: &mut Ui| {
        for (k, kind) in KINDS.iter().enumerate() {
            for (i, rules) in sets.iter().enumerate() {
                let place = Style::column().width(width).absolute(Some(10.0 + w * i as f32), Some(10.0 + h * k as f32), None, None);
                Container::new(place).show(ui, |ui| chart_with_rules(ui, kind, id(k, i), rules));
            }
        }
    };
    t.settle(&mut ui);
    let found = marks(&mut t);
    for (k, kind) in KINDS.iter().enumerate() {
        for (i, rules) in sets.iter().enumerate() {
            let r = t.ui.rect_of(id(k, i)).expect("the chart");
            let near: Vec<_> = found.iter().filter(|p| p.0 / w as u32 == i as u32 && p.1 / h as u32 == k as u32).collect();
            let outside = near.iter().find(|p| !r.expand(0.5).contains(vec2(p.0 as f32 + 0.5, p.1 as f32 + 0.5)));
            assert!(outside.is_none(), "{kind}, {width} px, {rules:?}: {outside:?} is outside of {r:?}");
            let found = pieces(near.iter().map(|p| if *kind == "lying bars" { p.0 } else { p.1 }));
            let whole = found.iter().all(|p| *kind == "lying bars" || (15..=19).contains(&(p.1 - p.0)));
            assert!(whole, "{kind}, {width} px, {rules:?}: {found:?}");
            check(kind, rules, &found);
        }
    }
}

#[test]
fn names_of_rules_never_cover_each_other() {
    let sets: [&[(f64, &str)]; 7] = [
        &[(50.0, "Target"), (53.0, "Average")],
        &[(53.0, "Average"), (50.0, "Target"), (56.0, "Limit")],
        &[(50.0, "Target"), (50.0, "Average"), (50.0, "Limit")],
        &[(80.0, "Highest"), (79.0, "Limit"), (20.0, "Lowest")],
        &[(0.0, "Nothing"), (1.0, "One"), (3.0, "Three")],
        &[(50.0, "What was planned for this year"), (52.0, "Average of all the years before"), (54.0, "Ø")],
        &[(30.0, "A"), (45.0, "B"), (47.0, "C"), (49.0, "D"), (66.0, "E")],
    ];
    for width in [120.0, 260.0, 520.0] {
        names(width, &sets, |kind, rules, found| assert_eq!(found.len(), rules.len(), "{kind}, {width} px, {rules:?}: {found:?}"));
    }
}

#[test]
fn more_names_of_rules_than_fit_are_left_out() {
    let many: Vec<(f64, String)> = (0..30).map(|i| (20.0 + i as f64, format!("Rule {i}"))).collect();
    let many: Vec<(f64, &str)> = many.iter().map(|(v, s)| (*v, s.as_str())).collect();
    for width in [1.0, 20.0, 40.0, 90.0, 300.0] {
        names(width, &[&many], |kind, _, found| assert!(found.len() < 20 && (width < 300.0 || found.len() > 6), "{kind}, {width} px: {found:?}"));
    }
}

/// Whether two pictures show the same. With many tests at once the graphics card sometimes
/// draws the very end of a line a little differently.
fn same(a: &Image, b: &Image) -> bool {
    a.pixels().chunks(4).zip(b.pixels().chunks(4)).filter(|(a, b)| a != b).count() < 10
}

#[test]
fn a_rule_outside_of_the_axis_takes_no_room() {
    for sideways in [false, true] {
        let mut t = marked(420.0, 260.0);
        let (max, rule) = (Cell::new(80.0), Cell::new(false));
        let mut ui = |ui: &mut Ui| {
            let rules: &[f64] = if rule.get() { &[200.0, -5.0] } else { &[] };
            if sideways {
                let c = BarChart::new().horizontal().labels(DAYS).series(visits()).min(0.0).max(max.get());
                rules.iter().fold(c, |c, r| c.rule(*r, "A limit far away")).show(ui);
            } else {
                let c = LineChart::new().labels(DAYS).series(visits()).min(0.0).max(max.get());
                rules.iter().fold(c, |c, r| c.rule(*r, "A limit far away")).show(ui);
            }
        };
        t.settle(&mut ui);
        let without = t.snapshot();
        rule.set(true);
        t.settle(&mut ui);
        assert!(same(&t.snapshot(), &without), "sideways {sideways}");
        // It gets its name once the axis reaches it, and loses it again.
        max.set(250.0);
        t.settle(&mut ui);
        assert!(marks(&mut t).len() > 200);
        max.set(80.0);
        t.settle(&mut ui);
        assert!(same(&t.snapshot(), &without), "sideways {sideways}");
    }
}

#[test]
fn values_behind_lying_bars_stay_inside_of_the_chart() {
    let money = |v: f64| format!("CHF {}", chart_number(v));
    let cases: [(&str, bool, [[f64; 3]; 2]); 4] = [
        ("sums", true, [[400e3, 500e3, 600e3], [700e3, 700e3, 650e3]]),
        ("sums of small and large", true, [[5.0, 9.0, 1.0], [4.0, 9999.0, 2.0]]),
        ("single values", false, [[400e3, 500e3, 600e3], [700e3, 700e3, 650e3]]),
        ("the longest is not the highest", false, [[199.25, 200.0, 100.0], [30.0, 188.75, 7.0]]),
    ];
    for (what, stacked, [a, b]) in cases {
        for sign in [false, true] {
            let mut t = marked(460.0, 260.0);
            let mut ui = |ui: &mut Ui| {
                Container::new(Style::column().width(360.0)).show(ui, |ui| {
                    let c = BarChart::new().horizontal().values().labels(["Mon", "Tue", "Wed"]).series(ChartSeries::new("A", a)).series(ChartSeries::new("B", b)).name("Chart");
                    let c = if stacked { c.stacked() } else { c };
                    if sign { c.format(money).show(ui) } else { c.show(ui) };
                });
            };
            t.settle(&mut ui);
            let end = t.find("Chart").right();
            let last = marks(&mut t).iter().map(|p| p.0 + 1).max().expect("values");
            assert!(last as f32 <= end + 0.5, "{what}, {sign}: the text ends at {last}, the chart at {end}");
        }
    }
}

/// The numbers at bars below zero stand between the bars and the labels, in both directions.
#[test]
fn values_below_zero_keep_clear_of_the_labels() {
    const NAME: Color = Color::rgb(0.0, 0.8, 0.0);
    for lying in [true, false] {
        let mut t = marked(420.0, 300.0);
        t.ui.customize_theme(|t| (t.text, t.text_secondary) = (MARK, NAME));
        let id = Id::new("chart");
        let mut ui = |ui: &mut Ui| {
            let c = BarChart::new().labels(["Monday", "Tuesday", "Wednesday"]).series(ChartSeries::new("Change", [-40, 40, -39])).values().id(id).height(260.0);
            if lying { c.horizontal() } else { c }.show(ui);
        };
        t.settle(&mut ui);
        let chart = t.ui.rect_of(id).unwrap();
        let numbers = marks(&mut t);
        let img = t.snapshot();
        let green = |p: &[u8]| p[1] > 150 && p[0] < 110 && p[2] < 110;
        let names: Vec<(u32, u32)> = img.pixels().chunks(4).enumerate().filter(|(_, p)| green(p)).map(|(i, _)| (i as u32 % img.width(), i as u32 / img.width())).collect();
        assert!(!names.is_empty() && !numbers.is_empty());
        if lying {
            // The labels of the days are in the first column; the scale is below the plot.
            let scale = names.iter().map(|p| p.1).max().unwrap() - 12;
            let end = names.iter().filter(|p| p.1 < scale).map(|p| p.0).max().unwrap();
            let first = numbers.iter().map(|p| p.0).min().unwrap();
            assert!(end + 2 < first, "names end at {end}, numbers begin at {first}");
        } else {
            // The labels are below the plot, the scale is to the left of it.
            let first = names.iter().filter(|p| p.0 as f32 > chart.x + 40.0).map(|p| p.1).min().unwrap();
            let last = numbers.iter().map(|p| p.1).max().unwrap();
            assert!(last + 1 < first, "numbers end at {last}, names begin at {first}");
            assert!((names.iter().map(|p| p.1).max().unwrap() as f32) < chart.bottom());
        }
    }
}

#[test]
fn a_rule_glides_to_its_new_value() {
    let goal = Cell::new(20.0);
    let mut ui = |ui: &mut Ui| _ = LineChart::new().labels(DAYS).series(visits()).rule(goal.get(), "Goal").id(Id::new("chart")).height(180.0).show(ui);
    let mut t = marked(400.0, 200.0);
    t.settle(&mut ui);
    let at = |t: &mut Harness| {
        let m = marks(t);
        m.iter().map(|p| p.1 as f32).sum::<f32>() / m.len() as f32
    };
    let before = at(&mut t);
    goal.set(60.0);
    let mut way = Vec::new();
    for _ in 0..4 {
        t.step(1.0 / 60.0, &mut ui);
        way.push(at(&mut t));
    }
    t.settle(&mut ui);
    let after = at(&mut t);
    assert!(after < before - 40.0 && !t.animating, "{before} {after}");
    assert!((way[0] - before).abs() < 12.0 && way.windows(2).all(|w| w[1] <= w[0] + 0.5), "{before} {way:?} {after}");
}

#[test]
fn toasts_keep_their_distance_from_the_sides() {
    use ToastPosition::*;
    let mut t = Harness::new(800.0, 600.0);
    let id = Id::new("saved");
    t.ui.show_toast(Toast::new("Saved").id(id).persistent());
    let mut place = |win: f32, position, left: f32, right: f32| {
        t.resize(win, 600.0);
        t.settle(&mut |ui| ui.set_toast_options(ToastOptions { position, margin: Edges::new(left, 20.0, right, 20.0), ..Default::default() }));
        let r = t.ui.rect_of(id).expect("the toast");
        (r.x, r.w)
    };
    // In the middle of the window, unless a margin is in the way.
    assert_eq!(place(800.0, BottomCenter, 20.0, 20.0), (222.0, 356.0));
    assert_eq!(place(800.0, BottomCenter, 260.0, 20.0), (260.0, 356.0));
    assert_eq!(place(800.0, TopCenter, 20.0, 260.0), (184.0, 356.0));
    // Wide margins stay what they are while there is room.
    assert_eq!(place(800.0, TopLeft, 300.0, 20.0), (300.0, 356.0));
    assert_eq!(place(800.0, BottomRight, 20.0, 420.0), (24.0, 356.0));
    // With less room the toast gets narrower first, and only then the margins do.
    assert_eq!(place(560.0, BottomCenter, 260.0, 20.0), (260.0, 280.0));
    for position in [TopLeft, TopCenter, BottomRight] {
        for win in [120.0, 200.0, 300.0, 420.0] {
            let (x, w) = place(win, position, 260.0, 20.0);
            assert!(x >= 0.0 && x + w <= win && w >= win.min(280.0) * 0.8, "{position:?} at {win} px: {x} {w}");
        }
    }
    // Nothing jumps while the window gets smaller.
    let mut last = place(900.0, BottomLeft, 260.0, 60.0);
    for win in (200..900).rev().step_by(7) {
        let now = place(win as f32, BottomLeft, 260.0, 60.0);
        assert!((now.0 - last.0).abs() <= 7.01 && (now.1 - last.1).abs() <= 7.01, "{win} px: {last:?} {now:?}");
        last = now;
    }
}

#[test]
fn a_toast_with_a_long_description_comes_to_rest() {
    let mut t = Harness::new(800.0, 600.0);
    let id = Id::new("saved");
    let mut ui = |_: &mut Ui| {};
    t.settle(&mut ui);
    for lines in ["One", "One\nTwo", "One\nTwo\nThree"] {
        for width in [280.0, 356.0] {
            t.ui.set_toast_options(ToastOptions { width, ..Default::default() });
            t.ui.show_toast(Toast::success("Saved").description(lines).action("Undo").id(id).persistent());
            t.run(2.0, &mut ui);
            assert!(!t.animating, "{lines:?} at {width} px");
        }
    }
}

#[test]
fn a_stepper_without_a_label_has_its_description_beside_the_buttons() {
    let mut t = Harness::new(400.0, 200.0);
    let mut n = 3;
    let ids = [Id::new("none"), Id::new("hidden"), Id::new("label")];
    let mut ui = |ui: &mut Ui| {
        let new = |id: Id| Stepper::new(0..=9).description("Without children").id(id);
        new(ids[0]).show(ui, &mut n);
        new(ids[1]).hidden_label("Guests").show(ui, &mut n);
        new(ids[2]).label("Guests").show(ui, &mut n);
    };
    t.settle(&mut ui);
    let middle = |id: Id| t.ui.rect_of(id).expect("drawn").center().y;
    for id in &ids[..2] {
        assert_eq!(middle(id.with("description")), middle(*id));
    }
    assert!(middle(ids[2].with("label")) < middle(ids[2]) && middle(ids[2].with("description")) > middle(ids[2]));
}

/// How far something is drawn outside of a box that a chart is put into: left, top, right, bottom.
fn outside(width: f32, mut build: impl FnMut(&mut Ui)) -> [f32; 4] {
    let mut t = marked(700.0, 700.0);
    let id = Id::new("box");
    let mut ui = |ui: &mut Ui| {
        Container::new(Style::column().padding((150.0, 200.0, 0.0, 0.0)).width(150.0 + width)).show(ui, |ui| {
            ui.add(Node::new(id, Style::column().width(width)), |ui| build(ui));
        });
    };
    t.settle(&mut ui);
    assert!(!t.animating);
    let b = t.ui.rect_of(id).unwrap();
    let img = t.snapshot();
    let mut out = [0.0f32; 4];
    for (i, _) in img.pixels().chunks(4).enumerate().filter(|(_, p)| p[..3].iter().any(|c| *c <= 200)) {
        let (x, y) = ((i as u32 % img.width()) as f32, (i as u32 / img.width()) as f32);
        for (o, d) in out.iter_mut().zip([b.x - x, b.y - y, x + 1.0 - b.right(), y + 1.0 - b.bottom()]) {
            *o = o.max(d);
        }
    }
    out
}

#[test]
fn charts_stay_in_their_place() {
    for days in [0, 10, 21, 60] {
        let out = outside(420.0, |ui| _ = Heatmap::new((0..days).map(|i| (i % 5) as f64)).scale("Less", "More").show(ui));
        assert!(out.iter().all(|o| *o <= 1.0), "a heatmap of {days} days: {out:?}");
    }
    for w in [240.0, 180.0, 120.0] {
        let out = outside(w, |ui| _ = Gauge::new(50.0, 0.0..=100.0).label("CPU").show(ui));
        assert!(out.iter().all(|o| *o <= 1.0), "a gauge {w} px wide: {out:?}");
    }
    for n in [6, 10, 20] {
        for w in [420.0, 212.0] {
            let out = outside(w, |ui| _ = DonutChart::new().slices((0..n).map(|i| (format!("Country {i}"), 5.0 + i as f64))).show(ui));
            assert!(out.iter().all(|o| *o <= 1.0), "a donut {w} px wide with {n} slices: {out:?}");
        }
    }
}

/// Bars are more important than the numbers beside them, and the numbers of the scale stand apart.
#[test]
fn narrow_lying_bars_can_be_seen() {
    const BAR: Color = Color::rgb(0.0, 0.8, 0.0);
    const QUIET: Color = Color::rgb(0.0, 0.0, 1.0);
    for values in [[-209_090.91, 654_545.45, 200_000.0], [654_545.45, 200_000.0, -200_000.0], [-1200.0, 3400.0, 900.0]] {
        for names in [["Mon", "Tue", "Wed"], ["Marketing and sales", "Research and so on", "Production"]] {
            for w in [120, 160, 220, 300, 380] {
                let mut t = marked(w as f32, 200.0);
                t.ui.customize_theme(|t| (t.text, t.text_secondary) = (MARK, QUIET));
                let mut ui = |ui: &mut Ui| _ = BarChart::new().horizontal().values().labels(names).series(ChartSeries::new("Change", values).color(BAR)).height(180.0).show(ui);
                t.settle(&mut ui);
                let img = t.snapshot();
                let like = |f: &dyn Fn(&[u8]) -> bool| -> Vec<(u32, u32)> { img.pixels().chunks(4).enumerate().filter(|(_, p)| f(p)).map(|(i, _)| (i as u32 % img.width(), i as u32 / img.width())).collect() };
                assert!(!like(&|p| p[1] > 150 && p[0] < 140 && p[2] < 140).is_empty(), "{values:?} {} {w}", names[0]);
                let blue = like(&|p| p[2] > 180 && p[0] < 150 && p[1] < 150);
                let low = blue.iter().map(|p| p.1).max().expect("a scale");
                // No number is wider than this, so a longer piece is several of them.
                let mut last = (0, 0);
                for (a, b) in pieces(blue.iter().filter(|p| p.1 + 12 > low).map(|p| p.0)) {
                    last = if last.1 > 0 && a <= last.1 + 4 { (last.0, b) } else { (a, b) };
                    assert!(last.1 - last.0 < 40, "{values:?} {} {w}: numbers touch at {last:?}", names[0]);
                }
            }
        }
    }
}

#[test]
fn an_area_chart_shows_a_single_value_and_no_data() {
    const LINE: Color = Color::rgb(0.0, 0.8, 0.0);
    for (value, some) in [(42.0, true), (f64::NAN, false)] {
        let mut t = marked(300.0, 200.0);
        let mut ui = |ui: &mut Ui| _ = AreaChart::new().labels(["Mon"]).series(ChartSeries::new("Visits", [value]).color(LINE)).height(180.0).show(ui);
        t.settle(&mut ui);
        let n = t.snapshot().pixels().chunks(4).filter(|p| p[1] > 150 && p[0] < 140 && p[2] < 140).count();
        assert_eq!(n > 10, some, "{value}: {n}");
    }
}

/// A rule keeps its place when another one goes, and a new one does not come from there.
#[test]
fn rules_come_and_go_without_moving_the_others() {
    let which = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        let c = LineChart::new().labels(DAYS).series(visits()).min(0.0).max(100.0).id(Id::new("chart")).height(180.0);
        match which.get() {
            0 => c.rule(80.0, "Goal").rule(20.0, "Low"),
            1 => c.rule(20.0, "Low"),
            2 => c,
            _ => c.rule(80.0, "Goal"),
        }
        .show(ui);
    };
    let mut t = marked(400.0, 200.0);
    t.settle(&mut ui);
    // The rows of the lower and of the upper half with a name.
    let half = |t: &mut Harness, low: bool| marks(t).iter().filter(|p| p.0 > 300 && (p.1 > 80) == low).map(|p| p.1).min();
    let low = half(&mut t, true);
    assert!(low.is_some() && half(&mut t, false).is_some());
    for (now, stays, comes) in [(1, true, false), (2, false, false), (3, false, true)] {
        which.set(now);
        for _ in 0..20 {
            t.step(1.0 / 60.0, &mut ui);
            assert_eq!(half(&mut t, true), low.filter(|_| stays), "{now}");
        }
        t.settle(&mut ui);
        assert_eq!(half(&mut t, false).is_some(), comes, "{now}");
    }
}

/// Four cells in a row: a text fills the lines that its box was made for.
#[test]
fn a_wrapped_text_fills_its_box() {
    let mut t = marked(420.0, 80.0);
    for w in (200..400).step_by(3) {
        let id = Id::new("text");
        let mut ui = |ui: &mut Ui| {
            Container::new(Style::row().width(w as f32).align(Align::Start)).show(ui, |ui| {
                Container::new(Style::column().width(w as f32 / 4.0).shrink(0.0)).show(ui, |ui| {
                    ui.text_node(id, Style::row().width(Len::FULL), TextSpec::new("Arrives tomorrow", TextStyle::new(12.0, 400)).wrap(), MARK)
                });
            });
        };
        t.settle(&mut ui);
        let high = t.ui.rect_of(id).unwrap().h;
        let ys: Vec<u32> = marks(&mut t).iter().map(|p| p.1).collect();
        let ink = ys.iter().max().unwrap() - ys.iter().min().unwrap();
        assert!(high < 25.0 || ink >= 16, "{w}: one line in a box {high} px high");
    }
}

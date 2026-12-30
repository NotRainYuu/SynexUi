//! Charts in a theme that was made larger or smaller.
use std::cell::Cell;
use std::path::PathBuf;
use synex_ui::{input::Event, prelude::*, testing::Harness};

const NONE: Modifiers = Modifiers::NONE;
const FRAME: f32 = 1.0 / 60.0;

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.01
}
/// A window in which everything has the scale `k`, on a plain background and of a plain material.
fn window(w: f32, h: f32, k: f32, scheme: Scheme, dense: f32) -> Harness {
    let mut t = Harness::with_scale(w, h, dense);
    t.ui.set_scheme(scheme);
    t.ui.set_material(if scheme == Scheme::Dark { Color::hex(0x24262C) } else { Color::hex(0xE4E6EC) });
    t.ui.customize_theme(move |t| *t = t.clone().scaled(k));
    t.background(Background::color(if scheme == Scheme::Dark { Color::hex(0x1C1E22) } else { Color::hex(0xF2F3F6) }));
    t
}

// --- Every chart ------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
enum Page {
    Lines,
    Points,
    Areas,
    Bars,
    Lying,
    Stacks,
    Candles,
    Rings,
    Pies,
    Wheel,
    Cells,
    Dials,
    Small,
    Own,
}
const PAGES: [Page; 14] = [
    Page::Lines,
    Page::Points,
    Page::Areas,
    Page::Bars,
    Page::Lying,
    Page::Stacks,
    Page::Candles,
    Page::Rings,
    Page::Pies,
    Page::Wheel,
    Page::Cells,
    Page::Dials,
    Page::Small,
    Page::Own,
];
const DAYS: [&str; 7] = ["Mon", "Tuesday", "周三", "Thu gjpqy", "Fri", "Saturday 周六", "Sun"];
const VISITS: [f64; 7] = [320.0, 512.0, 431.0, 677.0, 554.0, 892.0, 760.0];
const ORDERS: [f64; 7] = [140.0, 222.0, 335.0, 218.0, 461.0, 347.0, 402.0];
const CHANGE: [f64; 7] = [12.0, -8.0, 21.0, -15.0, 34.0, 9.0, -3.0];

fn visits() -> ChartSeries {
    ChartSeries::new("Visits 访问", VISITS)
}
fn orders() -> ChartSeries {
    ChartSeries::new("Orders", ORDERS)
}
fn candles() -> impl Iterator<Item = ChartCandle> {
    VISITS.into_iter().zip(ORDERS).map(|(a, b)| ChartCandle::new(a, a.max(b) + 60.0, a.min(b) - 50.0, b))
}

/// All charts. Lengths that a program would give are multiplied by `k`, those of the charts are
/// left to the theme. Sorted out by name are the ones a pointer or a key goes to.
fn page(ui: &mut Ui, which: Page, k: f32, seen: &Cell<Option<ChartHit>>) {
    let own = |v: f32| v * k;
    let hit = |r: ChartResponse| seen.set(seen.get().or(r.hovered));
    let body = Container::new(Style::column().fill().padding(own(24.0)).gap(own(18.0)).align(Align::Stretch));
    body.show(ui, |ui| match which {
        Page::Lines => {
            hit(LineChart::new().name("one").labels(DAYS).series(visits()).series(orders()).area().points().rule(600.0, "Goal 目标").show(ui));
            let points = |v: [f64; 7]| v.into_iter().enumerate().map(|(i, y)| (i as f64 * 17.0 + 3.0, y));
            let xy = LineChart::new().name("two").series(ChartSeries::xy("Long 很长", points(VISITS)).dashed()).series(ChartSeries::xy("B", points(ORDERS)));
            hit(xy.straight().format_x(|x| format!("{x:.0} seconds 秒")).rule(300.0, "Low").rule(330.0, "A bit higher").show(ui));
        }
        Page::Points => {
            hit(LineChart::new().name("one").labels((0..170).map(|i| format!("L{i}"))).series(ChartSeries::new("Many", (0..170).map(|i| (i as f64 * 0.2).sin()))).points().show(ui));
            let wave = (0..6000).map(|i| (i as f64 * 0.004).sin() * 40.0 + ((i * 7919) % 101) as f64 * 0.1);
            hit(LineChart::new().name("two").series(ChartSeries::new("Dense", wave)).area().show(ui));
        }
        Page::Areas => {
            hit(AreaChart::new().name("one").labels(DAYS).series(visits()).series(orders()).total("Sum 总和").rule(900.0, "Goal").show(ui));
            hit(AreaChart::new().name("two").labels(DAYS).series(visits()).axes(false).legend(ChartLegend::Bottom).show(ui));
        }
        Page::Bars => {
            hit(BarChart::new().name("one").labels(DAYS).series(visits()).series(orders()).rule(600.0, "Goal 目标").show(ui));
            hit(BarChart::new().name("two").labels(DAYS).series(ChartSeries::new("Change", CHANGE)).values().show(ui));
        }
        Page::Lying => {
            hit(BarChart::new().name("one").labels(DAYS).series(visits()).series(orders()).horizontal().rule(600.0, "Goal 目标").rule(640.0, "Second").show(ui));
            hit(BarChart::new().name("two").labels(DAYS).series(ChartSeries::new("Change", CHANGE)).horizontal().values().show(ui));
        }
        Page::Stacks => {
            hit(BarChart::new().name("one").labels(DAYS).series(visits()).series(orders()).stacked().values().total("Sum").show(ui));
            hit(BarChart::new().name("two").labels((0..300).map(|i| format!("L{i}"))).series(ChartSeries::new("Many", (0..300).map(|i| ((i * 37) % 91) as f64 - 20.0))).show(ui));
        }
        Page::Candles => {
            hit(CandleChart::new(candles()).name("one").labels(DAYS).rule(600.0, "Goal 目标").show(ui));
            hit(LineChart::new().name("two").labels(DAYS).series(ChartSeries::new("Nothing", [f64::NAN])).empty_text("No data 没有数据").show(ui));
        }
        Page::Rings => {
            let slices = [("Photos 照片", 128.0), ("Apps", 86.0), ("System", 24.0), ("Mail gjpqy", 12.0)];
            hit(DonutChart::new().name("one").slices(slices).center("Used 已用").format(|v| format!("{v:.0} GB")).show(ui));
            hit(DonutChart::new().name("two").slices(slices).legend(ChartLegend::Right).show(ui));
        }
        Page::Pies => {
            let slices = [("Photos 照片", 128.0), ("Apps", 86.0), ("System", 24.0)];
            hit(DonutChart::pie().name("one").slices(slices).show(ui));
            ui.row(|ui| hit(DonutChart::new().name("two").slices([("All", 1.0)]).legend(ChartLegend::Bottom).width(own(200.0)).show(ui)));
        }
        Page::Wheel => {
            let c = RadarChart::new().name("one").labels(["Speed", "Range 距离", "Comfort", "Price", "Safety 安全", "Weight"]);
            hit(c.series(ChartSeries::new("A", [80, 90, 70, 40, 95, 66])).series(ChartSeries::new("B", [60, 50, 90, 85, 80, 30])).max(100.0).show(ui));
        }
        Page::Cells => {
            let days = |n: usize| (0..n).map(|i| if i % 29 == 9 { f64::NAN } else { ((i * 7) % 13) as f64 });
            let h = |n: usize| Heatmap::new(days(n)).offset(3).row_labels(["Mon", "", "Wed 三", "", "Fri", "", ""]).column_labels([(0, "Jan"), (4, "Feb"), (9, "三月")]).scale("Less", "More 多");
            hit(h(180).name("one").cell_name(|i| format!("Day {i} 天")).show(ui));
            // Not all of them fit, although they get smaller.
            hit(h(500).name("two").show(ui));
            ui.row(|ui| hit(h(60).name("three").levels(0).cell_size(own(20.0)).width(own(280.0)).show(ui)));
        }
        Page::Dials => ui.row(|ui| {
            Gauge::new(62.0, 0.0..=100.0).label("CPU 负载").format(|v| format!("{v:.0}%")).show(ui);
            let zones = [(60.0, Color::hex(0x30D158)), (85.0, Color::hex(0xFF9F0A)), (100.0, Color::hex(0xFF453A))];
            Gauge::new(71.0, 0.0..=100.0).label("Heat").zones(zones).needle().show(ui);
            Gauge::new(123_456_789.0, 0.0..=2.0e8).name("Long").size(own(100.0), own(80.0)).show(ui);
        }),
        Page::Small => ui.row(|ui| {
            Sparkline::new(VISITS).name("one").show(ui);
            Sparkline::new(ORDERS).name("two").area().show(ui);
            Sparkline::new(CHANGE).name("three").bars().show(ui);
            Sparkline::new(VISITS).name("four").dot(false).size(own(140.0), own(60.0)).show(ui);
        }),
        Page::Own => {
            let c = LineChart::new().name("one").labels(DAYS).all_series((0..12).map(|i| ChartSeries::new(format!("Series {i}"), VISITS.map(|v| v + i as f64 * 90.0))));
            hit(c.legend(ChartLegend::Right).gap(own(4.0)).height(own(330.0)).show(ui));
            hit(BarChart::new().name("two").labels(DAYS).series(visits()).thickness(own(9.0)).radius(own(2.0)).size(own(360.0), own(120.0)).padding(own(6.0)).show(ui));
        }
    });
}

/// What is done to a page before a picture is taken, one after the other: the pointer goes to a
/// place in a chart, as a share of it, or a name in the legend is clicked, or keys are pressed.
#[derive(Clone, Copy, Debug)]
enum Deed {
    Nothing,
    Point(&'static str, f32, f32),
    Click(&'static str),
    Keys(&'static [Key]),
}
use Deed::*;

fn deeds(which: Page) -> &'static [Deed] {
    match which {
        Page::Lines => &[Nothing, Point("one", 0.4, 0.5), Point("two", 0.8, 0.4), Click("Visits 访问")],
        Page::Points => &[Nothing, Point("one", 0.4, 0.5), Point("two", 0.5, 0.5)],
        Page::Areas => &[Nothing, Point("one", 0.3, 0.5), Point("two", 0.6, 0.5)],
        Page::Bars => &[Nothing, Point("one", 0.6, 0.5), Point("two", 0.3, 0.4), Click("Orders")],
        Page::Lying => &[Nothing, Point("one", 0.4, 0.3), Point("two", 0.5, 0.6)],
        Page::Stacks => &[Nothing, Point("one", 0.6, 0.8), Point("two", 0.31, 0.5)],
        Page::Candles => &[Nothing, Point("one", 0.35, 0.5), Keys(&[Key::Tab, Key::Right, Key::Right])],
        Page::Rings => &[Nothing, Point("one", 0.9, 0.5), Point("two", 0.5, 0.92), Click("Apps")],
        Page::Pies => &[Nothing, Point("one", 0.6, 0.5), Point("one", 0.4, 0.4), Point("two", 0.5, 0.1)],
        Page::Wheel => &[Nothing, Point("one", 0.6, 0.4), Point("one", 0.4, 0.8), Keys(&[Key::Tab, Key::Right])],
        Page::Cells => &[Nothing, Point("one", 0.3, 0.5), Point("two", 0.7, 0.4), Point("three", 0.4, 0.5), Keys(&[Key::Tab, Key::Left])],
        Page::Dials | Page::Small => &[Nothing],
        Page::Own => &[Nothing, Point("one", 0.4, 0.5), Point("two", 0.5, 0.6)],
    }
}
fn act(t: &mut Harness, deed: Deed, ui: &mut dyn FnMut(&mut Ui)) {
    match deed {
        Nothing => {}
        Point(name, x, y) => t.move_to(t.find(name).at(x, y)),
        Click(name) => {
            t.click(name, ui);
            t.event(Event::PointerLeft);
        }
        Keys(keys) => {
            t.event(Event::PointerLeft);
            keys.iter().for_each(|k| t.key(NONE, *k, ui));
        }
    }
    t.settle(ui);
}

/// How much of what two pictures show in a place is not the same, from 0 to 1. A pixel is compared
/// with those around it, for an edge may lie half a pixel further.
fn unlike(a: &Image, b: &Image, at: Rect) -> f32 {
    let px = |i: &Image, x: i32, y: i32| -> Option<[i32; 3]> {
        let (w, h) = (i.width() as i32, i.height() as i32);
        ((0..w).contains(&x) && (0..h).contains(&y)).then(|| [0, 1, 2].map(|c| i.pixels()[((y * w + x) * 4 + c) as usize] as i32))
    };
    let (mut bad, mut all) = (0, 0);
    for y in at.y as i32..at.bottom() as i32 {
        for x in at.x as i32..at.right() as i32 {
            let Some(p) = px(a, x, y) else { continue };
            let around = (-1..=1).flat_map(|v| (-1..=1).map(move |u| (u, v))).filter_map(|(u, v)| px(b, x + u, y + v));
            let best = around.map(|q| (0..3).map(|c| (p[c] - q[c]).abs()).max().unwrap()).min();
            all += 1;
            bad += best.is_some_and(|b| b > 48) as i32;
        }
    }
    bad as f32 / all.max(1) as f32
}

/// What a page says about itself: name, value and place of everything, and what is pointed at.
type Seen = (Vec<(String, Option<String>, Rect)>, Option<ChartHit>);

fn look(t: &Harness, hit: &Cell<Option<ChartHit>>) -> Seen {
    (t.semantics().iter().map(|s| (s.label.to_string(), s.value.clone(), t.ui.rect_of(t.id_of(&s.label).unwrap()).unwrap_or_default())).collect(), hit.get())
}

/// The same page with the theme at 1 on a screen with `k` pixels per point, and with the theme
/// at `k` on a plain screen. Whatever does not follow the theme is of another size in the second.
fn like_a_dense_screen(which: Page) {
    let size = vec2(620.0, 580.0);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("scale_charts");
    for (scheme, k) in [(Scheme::Dark, 1.5f32), (Scheme::Light, 0.75)] {
        let see = |mut t: Harness, theme: f32, name: &str| {
            let hit = Cell::new(None);
            let mut ui = |ui: &mut Ui| {
                hit.set(None);
                page(ui, which, theme, &hit);
            };
            t.step(FRAME, &mut ui);
            t.settle(&mut ui);
            let mut seen = Vec::new();
            for deed in deeds(which) {
                act(&mut t, *deed, &mut ui);
                t.save_png(dir.join(format!("{which:?}-{k}-{}-{name}.png", seen.len())));
                seen.push((look(&t, &hit), t.snapshot()));
                assert_eq!(t.idle(1.0, &mut ui), 0, "{which:?} at {theme}: {deed:?}");
            }
            seen
        };
        let dense = see(window(size.x, size.y, 1.0, scheme, k), 1.0, "dense");
        let large = see(window(size.x * k, size.y * k, k, scheme, 1.0), k, "large");
        for (n, (((a, x), before), ((b, y), after))) in dense.iter().zip(&large).enumerate() {
            assert_eq!(x, y, "{which:?} {k} {n}");
            assert_eq!(a.len(), b.len(), "{which:?} {k} {n}");
            for ((name, value, r), (other, now, q)) in a.iter().zip(b) {
                assert_eq!((name, value), (other, now), "{which:?} {k} {n}");
                let r = Rect::from_min_size(r.min() * k, r.size() * k);
                let d = [r.x - q.x, r.y - q.y, r.w - q.w, r.h - q.h].into_iter().fold(0.0, |m: f32, d| m.max(d.abs()));
                assert!(d < 2.1, "{which:?} {k} {n} {name:?}: {r:?} and {q:?}");
                // The ring around what has the focus is as wide at every scale.
                let ring = if matches!(deeds(which)[n], Keys(_)) { -5.0 } else { 6.0 };
                let u = unlike(before, after, q.expand(ring));
                assert!(u < 0.012, "{which:?} {k} {n} {name:?} looks different: {u}");
            }
            if !matches!(deeds(which)[n], Keys(_)) {
                let u = unlike(before, after, Rect::from_min_size(Vec2::ZERO, size * k));
                assert!(u < 0.004, "{which:?} {k} {n} looks different: {u}");
            }
        }
    }
}
macro_rules! pages {
    ($($name:ident $page:ident;)*) => { $(#[test] fn $name() { like_a_dense_screen(Page::$page); })* };
}
pages! {
    lines_follow_the_theme Lines;
    many_points_follow_the_theme Points;
    areas_follow_the_theme Areas;
    bars_follow_the_theme Bars;
    lying_bars_follow_the_theme Lying;
    stacks_follow_the_theme Stacks;
    candles_follow_the_theme Candles;
    rings_follow_the_theme Rings;
    pies_follow_the_theme Pies;
    wheels_follow_the_theme Wheel;
    cells_follow_the_theme Cells;
    dials_follow_the_theme Dials;
    small_charts_follow_the_theme Small;
    charts_with_their_own_sizes_follow_the_theme Own;
}

// --- Sizes ------------------------------------------------------------------------------

/// One after the other in a column that is `w` wide, each with its name.
fn column(ui: &mut Ui, w: f32, f: impl FnOnce(&mut Ui)) {
    Container::new(Style::column().width(w).padding(10.0).gap(10.0).align(Align::Stretch)).show(ui, f);
}

#[test]
fn sizes_of_the_design_follow_and_given_ones_stay() {
    for k in [0.6f32, 1.0, 1.5, 2.0] {
        let mut t = window(1000.0, 6000.0, k, Scheme::Dark, 1.0);
        let mut ui = |ui: &mut Ui| {
            column(ui, 900.0, |ui| {
                LineChart::new().name("line").series(visits()).show(ui);
                AreaChart::new().name("area").series(visits()).show(ui);
                BarChart::new().name("bars").series(visits()).show(ui);
                CandleChart::new(candles()).name("candles").show(ui);
                DonutChart::new().name("donut").slice("A", 1).show(ui);
                RadarChart::new().name("radar").labels(DAYS).series(visits()).legend(ChartLegend::Hidden).show(ui);
                ui.row(|ui| _ = Gauge::new(5.0, 0.0..=9.0).name("gauge").show(ui));
                ui.row(|ui| _ = Sparkline::new(VISITS).name("spark").show(ui));
                Heatmap::new(vec![1.0; 70]).name("cells").width(800.0).show(ui);
                // From here on the program has its own wishes.
                LineChart::new().name("line 2").series(visits()).height(180.0).show(ui);
                ui.row(|ui| {
                    BarChart::new().name("bars 2").series(visits()).size(300.0, 130.0).show(ui);
                    DonutChart::new().name("donut 2").slice("A", 1).legend(ChartLegend::Hidden).size(160.0, 160.0).show(ui);
                });
                RadarChart::new().name("radar 2").labels(DAYS).series(visits()).legend(ChartLegend::Hidden).height(222.0).show(ui);
                ui.row(|ui| {
                    Gauge::new(5.0, 0.0..=9.0).name("gauge 2").width(120.0).show(ui);
                    Gauge::new(5.0, 0.0..=9.0).name("gauge 3").size(130.0, 90.0).show(ui);
                    Sparkline::new(VISITS).name("spark 2").width(70.0).show(ui);
                    Sparkline::new(VISITS).name("spark 3").size(50.0, 20.0).show(ui);
                });
                Heatmap::new(vec![1.0; 70]).name("cells 2").width(800.0).cell_size(20.0).show(ui);
                Heatmap::new(vec![1.0; 70]).name("cells 3").width(800.0).height(200.0).show(ui);
            });
        };
        t.step(FRAME, &mut ui);
        t.settle(&mut ui);
        for (name, w, h) in [
            ("line", None, 240.0 * k),
            ("area", None, 240.0 * k),
            ("bars", None, 240.0 * k),
            ("candles", None, 240.0 * k),
            ("donut", None, 200.0 * k),
            ("radar", None, 260.0 * k),
            ("gauge", Some(210.0 * k), 150.0 * k),
            ("spark", Some(96.0 * k), 28.0 * k),
            ("cells", Some(800.0), (7.0 * 14.0 + 6.0 * 3.0) * k),
            ("line 2", None, 180.0),
            ("bars 2", Some(300.0), 130.0),
            ("donut 2", Some(160.0), 160.0),
            ("radar 2", None, 222.0),
            ("gauge 2", Some(120.0), 150.0 * k),
            ("gauge 3", Some(130.0), 90.0),
            ("spark 2", Some(70.0), 28.0 * k),
            ("spark 3", Some(50.0), 20.0),
            ("cells 2", Some(800.0), 7.0 * 20.0 + 6.0 * 3.0 * k),
            ("cells 3", Some(800.0), 200.0),
        ] {
            let r = t.find(name);
            assert!(near(r.h, h) && w.is_none_or(|w| near(r.w, w)), "{k} {name}: {r:?}, not {w:?} x {h}");
        }
    }
}

/// The places with one of the pure colours red, green and blue, however light or dark it is there.
fn places(img: &Image, channel: usize) -> Vec<Vec2> {
    let is = |p: &[u8]| p[channel] > 130 && (0..3).all(|c| c == channel || p[c] < p[channel] / 2);
    let at = |i: usize| vec2((i as u32 % img.width()) as f32 + 0.5, (i as u32 / img.width()) as f32 + 0.5);
    img.pixels().chunks(4).enumerate().filter(|(_, p)| is(p)).map(|(i, _)| at(i)).collect()
}
const PURE: [Color; 3] = [Color::rgb(1.0, 0.0, 0.0), Color::rgb(0.0, 1.0, 0.0), Color::rgb(0.0, 0.0, 1.0)];

#[test]
fn bars_are_as_thick_as_the_program_says() {
    for (k, sideways) in [0.6f32, 1.0, 1.5, 2.0].into_iter().flat_map(|k| [(k, false), (k, true)]) {
        for (given, want) in [(Some(12.0), 12.0), (None, 28.0 * k)] {
            let mut t = window(600.0, 400.0, k, Scheme::Dark, 1.0);
            let mut ui = |ui: &mut Ui| {
                let c = BarChart::new().name("bars").labels(["A", "B"]).series(ChartSeries::new("One", [f64::NAN, 5.0]).color(PURE[0])).height(300.0);
                let c = if sideways { c.horizontal() } else { c };
                given.into_iter().fold(c, |c, v| c.thickness(v)).show(ui);
            };
            t.settle(&mut ui);
            let all = places(&t.snapshot(), 0);
            let (min, max) = all.iter().fold((all[0], all[0]), |(a, b), p| (a.min(*p), b.max(*p)));
            let thick = if sideways { max.y - min.y } else { max.x - min.x } + 1.0;
            assert!((thick - want).abs() < 1.6, "{k} sideways {sideways}, {given:?}: {thick}");
        }
    }
}

/// A chart that the program has made small gets no emptier in a large theme. At least what stands
/// here as a share of its size is painted, unless even the plain theme leaves less.
#[test]
fn small_charts_are_not_used_up_by_a_large_theme() {
    let three = |d: DonutChart| [0, 1, 2].iter().fold(d, |d, c| d.colored_slice("S", 3.0 + *c as f64, PURE[*c])).legend(ChartLegend::Hidden);
    let dial = || Gauge::new(9.0, 0.0..=9.0).color(PURE[0]);
    type Draw<'a> = Box<dyn Fn(&mut Ui, Vec2) + 'a>;
    let kinds: [(&str, f32, [f32; 3], Draw); 4] = [
        ("ring", 0.5, [24.0, 32.0, 48.0], Box::new(|ui, s| _ = three(DonutChart::new()).size(s.x, s.y).show(ui))),
        ("pie", 0.5, [24.0, 32.0, 48.0], Box::new(|ui, s| _ = three(DonutChart::pie()).size(s.x, s.y).show(ui))),
        ("dial", 0.4, [30.0, 44.0, 70.0], Box::new(|ui, s| _ = dial().size(s.x * 1.5, s.y).show(ui))),
        ("needle", 0.4, [80.0, 90.0, 110.0], Box::new(|ui, s| _ = dial().zones([(9.0, PURE[0])]).needle().size(s.x * 1.5, s.y).show(ui))),
    ];
    for (name, share, sizes, draw) in &kinds {
        for size in sizes {
            let height = |k: f32| {
                let mut t = window(300.0, 200.0, k, Scheme::Light, 1.0);
                let mut ui = |ui: &mut Ui| Container::new(Style::column().fill().padding(20.0).align(Align::Start)).show(ui, |ui| draw(ui, Vec2::splat(*size)));
                t.step(FRAME, &mut ui);
                t.settle(&mut ui);
                let img = t.snapshot();
                let ys: Vec<f32> = (0..3).flat_map(|c| places(&img, c)).map(|p| p.y).collect();
                ys.iter().copied().reduce(f32::max).map_or(0.0, |b| b - ys.iter().copied().fold(b, f32::min) + 1.0)
            };
            let plain = height(1.0);
            for k in [1.25f32, 1.5, 2.0, 4.0] {
                let now = height(k);
                assert!(now >= plain.min(size * share) - 1.5, "{name} of {size} at {k}: {now} pixels, {plain} in the plain theme");
            }
        }
    }
}

// --- What does not fit ------------------------------------------------------------------

/// No text of a chart is outside of it, neither below its neighbour nor beyond the window. It has
/// a colour here that nothing else has.
#[test]
fn nothing_is_cut_off() {
    for k in [0.6f32, 0.75, 1.0, 1.5, 2.0] {
        for width in [180.0, 280.0, 560.0] {
            let mut t = window(600.0 * k, 2700.0 * k, k, Scheme::Dark, 1.0);
            t.ui.customize_theme(move |t| {
                *t = t.clone().scaled(k);
                (t.text, t.text_secondary) = (Color::rgb(1.0, 0.0, 1.0), Color::rgb(1.0, 0.0, 1.0));
            });
            let mut ui = |ui: &mut Ui| {
                let boxed = |ui: &mut Ui, name: &'static str, f: &dyn Fn(&mut Ui)| ui.add(Node::new(Id::new(name), Style::column()), f);
                Container::new(Style::column().width(width * k + 40.0 * k).padding(20.0 * k).gap(20.0 * k).align(Align::Stretch)).show(ui, |ui| {
                    boxed(ui, "line", &|ui| _ = LineChart::new().labels(DAYS).series(visits()).series(orders()).points().rule(600.0, "Goal 目标").show(ui));
                    boxed(ui, "xy", &|ui| _ = LineChart::new().series(ChartSeries::xy("Gy 很长", [(0.0, 1.0e6), (99.0, 5.0e6)])).format_x(|x| format!("{x:.0} 秒 gy")).show(ui));
                    boxed(ui, "area", &|ui| _ = AreaChart::new().labels(DAYS).series(visits()).legend(ChartLegend::Bottom).rule(10.0, "Low").show(ui));
                    boxed(ui, "bars", &|ui| _ = BarChart::new().labels(DAYS).series(ChartSeries::new("Change", CHANGE)).values().show(ui));
                    boxed(ui, "lying", &|ui| _ = BarChart::new().labels(DAYS).series(visits()).horizontal().values().rule(890.0, "Goal 目标").show(ui));
                    boxed(ui, "candles", &|ui| _ = CandleChart::new(candles()).labels(DAYS).rule(180.0, "Low 低").show(ui));
                    boxed(ui, "donut", &|ui| _ = DonutChart::new().slices([("Photos 照片", 12.0), ("Mail gjpqy", 5.0)]).center("Used 已用").show(ui));
                    boxed(ui, "radar", &|ui| _ = RadarChart::new().labels(DAYS).series(visits()).show(ui));
                    let cells = || Heatmap::new((0..90).map(|i| i % 7)).row_labels(["Mon", "", "Wed 三", "", "Fri gy", "", "周日"]);
                    boxed(ui, "cells", &|ui| _ = cells().column_labels([(0, "Jan"), (6, "三月 gy")]).scale("Less", "More 多").show(ui));
                    boxed(ui, "gauge", &|ui| _ = Gauge::new(62.0, 0.0..=100.0).label("CPU 负载 gy").format(|v| format!("{v:.0} % 度")).show(ui));
                    boxed(ui, "spark", &|ui| _ = Sparkline::new(VISITS).show(ui));
                });
            };
            t.step(FRAME, &mut ui);
            t.settle(&mut ui);
            t.save_png(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("scale_charts/fit-{k}-{width}.png")));
            let names = ["line", "xy", "area", "bars", "lying", "candles", "donut", "radar", "cells", "gauge", "spark"];
            let boxes = names.map(|n| t.ui.rect_of(Id::new(n)).unwrap().expand(k.max(1.0)));
            let img = t.snapshot();
            for (i, p) in img.pixels().chunks(4).enumerate() {
                let at = vec2((i as u32 % img.width()) as f32 + 0.5, (i as u32 / img.width()) as f32 + 0.5);
                if p[0] > 90 && p[2] > 90 && p[1] < p[0] / 2 && !boxes.iter().any(|b| b.contains(at)) {
                    let next = names.iter().zip(&boxes).min_by(|a, b| a.1.clamp_point(at).distance(at).total_cmp(&b.1.clamp_point(at).distance(at))).unwrap();
                    panic!("{k}, {width} px: text at {at:?} is outside of {next:?}");
                }
            }
        }
    }
}

#[test]
fn names_in_a_legend_have_room() {
    for k in [0.6f32, 0.75, 1.0, 1.5, 2.0] {
        let mut t = window(1200.0, 1800.0, k, Scheme::Light, 1.0);
        let names = [("Visits 访问", 14.0, false), ("Something longer gy", 14.0, false), ("收入与支出", 10.0, false), ("照片与视频 gy", 10.0, true), ("Applications", 10.0, true)];
        let mut ui = |ui: &mut Ui| {
            column(ui, 1100.0, |ui| {
                LineChart::new().labels(DAYS).series(visits()).series(ChartSeries::new("Something longer gy", ORDERS)).legend(ChartLegend::Right).show(ui);
                BarChart::new().labels(DAYS).series(ChartSeries::new("收入与支出", ORDERS)).legend(ChartLegend::Bottom).show(ui);
                DonutChart::new().slices([("照片与视频 gy", 128.0), ("Applications", 86.0)]).show(ui);
                let font = ui.theme().caption.clone().size(12.5 * k);
                ui.row(|ui| names.iter().for_each(|n| ui.text_node(Id::new(("alone", n.0)), Style::row().shrink(0.0), TextSpec::new(n.0, font.clone()), Color::BLACK)));
            });
        };
        t.step(FRAME, &mut ui);
        t.settle(&mut ui);
        for (name, mark, value) in names {
            let (text, r) = (t.ui.rect_of(Id::new(("alone", name))).unwrap().w, t.find(name));
            assert!(text > 20.0 * k, "{k} {name}");
            let need = text + (if value { 15.0 } else { 0.0 } + 23.0 + mark) * k;
            assert!(r.w > need - 1.01 && near(r.h, 26.0 * k), "{k} {name}: {r:?}, {need} needed");
        }
    }
}

// --- The pointer ------------------------------------------------------------------------

/// Everything that can be pointed at has a colour of its own. The pointer goes to the ends and to
/// the middle of each, where it was painted.
#[test]
fn the_pointer_finds_what_is_drawn_below_it() {
    const GAP: f64 = f64::NAN;
    let one = |i: usize, v: f64| (0..6).map(move |n| if n == i { v } else { GAP });
    let series = |c: usize, i: usize, v: f64| ChartSeries::new(["R", "G", "B"][c], one(i, v)).color(PURE[c]);
    let all = move || [series(0, 0, 50.0), series(1, 2, 90.0), series(2, 5, 20.0)];
    let many = [ChartHit { series: 0, index: 0 }, ChartHit { series: 1, index: 2 }, ChartHit { series: 2, index: 5 }];
    let own = [0, 1, 2].map(|i| ChartHit { series: i, index: 0 });
    let single = |a: usize, b: usize| vec![ChartHit { series: 0, index: a }, ChartHit { series: 0, index: b }];
    let wall = |i: usize| [ChartCandle::new(4.0, 9.0, 1.0, 6.0), ChartCandle::new(6.0, 8.0, 2.0, 3.0), ChartCandle::new(GAP, GAP, GAP, GAP)][i];
    macro_rules! put {
        ($ui:ident, $c:expr) => { $c.name("it").legend(ChartLegend::Hidden).show($ui).hovered };
    }
    type Draw<'a> = Box<dyn Fn(&mut Ui) -> Option<ChartHit> + 'a>;
    let kinds: Vec<(&str, Vec<ChartHit>, Draw)> = vec![
        ("dots", many.to_vec(), Box::new(|ui| put!(ui, LineChart::new().labels(DAYS).all_series(all()).points()))),
        ("bars", many.to_vec(), Box::new(|ui| put!(ui, BarChart::new().labels(DAYS).all_series(all())))),
        ("lying bars", many.to_vec(), Box::new(|ui| put!(ui, BarChart::new().labels(DAYS).all_series(all()).horizontal()))),
        ("thick bars", many.to_vec(), Box::new(|ui| put!(ui, BarChart::new().labels(DAYS).all_series(all()).thickness(33.0)))),
        ("a pile", own.to_vec(), Box::new(|ui| put!(ui, BarChart::new().all_series([0, 1, 2].map(|c| ChartSeries::new("S", [9.0]).color(PURE[c]))).stacked()))),
        ("a ring", own.to_vec(), Box::new(|ui| put!(ui, [0, 1, 2].iter().fold(DonutChart::new(), |d, c| d.colored_slice("S", 3.0 + *c as f64 * 4.0, PURE[*c]))))),
        ("a pie", own.to_vec(), Box::new(|ui| put!(ui, [0, 1, 2].iter().fold(DonutChart::pie(), |d, c| d.colored_slice("S", 3.0 + *c as f64 * 4.0, PURE[*c]))))),
        ("candles", single(1, 4), Box::new(move |ui| CandleChart::new((0..7).map(|i| wall([2, 0, 2, 2, 1, 2, 2][i]))).name("it").labels(DAYS).colors(PURE[0], PURE[1]).show(ui).hovered)),
        ("cells", single(25, 25), Box::new(|ui| Heatmap::new((0..100).map(|i| if i == 25 { 9.0 } else { 0.0 })).name("it").color(PURE[0]).row_labels(["Mon", "周二"]).show(ui).hovered)),
        ("large cells", single(9, 9), Box::new(|ui| Heatmap::new((0..40).map(|i| if i == 9 { 9.0 } else { 0.0 })).name("it").color(PURE[0]).cell_size(31.0).show(ui).hovered)),
    ];
    for k in [0.6f32, 0.75, 1.0, 1.5, 2.0] {
        for (name, hits, draw) in &kinds {
            let mut t = window(700.0, 640.0, k, Scheme::Dark, 1.0);
            let hit = Cell::new(None);
            let mut ui = |ui: &mut Ui| Container::new(Style::column().fill().padding(40.0).align(Align::Stretch)).show(ui, |ui| hit.set(draw(ui)));
            t.settle(&mut ui);
            let img = t.snapshot();
            let mut seen = 0;
            for (c, want) in hits.iter().enumerate() {
                let all = places(&img, c);
                if all.is_empty() {
                    continue;
                }
                seen += 1;
                let far = |f: fn(&Vec2) -> f32| all.iter().copied().max_by(|a, b| f(a).total_cmp(&f(b))).unwrap();
                for at in [far(|p| p.x), far(|p| -p.x), far(|p| p.y), far(|p| -p.y), all[all.len() / 2]] {
                    t.move_to(at);
                    t.settle(&mut ui);
                    assert_eq!(hit.get(), Some(*want), "{k} {name}, colour {c} at {at:?}");
                }
            }
            assert!(seen > 0 && seen >= if name.contains("cells") { 1 } else { hits.len() }, "{k} {name}");
            t.move_to(vec2(2.0, 2.0));
            t.settle(&mut ui);
            assert!(hit.get().is_none(), "{k} {name}");
            assert_eq!(t.idle(1.0, &mut ui), 0, "{k} {name}");
        }
    }
}

#[test]
fn corners_of_a_wheel_are_found_where_they_are_drawn() {
    for k in [0.6f32, 0.75, 1.0, 1.5, 2.0] {
        let mut t = window(700.0, 640.0, k, Scheme::Dark, 1.0);
        let hit = Cell::new(None);
        let mut ui = |ui: &mut Ui| {
            let c = RadarChart::new().name("it").labels(["A 甲", "B", "C 丙", "D", "E", "F"]).legend(ChartLegend::Hidden).max(100.0);
            let c = c.series(ChartSeries::new("R", [9, 95, 9, 9, 9, 9]).color(PURE[0])).series(ChartSeries::new("G", [20, 20, 20, 20, 90, 20]).color(PURE[1]));
            hit.set(c.show(ui).hovered);
        };
        t.settle(&mut ui);
        let img = t.snapshot();
        for (c, index) in [(0, 1), (1, 4)] {
            // B is on the right and E is on the left.
            let at = places(&img, c).into_iter().max_by(|a, b| if c == 0 { a.x.total_cmp(&b.x) } else { b.x.total_cmp(&a.x) }).expect("a corner");
            t.move_to(at);
            t.settle(&mut ui);
            assert_eq!(hit.get(), Some(ChartHit { series: c, index }), "{k}: {at:?}");
        }
    }
}

/// Where neither the scale nor the screen gives whole pixels, the place of a tooltip and its size
/// can depend on each other. It must not go back and forth by a pixel for longer than it glides.
#[test]
fn a_tooltip_does_not_tremble() {
    let one = || ChartSeries::new("One", [1.0, 5.0, 3.0, 4.0]);
    let names = ["a", "b", "c", "d"];
    type Draw<'a> = Box<dyn Fn(&mut Ui) + 'a>;
    let kinds: [(&str, f32, f32, Draw); 4] = [
        ("bars", 1.5, 1.5, Box::new(|ui| _ = BarChart::new().name("it").labels(names).series(one()).show(ui))),
        ("lines", 1.25, 1.5, Box::new(|ui| _ = LineChart::new().name("it").labels(names).series(one()).show(ui))),
        ("a wheel", 1.5, 1.5, Box::new(|ui| _ = RadarChart::new().name("it").labels(names).series(one()).show(ui))),
        ("cells", 1.0, 1.75, Box::new(|ui| _ = Heatmap::new((0..180).map(|i| (i * 7 % 13) as f64)).name("it").offset(3).cell_name(|i| format!("Day {i}")).show(ui))),
    ];
    for (name, k, dense, draw) in &kinds {
        let mut t = Harness::with_scale(460.0 * k, 340.0 * k, *dense);
        let k = *k;
        t.ui.customize_theme(move |t| *t = t.clone().scaled(k));
        let mut ui = |ui: &mut Ui| Container::new(Style::column().fill().padding(20.0).align(Align::Stretch)).show(ui, draw);
        t.step(FRAME, &mut ui);
        t.settle(&mut ui);
        let r = t.find("it");
        for i in 0..25 {
            t.move_to(r.at(0.05 + 0.9 * (i * 7 % 25) as f32 / 25.0, 0.1 + 0.8 * (i * 11 % 25) as f32 / 25.0));
            let frames = t.idle(5.0, &mut ui);
            assert!(frames < 90, "{name} at {k} on a screen with {dense}, place {i}: {frames} frames");
        }
    }
}

// --- Another scale ----------------------------------------------------------------------

/// The pointer stays where it is while the theme changes under an open tooltip. In the end all is
/// as if the window had had this scale from the start.
#[test]
fn a_new_scale_while_a_tooltip_is_open() {
    for which in PAGES {
        for deed in deeds(which) {
            let Point(name, x, y) = deed else { continue };
            let (k, hit) = (Cell::new(1.0f32), Cell::new(None));
            let mut ui = |ui: &mut Ui| {
                hit.set(None);
                page(ui, which, k.get(), &hit);
            };
            let size = vec2(1000.0, 900.0);
            let mut t = window(size.x, size.y, 1.0, Scheme::Dark, 1.0);
            t.step(FRAME, &mut ui);
            t.settle(&mut ui);
            let at = t.find(name).at(*x, *y);
            let rest: Vec<String> = look(&t, &hit).0.into_iter().map(|s| s.0).collect();
            t.move_to(at);
            t.settle(&mut ui);
            for to in [1.5f32, 0.75, 1.0] {
                t.ui.customize_theme(move |t| *t = t.clone().scaled(to));
                k.set(to);
                for _ in 0..12 {
                    t.step(FRAME, &mut ui);
                    for (name, _, r) in look(&t, &hit).0 {
                        assert!(r.x.is_finite() && r.y.is_finite() && r.w < 1001.0 && r.h < 1000.0, "{which:?} {to} {name:?}: {r:?}");
                    }
                }
                t.settle(&mut ui);
                assert_eq!(t.idle(1.0, &mut ui), 0, "{which:?} {to} {deed:?}");
                let now = look(&t, &hit);
                let mut fresh = window(size.x, size.y, to, Scheme::Dark, 1.0);
                fresh.step(FRAME, &mut ui);
                fresh.settle(&mut ui);
                fresh.move_to(at);
                fresh.settle(&mut ui);
                let new = look(&fresh, &hit);
                assert_eq!((now.0.len(), now.1), (new.0.len(), new.1), "{which:?} {to} {deed:?}");
                for ((name, value, a), (other, own, b)) in now.0.iter().zip(&new.0) {
                    assert_eq!((name, value), (other, own), "{which:?} {to} {deed:?}");
                    // A tooltip gets wider with its numbers, but not narrower again.
                    let slack = if rest.contains(name) { 1.01 } else { 9.0 * to };
                    let same = near(a.y, b.y) && near(a.h, b.h) && (a.x - b.x).abs() <= slack && a.w >= b.w - 1.01 && a.w <= b.w + slack;
                    assert!(same, "{which:?} {to} {deed:?} {name:?}: {a:?} and {b:?}");
                }
            }
        }
    }
}

#[test]
fn strange_scales_do_no_harm() {
    for v in [f32::NAN, 0.0, f32::INFINITY, -3.0, 1.0e9] {
        for set in [|t: &mut Theme, v: f32| t.scale = v, |t: &mut Theme, v: f32| *t = t.clone().scaled(v)] {
            let (hit, which) = (Cell::new(None), Cell::new(PAGES[0]));
            let mut t = Harness::new(500.0, 400.0);
            t.ui.customize_theme(move |t| set(t, v));
            let mut ui = |ui: &mut Ui| {
                hit.set(None);
                ui.push_id(which.get() as usize, |ui| page(ui, which.get(), 1.0, &hit));
            };
            for p in PAGES {
                which.set(p);
                t.step(FRAME, &mut ui);
                for deed in deeds(p) {
                    if let Point(name, x, y) = deed {
                        t.move_to(t.id_of(name).and_then(|i| t.ui.rect_of(i)).unwrap_or_default().at(*x, *y));
                    }
                    (0..12).for_each(|_| t.step(FRAME, &mut ui));
                    for (name, _, r) in look(&t, &hit).0 {
                        assert!(r.x.is_finite() && r.y.is_finite() && r.w.is_finite() && r.h.is_finite(), "{p:?} {v} {name:?}: {r:?}");
                    }
                }
                t.settle(&mut ui);
                // What the page before has left behind is thrown away after a while.
                t.idle(5.0, &mut ui);
                assert_eq!(t.idle(1.0, &mut ui), 0, "{p:?} {v}");
            }
            t.snapshot();
        }
    }
}

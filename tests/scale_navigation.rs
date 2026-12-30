//! Navigation, floating things, toasts, docks and pickers in a theme that was made larger or
//! smaller.
use std::cell::RefCell;
use std::path::PathBuf;
use synex_ui::{prelude::*, testing::Harness};

const NONE: Modifiers = Modifiers::NONE;
const FRAME: f32 = 1.0 / 60.0;

fn scaled(ui: &mut Ui, k: f32, f: impl FnOnce(&mut Ui)) {
    ui.with_theme(move |t| *t = t.clone().scaled(k), f);
}
/// A window in which everything has the scale `k`, also what lies above the page.
fn window(w: f32, h: f32, k: f32) -> Harness {
    let mut t = Harness::new(w, h);
    t.ui.set_scheme(Scheme::Dark);
    t.ui.customize_theme(move |t| *t = t.clone().scaled(k));
    t
}
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.01
}
fn column(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    Container::new(Style::column().fill().padding(20.0).gap(12.0).align(Align::Stretch)).show(ui, f);
}
/// Until pictures and wallpapers are there. No time passes meanwhile.
fn load(t: &mut Harness, ui: &mut dyn FnMut(&mut Ui)) {
    for _ in 0..3000 {
        t.step(0.0, ui);
        if t.semantics().iter().all(|s| s.value.as_deref() != Some("loading")) && !t.ui.background_loading() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    t.settle(ui);
}
fn picture() -> Image {
    Image::from_rgba(64, 48, (0..64 * 48).flat_map(|i| [(i % 64) as u8 * 4, (i / 64) as u8 * 5, 120, 255]).collect::<Vec<u8>>()).unwrap()
}
fn wall(name: &str) -> PathBuf {
    format!("assets/wallpapers/{name}.jpg").into()
}

// --- Everything, in a large theme and on a dense screen --------------------------------

struct State {
    page: usize,
    step: usize,
    dot: usize,
    sections: AccordionOpen,
    open: [bool; 4],
    card: usize,
    split: [f32; 3],
    dial: [bool; 2],
    apart: bool,
    panels: [bool; 4],
    capsule: bool,
    bg: Background,
    own: Vec<PathBuf>,
}
impl State {
    fn new() -> Self {
        State {
            page: 4,
            step: 1,
            dot: 1,
            sections: AccordionOpen::default().with("one"),
            open: [true, false, true, true],
            card: 1,
            split: [0.4, 0.5, 0.0],
            dial: [false; 2],
            apart: false,
            panels: [true; 4],
            capsule: true,
            bg: Background::file(wall("dunes")),
            own: vec![wall("petals"), "nowhere/gone.jpg".into()],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Page {
    Paths,
    Steps,
    Folds,
    Cards,
    Splits,
    Toasts,
    Docks,
    Dials,
    Panels,
    Buttons,
    Walls,
}
const PAGES: [Page; 11] =
    [Page::Paths, Page::Steps, Page::Folds, Page::Cards, Page::Splits, Page::Toasts, Page::Docks, Page::Dials, Page::Panels, Page::Buttons, Page::Walls];

/// All widgets. Lengths that a program would give are multiplied by `k`, those of the widgets
/// are left to the theme.
fn page(ui: &mut Ui, which: Page, k: f32, s: &mut State) {
    let own = |v: f32| v * k;
    let page = || Container::new(Style::column().fill().padding(own(24.0)).gap(own(16.0)).align(Align::Stretch));
    let line = |id: &str| Node::new(Id::new(id), Style::row().gap(own(16.0)).align(Align::Center));
    let wide = |id: &str, w: f32| Node::new(Id::new(id), Style::column().width(own(w)).align(Align::Stretch));
    match which {
        Page::Paths => page().show(ui, |ui| {
            Breadcrumb::new([BreadcrumbItem::new("Home 主页").icon(icons::HOME), "Documents".into(), "报告 gjpqy".into()]).show(ui);
            Pagination::new(20).show(ui, &mut s.page);
            PageDots::new(6).show(ui, &mut s.dot);
            PageDots::new(4).backdrop().label("Backdrop").show(ui, &mut s.dot);
            ui.add(line("links"), |ui| {
                Link::new("Link 链接 gjpqy").show(ui);
                Link::new("Outside").icon(icons::STAR).external().show(ui);
                Link::new("Given").font(TextStyle::new(own(11.0), 500)).icon(icons::STAR).show(ui);
            });
            ui.add(wide("tools", 180.0), |ui| {
                Toolbar::new().show(ui, |t| (0..8).for_each(|i| _ = t.button(icons::STAR, format!("Tool {i} 工具"))));
            });
            ui.add(wide("very", 120.0), |ui| Breadcrumb::new(["Folded one", "A very long name of the last place 很长"]).show(ui));
        }),
        Page::Steps => page().show(ui, |ui| {
            let items = || {
                let a = StepsItem::new("Account 账户").description("Who are you 你是谁");
                [a, StepsItem::new("Pay 付款").icon(icons::STAR).description("How gjpqy"), StepsItem::new("Broken 坏").failed(true)]
            };
            Steps::new(items()).clickable().show(ui, &mut s.step);
            ui.add(wide("narrow", 190.0), |ui| Steps::new(["Account 账户", "Payment 付款", "Address", "Delivery", "Done"]).show(ui, &mut 1));
            Steps::new(items()).vertical().id(Id::new("tall")).show(ui, &mut s.step);
        }),
        Page::Folds => page().show(ui, |ui| {
            Collapsible::new("Notes 备注 gjpqy").subtitle("Second line 第二行").value("Value 值").icon(icons::FILE).show(ui, &mut s.open[0], |ui| ui.label("Inside 里面"));
            Collapsible::new("Tile 图块").icon_tile(icons::BLUETOOTH, Color::hex(0x0A84FF)).show(ui, &mut s.open[1], |ui| {
                ui.label("Inside tile");
                ui.label("Another");
            });
            Collapsible::new("Plain 普通").plain().value("12").icon(icons::STAR).show(ui, &mut s.open[2], |ui| ui.label("Inside plain"));
            Accordion::new().show(ui, &mut s.sections, |a| {
                a.section(Collapsible::new("Sound 声音").icon_tile(icons::BELL, Color::hex(0xFF9F0A)).key("one"), |ui| {
                    ui.label("Loud 大声");
                    ui.label("Quiet");
                });
                a.section(Collapsible::new("Wi-Fi").subtitle("On").icon(icons::WIFI), |ui| ui.label("Network"));
            });
            ui.collapse("free", s.open[3], |ui| {
                ui.label("Free one");
                ui.label("Free two");
            });
        }),
        Page::Cards => page().show(ui, |ui| {
            let card = |ui: &mut Ui, i: usize| ui.label(format!("Card {i} 卡片"));
            Carousel::new(5).label("Cards").show(ui, &mut s.card, card);
            Carousel::new(3).label("Own").card_height(own(70.0)).card_gap(own(6.0)).peek(own(10.0)).radius(own(6.0)).show(ui, &mut 1, card);
            ui.add(Node::new(Id::new("pictures"), Style::row().gap(own(12.0)).height(own(120.0))), |ui| {
                ImageView::new(&picture()).label("Picture").zoomable().clickable().grow(1.0).height(Len::FULL).show(ui);
                ImageView::file("nowhere/missing.jpg").label("Missing").grow(1.0).height(Len::FULL).show(ui);
            });
            Waveform::new(0.6).show(ui);
            Waveform::new(0.8).bars(9).scale(own(2.0)).label("Large").show(ui);
        }),
        Page::Splits => page().show(ui, |ui| {
            let [a, b, c] = &mut s.split;
            Split::horizontal().label("Outer").show(
                ui,
                a,
                |ui| {
                    Split::vertical().label("Inner").collapsible(true, true).show(
                        ui,
                        b,
                        |ui| ui.scroll(|ui| (0..20).for_each(|i| ui.label(format!("Row {i} 行")))),
                        |ui| ui.label("Below 下面"),
                    );
                },
                |ui| {
                    Split::horizontal().collapsible(true, false).label("Shut").show(ui, c, |ui| ui.label("Hidden"), |ui| {
                        ScrollArea::horizontal().show(ui, |ui| (0..12).for_each(|i| ui.label(format!("Column {i}"))));
                    });
                },
            );
        }),
        Page::Toasts => page().show(ui, |ui| {
            if ui.button("Load").clicked() {
                ui.show_toast(Toast::loading("Loading 加载").persistent());
                ui.show_toast(Toast::danger("Failed 失败").description("Why it failed\n第二行 gjpqy").persistent());
                ui.show_toast(Toast::info("Upload").progress(0.4).persistent());
            }
            if ui.button("More").clicked() {
                ui.show_toast(Toast::success("Saved 已保存 gjpqy").description("One line").action("Undo 撤销").persistent());
            }
        }),
        Page::Docks => {
            page().show(ui, |ui| {
                Dock::new().id(Id::new("small")).tile_size(own(32.0)).magnification(1.0).show(ui, |d| {
                    d.add(DockItem::new(icons::CODE, "Code", Color::hex(0x333333)).running(true));
                    d.separator();
                    d.add(DockItem::picture(picture(), "Shot").badge("7"));
                });
            });
            for (side, id) in [(Side::Bottom, "bottom"), (Side::Left, "left")] {
                Dock::new().side(side).floating().id(Id::new(id)).show(ui, |d| {
                    d.add(DockItem::new(icons::HOME, format!("Home {id}"), Color::hex(0x2F80ED)).running(true));
                    d.add(DockItem::new(icons::MAIL, format!("Mail {id}"), Color::hex(0x20A050)).badge("128"));
                    d.separator();
                    d.add(DockItem::new(icons::STAR, format!("Star {id}"), Color::hex(0xE0A020)).badge(""));
                });
            }
        }
        Page::Dials => page().show(ui, |ui| {
            if ui.button("Split").clicked() {
                s.apart = !s.apart;
            }
            LiquidToolbar::new().item(icons::SHARE, "Share").item(icons::HEART, "Like").item(icons::CHECK, "Ready").detached(s.apart).show(ui);
            ui.spacer();
            ui.add(line("dials"), |ui| {
                SpeedDial::new(icons::EDIT, "Side").side(Side::Right).diameter(own(40.0)).action(icons::EDIT, "Pen").action(icons::STAR, "Mark").show(ui, &mut s.dial[0]);
                ui.spacer();
                SpeedDial::new(icons::PLUS, "New").action(icons::EDIT, "Note 笔记 gjpqy").action(icons::CAMERA, "Photo").show(ui, &mut s.dial[1]);
            });
        }),
        Page::Panels => {
            FloatingPanel::new("Tools 工具 gjpqy").icon(icons::SETTINGS).place(FloatPlace::TopLeft).collapsible(FloatCollapse::Header).show(ui, &mut s.panels[0], |ui| {
                ui.button("Inside 里面");
                ui.label("Second");
            });
            let long = FloatingPanel::new("Long").id(Id::new("long")).place(FloatPlace::TopRight).size(own(220.0), own(260.0)).collapsible(FloatCollapse::Bubble).icon(icons::STAR);
            let foot = |ui: &mut Ui| {
                ui.button("OK 好");
                ui.button("Cancel");
            };
            long.footer(foot).show(ui, &mut s.panels[1], |ui| (0..16).for_each(|i| ui.label(format!("Line {i} 行"))));
            let bare = FloatingPanel::new("Bare").id(Id::new("bare")).place(FloatPlace::BottomLeft).header(|ui| ui.label("Own head 自己的"));
            bare.show(ui, &mut s.panels[2], |ui| ui.label("Bare body"));
            FloatingPanel::new("").id(Id::new("grip")).place(FloatPlace::BottomRight).closable(false).show(ui, &mut s.panels[3], |ui| ui.label("Without title"));
        }
        Page::Buttons => {
            FloatingButton::new(icons::PLUS, "Small").small().place(FloatPlace::TopLeft).badge(Badge::count(3)).show(ui);
            FloatingButton::new(icons::EDIT, "Write 写 gjpqy").extended(true).place(FloatPlace::Top).show(ui);
            FloatingButton::new(icons::MIC, "Large").large().prominent().place(FloatPlace::TopRight).progress(0.6).show(ui);
            FloatingButton::new(icons::STAR, "Actions").place(FloatPlace::BottomRight).action(icons::EDIT, "Note 笔记").action(icons::CAMERA, "Photo").show(ui);
            FloatingButton::new(icons::STAR, "Wide large").large().extended(true).place(FloatPlace::Right).show(ui);
            Capsule::text("Listening 正在听").icon(icons::MIC).wave(Waveform::new(0.6)).show(ui, s.capsule);
            Capsule::text("Second 第二 gjpqy").id(Id::new("second")).show(ui, s.capsule);
            Capsule::new().id(Id::new("third")).place(FloatPlace::Center).height(own(50.0)).show_with(ui, s.capsule, |ui| {
                ui.label("Own");
                ui.label("Content 内容");
            });
        }
        Page::Walls => ui.scroll(|ui| {
            let files = [wall("dusk-lake"), wall("dunes")];
            WallpaperPicker::new().files(&files).recent(&mut s.own).show(ui, &mut s.bg);
        }),
    }
}
/// What is clicked before a picture is taken, one after the other. After a `~` it is only
/// pointed at, and `+` means that files are held over the window.
fn deeds(which: Page) -> &'static [&'static str] {
    match which {
        Page::Paths => &["6", "~6", "…"],
        Page::Steps => &["Account 账户"],
        Page::Folds => &["Tile 图块", "Wi-Fi", "~Wi-Fi"],
        Page::Cards => &["~Cards"],
        Page::Splits => &["~Shut"],
        Page::Toasts => &["Load", "More", "~Saved 已保存 gjpqy"],
        Page::Docks => &["~Home bottom"],
        Page::Dials => &["Split", "New"],
        Page::Panels => &["Collapse", "Tools 工具 gjpqy"],
        Page::Buttons => &["Actions"],
        Page::Walls => &["gone", "~petals", "+"],
    }
}
fn act(t: &mut Harness, deed: &str, ui: &mut dyn FnMut(&mut Ui)) {
    if deed == "+" {
        t.event(Event::FileHovered("a.png".into()));
    } else if let Some(name) = deed.strip_prefix('~') {
        t.move_to(t.find(name).center());
    } else if !deed.is_empty() {
        t.click(deed, ui);
        t.move_to(vec2(-50.0, -50.0));
    }
    load(t, ui);
}
/// Widgets from elsewhere: tooltips, and what the wallpaper picker is made of.
const FOREIGN: [&str; 0] = [];

/// How much of what two pictures show around a widget is not the same, from 0 to 1. A pixel is
/// compared with those around it, for an edge may lie half a pixel further.
fn unlike(a: &Image, at: Rect, b: &Image, to: Rect) -> f32 {
    let size = at.size().min(to.size());
    let px = |i: &Image, x: i32, y: i32| -> Option<[i32; 3]> {
        let (w, h) = (i.width() as i32, i.height() as i32);
        let n = (0..w).contains(&x).then_some(())?;
        (0..h).contains(&y).then_some(n)?;
        let n = ((y * w + x) * 4) as usize;
        Some([i.pixels()[n] as i32, i.pixels()[n + 1] as i32, i.pixels()[n + 2] as i32])
    };
    let far = |a: [i32; 3], b: [i32; 3]| (0..3).map(|c| (a[c] - b[c]).abs()).max().unwrap();
    let (mut bad, mut all) = (0, 0);
    for y in 0..size.y as i32 {
        for x in 0..size.x as i32 {
            let Some(p) = px(a, at.x as i32 + x, at.y as i32 + y) else { continue };
            let around = (-1..=1).flat_map(|v| (-1..=1).map(move |u| (u, v)));
            let best = around.filter_map(|(u, v)| px(b, to.x as i32 + x + u, to.y as i32 + y + v)).map(|q| far(p, q)).min();
            let Some(best) = best else { continue };
            all += 1;
            bad += (best > 48) as i32;
        }
    }
    bad as f32 / all.max(1) as f32
}

/// The same page with the theme at 1 on a screen with `k` pixels per point, and with the theme
/// at `k` on a plain screen. Whatever does not follow the theme is of another size in the second.
fn like_a_dense_screen(which: Page) {
    let size = if which == Page::Walls { vec2(760.0, 1000.0) } else { vec2(760.0, 640.0) };
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("scale_navigation");
    std::fs::create_dir_all(&dir).unwrap();
    for (scheme, k) in [(Scheme::Dark, 1.5f32), (Scheme::Light, 0.75)] {
        let see = |mut t: Harness, theme: f32, name: &str| {
            t.ui.set_scheme(scheme);
            t.ui.set_material(if scheme == Scheme::Dark { Color::hex(0x24262C) } else { Color::hex(0xE4E6EC) });
            t.ui.customize_theme(move |t| *t = t.clone().scaled(theme));
            t.background(Background::color(Color::hex(0x808488)));
            let s = RefCell::new(State::new());
            let mut ui = |ui: &mut Ui| page(ui, which, theme, &mut s.borrow_mut());
            t.step(FRAME, &mut ui);
            load(&mut t, &mut ui);
            let mut seen = Vec::new();
            for deed in std::iter::once("").chain(deeds(which).iter().copied()) {
                act(&mut t, deed, &mut ui);
                let part = |id: Id| t.ui.rect_of(id).zip(t.ui.visible_rect(id)).filter(|(r, v)| !r.is_empty() && near(r.w, v.w) && near(r.h, v.h));
                let place = |s: &Semantics| part(t.id_of(&s.label)?).map(|(r, _)| Rect::from_min_size(r.min() * (k / theme), r.size() * (k / theme)));
                let all: Vec<_> = t.semantics().iter().map(|s| (s.label.to_string(), place(s))).collect();
                t.save_png(dir.join(format!("{which:?}-{k}-{name}-{}.png", seen.len())));
                seen.push((all, t.snapshot()));
            }
            // What moves by itself never rests.
            if !matches!(which, Page::Cards | Page::Buttons | Page::Toasts) {
                t.run(3.0, &mut ui);
                assert_eq!(t.idle(1.0, &mut ui), 0, "{which:?} at {theme}");
            }
            seen
        };
        let dense = see(Harness::with_scale(size.x, size.y, k), 1.0, "dense");
        let large = see(Harness::new(size.x * k, size.y * k), k, "large");
        for (n, ((a, before), (b, after))) in dense.iter().zip(&large).enumerate() {
            let names = |v: &[(String, Option<Rect>)]| v.iter().map(|v| v.0.clone()).collect::<Vec<_>>();
            assert_eq!(names(a), names(b), "{which:?} {k} {n}");
            for ((name, a), (_, b)) in a.iter().zip(b) {
                let (Some(a), Some(b)) = (a, b) else { continue };
                if FOREIGN.contains(&&**name) {
                    continue;
                }
                let (d, u) = (a.size() - b.size(), unlike(before, a.expand(6.0 * k), after, b.expand(6.0 * k)));
                assert!(d.x.abs().max(d.y.abs()) < 2.1, "{which:?} {k} {n} {name:?}: {a:?} and {b:?}");
                assert!(u < 0.04, "{which:?} {k} {n} {name:?} looks different: {u}");
            }
            // Where nothing keeps its distance to the window, the whole picture is the same.
            let all = Rect::from_min_size(Vec2::ZERO, before.size());
            let u = unlike(before, all, after, all);
            let apart = matches!(which, Page::Toasts | Page::Docks | Page::Panels | Page::Buttons | Page::Walls);
            assert!(apart || u < 0.004, "{which:?} {k} {n} looks different: {u}");
        }
    }
}
macro_rules! pages {
    ($($name:ident $page:ident;)*) => { $(#[test] fn $name() { like_a_dense_screen(Page::$page); })* };
}
pages! {
    paths_follow_the_theme Paths;
    steps_follow_the_theme Steps;
    sections_follow_the_theme Folds;
    cards_follow_the_theme Cards;
    splits_follow_the_theme Splits;
    toasts_follow_the_theme Toasts;
    docks_follow_the_theme Docks;
    dials_follow_the_theme Dials;
    panels_follow_the_theme Panels;
    floating_buttons_follow_the_theme Buttons;
    the_wallpaper_picker_follows_the_theme Walls;
}

/// At other scales, too, no text is shortened and nothing is left out.
#[test]
fn everything_keeps_its_proportions() {
    for which in PAGES.into_iter().filter(|p| *p != Page::Walls) {
        let sizes = |k: f32| {
            let mut t = window(760.0 * k, 640.0 * k, k);
            let s = RefCell::new(State::new());
            let mut ui = |ui: &mut Ui| page(ui, which, k, &mut s.borrow_mut());
            t.step(FRAME, &mut ui);
            load(&mut t, &mut ui);
            deeds(which).iter().filter(|d| !d.starts_with('~')).for_each(|d| act(&mut t, d, &mut ui));
            t.semantics().iter().map(|s| (s.label.to_string(), t.ui.rect_of(t.id_of(&s.label).unwrap()).unwrap_or_default().size())).collect::<Vec<_>>()
        };
        let plain = sizes(1.0);
        for k in [0.6, 2.0] {
            let other = sizes(k);
            assert_eq!(plain.len(), other.len(), "{which:?} {k}");
            for ((name, a), (_, b)) in plain.iter().zip(&other) {
                let d = *a * k - *b;
                assert!(FOREIGN.contains(&&**name) || d.x.abs().max(d.y.abs()) < 1.0 + 1.6 * k, "{which:?} {k} {name:?}: {a:?} and {b:?}");
            }
        }
    }
}

#[test]
fn sizes_of_the_design_follow_and_given_ones_stay() {
    let mut links = (Vec2::ZERO, Vec2::ZERO);
    for k in [1.0, 0.75, 1.5, 2.0] {
        let mut t = Harness::new(1200.0, 1100.0);
        let rects = RefCell::new([Rect::ZERO; 4]);
        let mut ui = |ui: &mut Ui| {
            scaled(ui, k, |ui| {
                let (mut free, mut tight) = (Rect::ZERO, Rect::ZERO);
                column(ui, |ui| {
                    let line = |ui: &mut Ui, key: &str, f: &mut dyn FnMut(&mut Ui)| ui.add(Node::new(Id::new(key), Style::row().gap(12.0).align(Align::Start)), |ui| f(ui));
                    line(ui, "docks", &mut |ui| {
                        Dock::new().show(ui, |d| _ = d.item(icons::HOME, "Tile", Color::hex(0x2F80ED)));
                        Dock::new().id(Id::new("own")).tile_size(32.0).show(ui, |d| _ = d.item(icons::HOME, "Tile 32", Color::hex(0x2F80ED)));
                        SpeedDial::new(icons::PLUS, "Dial").action(icons::EDIT, "Pen").show(ui, &mut false);
                        SpeedDial::new(icons::PLUS, "Dial 40").diameter(40.0).action(icons::EDIT, "Pen").show(ui, &mut false);
                        Waveform::new(0.0).label("Wave").show(ui);
                        Waveform::new(0.0).scale(2.0).label("Wave 2").show(ui);
                    });
                    Carousel::new(3).hide_dots().label("Cards").show(ui, &mut 0, |_, _| {});
                    Carousel::new(3).hide_dots().label("Cards 70").card_height(70.0).show(ui, &mut 0, |_, _| {});
                    // Lists and sections, with the gap and the padding of the design and with others.
                    line(ui, "lists", &mut |ui| {
                        for (key, gap) in [("free", None), ("chosen", Some(4.0)), ("ten", Some(10.0))] {
                            let area = ScrollArea::vertical().content(|s| gap.map_or(s.clone(), |g| s.gap(g)));
                            ui.add(Node::new(Id::new(key), Style::column().size(80.0, 60.0)), |ui| {
                                area.show(ui, |ui| {
                                    for i in 0..2 {
                                        ui.leaf(Node::new(Id::new((key, i)), Style::row().height(9.0)));
                                    }
                                });
                            });
                        }
                    });
                    line(ui, "folds", &mut |ui| {
                        Accordion::new().width(200.0).show(ui, &mut AccordionOpen::default(), |a| free = a.section("Free", |_| {}).rect);
                        Accordion::new().id(Id::new("tight")).padding(3.0).width(200.0).show(ui, &mut AccordionOpen::default(), |a| tight = a.section("Tight", |_| {}).rect);
                    });
                    line(ui, "links", &mut |ui| {
                        Link::new("Link").show(ui);
                        Link::new("Link 11").font(TextStyle::new(11.0, 500)).show(ui);
                    });
                    Split::horizontal().label("Bar").height(60.0).show(ui, &mut 0.5, |_| {}, |_| {});
                    Split::horizontal().label("Bar 20").divider(20.0).height(60.0).show(ui, &mut 0.5, |_| {}, |_| {});
                });
                Capsule::text("Capsule").icon(icons::MIC).show(ui, true);
                Capsule::text("Capsule 50").id(Id::new("own capsule")).height(50.0).show(ui, true);
                FloatingButton::new(icons::PLUS, "Button").place(FloatPlace::Right).show(ui);
                let panel = FloatingPanel::new("Panel").place(FloatPlace::BottomLeft).show(ui, &mut true, |_| {}).rect;
                let own = FloatingPanel::new("Panel 220").place(FloatPlace::BottomRight).size(220.0, 160.0).show(ui, &mut true, |_| {}).rect;
                *rects.borrow_mut() = [free, tight, panel, own];
            });
        };
        t.step(FRAME, &mut ui);
        t.settle(&mut ui);
        let size = |name: &str| t.find(name).size();
        let is = |name: &str, w: f32, h: f32| assert!(near(size(name).x, w) && near(size(name).y, h), "{name} at {k}: {:?}, not {w} x {h}", size(name));
        is("Tile", 48.0 * k, 48.0 * k);
        is("Tile 32", 32.0, 32.0);
        is("Dial", 56.0 * k, 56.0 * k);
        is("Dial 40", 40.0, 40.0);
        is("Button", 56.0 * k, 56.0 * k);
        assert!((size("Wave 2").x - 178.0).abs() < 3.0 && (size("Wave").x - 89.0 * k).abs() < 2.0, "{k}: {:?} {:?}", size("Wave"), size("Wave 2"));
        is("Cards", 1160.0, 200.0 * k);
        is("Cards 70", 1160.0, 70.0);
        assert!(near(size("Capsule").y, 38.0 * k) && near(size("Capsule 50").y, 50.0), "{k}: {:?} {:?}", size("Capsule"), size("Capsule 50"));
        assert!(near(size("Bar 20").x, 20.0) && near(size("Bar").x, 14.0 * k), "{k}: {:?}", size("Bar"));
        if k == 1.0 {
            links = (size("Link"), size("Link 11"));
        }
        let (free, given) = (links.0 * k - size("Link"), links.1 - size("Link 11"));
        assert!(free.x.abs().max(free.y.abs()) < 2.5 && given.x.abs().max(given.y.abs()) < 1.01, "{k}: {free:?} {given:?}");
        let gap = |key: &str| t.ui.rect_of(Id::new((key, 1))).unwrap().y - t.ui.rect_of(Id::new((key, 0))).unwrap().bottom();
        // Whoever writes the number of the design gets that number.
        assert!(near(gap("free"), 10.0 * k) && near(gap("chosen"), 4.0) && near(gap("ten"), 10.0), "{k}: {} {} {}", gap("free"), gap("chosen"), gap("ten"));
        let [free, tight, panel, own] = *rects.borrow();
        assert!(near(200.0 - free.w, 12.0 * k) && near(200.0 - tight.w, 6.0), "{k}: {free:?} {tight:?}");
        assert!(near(panel.w, 280.0 * k) && near(own.w, 220.0) && near(own.h, 160.0), "{k}: {panel:?} {own:?}");
    }
}

#[test]
fn a_toast_is_as_wide_as_asked() {
    // Beside the text there is room for the icon and the padding, which follow the theme.
    let text = |k: f32, options: Option<ToastOptions>| {
        let mut t = window(900.0, 500.0, k);
        let mut ui = |ui: &mut Ui| {
            if let Some(o) = &options {
                ui.set_toast_options(o.clone());
            }
            if ui.time() < 0.02 {
                ui.show_toast(Toast::info("A title 标题 gjpqy").persistent());
            }
        };
        t.step(FRAME, &mut ui);
        t.settle(&mut ui);
        t.find("A title 标题 gjpqy").w
    };
    let own = |width: f32| Some(ToastOptions { width, ..Default::default() });
    assert!(near(text(1.5, None), text(1.0, None) * 1.5), "{} {}", text(1.5, None), text(1.0, None));
    let (a, b) = (text(1.0, own(300.0)), text(1.5, own(300.0)));
    assert!((300.0 - b - (300.0 - a) * 1.5).abs() < 2.0, "{a} {b}");
}

// --- The pointer ------------------------------------------------------------------------

#[test]
fn the_pointer_hits_what_is_drawn() {
    for k in [0.75, 1.0, 1.5] {
        let mut t = window(900.0, 700.0, k);
        let state = RefCell::new((4usize, 2usize, 1usize, AccordionOpen::default(), 0usize, 0.5f32));
        let hits = RefCell::new(Vec::<String>::new());
        let mut ui = |ui: &mut Ui| {
            let (page, step, dot, open, card, share) = &mut *state.borrow_mut();
            column(ui, |ui| {
                Pagination::new(9).show(ui, page);
                Steps::new(["One 一", "Two 二", "Three 三"]).clickable().show(ui, step);
                PageDots::new(6).show(ui, dot);
                Accordion::new().show(ui, open, |a| _ = a.section("Section 章节", |ui| ui.label("Inside")));
                Dock::new().magnification(1.0).show(ui, |d| {
                    for name in ["Left", "Right"] {
                        if d.item(icons::HOME, name, Color::hex(0x2F80ED)).clicked() {
                            hits.borrow_mut().push(name.into());
                        }
                    }
                });
                Carousel::new(4).card_height(60.0).label("Cards").show(ui, card, |_, _| {});
                Split::horizontal().label("Bar").height(60.0).show(ui, share, |_| {}, |_| {});
                if ui.link("Link 链接").clicked() {
                    hits.borrow_mut().push("Link".into());
                }
            });
        };
        t.step(FRAME, &mut ui);
        t.settle(&mut ui);
        // A number is hit up to its edge, and not in the gap behind it.
        for (name, page) in [("4", 3), ("6", 5)] {
            state.borrow_mut().0 = 4;
            t.settle(&mut ui);
            let r = t.find(name);
            assert!(near(r.h, 36.0 * k) && r.w >= r.h, "{k}: {r:?}");
            for x in [r.x + 1.5, r.right() - 1.5] {
                state.borrow_mut().0 = 4;
                t.settle(&mut ui);
                t.click_at(vec2(x, r.center().y), &mut ui);
                assert_eq!(state.borrow().0, page, "{k} {name} {x}");
            }
        }
        for i in [1usize, 0] {
            let at = t.find(["One 一", "Two 二", "Three 三"][i]);
            t.click_at(at.center(), &mut ui);
            assert_eq!(state.borrow().1, i, "{k}");
        }
        let dots = t.find("Page");
        for i in [5usize, 0, 3] {
            t.click_at(dots.center() + vec2((i as f32 - 2.5) * 16.0 * k, 0.0), &mut ui);
            t.settle(&mut ui);
            assert_eq!(state.borrow().2, i, "{k}: {dots:?}");
        }
        // The arrow at the end of a section opens it, down to its last line of pixels.
        let r = t.find("Section 章节");
        t.click_at(vec2(880.0 - 20.0 * k, r.center().y + 18.0 * k), &mut ui);
        t.settle(&mut ui);
        assert!(state.borrow().3.is_open("Section 章节"), "{k}: {r:?}");
        for name in ["Left", "Right"] {
            let r = t.find(name);
            t.click_at(r.min() + Vec2::splat(2.0), &mut ui);
            t.click_at(r.max() - Vec2::splat(2.0), &mut ui);
            t.settle(&mut ui);
        }
        assert_eq!(*hits.borrow(), ["Left", "Left", "Right", "Right"], "{k}");
        t.move_to(t.find("Cards").center());
        t.settle(&mut ui);
        let next = t.find("Next");
        t.click_at(vec2(next.right() - 2.0, next.center().y), &mut ui);
        t.settle(&mut ui);
        assert_eq!(state.borrow().4, 1, "{k}: {next:?}");
        // The divider keeps to the pointer.
        let bar = t.find("Bar").center();
        t.drag(bar, bar + vec2(86.0, 0.0), &mut ui);
        t.settle(&mut ui);
        assert!(near(t.find("Bar").center().x, bar.x + 86.0), "{k}: {bar:?} {:?}", t.find("Bar"));
        let link = t.find("Link 链接");
        t.click_at(vec2(link.right() - 1.5, link.bottom() - 1.5), &mut ui);
        assert_eq!(hits.borrow().last().map(|s| &**s), Some("Link"), "{k}");
    }
}

#[test]
fn drops_panels_and_toasts_are_hit_where_they_are_drawn() {
    for k in [0.75, 1.0, 1.5] {
        let mut t = window(1500.0, 800.0, k);
        let (picked, dial) = (RefCell::new(Vec::new()), RefCell::new(false));
        let (panel, open) = (RefCell::new(Rect::ZERO), RefCell::new(true));
        let mut ui = |ui: &mut Ui| {
            if ui.time() < 0.02 {
                ui.show_toast(Toast::info("Toast 提示").persistent());
            }
            column(ui, |ui| {
                ui.spacer();
                ui.add(Node::new(Id::new("middle"), Style::row().justify(Justify::Center)), |ui| {
                    let d = SpeedDial::new(icons::PLUS, "New").action(icons::EDIT, "Note 笔记").action(icons::CAMERA, "Photo").show(ui, &mut dial.borrow_mut());
                    picked.borrow_mut().extend(d.picked);
                });
            });
            let f = FloatingButton::new(icons::PLUS, "More").place(FloatPlace::BottomLeft).action(icons::EDIT, "First").action(icons::STAR, "Second").show(ui);
            picked.borrow_mut().extend(f.picked.map(|i| i + 10));
            let p = FloatingPanel::new("Panel 面板").at((300.0, 40.0)).collapsible(FloatCollapse::Header).show(ui, &mut open.borrow_mut(), |ui| ui.label("Inside"));
            *panel.borrow_mut() = p.rect;
        };
        t.step(FRAME, &mut ui);
        t.settle(&mut ui);
        // Both ends of a drop, and the name beside it.
        for (host, name, i) in [("New", "Photo", 1), ("New", "Note 笔记", 0), ("More", "Second", 11)] {
            for side in [-1.0, 1.0] {
                t.click(host, &mut ui);
                t.settle(&mut ui);
                let r = t.find(name);
                assert!(near(r.w, 44.0 * k) && near(r.h, 44.0 * k), "{k} {name}: {r:?}");
                t.click_at(r.center() + vec2(side * (22.0 * k - 2.0), 0.0), &mut ui);
                t.settle(&mut ui);
                assert_eq!(picked.borrow().last(), Some(&i), "{k} {name}");
            }
        }
        // The corner of a panel follows the hand.
        let before = *panel.borrow();
        assert!(near(before.w, 280.0 * k), "{k}: {before:?}");
        t.drag(before.max() - Vec2::splat(4.0), before.max() + vec2(56.0, 96.0), &mut ui);
        t.settle(&mut ui);
        let after = *panel.borrow();
        assert!(near(after.w, before.w + 60.0) && near(after.h, before.h + 100.0) && after.min() == before.min(), "{k}: {before:?} {after:?}");
        t.click("Collapse", &mut ui);
        t.settle(&mut ui);
        assert!(near(panel.borrow().h, 44.0 * k), "{k}: {:?}", panel.borrow());
        let close = t.find("Close");
        assert!(near(close.w, 28.0 * k), "{k}: {close:?}");
        t.click_at(close.min() + Vec2::splat(6.0 * k), &mut ui);
        t.settle(&mut ui);
        assert!(!*open.borrow(), "{k}");
        // So does the small cross of a toast, which shows up under the pointer.
        t.move_to(t.find("Toast 提示").center());
        t.settle(&mut ui);
        let cross = t.find("Close");
        t.click_at(cross.center() + vec2(cross.w * 0.5 - 1.5, 0.0), &mut ui);
        t.settle(&mut ui);
        assert!(t.get("Toast 提示").is_none(), "{k}");
        assert_eq!(t.idle(1.0, &mut ui), 0, "{k}");
    }
}

#[test]
fn tiles_of_the_wallpaper_picker_are_hit_where_they_are_drawn() {
    for k in [0.75, 1.5] {
        let mut t = window(800.0 * k, 700.0 * k, k);
        let (bg, own) = (RefCell::new(Background::color(Color::BLACK)), RefCell::new(vec![PathBuf::from("nowhere/gone.jpg")]));
        let mut ui = |ui: &mut Ui| {
            let mut own = own.borrow_mut();
            let picker = WallpaperPicker::new().scenes([Scene::Silk, Scene::Orbs, Scene::Hills]).recent(&mut own).appearance(false).frameless();
            ui.scroll(|ui| picker.show(ui, &mut bg.borrow_mut()));
        };
        t.step(FRAME, &mut ui);
        load(&mut t, &mut ui);
        for (name, scene) in [("Orbs", Scene::Orbs), ("Hills", Scene::Hills)] {
            let r = t.find(name);
            // The picture with its name below.
            assert!(near(r.h, (r.w / 1.6).round() + 24.0 * k), "{k}: {r:?}");
            t.click_at(r.max() - Vec2::splat(3.0), &mut ui);
            load(&mut t, &mut ui);
            assert_eq!(bg.borrow().to_text(), Background::scene(scene).to_text(), "{k} {name}");
        }
        t.move_to(t.find("gone").center());
        t.settle(&mut ui);
        let cross = t.find("Remove");
        assert!(near(cross.w, 26.0 * k), "{k}: {cross:?}");
        t.click_at(cross.center() - vec2(cross.w * 0.5 - 2.0, 0.0), &mut ui);
        t.settle(&mut ui);
        assert!(own.borrow().is_empty(), "{k}");
    }
}

// --- Another scale ----------------------------------------------------------------------

/// Everything is opened first. Then the theme changes, and at the end it is as before.
#[test]
fn a_new_scale_while_everything_is_open() {
    for which in PAGES.into_iter().filter(|p| *p != Page::Walls) {
        let mut t = Harness::new(1200.0, 1100.0);
        let (k, s) = (RefCell::new(1.0f32), RefCell::new(State::new()));
        let mut ui = |ui: &mut Ui| page(ui, which, *k.borrow(), &mut s.borrow_mut());
        t.step(FRAME, &mut ui);
        load(&mut t, &mut ui);
        deeds(which).iter().filter(|d| !d.starts_with('~')).for_each(|d| act(&mut t, d, &mut ui));
        let see = |t: &Harness| t.semantics().iter().map(|s| (s.label.to_string(), t.ui.rect_of(t.id_of(&s.label).unwrap()).unwrap_or_default())).collect::<Vec<_>>();
        let first = see(&t);
        for to in [1.5f32, 0.75, 1.0] {
            t.ui.customize_theme(move |t| *t = t.clone().scaled(to));
            *k.borrow_mut() = to;
            for _ in 0..12 {
                t.step(FRAME, &mut ui);
                for (name, r) in see(&t) {
                    assert!(r.x.is_finite() && r.y.is_finite() && r.w < 1201.0 && r.h < 2000.0, "{which:?} {to} {name:?}: {r:?}");
                }
            }
            load(&mut t, &mut ui);
            let now = see(&t);
            // Of a list there may now be more or fewer lines.
            if which == Page::Splits && to != 1.0 {
                continue;
            }
            assert_eq!(first.len(), now.len(), "{which:?} {to}");
            for ((name, a), (_, b)) in first.iter().zip(&now) {
                if to == 1.0 {
                    assert!(near(a.x, b.x) && near(a.y, b.y) && near(a.w, b.w) && near(a.h, b.h), "{which:?} {name:?}: {a:?}, then {b:?}");
                } else if !FOREIGN.contains(&&**name) {
                    assert!((a.h * to - b.h).abs() < 1.0 + 1.6 * to || a.h > 200.0, "{which:?} {to} {name:?}: {a:?} and {b:?}");
                }
            }
        }
    }
}

#[test]
fn a_panel_the_user_has_pulled_keeps_its_proportions() {
    let mut t = Harness::new(1200.0, 900.0);
    let (k, rect) = (RefCell::new(1.0f32), RefCell::new(Rect::ZERO));
    let mut ui = |ui: &mut Ui| {
        scaled(ui, *k.borrow(), |ui| {
            let p = FloatingPanel::new("Panel").place(FloatPlace::TopLeft).show(ui, &mut true, |ui| (0..30).for_each(|i| ui.label(format!("Line {i} 行"))));
            *rect.borrow_mut() = p.rect;
        });
    };
    t.step(FRAME, &mut ui);
    t.settle(&mut ui);
    let corner = rect.borrow().max() - Vec2::splat(4.0);
    t.drag(corner, vec2(400.0, 300.0), &mut ui);
    t.settle(&mut ui);
    let pulled = *rect.borrow();
    assert!(near(pulled.right(), 404.0) && near(pulled.bottom(), 304.0), "{pulled:?}");
    for to in [2.0, 0.75, 1.0] {
        *k.borrow_mut() = to;
        // It has its new size at once, together with what is in it.
        t.step(FRAME, &mut ui);
        t.step(FRAME, &mut ui);
        let now = *rect.borrow();
        assert!(near(now.w, pulled.w * to) && near(now.h, pulled.h * to), "{to}: {pulled:?} {now:?}");
        t.settle(&mut ui);
        assert_eq!(rect.borrow().size(), now.size(), "{to}");
        assert_eq!(t.idle(1.0, &mut ui), 0, "{to}");
    }
}

/// A side that the program has chosen stays, also after the user has pulled it a little.
#[test]
fn a_panel_with_a_given_size_keeps_it() {
    let mut t = Harness::new(1200.0, 900.0);
    let (k, rect) = (RefCell::new(1.0f32), RefCell::new(Rect::ZERO));
    let mut ui = |ui: &mut Ui| {
        scaled(ui, *k.borrow(), |ui| {
            let p = FloatingPanel::new("Panel").place(FloatPlace::TopLeft).size(320.0, Len::Auto).show(ui, &mut true, |ui| (0..30).for_each(|i| ui.label(format!("Line {i} 行"))));
            *rect.borrow_mut() = p.rect;
        });
    };
    t.step(FRAME, &mut ui);
    t.settle(&mut ui);
    let corner = rect.borrow().max() - Vec2::splat(4.0);
    t.drag(corner, vec2(corner.x + 10.0, 300.0), &mut ui);
    t.settle(&mut ui);
    let pulled = *rect.borrow();
    assert!(near(pulled.w, 330.0), "{pulled:?}");
    for to in [1.5, 0.75, 1.0] {
        *k.borrow_mut() = to;
        t.settle(&mut ui);
        let now = *rect.borrow();
        assert!(near(now.w, 330.0) && near(now.h, pulled.h * to), "{to}: {pulled:?} {now:?}");
    }
}

/// The mark in the corner says where to pull, and the button in the other corner stays free.
#[test]
fn the_corner_of_a_panel_is_hit_where_it_is_drawn() {
    for k in [0.5, 0.75, 1.0, 1.5, 2.0, 3.0] {
        let mut t = window(1500.0, 1100.0, k);
        let (open, rect) = (RefCell::new(true), RefCell::new(Rect::ZERO));
        let mut ui = |ui: &mut Ui| {
            *rect.borrow_mut() = FloatingPanel::new("Panel").at((40.0, 40.0)).show(ui, &mut open.borrow_mut(), |ui| ui.label("Inside")).rect;
        };
        t.step(FRAME, &mut ui);
        t.settle(&mut ui);
        let before = *rect.borrow();
        // The middle of the arc, 5 points within a corner of 20.
        let mark = before.max() - Vec2::splat((20.0 - 15.0 * std::f32::consts::FRAC_1_SQRT_2) * k);
        t.drag(mark, mark + vec2(30.0, 40.0), &mut ui);
        t.settle(&mut ui);
        let now = *rect.borrow();
        assert!(near(now.w, before.w + 30.0) && near(now.h, before.h + 40.0), "{k}: {before:?} {now:?}");
        let cross = t.find("Close");
        t.click_at(cross.center() + vec2(6.0, -6.0) * k, &mut ui);
        t.settle(&mut ui);
        assert!(!*open.borrow(), "{k}: {cross:?}");
    }
}

/// The picture in the preview of the wallpaper picker fills it in every frame.
#[test]
fn the_wallpaper_preview_has_no_empty_part_at_a_new_scale() {
    let mut t = Harness::new(700.0, 900.0);
    let s = RefCell::new(State::new());
    s.borrow_mut().bg = Background::file(wall("dunes"));
    let mut ui = |ui: &mut Ui| page(ui, Page::Walls, 1.0, &mut s.borrow_mut());
    t.step(FRAME, &mut ui);
    load(&mut t, &mut ui);
    t.settle(&mut ui);
    for to in [1.5f32, 0.75, 1.0] {
        t.ui.customize_theme(move |t| *t = t.clone().scaled(to));
        for frame in 0..20 {
            t.step(FRAME, &mut ui);
            let (r, shot) = (t.find("Part of the picture to keep").expand(-3.0), t.snapshot());
            let (rows, columns) = (r.y as usize..r.bottom() as usize, r.x as usize..r.right() as usize);
            let line = |y: usize| &shot.pixels()[(y * shot.width() as usize + columns.start) * 4..][..columns.len() * 4];
            let black = rows.flat_map(|y| line(y).chunks(4)).filter(|p| p[..3].iter().all(|v| *v < 12)).count();
            assert_eq!(black, 0, "{to}, frame {frame}: {r:?}");
        }
        load(&mut t, &mut ui);
        t.settle(&mut ui);
    }
}

#[test]
fn strange_scales_do_no_harm() {
    for which in PAGES {
        let mut t = Harness::new(500.0, 400.0);
        let s = RefCell::new(State::new());
        let mut ui = |ui: &mut Ui| page(ui, which, 1.0, &mut s.borrow_mut());
        t.step(FRAME, &mut ui);
        load(&mut t, &mut ui);
        for v in [f32::NAN, 0.0, f32::INFINITY, -3.0, f32::NEG_INFINITY, 1.0e9, 1.0e-9, 1.0] {
            // As a field that a program has set, and as the wish it may hand over.
            t.ui.customize_theme(move |t| t.scale = v);
            for _ in 0..2 {
                t.run(0.1, &mut ui);
                for d in deeds(which) {
                    let name = d.trim_start_matches('~');
                    let r = t.id_of(name).and_then(|id| t.ui.visible_rect(id));
                    if let Some(r) = r.filter(|r| !r.is_empty()) {
                        t.move_to(r.center());
                        t.run(0.05, &mut ui);
                        t.drag(r.center(), r.center() + vec2(30.0, 20.0), &mut ui);
                        t.click_at(r.center(), &mut ui);
                    }
                }
                for key in [Key::Tab, Key::Right, Key::Enter, Key::Escape] {
                    t.key(NONE, key, &mut ui);
                }
                t.event(Event::Wheel(vec2(0.0, -80.0)));
                t.run(0.2, &mut ui);
                for s in t.semantics() {
                    let r = t.id_of(&s.label).and_then(|id| t.ui.rect_of(id)).unwrap_or_default();
                    assert!([r.x, r.y, r.w, r.h].iter().all(|v| v.is_finite()), "{which:?} {v} {:?}: {r:?}", s.label);
                }
                t.ui.customize_theme(move |t| *t = t.clone().scaled(v));
            }
        }
    }
}

/// The words of a toast get another size at once, and so does the glass around them.
#[test]
fn toasts_fit_their_words_at_a_new_scale() {
    for (from, to) in [(1.0, 1.5), (1.5, 0.75)] {
        let k = std::cell::Cell::new(from);
        let mut t = window(900.0, 700.0, from);
        let id = std::cell::Cell::new(None);
        let mut ui = |ui: &mut Ui| {
            let k = k.get();
            ui.customize_theme(move |t| *t = t.clone().scaled(k));
            if id.get().is_none() {
                let long = "A few words more than there is room for in a single line, so that it has several 几行文字";
                ui.show_toast(Toast::new("Behind").persistent());
                id.set(Some(ui.show_toast(Toast::new("Saved").description(long).persistent())));
            }
        };
        t.settle(&mut ui);
        k.set(to);
        let heights: Vec<f32> = (0..30).map(|_| { t.step(FRAME, &mut ui); t.ui.rect_of(id.get().unwrap()).unwrap().h }).collect();
        t.settle(&mut ui);
        let end = t.ui.rect_of(id.get().unwrap()).unwrap().h;
        assert!(heights[3..].iter().all(|h| near(*h, end)), "{from} {to}: {heights:?} and {end}");
        // The new theme counts from the second frame on.
        assert!(heights[1..].iter().all(|h| (h - end).abs() < end * 0.25), "{from} {to}: {heights:?} and {end}");
    }
}

/// In a place that is too narrow for a list of pages the numbers may use the edges of the arrows.
#[test]
fn a_short_page_counter_is_not_cut_off() {
    for k in [0.75, 1.0, 1.5] {
        let see = |w: f32| {
            let mut t = window(w, 60.0, k);
            t.background(Background::color(Color::hex(0x202020)));
            let mut page = 24;
            t.settle(&mut |ui| _ = Pagination::new(40).width(w).show(ui, &mut page));
            let label = t.find("25 / 40");
            let (c, i) = (label.center(), t.snapshot());
            let half = vec2(24.0, 9.0) * k;
            let at = |x: i32, y: i32| (((c.y - half.y) as i32 + y) * i.width() as i32 + (c.x - half.x) as i32 + x) as usize * 4;
            (0..(half.y * 2.0) as i32).flat_map(|y| (0..(half.x * 2.0) as i32).map(move |x| (x, y))).map(|(x, y)| i.pixels()[at(x, y)]).collect::<Vec<_>>()
        };
        let (narrow, wide) = (see((120.0 * k).round()), see((120.0 * k).round() + 20.0));
        let apart = narrow.iter().zip(&wide).filter(|(a, b)| a.abs_diff(**b) > 60).count();
        assert!(apart * 50 < wide.len(), "{k}: {apart} of {}", wide.len());
    }
}

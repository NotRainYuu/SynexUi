//! Pickers, dialogs, sheets, popovers, tabs, tours, forms, texts and fields in a scaled theme.

use std::cell::{Cell, RefCell};
use synex_ui::{prelude::*, testing::Harness};

const FRAME: f32 = 1.0 / 60.0;
const NONE: Modifiers = Modifiers::NONE;
type Build<'a> = &'a mut dyn FnMut(&mut Ui);
/// Builds a page. Lengths that a program would set are multiplied by the number.
type Page = Box<dyn FnMut(&mut Ui, f32)>;

fn d(s: &str) -> Date {
    Date::parse(s).unwrap()
}
fn close(a: f32, b: f32, by: f32) -> bool {
    (a - b).abs() <= by
}
fn scaled<R>(ui: &mut Ui, k: f32, f: impl FnOnce(&mut Ui) -> R) -> R {
    ui.with_theme(move |t| *t = t.clone().scaled(k), f)
}
fn at(t: &Harness, id: &str) -> Rect {
    t.ui.rect_of(Id::new(id)).unwrap_or_else(|| panic!("{id} is not shown"))
}

// --- Everything -----------------------------------------------------------------

struct Scene {
    name: &'static str,
    size: Vec2,
    page: fn() -> Page,
    /// What happens before the pictures are compared.
    act: fn(&mut Harness, Build),
}

fn column(ui: &mut Ui, k: f32, f: impl FnOnce(&mut Ui)) {
    Container::new(Style::column().padding(20.0 * k).gap(12.0 * k).align(Align::Start).fill()).show(ui, f);
}
fn row(ui: &mut Ui, k: f32, f: impl FnOnce(&mut Ui)) {
    Container::new(Style::row().gap(20.0 * k).align(Align::Start)).show(ui, f);
}

const TEXT: &str = "# 更新说明 Release\nSome **bold** and `code` with a [link](page:x).\n\n- One\n- Two 二\n  - Nested\n\n1. First\n\n- [x] Done 完成\n\n> A quote 引用\n\n```rust\nfn main() {} // 你好\n```\n\n| Name | Wert 值 |\n|---|---:|\n| a | 1 |\n\n---\n\n![A picture](missing.png)";

fn scenes() -> Vec<Scene> {
    let quiet: fn(&mut Harness, Build) = |_, _| ();
    let scene = |name, w, h, page, act| Scene { name, size: vec2(w, h), page, act };
    vec![
        scene("calendar", 620.0, 330.0, || {
            let (mut day, mut range) = (Some(d("2026-12-23")), Some(DateRange::new(d("2026-12-08"), d("2026-12-17"))));
            Box::new(move |ui, k| {
                column(ui, k, |ui| {
                    row(ui, k, |ui| {
                        Calendar::new().id(Id::new("a")).today(d("2026-10-24")).disabled(|d| d.weekday() == Weekday::Sunday).show(ui, &mut day);
                        Calendar::new().id(Id::new("b")).today(d("2026-12-24")).week_numbers(true).locale(Locale::CHINESE).show_range(ui, &mut range);
                    })
                })
            })
        }, quiet),
        scene("months", 620.0, 330.0, || {
            let mut day = Some(d("2026-12-23"));
            Box::new(move |ui, k| column(ui, k, |ui| _ = Calendar::new().today(d("2026-12-24")).show(ui, &mut day)))
        }, |t, ui| t.click("December 2026", ui)),
        scene("date", 640.0, 460.0, || {
            let (mut day, mut range) = (Some(d("2026-12-23")), Some(DateRange::new(d("2026-12-08"), d("2027-01-17"))));
            Box::new(move |ui, k| {
                column(ui, k, |ui| {
                    row(ui, k, |ui| {
                        DatePicker::new("One").id(Id::new("one")).calendar(Calendar::new().today(d("2026-12-24"))).error(Some("Not then 不行")).show(ui, &mut day);
                        DatePicker::new("Two").calendar(Calendar::new().locale(Locale::CHINESE)).small().show_range(ui, &mut range);
                        DatePicker::new("Three").large().show(ui, &mut None);
                    })
                })
            })
        }, |t, ui| t.click("Two", ui)),
        scene("time", 520.0, 210.0, || {
            let mut time = TimeOfDay::new(9, 40);
            Box::new(move |ui, k| {
                column(ui, k, |ui| {
                    row(ui, k, |ui| {
                        TimePicker::new().id(Id::new("a")).show(ui, &mut time);
                        TimePicker::new().id(Id::new("b")).hour12(false).minute_step(5).show(ui, &mut time);
                    })
                })
            })
        }, quiet),
        scene("dialog", 470.0, 400.0, || {
            Box::new(|ui, _| {
                let dialog = Dialog::new("New project 新项目").subtitle("Where should it go? 放在哪里？").icon(icons::FOLDER).id(Id::new("dialog"));
                dialog.width(ui.window_size().x * 0.88).show(ui, &mut true, |ui| {
                    ui.label("A longer text that takes a line or two, so that one sees where it breaks.");
                    ui.caption("Second 第二行");
                    ui.dialog_footer(|ui| {
                        ui.button("Cancel");
                        ui.primary_button("Create 创建");
                    });
                });
            })
        }, quiet),
        scene("alert", 460.0, 420.0, || {
            Box::new(|ui, _| {
                Alert::new("Discard “Holiday.mov”?").message("This cannot be undone. 无法撤销").icon(icons::TRASH).danger().buttons(["Keep", "Discard"]).id(Id::new("alert")).show(ui, &mut true);
            })
        }, quiet),
        scene("stacked", 460.0, 420.0, || {
            Box::new(|ui, _| _ = Alert::new("Save changes? 保存更改？").buttons(["Cancel", "Don't save them at all", "Save everything now"]).id(Id::new("alert")).show(ui, &mut true))
        }, quiet),
        scene("sheet", 700.0, 460.0, || {
            Box::new(|ui, k| {
                let sheet = Sheet::new(Edge::Right).id(Id::new("sheet")).title("Queue 队列").subtitle("Next up").icon(icons::LIST).margin(12.0 * k);
                sheet.show(ui, &mut true, |ui| {
                    ui.label("Song one 歌曲");
                    ui.label("Song two");
                    ui.dialog_footer(|ui| _ = ui.primary_button("Done 完成"));
                });
            })
        }, quiet),
        scene("bottom", 760.0, 400.0, || {
            Box::new(|ui, k| {
                Sheet::new(Edge::Bottom).id(Id::new("sheet")).title("Queue 队列").margin(12.0 * k).detents([Len::Auto, Len::Pct(0.7)]).show(ui, &mut true, |ui| ui.label("Song one 歌曲"));
            })
        }, quiet),
        scene("popover", 620.0, 300.0, || {
            let mut open = true;
            Box::new(move |ui, k| {
                column(ui, k, |ui| {
                    row(ui, k * 4.0, |ui| {
                        ui.space(10.0 * k);
                        let r = ui.button("Pop");
                        Popover::new(&r).show(ui, &mut open, |ui| {
                            ui.subheading("Options 选项");
                            ui.label("Anything goes here");
                            ui.button("Inside");
                        });
                        let r = ui.button("Own");
                        Floating::beside(Id::new("own"), r.id, Side::Bottom, 0.5).show(ui, true, |ui| {
                            ui.label("One");
                            ui.label("Two 二");
                        });
                        let r = ui.button("Card");
                        HoverCard::new(&r).width(240.0 * k).delay(0.0).show(ui, |ui| {
                            ui.subheading("Ada Lovelace");
                            ui.secondary("Wrote the first program. 第一个程序");
                        });
                    })
                })
            })
        }, |t, ui| {
            t.move_to(t.find("Card").center());
            t.run(0.5, ui);
        }),
        scene("tooltip", 500.0, 160.0, || {
            Box::new(|ui, k| {
                column(ui, k, |ui| {
                    row(ui, k * 6.0, |ui| {
                        ui.space(0.0);
                        ui.button("Tip").tooltip(ui, "What it does 它做什么, in more words than fit into one single line of it");
                    })
                })
            })
        }, |t, ui| {
            t.move_to(t.find("Tip").center());
            t.run(1.0, ui);
        }),
        scene("color", 560.0, 460.0, || {
            let mut c = Color::hex(0x3A86FF).with_alpha(0.7);
            Box::new(move |ui, k| {
                column(ui, k, |ui| {
                    row(ui, k, |ui| {
                        ColorPicker::new().id(Id::new("a")).alpha(true).presets([Color::hex(0xFF0000), Color::hex(0x3A86FF)]).show(ui, &mut c);
                        ui.color_well("Well", &mut c);
                    })
                })
            })
        }, quiet),
        scene("tabs", 640.0, 340.0, || {
            let (mut a, mut b, mut c) = (1, 1, 2);
            Box::new(move |ui, k| {
                column(ui, k, |ui| {
                    Tabs::new([TabItem::new("General 通用"), TabItem::new("Net").icon(icons::GLOBE).badge("12"), TabItem::new("Dot").badge(""), TabItem::new("Off").enabled(false)]).id(Id::new("plain")).show(ui, &mut a);
                    let files = ["main.rs", "很长的文件名字.rs", "a name that is far too long for a tab, really", "lib.rs"];
                    Tabs::new(files.map(|f| TabItem::new(f).icon(icons::FILE))).id(Id::new("files")).closable().show(ui, &mut b);
                    Tabs::new([TabItem::new("Day").icon(icons::CALENDAR), TabItem::new("Week 周").badge("3"), TabItem::new("Month").closable(true)]).id(Id::new("line")).underline().show(ui, &mut c);
                    let bar = BottomBar::new([TabItem::new("Home").icon(icons::HOME), TabItem::new("Search 搜索").icon(icons::SEARCH).badge("5"), TabItem::new("Me").icon(icons::USER).badge(""), TabItem::new("Words")]);
                    bar.id(Id::new("bar")).label("Bar").show(ui, &mut c);
                    BottomBar::new([(icons::HOME, "Start"), (icons::USER, "You")]).id(Id::new("small")).label("Small").compact(true).show(ui, &mut 1);
                })
            })
        }, quiet),
        scene("lifted", 560.0, 240.0, || {
            let (mut a, mut b) = (1, 1);
            Box::new(move |ui, k| {
                column(ui, k, |ui| {
                    BottomBar::new([(icons::HOME, "Home"), (icons::SEARCH, "Search 搜索"), (icons::USER, "Me")]).show(ui, &mut a);
                    Segmented::new(["Day", "Week 周", "Month"]).show(ui, &mut b);
                })
            })
        }, |t, ui| {
            t.move_to(t.find("Search 搜索").center());
            t.press();
            t.run(1.0, ui);
        }),
        scene("lens", 560.0, 160.0, || {
            let mut a = 1;
            Box::new(move |ui, k| column(ui, k, |ui| _ = Segmented::new(["Day", "Week 周", "Month"]).show(ui, &mut a)))
        }, |t, ui| {
            t.move_to(t.find("Week 周").center());
            t.press();
            t.run(1.0, ui);
        }),
        scene("toggles", 720.0, 420.0, || {
            let (mut at, mut on) = (1, [true, false, true]);
            Box::new(move |ui, k| {
                column(ui, k, |ui| {
                    row(ui, k, |ui| {
                        Container::new(Style::column().width(330.0 * k).gap(12.0 * k).align(Align::Start)).show(ui, |ui| {
                            Segmented::new(["Day 日", "Week", "Month"]).show(ui, &mut at);
                            Segmented::new(["List", "Grid 网格"]).icons([icons::LIST, icons::GRID]).fit().small().tinted().id(Id::new("fit")).show(ui, &mut at);
                            Segmented::new(["One", "Two"]).large().width(320.0 * k).id(Id::new("wide")).show(ui, &mut at);
                            ToggleGroup::new().show(ui, |g| {
                                g.toggle(icons::BOLD, "Bold", &mut on[0]);
                                g.toggle(icons::ITALIC, "Italic", &mut on[1]);
                                g.separator();
                                g.toggle(icons::LINK, "Link", &mut on[2]);
                            });
                            ToggleButton::new("Pin 固定").icon(icons::STAR).show(ui, &mut on[2]);
                            ToggleButton::icon_only(icons::HEART, "Like").show(ui, &mut on[1]);
                        });
                        Container::new(Style::column().width(300.0 * k).gap(12.0 * k)).show(ui, |ui| {
                            ui.switch("Wi-Fi 无线", &mut on[0]);
                            Switch::new("Quiet").description("Hide notifications 隐藏通知").label_end().show(ui, &mut on[1]);
                            ui.checkbox("Tick 勾选", &mut on[2]);
                            RadioGroup::new(["Red 红", "Green"]).descriptions(["first", "second"]).show(ui, &mut at);
                            RadioGroup::new(["Up", "Down"]).horizontal().id(Id::new("flat")).show(ui, &mut at);
                        });
                    })
                })
            })
        }, quiet),
        scene("tour", 700.0, 460.0, || {
            Box::new(|ui, k| {
                column(ui, k, |ui| {
                    ui.space(60.0 * k);
                    let a = Container::new(Style::row().padding((200.0 * k, 0.0))).show(ui, |ui| ui.button("New"));
                    let step = TourStep::new("Start here 从这里").text("Two things you will need every day. 每天都会用到。").target(a.id);
                    Tour::new([TourStep::new("Welcome"), step, TourStep::new("End")]).show(ui, &mut Some(1));
                })
            })
        }, quiet),
        scene("form", 720.0, 440.0, || {
            let mut texts = [String::from("Ada"), String::new(), String::new()];
            let (mut on, mut n) = (true, 5.0);
            Box::new(move |ui, k| {
                column(ui, k, |ui| {
                    row(ui, k, |ui| {
                        for (w, stacked) in [(420.0, false), (230.0, true)] {
                            Container::new(Style::column().width(w * k).shrink(0.0)).show(ui, |ui| {
                                let form = Form::new();
                                if stacked { form.stacked() } else { form }.show(ui, |ui| {
                                    FormRow::new("Name 名字").hint("Shown to others 别人能看到").required().show(ui, |ui| ui.text_field("Ada", &mut texts[0]));
                                    FormRow::new("Port").error(Some("Not a port 端口不对")).show(ui, |ui| ui.text_field("443", &mut texts[1]));
                                    FormRow::new("Encrypt").show(ui, |ui| ui.switch("", &mut on));
                                    FormRow::new("Many").show(ui, |ui| NumberField::new().show(ui, &mut n));
                                });
                            });
                        }
                    })
                })
            })
        }, quiet),
        scene("timeline", 560.0, 400.0, || {
            Box::new(|ui, k| {
                column(ui, k, |ui| {
                    row(ui, k, |ui| {
                        for first in [false, true] {
                            let line = Timeline::new().width(240.0 * k);
                            if first { line.times_first() } else { line }.show(ui, |ui| {
                                TimelineEvent::new("Order placed 已下单").time("09:12").show(ui);
                                TimelineEvent::new("Shipped").time("14:30").icon(icons::PACKAGE).tone(Tone::Accent).text("From the south 从南方").show(ui);
                                TimelineEvent::new("Checked").content(|ui| _ = ui.button("Details")).show(ui);
                                TimelineEvent::new("Delivered").text("Tomorrow before noon").time("later").pending(true).show(ui);
                            });
                        }
                    })
                })
            })
        }, quiet),
        scene("shortcut", 660.0, 170.0, || {
            let mut keys = Some((Modifiers::CTRL.with_shift(), Key::Char('k')));
            Box::new(move |ui, k| {
                column(ui, k, |ui| {
                    row(ui, k, |ui| {
                        ShortcutField::new().label("Search 搜索").help("Works anywhere").show(ui, &mut keys);
                        ShortcutField::new().label("Small").small().show(ui, &mut keys);
                        ShortcutField::new().label("Large").large().error(Some("Taken")).show(ui, &mut keys);
                    });
                    ShortcutField::new().label("None").show(ui, &mut None);
                })
            })
        }, quiet),
        scene("markdown", 420.0, 560.0, || {
            Box::new(|ui, k| column(ui, k, |ui| _ = Container::new(Style::column().width(380.0 * k)).show(ui, |ui| ui.markdown(TEXT))))
        }, quiet),
        scene("text", 520.0, 330.0, || {
            Box::new(|ui, k| {
                column(ui, k, |ui| {
                    ui.title("Title 标题");
                    ui.heading("Heading");
                    ui.selectable(|ui| {
                        ui.label("Access is denied. 拒绝访问");
                        ui.secondary("Ask the owner of the folder.");
                    });
                    ui.code("let x = 1;");
                    Label::new("Read the terms before").link(5..14, "https://example.com/terms").show(ui);
                })
            })
        }, |t, ui| {
            let (a, b) = (t.find("Access is denied. 拒绝访问"), t.find("Ask the owner of the folder."));
            t.drag(a.at(0.1, 0.5), b.at(0.3, 0.5), ui);
        }),
        scene("button", 680.0, 200.0, || {
            Box::new(|ui, k| {
                column(ui, k, |ui| {
                    for (i, size) in [ControlSize::Small, ControlSize::Medium, ControlSize::Large].into_iter().enumerate() {
                        row(ui, k, |ui| {
                            ui.with_scope(Id::new(i), |ui| {
                                Button::new(format!("Save 保存 {i}")).icon(icons::CHECK).control_size(size).show(ui);
                                Button::new(format!("Next {i}")).trailing_icon(icons::CHEVRON_RIGHT).prominent().control_size(size).show(ui);
                                Button::new(format!("Plain {i}")).plain().control_size(size).show(ui);
                                Button::icon_only(icons::HEART, format!("Like {i}")).control_size(size).show(ui);
                                Button::new(format!("Own {i}")).icon(icons::GLOBE).control_height(44.0 * k).show(ui);
                            })
                        })
                    }
                })
            })
        }, quiet),
        scene("panel", 560.0, 400.0, || {
            Box::new(|ui, k| {
                column(ui, k, |ui| {
                    row(ui, k, |ui| {
                        Panel::new().id(Id::new("panel")).show(ui, |ui| {
                            ui.heading("Panel 面板");
                            ui.row(|ui| {
                                ui.button("One");
                                ui.button("Two");
                            });
                            ui.separator();
                            ui.separator_with("or 或者");
                            Panel::card().show(ui, |ui| {
                                ui.label("Card 卡片");
                                ui.label("more");
                            });
                            Well::new().show(ui, |ui| {
                                ui.label("Well");
                                ui.label("deep");
                            });
                        });
                        ui.column(|ui| {
                            ui.grid(2, |ui| {
                                for i in 0..4 {
                                    ui.button(format!("Cell {i}"));
                                }
                            });
                            Panel::card().horizontal().show(ui, |ui| {
                                ui.label("left");
                                ui.label("right");
                            });
                        });
                    })
                })
            })
        }, quiet),
        scene("field", 620.0, 500.0, || {
            let mut s = String::from("Ada 阿达");
            let (mut empty, mut lines, mut code) = (String::new(), String::from("Two\nlines 两行"), String::from("12"));
            let mut n = 12.0;
            Box::new(move |ui, k| {
                column(ui, k, |ui| {
                    row(ui, k, |ui| {
                        Container::new(Style::column().width(270.0 * k).gap(12.0 * k)).show(ui, |ui| {
                            TextField::new().label("Name 名字").help("Shown to others").max_length(20).clearable().show(ui, &mut s);
                            TextField::new().label("Mail 邮箱").floating().icon(icons::USER).show(ui, &mut s);
                            TextField::new().label("Bad").error(Some("Taken 已被占用")).show(ui, &mut empty);
                            TextField::new().label("Tiny").small().password().show(ui, &mut s);
                            TextField::new().label("Large").large().search().show(ui, &mut s);
                        });
                        Container::new(Style::column().width(270.0 * k).gap(12.0 * k)).show(ui, |ui| {
                            TextArea::new().label("Notes").show(ui, &mut lines);
                            NumberField::new().label("Many 数量").prefix("x ").suffix(" px").show(ui, &mut n);
                            NumberField::new().label("Few").small().show(ui, &mut n);
                            PinField::new(6).label("Code 验证码").group(3).show(ui, &mut code);
                        });
                    })
                })
            })
        }, quiet),
    ]
}

/// How far the pictures are apart where they differ most, as the average of a small square.
fn apart(a: &Image, b: &Image) -> (i32, Vec2) {
    assert_eq!((a.width(), a.height()), (b.width(), b.height()));
    const N: usize = 12;
    let (w, h) = (a.width() as usize, a.height() as usize);
    let light = |i: &Image, x0: usize, y0: usize| {
        let at = |x: usize, y: usize| i.pixels()[(y * w + x) * 4..][..3].iter().map(|v| *v as i32).sum::<i32>();
        (0..N * N).map(|j| at(x0 + j % N, y0 + j / N)).sum::<i32>() / (3 * N * N) as i32
    };
    let cells = (0..h / N).flat_map(|y| (0..w / N).map(move |x| (x * N, y * N)));
    cells.map(|(x, y)| ((light(a, x, y) - light(b, x, y)).abs(), vec2(x as f32, y as f32))).max_by_key(|m| m.0).unwrap_or_default()
}

/// Builds a page in a theme of the size `k`.
fn build(page: &mut Page, k: f32) -> impl FnMut(&mut Ui) {
    move |ui| scaled(ui, k, |ui| page(ui, k))
}
fn plain(t: &mut Harness, scheme: Scheme) {
    t.background(Background::color(if scheme == Scheme::Dark { Color::hex(0x1C2430) } else { Color::hex(0xCFD8E6) }));
    t.ui.set_scheme(scheme);
}

/// Everything with a name lies in the same place, up to `by` pixels.
#[track_caller]
fn same_places(what: &str, a: &Harness, k: f32, b: &Harness, by: f32) {
    let names = |t: &Harness| t.semantics().into_iter().map(|s| s.label).collect::<Vec<_>>();
    let all = names(a);
    assert_eq!(all, names(b), "{what}");
    let place = |t: &Harness, label: &str| t.ui.rect_of(t.id_of(label)?);
    for label in all.iter().filter(|l| !l.is_empty()) {
        let (Some(a), Some(b)) = (place(a, label), place(b, label)) else { continue };
        for (a, b) in [(a.x, b.x), (a.y, b.y), (a.right(), b.right()), (a.bottom(), b.bottom())] {
            assert!(close(a * k, b, by), "{what}, {label}: {} and {b}", a * k);
        }
    }
}

#[test]
fn a_scaled_theme_looks_like_a_dense_screen() {
    for s in scenes() {
        for (k, scheme) in [(0.75, Scheme::Dark), (1.5, Scheme::Light)] {
            // The same pixels in both: here the screen is denser, there the theme is larger.
            let mut dense = Harness::with_scale(s.size.x, s.size.y, k);
            let mut large = Harness::new(s.size.x * k, s.size.y * k);
            let (mut one, mut other) = ((s.page)(), (s.page)());
            for (t, ui) in [(&mut dense, &mut (|ui: &mut Ui| one(ui, 1.0)) as Build), (&mut large, &mut build(&mut other, k))] {
                plain(t, scheme);
                t.settle(ui);
                (s.act)(t, ui);
                t.settle(ui);
                assert!(!t.animating && t.idle(0.5, ui) == 0, "{} {k} does not rest", s.name);
            }
            let what = format!("{} {k}", s.name);
            same_places(&what, &dense, k, &large, 3.0);
            // Icons, dots, lines and corners as well. A few hairlines and rims are finer.
            let (far, place) = apart(&dense.snapshot(), &large.snapshot());
            assert!(far < 20, "{what}: {far} at {place:?}");
        }
    }
}

#[test]
fn everything_takes_on_a_new_scale_while_it_is_open() {
    for s in scenes().iter().filter(|s| !["popover", "tooltip", "lifted", "lens"].contains(&s.name)) {
        let size = s.size * 1.5;
        let (mut t, mut page) = (Harness::new(size.x, size.y), (s.page)());
        plain(&mut t, Scheme::Dark);
        t.settle(&mut build(&mut page, 1.0));
        (s.act)(&mut t, &mut build(&mut page, 1.0));
        for k in [1.5, 0.75] {
            t.settle(&mut build(&mut page, k));
            assert!(!t.animating, "{} {k} does not rest", s.name);
            // As if it had never had another size.
            let (mut new, mut other) = (Harness::new(size.x, size.y), (s.page)());
            plain(&mut new, Scheme::Dark);
            new.settle(&mut build(&mut other, k));
            (s.act)(&mut new, &mut build(&mut other, k));
            new.settle(&mut build(&mut other, k));
            let what = format!("{} {k}", s.name);
            same_places(&what, &new, 1.0, &t, 1.1);
            for (t, page) in [(&mut t, &mut page), (&mut new, &mut other)] {
                t.move_to(size - vec2(2.0, 2.0));
                t.settle(&mut build(page, k));
            }
            let (far, place) = apart(&new.snapshot(), &t.snapshot());
            assert!(far < 20, "{what}: {far} at {place:?}");
        }
    }
}

#[test]
fn strange_scales_do_no_harm() {
    for s in scenes() {
        let mut page = (s.page)();
        let mut t = Harness::new(s.size.x, s.size.y);
        for (k, direct) in [(0.0, false), (0.0, true), (-3.0, true), (1.0e9, true), (f32::NAN, true), (f32::INFINITY, true)] {
            let mut ui = |ui: &mut Ui| {
                ui.with_theme(move |t| if direct { t.scale = k } else { *t = t.clone().scaled(k) }, |ui| page(ui, 1.0));
            };
            t.settle(&mut ui);
            let c = s.size * 0.4;
            t.drag(c, c + vec2(30.0, 20.0), &mut ui);
            t.key(NONE, Key::Tab, &mut ui);
            t.key(NONE, Key::Down, &mut ui);
            t.settle(&mut ui);
            assert!(!t.animating, "{} {k} does not rest", s.name);
            for l in t.semantics().iter().filter(|l| !l.label.is_empty()) {
                let r = t.id_of(&l.label).and_then(|id| t.ui.rect_of(id)).unwrap_or_default();
                assert!(r.x.is_finite() && r.y.is_finite() && r.w.is_finite() && r.h.is_finite(), "{} {k} {}: {r:?}", s.name, l.label);
            }
            t.snapshot();
        }
    }
}

// --- Sizes ----------------------------------------------------------------------

/// Two boxes of the program, 50 x 10 each.
fn boxes(ui: &mut Ui) -> (Rect, Rect) {
    let mut one = |i: usize| ui.canvas(50.0, 10.0, Sense::HOVER, move |p, r| p.rect(r, 0.0, Color::hex(i as u32))).rect;
    (one(1), one(2))
}

/// Shows a page in a window with plenty of room, in a theme of the size `k`.
fn alone<R: Default>(k: f32, mut page: impl FnMut(&mut Ui) -> R) -> (Harness, R) {
    let mut t = Harness::new(1500.0, 1200.0);
    let mut out = R::default();
    t.settle(&mut |ui| scaled(ui, k, |ui| out = page(ui)));
    (t, out)
}

#[test]
fn sizes_of_the_design_follow_the_theme() {
    for k in [0.75, 1.0, 1.5] {
        let is = |what: &str, a: f32, b: f32| assert!(close(a, b * k, 0.6), "{what} at {k}: {a} and {}", b * k);
        let (mut code, mut text, mut n) = (String::new(), String::new(), 1.0);
        let (t, _) = alone(k, |ui| {
            Container::new(Style::column().padding(40.0).gap(20.0).align(Align::Start)).show(ui, |ui| {
                PinField::new(4).id(Id::new("pin")).show(ui, &mut code);
                TextField::new().id(Id::new("small")).small().show(ui, &mut text);
                TextField::new().id(Id::new("large")).large().show(ui, &mut text);
                TextField::new().id(Id::new("float")).label("Mail").floating().show(ui, &mut text);
                NumberField::new().id(Id::new("number")).show(ui, &mut n);
                ShortcutField::new().id(Id::new("keys")).show(ui, &mut None);
                let items = || [TabItem::new("Home").icon(icons::HOME), TabItem::new("Me").icon(icons::USER)];
                BottomBar::new(items()).id(Id::new("bar")).show(ui, &mut 0);
                BottomBar::new(items()).id(Id::new("compact")).compact(true).show(ui, &mut 0);
                ColorWell::new("Well").id(Id::new("well")).show(ui, &mut { Color::WHITE });
                TimePicker::new().id(Id::new("time")).show(ui, &mut TimeOfDay::new(9, 41));
                Calendar::new().id(Id::new("days")).show(ui, &mut None);
            });
        });
        for (id, h) in [("pin", 52.0), ("small", 28.0), ("large", 46.0), ("float", 52.0), ("number", 36.0), ("keys", 36.0), ("bar", 62.0), ("compact", 54.0), ("well", 32.0), ("time", 170.0)] {
            is(id, at(&t, id).h, h);
        }
        for (id, w) in [("keys", 148.0), ("time", 216.0), ("days", 294.0), ("well", 32.0)] {
            is(id, at(&t, id).w, w);
        }
        // The room between two boxes, and between them and the edge.
        let gap = |page: &dyn Fn(&mut Ui) -> (Rect, Rect)| {
            let (_, (a, b)) = alone(k, page);
            (b.y - a.bottom()).max(b.x - a.right())
        };
        is("row", gap(&|ui| ui.row(boxes)), 10.0);
        is("column", gap(&|ui| ui.column(boxes)), 10.0);
        is("grid", gap(&|ui| ui.add(Node::new(Id::new("g"), Style::row()), |ui| ui.grid(2, boxes))), 12.0);
        is("panel", gap(&|ui| Panel::new().show(ui, boxes)), 14.0);
        is("well", gap(&|ui| Well::new().show(ui, boxes)), 10.0);
        is("selectable", gap(&|ui| ui.selectable(boxes)), 10.0);
        is("form", gap(&|ui| Form::new().show(ui, boxes)), 16.0);
        let (t, _) = alone(k, |ui| {
            ui.switch("Switch", &mut true);
            ui.checkbox("Box", &mut true);
            Segmented::new(["One", "Two"]).label("Choice").show(ui, &mut 0);
        });
        for (label, h) in [("Switch", 32.0), ("Box", 28.0), ("Choice", 36.0), ("One", 30.0)] {
            is(label, t.find(label).h, h);
        }
        is("dialog", gap(&|ui| Dialog::new("").show(ui, &mut true, boxes).unwrap_or_default()), 14.0);
        is("sheet", gap(&|ui| Sheet::new(Edge::Left).show(ui, &mut true, boxes).unwrap_or_default()), 12.0);
        for (what, wide, page) in [
            ("dialog", 440.0, (&|ui: &mut Ui| _ = Dialog::new("A").id(Id::new("it")).show(ui, &mut true, |_| ())) as &dyn Fn(&mut Ui)),
            ("alert", 320.0, &|ui| _ = Alert::new("A").id(Id::new("it")).show(ui, &mut true)),
            ("sheet", 340.0, &|ui| _ = Sheet::new(Edge::Right).id(Id::new("it")).show(ui, &mut true, |_| ())),
            ("bottom", 640.0, &|ui| _ = Sheet::new(Edge::Bottom).id(Id::new("it")).show(ui, &mut true, |_| ())),
        ] {
            let (t, _) = alone(k, page);
            is(what, t.ui.rect_of(Id::new("it").with("sheet")).unwrap().w, wide);
        }
        // Between a button and what opens at it: the gap and the padding.
        let (t, inside) = alone(k, |ui| {
            Container::new(Style::row().padding(300.0)).show(ui, |ui| {
                let r = ui.button("Pop");
                Popover::new(&r).show(ui, &mut true, boxes).unwrap_or_default().0
            })
        });
        is("popover", inside.y - t.find("Pop").bottom(), 26.0);
    }
}

#[test]
fn sizes_of_the_program_stay() {
    let mut seen: Vec<Vec<(&str, f32)>> = Vec::new();
    for k in [0.75, 1.0, 1.5] {
        let mut all = Vec::new();
        let gap = |page: &dyn Fn(&mut Ui) -> (Rect, Rect)| {
            let (_, (a, b)) = alone(k, page);
            (b.y - a.bottom()).max(b.x - a.right())
        };
        all.push(("row", gap(&|ui| Container::new(Style::row().gap(7.0)).show(ui, boxes))));
        all.push(("panel", gap(&|ui| Panel::new().gap(7.0).show(ui, boxes))));
        all.push(("inset", gap(&|ui| Well::new().gap(7.0).show(ui, boxes))));
        all.push(("selectable", gap(&|ui| Selectable::new().gap(7.0).show(ui, boxes))));
        all.push(("form", gap(&|ui| Form::new().gap(7.0).show(ui, boxes))));
        let (t, _) = alone(k, |ui| _ = Switch::new("Tall").min_height(60.0).show(ui, &mut true));
        all.push(("tall", t.find("Tall").h));
        let (t, (a, _)) = alone(k, |ui| Panel::new().id(Id::new("p")).padding((9.0, 7.0)).show(ui, boxes));
        let p = at(&t, "p");
        all.extend([("padding", a.x - p.x), ("padding", a.y - p.y)]);

        let (mut text, mut n, mut keys) = (String::from("x"), 1.0, None);
        let (t, _) = alone(k, |ui| {
            Container::new(Style::column().padding(40.0).gap(20.0).align(Align::Start)).show(ui, |ui| {
                TextField::new().id(Id::new("text")).width(150.0).show(ui, &mut text);
                NumberField::new().id(Id::new("number")).width(130.0).show(ui, &mut n);
                ShortcutField::new().id(Id::new("keys")).width(120.0).show(ui, &mut keys);
                DatePicker::new("Day").id(Id::new("date")).width(190.0).show(ui, &mut None);
                Calendar::new().id(Id::new("days")).width(250.0).show(ui, &mut None);
                ColorPicker::new().id(Id::new("color")).width(210.0).show(ui, &mut { Color::WHITE });
                ColorWell::new("Well").id(Id::new("well")).size(40.0, 24.0).show(ui, &mut { Color::WHITE });
                TimePicker::new().id(Id::new("time")).size(180.0, 120.0).show(ui, &mut TimeOfDay::new(9, 41));
                Button::new("High").id(Id::new("button")).control_height(50.0).show(ui);
            });
        });
        all.extend(["text", "number", "keys", "date", "days", "color", "well", "time"].map(|id| (id, at(&t, id).w)));
        all.extend(["well", "time", "button"].map(|id| (id, at(&t, id).h)));

        let own = |page: &dyn Fn(&mut Ui)| alone(k, page).0.ui.rect_of(Id::new("it").with("sheet")).unwrap();
        all.push(("dialog", own(&|ui| _ = Dialog::new("A").width(300.0).id(Id::new("it")).show(ui, &mut true, |_| ())).w));
        all.push(("alert", own(&|ui| _ = Alert::new("A").width(290.0).id(Id::new("it")).show(ui, &mut true)).w));
        all.push(("side", own(&|ui| _ = Sheet::new(Edge::Right).size(280.0).id(Id::new("it")).show(ui, &mut true, |_| ())).w));
        let r = own(&|ui| _ = Sheet::new(Edge::Bottom).size(180.0).max_breadth(500.0).id(Id::new("it")).show(ui, &mut true, |_| ()));
        all.extend([("breadth", r.w), ("size", r.h)]);

        let opened = |page: &dyn Fn(&Response, &mut Ui) -> Rect| {
            let (t, inside) = alone(k, |ui| {
                Container::new(Style::row().padding(300.0)).show(ui, |ui| {
                    let r = ui.button("Pop");
                    page(&r, ui)
                })
            });
            inside.y - t.find("Pop").bottom()
        };
        all.push(("popover", opened(&|r, ui| Popover::new(r).distance(21.0).padding(5.0).show(ui, &mut true, boxes).unwrap_or_default().0)));
        let (t, (a, b)) = alone(k, |ui| {
            let r = ui.button("Pop");
            Floating::beside(Id::new("f"), r.id, Side::Bottom, 0.5).padding(5.0).gap(7.0).show(ui, true, boxes).unwrap_or_default()
        });
        all.extend([("floating", a.y - at(&t, "f").y), ("floating", b.y - a.bottom())]);
        seen.push(all);
    }
    let own = [("row", 7.0), ("tall", 60.0), ("padding", 9.0), ("text", 150.0), ("days", 250.0), ("well", 40.0), ("button", 50.0), ("dialog", 300.0), ("alert", 290.0), ("side", 280.0), ("breadth", 500.0), ("size", 180.0), ("popover", 26.0)];
    for (what, size) in own {
        assert_eq!(seen[1].iter().find(|s| s.0 == what).unwrap().1, size, "{what}");
    }
    for all in &seen {
        for (a, b) in all.iter().zip(&seen[1]) {
            assert!(close(a.1, b.1, 0.6), "{}: {} and {}", a.0, a.1, b.1);
        }
    }
}

#[test]
fn own_spaces_of_forms_and_timelines_stay() {
    for k in [0.75, 1.5] {
        let line = |own: Option<f32>, k: f32| {
            let (t, _) = alone(k, |ui| {
                let line = Timeline::new().width(300.0);
                if let Some(px) = own { line.spacing(px) } else { line }.show(ui, |ui| {
                    TimelineEvent::new("One").show(ui);
                    TimelineEvent::new("Two").show(ui);
                });
            });
            t.find("Two").y - t.find("One").y
        };
        // From one event to the next: the event itself and the space.
        let (none, usual, own) = (line(Some(0.0), k), line(None, k), line(Some(30.0), k));
        assert!(close(usual - none, 22.0 * k, 0.6) && close(own - none, 30.0, 0.6), "{k}: {none} {usual} {own}");
        // Whether the controls find room beside their labels.
        let beside = |wide: f32, own: Option<f32>| {
            let mut text = String::new();
            let (t, _) = alone(k, |ui| {
                ui.add(Node::new(Id::new("box"), Style::column().width(wide)), |ui| {
                    let form = Form::new();
                    if let Some(w) = own { form.control_width(w) } else { form }.show(ui, |ui| FormRow::new("Name").show(ui, |ui| TextField::new().id(Id::new("it")).show(ui, &mut text)));
                });
            });
            at(&t, "it").x > 30.0
        };
        assert!(beside(340.0 * k, None) && !beside(240.0 * k, None), "{k}");
        assert!(beside(260.0, Some(100.0)) && !beside(260.0, Some(255.0)), "{k}");
    }
}

// --- The pointer ----------------------------------------------------------------

#[test]
fn the_pointer_finds_what_is_drawn_in_pickers() {
    for k in [0.75, 1.5] {
        let (day, time, color) = (Cell::new(Some(d("2026-12-23"))), Cell::new(TimeOfDay::new(9, 41)), Cell::new(Color::hex(0x3A86FF)));
        let mut t = Harness::new(1400.0, 1000.0);
        let mut ui = |ui: &mut Ui| {
            scaled(ui, k, |ui| {
                Container::new(Style::row().padding(20.0).gap(20.0).align(Align::Start)).show(ui, |ui| {
                    let (mut a, mut b, mut c) = (day.get(), time.get(), color.get());
                    Calendar::new().show(ui, &mut a);
                    TimePicker::new().show(ui, &mut b);
                    ColorPicker::new().alpha(true).show(ui, &mut c);
                    (day.set(a), time.set(b), color.set(c));
                });
            });
        };
        let ui = &mut ui;
        t.settle(ui);
        // Just inside a corner of the cell.
        t.click_at(t.find("December 9, 2026").at(0.12, 0.12), ui);
        assert_eq!(day.get(), Some(d("2026-12-09")), "{k}");
        // The row below the middle one, and one row further by hand.
        let hour = t.find("Hour");
        t.click_at(hour.center() + vec2(0.0, 34.0 * k), ui);
        t.settle(ui);
        assert_eq!(time.get().hour(), 10, "{k}");
        t.move_to(hour.center());
        t.press();
        t.step(FRAME, ui);
        for i in 1..=10 {
            t.move_to(hour.center() - vec2(0.0, 3.4 * k * i as f32));
            t.step(FRAME, ui);
        }
        // Held still for a moment, so that it does not roll on.
        t.run(0.3, ui);
        t.release();
        t.settle(ui);
        assert_eq!(time.get().hour(), 11, "{k}");
        // The knob of a bar lies under the pointer.
        let hue = t.find("Hue");
        t.click_at(vec2(hue.x + hue.h * 0.5 + (hue.w - hue.h) * 0.5, hue.center().y), ui);
        t.settle(ui);
        let degrees: f32 = t.get("Hue").unwrap().value.unwrap().trim_end_matches('°').parse().unwrap();
        assert!(close(degrees, 180.0, 2.0), "{k}: {degrees}");
        t.click_at(t.find("#FF453A").center(), ui);
        assert_eq!(color.get().to_hex(), "#FF453A", "{k}");
    }
}

#[test]
fn the_pointer_finds_what_is_drawn_in_fields() {
    for k in [0.75, 1.5] {
        let (n, code, text) = (Cell::new(5.0), RefCell::new(String::from("1234")), RefCell::new(String::from("some words")));
        let mut t = Harness::new(900.0, 600.0);
        let mut ui = |ui: &mut Ui| {
            scaled(ui, k, |ui| {
                Container::new(Style::column().padding(20.0).gap(20.0).align(Align::Start).width(700.0)).show(ui, |ui| {
                    let mut v = n.get();
                    NumberField::new().show(ui, &mut v);
                    n.set(v);
                    ui.add(Node::new(Id::new("wide"), Style::column().width(Len::FULL)), |ui| PinField::new(6).id(Id::new("pin")).group(3).show(ui, &mut code.borrow_mut()));
                    TextField::new().id(Id::new("text")).clearable().show(ui, &mut text.borrow_mut());
                });
            });
        };
        let ui = &mut ui;
        t.settle(ui);
        for (label, v) in [("Increase", 6.0), ("Decrease", 5.0)] {
            let r = t.find(label);
            assert!(close(r.w, 22.0 * k, 0.6) && close(r.h, 14.0 * k, 0.6), "{k}: {r:?}");
            t.click_at(r.at(0.5, 0.5), ui);
            assert_eq!(n.get(), v, "{k}");
        }
        // The next digit replaces the one in the box that was pressed.
        let second = t.ui.rect_of(Id::new("pin").with(("box", 1usize))).unwrap();
        assert!(close(second.h, 52.0 * k, 0.6) && close(second.w, 46.0 * k, 0.6), "{k}: {second:?}");
        t.click_at(second.at(0.9, 0.5), ui);
        t.type_text("9", ui);
        assert_eq!(*code.borrow(), "1934", "{k}");
        // Icons at the end of a field.
        let (field, clear) = (at(&t, "text"), t.find("Clear"));
        assert!(clear.right() < field.right() && close(clear.w, 23.0 * k, 0.6), "{k}: {clear:?}");
        t.click_at(clear.at(0.2, 0.5), ui);
        assert!(text.borrow().is_empty(), "{k}");
    }
}

#[test]
fn the_pointer_finds_what_is_drawn_in_tabs_and_sheets() {
    for k in [0.75, 1.5] {
        let (tab, page, open) = (Cell::new(0), Cell::new(0), Cell::new(false));
        let files = RefCell::new(vec!["one.rs", "two 二.rs", "three.rs"]);
        let mut t = Harness::new(1000.0, 800.0);
        let mut ui = |ui: &mut Ui| {
            scaled(ui, k, |ui| {
                Container::new(Style::column().padding(20.0).gap(20.0).align(Align::Start).fill()).show(ui, |ui| {
                    let (mut a, mut b, mut o) = (tab.get(), page.get(), open.get());
                    let r = Tabs::new(files.borrow().iter().copied()).closable().reorderable().show(ui, &mut a);
                    r.apply(&mut files.borrow_mut());
                    BottomBar::new([(icons::HOME, "Home"), (icons::SEARCH, "Search 搜索"), (icons::USER, "Me")]).show(ui, &mut b);
                    Sheet::new(Edge::Left).id(Id::new("it")).title("Queue").detents([200.0, 500.0]).show(ui, &mut o, |ui| ui.label("Inside"));
                    (tab.set(a), page.set(b), open.set(o));
                });
            });
        };
        let ui = &mut ui;
        t.settle(ui);
        t.click_at(t.find("two 二.rs").at(0.1, 0.5), ui);
        t.click_at(t.find("Search 搜索").at(0.1, 0.1), ui);
        assert_eq!((tab.get(), page.get()), (1, 1), "{k}");
        t.settle(ui);
        let cross = t.find("Close one.rs");
        assert!(close(cross.w, 18.0 * k, 0.6) && close(cross.h, 18.0 * k, 0.6), "{k}: {cross:?}");
        // A tab follows the pointer and lands where it is let go.
        let (a, b) = (t.find("one.rs").center(), t.find("three.rs").center());
        t.drag(a, b + vec2(20.0 * k, 0.0), ui);
        t.settle(ui);
        assert_eq!(*files.borrow(), ["two 二.rs", "three.rs", "one.rs"], "{k}");
        t.click_at(t.find("Close three.rs").at(0.15, 0.5), ui);
        assert_eq!(*files.borrow(), ["two 二.rs", "one.rs"], "{k}");

        // The edge of a sheet stays at the pointer, and snaps to the next size.
        open.set(true);
        t.settle(ui);
        let wide = |t: &Harness| t.ui.rect_of(Id::new("it").with("sheet")).unwrap();
        assert!(close(wide(&t).w, 200.0, 0.6), "{k}: {:?}", wide(&t));
        let grip = t.find("Resize").center();
        t.move_to(grip);
        t.press();
        t.step(FRAME, ui);
        for i in 1..=10 {
            t.move_to(grip + vec2(20.0 * i as f32, 0.0));
            t.step(FRAME, ui);
        }
        t.run(0.5, ui);
        assert!(close(wide(&t).right() - grip.x, 200.0 + (wide(&t).right() - t.find("Resize").center().x), 2.0), "{k}");
        t.release();
        t.settle(ui);
        assert!(close(wide(&t).w, 500.0, 0.6), "{k}: {:?}", wide(&t));
        let cross = t.find("Close");
        assert!(close(cross.right(), wide(&t).right() - 16.0 * k, 0.6), "{k}: {cross:?}");
        t.click_at(cross.at(0.2, 0.5), ui);
        assert!(!open.get(), "{k}");
    }
}

#[test]
fn what_is_open_does_not_slide_when_the_scale_changes() {
    // A slider for the size of everything may stand in the sheet itself.
    let sheet = |edge: Edge, own: Option<f32>| {
        move |ui: &mut Ui| {
            let mut s = Sheet::new(edge).id(Id::new("it")).title("Queue 队列").modeless();
            if let Some(v) = own {
                s = s.size(v);
            }
            s.show(ui, &mut true, |ui| {
                ui.label("Inside");
                ui.dialog_footer(|ui| ui.button("Done"));
            });
        }
    };
    let tabs = |line: bool| {
        move |ui: &mut Ui| {
            Container::new(Style::column().width(400.0)).show(ui, |ui| {
                let row = Tabs::new((0..12).map(|i| TabItem::new(format!("File {i}")).badge("7"))).id(Id::new("row"));
                (if line { row.underline() } else { row }).show(ui, &mut 0);
                Tabs::new(["Day", "Week", "Month"]).show(ui, &mut 2);
            });
        }
    };
    let pages: [(&str, &dyn Fn(&mut Ui)); 8] = [
        ("right", &sheet(Edge::Right, None)),
        ("left", &sheet(Edge::Left, None)),
        ("bottom", &sheet(Edge::Bottom, None)),
        ("top", &sheet(Edge::Top, None)),
        ("own", &sheet(Edge::Right, Some(300.0))),
        ("own bottom", &sheet(Edge::Bottom, Some(200.0))),
        ("tabs", &tabs(false)),
        ("line", &tabs(true)),
    ];
    for (what, page) in pages {
        let mut t = Harness::new(900.0, 700.0);
        plain(&mut t, Scheme::Light);
        t.settle(&mut |ui| scaled(ui, 1.0, page));
        for k in [1.5, 0.75, 1.0] {
            let ui: Build = &mut |ui| scaled(ui, k, page);
            // The height of the content is known a little later, to about a pixel, and comes to rest
            // softly. A sheet that slides is off by more than 100.
            (0..3).for_each(|_| t.step(FRAME, ui));
            let soon = t.snapshot();
            t.settle(ui);
            let (far, place) = apart(&soon, &t.snapshot());
            assert!(far < 30, "{what} {k}: {far} at {place:?}");
        }
    }
}

#[test]
fn the_chosen_tab_stays_in_view_when_the_scale_changes() {
    for line in [false, true] {
        let mut t = Harness::new(500.0, 200.0);
        let page = |ui: &mut Ui| {
            Container::new(Style::column().width(300.0)).show(ui, |ui| {
                let row = Tabs::new((0..30).map(|i| format!("File {i}"))).id(Id::new("row"));
                (if line { row.underline() } else { row }).show(ui, &mut 17);
            });
        };
        for k in [1.0, 1.5, 0.75, 2.0, 1.0] {
            t.settle(&mut |ui| scaled(ui, k, page));
            let (tab, row) = (t.find("File 17"), at(&t, "row"));
            assert!(tab.x >= row.x && tab.right() <= row.right(), "{k}: {tab:?} in {row:?}");
        }
    }
}

#[test]
fn small_marks_and_pulls_follow_too() {
    // How dark something is altogether, in pixels.
    let ink = |i: &Image, r: Rect| {
        let w = i.width() as usize;
        let light = |x: usize, y: usize| i.pixels()[(y * w + x) * 4 + 1] as f32 / 255.0;
        let back = light(r.x as usize, r.y as usize);
        let all = (r.y as usize..r.bottom() as usize).flat_map(|y| (r.x as usize..r.right() as usize).map(move |x| (x, y)));
        all.map(|(x, y)| (light(x, y) - back).abs()).sum::<f32>()
    };
    for k in [0.75, 1.5, 2.0] {
        let mut seen = Vec::new();
        for (screen, theme) in [(k, 1.0), (1.0, k)] {
            let mut t = Harness::with_scale(300.0 * theme, 200.0 * theme, screen);
            plain(&mut t, Scheme::Light);
            let ui: Build = &mut |ui| {
                scaled(ui, theme, |ui| {
                    column(ui, theme, |ui| {
                        // Not a lens, which bends the same few pixels whatever the size.
                        ui.with_theme(|t| t.glass_knob = Some(Glass::solid(Color::WHITE)), |ui| ui.switch("Pull", &mut false));
                        Markdown::new("- One\n  - Nested").show(ui);
                    })
                })
            };
            t.settle(ui);
            // The ring in front of the inner entry.
            let r = t.find("Nested");
            let ring = rect((r.x - 18.0 * theme) * screen, r.y * screen, 14.0 * k, r.h * screen);
            let ring = ink(&t.snapshot(), ring);
            // A switch gives way a little past its end.
            let r = t.find("Pull");
            let from = vec2(r.right() - 34.0 * theme, r.center().y);
            t.move_to(from);
            t.press();
            for i in 1..=8 {
                t.move_to(from + vec2(20.0 * theme * i as f32, 0.0));
                t.step(FRAME, ui);
            }
            t.run(0.5, ui);
            seen.push((ring, t.snapshot()));
        }
        let (a, b) = (&seen[0], &seen[1]);
        assert!(a.0 > 3.0 && close(a.0, b.0, a.0 * 0.08), "{k}: ring {} and {}", a.0, b.0);
        let (far, place) = apart(&a.1, &b.1);
        assert!(far < 12, "{k}: {far} at {place:?}");
    }
}

#[test]
fn the_lens_of_a_clock_does_not_reach_the_next_row() {
    for k in [0.5, 0.75, 1.0, 1.5] {
        let mut t = Harness::new(300.0 * k, 220.0 * k);
        plain(&mut t, Scheme::Light);
        let page = |ui: &mut Ui| _ = TimePicker::new().id(Id::new("time")).show(ui, &mut TimeOfDay::new(9, 41));
        t.settle(&mut |ui| scaled(ui, k, |ui| column(ui, k, page)));
        let (picture, r) = (t.snapshot(), at(&t, "time"));
        let light = |x: usize, y: usize| picture.pixels()[(y * picture.width() as usize + x) * 4 + 1];
        // Its lower rim is one even band below the hours, with no pieces of numbers in it.
        let rim = r.center().y + 19.0 * k;
        for y in (rim - 5.0 * k) as usize..rim as usize {
            let row = (r.x as usize + (24.0 * k) as usize..r.x as usize + (84.0 * k) as usize).map(|x| light(x, y));
            let (lo, hi) = row.fold((255, 0), |(lo, hi), v| (v.min(lo), v.max(hi)));
            assert!(hi - lo < 14, "{k}: {lo} and {hi} in line {y}");
        }
    }
}

#[test]
fn the_drop_of_a_bar_leaves_its_words_alone() {
    for k in [0.5, 0.75, 1.5] {
        let mut seen = Vec::new();
        for (screen, theme) in [(k, 1.0), (1.0, k)] {
            let mut t = Harness::with_scale(300.0 * theme, 90.0 * theme, screen);
            plain(&mut t, Scheme::Light);
            let bar = |ui: &mut Ui| _ = BottomBar::new((0..5).map(|i| TabItem::new(format!("Item {i}")).icon(icons::HOME))).show(ui, &mut 1);
            t.settle(&mut |ui| scaled(ui, theme, |ui| column(ui, theme, |ui| Container::new(Style::column().width(260.0 * theme)).show(ui, bar))));
            seen.push((t.snapshot(), t.find("Item 1")));
        }
        let ((a, _), (b, r)) = (&seen[0], &seen[1]);
        let light = |i: &Image, x: usize, y: usize| i.pixels()[(y * i.width() as usize + x) * 4 + 1] as i32;
        let all = (r.y as usize..r.bottom() as usize).flat_map(|y| (r.x as usize..r.right() as usize).map(move |x| (x, y)));
        let far = all.map(|(x, y)| (light(a, x, y) - light(b, x, y)).abs()).max().unwrap_or(0);
        assert!(far < 35, "{k}: {far}");
    }
}

#[test]
fn nothing_is_cut_off() {
    // Words of both scripts have the room that they need, whatever the size.
    for k in [0.75, 1.0, 1.25, 1.5, 2.0] {
        let words = ["Save 保存更改", "Gyjpq", "很长的文件名字"];
        let mut keys = Some((Modifiers::CTRL.with_shift(), Key::Char('k')));
        let (t, need) = alone(k, |ui| {
            Container::new(Style::column().padding(20.0).gap(10.0).align(Align::Start)).show(ui, |ui| {
                Tabs::new(words.map(|w| TabItem::new(format!("t{w}")))).show(ui, &mut 0);
                BottomBar::new(words.map(|w| TabItem::new(format!("b{w}")).icon(icons::HOME))).show(ui, &mut 0);
                for w in words {
                    Button::new(format!("s{w}")).small().show(ui);
                    TextField::new().placeholder(format!("f{w}")).small().show(ui, &mut String::new());
                }
                ShortcutField::new().label("Keys").small().show(ui, &mut keys);
            });
            // The size of the words in each, and the least room beside them.
            let mut need = Vec::new();
            for (kind, font, room) in [("t", 14.0, 20.0), ("b", 10.5, 6.0), ("s", 12.5, 20.0), ("f", 12.5, 16.0)] {
                for w in words {
                    let name = format!("{kind}{w}");
                    let size = ui.layout_text(&TextSpec::new(name.as_str(), TextStyle::new(font * k, 500)), None).size;
                    need.push((name, size + vec2(room * k, 0.0)));
                }
            }
            need
        });
        for (name, need) in need {
            let r = t.find(&name);
            assert!(r.w >= need.x && r.h >= need.y, "{k} {name}: {r:?} and {need:?}");
        }
    }
}

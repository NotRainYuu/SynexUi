//! Lists, tables, trees, split views, carousels and pictures.

use std::collections::{BTreeSet, HashSet};
use synex_ui::prelude::*;

const BLUE: u32 = 0x0A84FF;
const GREEN: u32 = 0x30B85A;
const ORANGE: u32 = 0xFF9500;
const PINK: u32 = 0xFF375F;
const PURPLE: u32 = 0xA259E6;
const TEAL: u32 = 0x24A9C7;

const PLACES: [(&str, &str, &str); 4] = [
    ("dusk-lake.jpg", "暮色湖畔", "入夜前最后的一点光"),
    ("dunes.jpg", "沙丘", "风在清晨画出的线条"),
    ("petals.jpg", "花瓣", "近处的颜色"),
    ("night-city.jpg", "夜城", "雨后的街道"),
];

fn wallpaper(file: &str) -> String {
    format!("{}/assets/wallpapers/{file}", env!("CARGO_MANIFEST_DIR"))
}

#[derive(Clone)]
struct Task {
    id: u32,
    title: &'static str,
    detail: &'static str,
    icon: Icon,
    color: u32,
}

#[derive(Clone)]
struct Song {
    id: u32,
    title: &'static str,
    artist: &'static str,
    album: &'static str,
    plays: u32,
    seconds: u32,
}

/// Something to buy, or a group of such things.
struct Ware {
    id: u32,
    name: String,
    count: u32,
    price: u32,
    from: &'static str,
    note: String,
    parts: Vec<Ware>,
}

impl Ware {
    fn total(&self) -> u32 {
        if self.parts.is_empty() { self.count * self.price } else { self.parts.iter().map(Ware::total).sum() }
    }
    fn find(all: &mut [Ware], id: u32) -> Option<&mut Ware> {
        all.iter_mut().find_map(|w| if w.id == id { Some(w) } else { Ware::find(&mut w.parts, id) })
    }
}

fn wares() -> Vec<Ware> {
    let ware = |id, name: &str, count, price, from, note: &str| Ware { id, name: name.into(), count, price, from, note: note.into(), parts: Vec::new() };
    let group = |id, name: &str, parts| Ware { parts, ..ware(id, name, 0, 0, "", "") };
    vec![
        group(1, "书房", vec![
            group(2, "书桌", vec![ware(3, "胡桃木桌面", 1, 860, "木器坊", "长 1.6 米"), ware(4, "升降桌腿", 1, 1290, "站立办公", ""), ware(5, "理线槽", 2, 39, "站立办公", "黑色")]),
            ware(6, "阅读灯", 1, 329, "光与影", "色温可调"),
            ware(7, "书架隔板", 6, 75, "木器坊", ""),
        ]),
        group(8, "阳台", vec![ware(9, "陶土花盆", 8, 24, "青禾园艺", "直径 20 厘米"), ware(10, "折叠椅", 2, 189, "轻居", "")]),
        ware(11, "搬运和安装", 1, 480, "同城快运", "周六上午"),
    ]
}

/// What the page starts with.
struct Data {
    sections: AccordionOpen,
    advanced: bool,
    note: bool,
    side: f32,
    preview: f32,
    file: Option<&'static str>,
    tasks: Vec<Task>,
    next_task: u32,
    task: Option<u32>,
    mails: BTreeSet<u32>,
    person: Option<usize>,
    songs: Vec<Song>,
    sort: Option<TableSort>,
    playing: BTreeSet<u32>,
    wares: Vec<Ware>,
    unfolded: HashSet<u32>,
    ware: Option<u32>,
    place: usize,
    record: usize,
    fit: usize,
    boxes: [Vec<&'static str>; 3],
}

impl Default for Data {
    fn default() -> Self {
        let task = |id, title, detail, icon, color| Task { id, title, detail, icon, color };
        let song = |id, title, artist, album, plays, seconds| Song { id, title, artist, album, plays, seconds };
        Data {
            sections: AccordionOpen::default().with("外观"),
            advanced: true,
            note: false,
            side: 0.36,
            preview: 0.58,
            file: Some("dusk-lake.jpg"),
            tasks: vec![
                task(1, "整理旅行照片", "挑出 40 张做成相册", icons::IMAGE, PURPLE),
                task(2, "回复设计评审", "今天 17:00 之前", icons::MAIL, BLUE),
                task(3, "预订高铁票", "周五下午，靠窗", icons::CALENDAR, ORANGE),
                task(4, "给植物浇水", "每三天一次", icons::HEART, GREEN),
                task(5, "练琴半小时", "新曲子的第二段", icons::MUSIC, PINK),
            ],
            next_task: 6,
            task: Some(2),
            mails: [1, 2, 4].into(),
            person: Some(3),
            songs: vec![
                song(1, "海边的信", "林远", "潮汐", 1284, 243),
                song(2, "午夜电车", "北岸乐队", "末班", 982, 198),
                song(3, "慢慢亮起来", "苏南", "晨光", 2417, 221),
                song(4, "Glass Garden", "Mira Holt", "Refractions", 764, 305),
                song(5, "雨停之后", "林远", "潮汐", 1830, 256),
                song(6, "纸飞机", "北岸乐队", "末班", 415, 174),
                song(7, "Northern Line", "The Quiet Hours", "Maps", 1569, 287),
                song(8, "云的背面", "苏南", "晨光", 1102, 232),
            ],
            sort: None,
            playing: [3].into(),
            wares: wares(),
            unfolded: [1, 2].into(),
            ware: None,
            place: 0,
            record: 1,
            fit: 0,
            boxes: [vec!["写发布说明", "更新截图", "检查翻译"], vec!["修复滚动"], vec!["设计图标"]],
        }
    }
}

#[derive(Default)]
pub struct CollectionsPage {
    data: Data,
}

impl CollectionsPage {
    pub fn show(&mut self, ui: &mut Ui) {
        let d = &mut self.data;
        column().gap(20.0).show(ui, |ui| {
            files(ui, d);
            grid_fit(300.0).gap(20.0).align(Align::Start).show(ui, |ui| {
                column().gap(20.0).show(ui, |ui| {
                    tasks(ui, d);
                    mails(ui, d);
                });
                column().gap(20.0).show(ui, |ui| {
                    sections(ui, d);
                    people(ui, d);
                });
            });
            songs(ui, d);
            order(ui, d);
            places(ui, d);
            board(ui, d);
            pictures(ui, d);
        });
    }
}

/// A heading with room for buttons at the end.
fn title(ui: &mut Ui, text: &str, hint: &str, trailing: impl FnOnce(&mut Ui)) {
    row().gap(8.0).show(ui, |ui| {
        column().gap(4.0).grow(1.0).width(0.0).show(ui, |ui| {
            ui.heading(text);
            ui.secondary(hint);
        });
        trailing(ui);
    });
}

// --- A file browser: tree, split views and a preview --------------------------

const FOLDERS: [&str; 6] = ["图片", "壁纸", "截图", "项目", "src", "音乐"];
const PHOTOS: [&str; 4] = ["dusk-lake.jpg", "dunes.jpg", "petals.jpg", "night-city.jpg"];

fn tree(t: &mut TreeUi<&'static str>) {
    let file = |name| TreeItem::new(name, name);
    t.branch(TreeItem::new("图片", "图片").start_open(), |t| {
        t.branch(TreeItem::new("壁纸", "壁纸").start_open(), |t| {
            for name in PHOTOS {
                t.leaf(file(name).icon(icons::IMAGE));
            }
        });
        t.branch(TreeItem::new("截图", "截图"), |t| {
            for name in ["首页.png", "设置.png", "深色模式.png"] {
                t.leaf(file(name).icon(icons::IMAGE));
            }
        });
    });
    t.branch(TreeItem::new("项目", "项目").start_open(), |t| {
        t.branch(TreeItem::new("src", "src"), |t| {
            for name in ["main.rs", "glass.rs", "theme.rs", "widgets.rs"] {
                t.leaf(file(name).icon(icons::CODE));
            }
        });
        t.leaf(file("说明.md").icon(icons::FILE_TEXT).detail("4 KB"));
        t.leaf(file("计划表.xlsx").detail("86 KB"));
    });
    t.branch(TreeItem::new("音乐", "音乐"), |t| {
        for name in ["海边的信.flac", "午夜电车.flac", "慢慢亮起来.flac"] {
            t.leaf(file(name).icon(icons::MUSIC));
        }
    });
    t.leaf(file("待办.txt").icon(icons::FILE_TEXT).detail("1 KB"));
}

fn files(ui: &mut Ui, d: &mut Data) {
    Panel::new().show(ui, |ui| {
        title(ui, "文件", "拖动分隔条，双击复原；树可以用方向键和打字来查找", |_| {});
        Well::new().padding(0.0).height(380.0).show(ui, |ui| {
            let (side, preview, file) = (&mut d.side, &mut d.preview, &mut d.file);
            let mut name = *file;
            let left = |ui: &mut Ui| {
                ScrollArea::vertical().content(|s| s.padding(8.0)).show(ui, |ui| Tree::new().show(ui, &mut name, tree));
            };
            let shown = file.unwrap_or("没有选择文件");
            let picture = PHOTOS.contains(&shown);
            let folder = FOLDERS.contains(&shown);
            let right = |ui: &mut Ui| {
                let top = |ui: &mut Ui| {
                    Container::new(Style::column().padding(12.0).fill()).show(ui, |ui| {
                        if picture {
                            ImageView::file(wallpaper(shown)).label(shown).zoomable().grow(1.0).height(0.0).show(ui);
                        } else {
                            ui.centered(|ui| {
                                ui.icon(if folder { icons::FOLDER } else { icons::FILE_TEXT }, 40.0);
                                ui.secondary(shown);
                            });
                        }
                    });
                };
                let bottom = |ui: &mut Ui| {
                    ScrollArea::vertical().content(|s| s.padding((16.0, 12.0)).gap(6.0)).show(ui, |ui| {
                        ui.subheading(shown);
                        let kind = match () {
                            _ if picture => "JPEG 图像",
                            _ if folder => "文件夹",
                            _ if shown.ends_with(".png") => "PNG 图像",
                            _ => "文件",
                        };
                        for (name, value) in [("类型", kind), ("位置", "本地磁盘"), ("修改时间", "昨天 21:46"), ("权限", "可读写")] {
                            row().show(ui, |ui| {
                                Label::new(name).tone(Tone::Secondary).width(72.0).show(ui);
                                ui.label(value);
                            });
                        }
                    });
                };
                Split::vertical().min_sizes(110.0, 72.0).default_value(0.58).show(ui, preview, top, bottom);
            };
            Split::horizontal().min_sizes(170.0, 240.0).collapsible(true, false).default_value(0.36).show(ui, side, left, right);
            *file = name;
        });
    });
}

// --- Lists --------------------------------------------------------------------

fn tasks(ui: &mut Ui, d: &mut Data) {
    Panel::new().show(ui, |ui| {
        title(ui, "今天", "拖动可以排序", |ui| {
            if ui.icon_button(icons::PLUS, "添加任务").clicked {
                let at = d.tasks.iter().position(|t| Some(t.id) == d.task).map_or(0, |i| i + 1);
                d.tasks.insert(at, Task { id: d.next_task, title: "新的任务", detail: "还没有说明", icon: icons::STAR, color: TEAL });
                d.next_task += 1;
            }
            let at = d.tasks.iter().position(|t| Some(t.id) == d.task);
            if ui.disabled(at.is_none(), |ui| ui.icon_button(icons::TRASH, "删除任务")).clicked && let Some(i) = at {
                take_task(d, i);
            }
        });
        let out = List::new()
            .reorderable()
            .separators(52.0)
            .radius(14.0)
            .margin((-10.0, 0.0))
            .empty(icons::CHECK, "都做完了", "用右上角的加号添加任务")
            .show(ui, &mut d.task, &d.tasks, |t| t.id, |ui, t, _| {
                ListRow::new(t.title).detail(t.detail).icon_tile(t.icon, Color::hex(t.color)).grip().show(ui);
            });
        let mut done = None;
        let out = out.context_menu(ui, |m, i| {
            if m.item("完成").icon(icons::CHECK).clicked() {
                done = Some(i);
            }
        });
        if let Some(m) = out.moved {
            m.apply(&mut d.tasks);
        }
        if let Some(i) = done {
            let t = take_task(d, i);
            ui.show_toast(Toast::success(format!("已完成“{}”", t.title)));
        }
    });
}

/// Take a task out. If it was chosen, its neighbour is next.
fn take_task(d: &mut Data, i: usize) -> Task {
    let t = d.tasks.remove(i);
    if d.task == Some(t.id) {
        d.task = d.tasks.get(i).or(d.tasks.last()).map(|t| t.id);
    }
    t
}

fn mails(ui: &mut Ui, d: &mut Data) {
    const MAILS: [(u32, &str, &str, Icon); 6] = [
        (1, "周末去爬山吗", "9:41", icons::MAIL),
        (2, "合同已签署", "昨天", icons::FILE_TEXT),
        (3, "第 12 期设计周刊", "昨天", icons::MAIL),
        (4, "会议改到三点", "周二", icons::CALENDAR),
        (5, "照片已经备份完成", "周一", icons::IMAGE),
        (6, "你的账单", "12 月 1 日", icons::FILE),
    ];
    Panel::new().show(ui, |ui| {
        title(ui, "收件箱", "按住 Ctrl 或 Shift 可以多选", |ui| {
            Label::new(format!("已选 {}", d.mails.len())).tone(Tone::Secondary).show(ui);
        });
        Well::new().padding(6.0).show(ui, |ui| {
            List::new().radius(9.0).row_height(36.0).show(ui, &mut d.mails, &MAILS, |m| m.0, |ui, m, _| {
                ListRow::new(m.1).icon(m.3).value(m.2).show(ui);
            });
        });
    });
}

fn people(ui: &mut Ui, d: &mut Data) {
    const NAMES: [&str; 10] = ["安然", "白露", "陈默", "方圆", "江河", "李想", "沈星", "唐棠", "叶知秋", "周舟"];
    const PEOPLE: usize = 100_000;
    let color = |i: usize| Color::hex([BLUE, PURPLE, PINK, ORANGE, GREEN, TEAL][i % 6]);
    let sections: Vec<VirtualSection> = (0..NAMES.len()).map(|i| VirtualSection::new(i * PEOPLE / NAMES.len(), NAMES[i])).collect();
    Panel::new().show(ui, |ui| {
        let list = Id::new("people");
        title(ui, "十万位联系人", "只创建看得见的行", |ui| {
            if ui.icon_button(icons::ARROW_UP, "回到开头").clicked {
                ui.scroll_to_row(list, 0);
            }
            if ui.icon_button(icons::ARROW_DOWN, "跳到中间").clicked {
                ui.scroll_to_row(list, PEOPLE / 2);
            }
        });
        Well::new().padding(0.0).height(300.0).show(ui, |ui| {
            VirtualList::new(PEOPLE).id(list).row_height(48.0).sections(&sections).inset(6.0).show(ui, &mut d.person, |ui, i| {
                let name = NAMES[i * NAMES.len() / PEOPLE];
                let dot = move |ui: &mut Ui| {
                    ui.canvas(30.0, 30.0, Sense::HOVER, move |p, r| p.rect(r, Radii::PILL, color(i)));
                };
                ListRow::new(format!("{name} {}", i + 1)).detail(format!("分机 {:06}", i * 7 % 1_000_000)).leading(dot).show(ui);
            });
        });
    });
}

// --- Folding --------------------------------------------------------------------

fn sections(ui: &mut Ui, d: &mut Data) {
    Panel::new().show(ui, |ui| {
        title(ui, "设置", "一次只展开一项", |_| {});
        let look = ui.scheme();
        Accordion::new().exclusive().show(ui, &mut d.sections, |a| {
            const LOOKS: [(&str, Scheme); 3] = [("自动", Scheme::Auto), ("浅色", Scheme::Light), ("深色", Scheme::Dark)];
            let now = LOOKS.iter().position(|l| l.1 == look).unwrap_or(0);
            a.section(Collapsible::new("外观").icon_tile(icons::PALETTE, Color::hex(PURPLE)).value(LOOKS[now].0), |ui| {
                ui.secondary("界面随壁纸的明暗切换深色与浅色，也可以固定为其中一种。");
                ui.row(|ui| {
                    for (i, (name, scheme)) in LOOKS.into_iter().enumerate() {
                        let b = Button::new(name).small();
                        if (if i == now { b.prominent() } else { b }).show(ui).clicked() {
                            ui.set_scheme(scheme);
                        }
                    }
                });
            });
            a.section(Collapsible::new("网络").icon_tile(icons::WIFI, Color::hex(BLUE)).value("已连接"), |ui| {
                ui.label("Studio-5G");
                ui.caption("信号强，5 GHz");
            });
            a.section(Collapsible::new("声音").icon_tile(icons::VOLUME, Color::hex(PINK)).value("60%"), |ui| {
                ui.secondary("提示音跟随系统音量。");
            });
        });
        Collapsible::new("高级").subtitle("很少需要改动的设置").icon(icons::SLIDERS).show(ui, &mut d.advanced, |ui| {
            ui.label("硬件加速已开启");
            ui.caption("动画以 144 Hz 呈现");
        });
        if Button::new(if d.note { "收起说明" } else { "展开说明" }).plain().small().align_self(Align::Start).show(ui).clicked {
            d.note = !d.note;
        }
        ui.collapse("note", d.note, |ui| ui.secondary("collapse 只负责高度的动画，标题和外观由你决定。"));
    });
}

// --- Table ----------------------------------------------------------------------

fn songs(ui: &mut Ui, d: &mut Data) {
    Panel::new().show(ui, |ui| {
        title(ui, "播放列表", "点标题排序，拖动标题换位置，拖动边缘调整列宽，右键点歌曲", |ui| {
            Label::new(format!("{} 首", d.songs.len())).tone(Tone::Secondary).show(ui);
        });
        let most = d.songs.iter().map(|s| s.plays).max().unwrap_or(1).max(1);
        let accent = ui.theme().accent;
        let track = ui.theme().fill;
        let out = Table::new()
            .column(TableColumn::new("歌曲").share(1.5).min_width(120.0).sortable())
            .column(TableColumn::new("艺人").sortable())
            .column(TableColumn::new("专辑"))
            .column(TableColumn::new("播放次数").width(160.0).sortable())
            .column(TableColumn::new("时长").width(80.0).align_end().sortable())
            .sort(d.sort)
            .reorderable()
            .zebra()
            .label("播放列表")
            .height(360.0)
            .margin((-8.0, 0.0))
            .show(ui, &mut d.playing, &d.songs, |s| s.id, |ui, s, column| match column {
                0 => ui.table_text(s.title),
                1 => ui.table_text(s.artist),
                2 => Label::new(s.album).tone(Tone::Secondary).ellipsis().show(ui),
                3 => {
                    let share = s.plays as f32 / most as f32;
                    ui.canvas(72.0, 5.0, Sense::HOVER, move |p, r| {
                        p.rect(r, Radii::PILL, track);
                        p.rect(rect(r.x, r.y, r.w * share, r.h), Radii::PILL, accent);
                    });
                    ui.table_text(s.plays.to_string());
                }
                _ => ui.table_text(format!("{}:{:02}", s.seconds / 60, s.seconds % 60)),
            });
        let (mut up, mut remove) = (None, None);
        let songs = &d.songs;
        let out = out.context_menu(ui, |m, i| {
            m.header(songs[i].title);
            if m.item("移到最前").icon(icons::ARROW_UP).enabled(i > 0).clicked() {
                up = Some(i);
            }
            m.separator();
            if m.item("从列表中移除").icon(icons::TRASH).danger().clicked() {
                remove = Some(i);
            }
        });
        if let Some(i) = up {
            d.songs[..=i].rotate_right(1);
            d.sort = None;
        }
        if let Some(i) = remove {
            d.songs.remove(i);
        }
        if let Some(sort) = out.sorted {
            d.sort = Some(sort);
            d.songs.sort_by(|a, b| {
                sort.order(match sort.column {
                    0 => a.title.cmp(b.title),
                    1 => a.artist.cmp(b.artist),
                    3 => a.plays.cmp(&b.plays),
                    _ => a.seconds.cmp(&b.seconds),
                })
            });
        }
    });
}

/// Rows that unfold, cells to edit and a first column that stays.
fn order(ui: &mut Ui, d: &mut Data) {
    Panel::new().show(ui, |ui| {
        let sum: u32 = d.wares.iter().map(Ware::total).sum();
        title(ui, "采购清单", "双击或按 F2 修改单元格，Tab 到下一格；横向滚动时第一列不动", |ui| {
            Label::new(format!("合计 ¥{sum}")).weight(600).show(ui);
        });
        let out = Table::new()
            .column(TableColumn::new("名称").width(230.0).editable())
            .column(TableColumn::new("数量").width(90.0).align_end().editable())
            .column(TableColumn::new("单价").width(110.0).align_end().editable())
            .column(TableColumn::new("小计").width(120.0).align_end())
            .column(TableColumn::new("供应商").width(160.0))
            .column(TableColumn::new("备注").width(260.0).editable())
            .column(TableColumn::new("编号").width(120.0))
            .freeze(1)
            .reorderable()
            .lines()
            .label("采购清单")
            .height(400.0)
            .margin((-8.0, 0.0))
            .show_tree(ui, &mut d.ware, &mut d.unfolded, &d.wares, |w| w.id, |w| &w.parts, |ui, w, column| {
                let single = w.parts.is_empty();
                match column {
                    0 => Label::new(&*w.name).weight(if single { 400 } else { 600 }).ellipsis().show(ui),
                    1 if single => ui.table_text(w.count.to_string()),
                    2 if single => ui.table_text(format!("¥{}", w.price)),
                    3 => ui.table_text(format!("¥{}", w.total())),
                    4 => ui.table_text(w.from),
                    5 => ui.table_text(&*w.note),
                    6 => Label::new(format!("CG-{:04}", w.id)).tone(Tone::Secondary).show(ui),
                    _ => {}
                }
                match column {
                    0 => ui.table_value(&*w.name),
                    2 if single => ui.table_value(w.price.to_string()),
                    _ => {}
                }
            });
        if let Some(e) = out.edited
            && let Some(w) = Ware::find(&mut d.wares, e.row)
        {
            let text = e.text.trim();
            match e.column {
                0 if !text.is_empty() => w.name = text.into(),
                // Anything that is not a number leaves the old one.
                1 => w.count = text.parse().unwrap_or(w.count).min(9999),
                2 => w.price = text.parse().unwrap_or(w.price).min(99_999),
                5 => w.note = text.into(),
                _ => {}
            }
        }
    });
}

// --- Carousels and pictures -------------------------------------------------------

fn places(ui: &mut Ui, d: &mut Data) {
    Panel::new().show(ui, |ui| {
        title(ui, "精选壁纸", "拖动、滚动或用方向键翻页，停下来时会自动播放", |_| {});
        let slides = Carousel::new(PLACES.len()).card_height(260.0).peek(56.0).endless().auto_advance(6.0).label("精选壁纸");
        slides.show(ui, &mut d.place, |ui, i| {
            let (file, name, about) = PLACES[i];
            stack().grow(1.0).show(ui, |ui| {
                ImageView::file(wallpaper(file)).label(name).radius(20.0).fill().show(ui);
                Container::new(Style::column().justify(Justify::End).align(Align::Start).padding(14.0)).show(ui, |ui| {
                    Panel::card().radius(14.0).padding((14.0, 10.0)).gap(2.0).show(ui, |ui| {
                        ui.subheading(name);
                        ui.caption(about);
                    });
                });
            });
        });
        ui.separator();
        title(ui, "唱片", "点两侧的封面翻到那一张", |_| {});
        const RECORDS: [(&str, u32, u32); 7] = [
            ("潮汐", 0x2B5876, 0x4E9FB5),
            ("末班", 0x3A1C71, 0xD76D77),
            ("晨光", 0xF2994A, 0xF2C94C),
            ("Refractions", 0x0F2027, 0x2C7744),
            ("Maps", 0x614385, 0x516395),
            ("远山", 0x355C7D, 0xC06C84),
            ("静默", 0x232526, 0x5C6470),
        ];
        let shelf = Carousel::new(RECORDS.len()).cover_flow().endless().card_width(190.0).card_height(190.0).radius(18.0).label("唱片");
        shelf.show(ui, &mut d.record, |ui, i| {
            let (name, from, to) = RECORDS[i];
            let cover = Node::new(ui.make_id("cover"), Style::column().grow(1.0).justify(Justify::End).padding(16.0));
            let cover = cover.paint(move |p, r| {
                p.rect(r, 18.0, Fill::vertical(Color::hex(to), Color::hex(from)));
                p.with_clip(r, 18.0, |p| {
                    let at = vec2(r.right() - 40.0, r.y + 44.0);
                    p.rect(Rect::from_center_size(at, vec2(150.0, 150.0)), Radii::PILL, Color::white(0.08));
                    p.rect(Rect::from_center_size(at, vec2(84.0, 84.0)), Radii::PILL, Color::white(0.10));
                });
                p.stroke(r, 18.0, 1.0, Color::white(0.18));
            });
            ui.add(cover, |ui| Label::new(name).text_size(18.0).weight(700).color(Color::WHITE).show(ui));
        });
    });
}

/// A card of the board: from which column, and which one there.
struct Card(usize, usize);

fn board(ui: &mut Ui, d: &mut Data) {
    Panel::new().show(ui, |ui| {
        title(ui, "拖放", "把卡片拖到另一列；放到别处会飞回去", |_| {});
        let mut moved = None;
        row().gap(14.0).align(Align::Stretch).show(ui, |ui| {
            for (to, name) in ["待办", "进行中", "完成"].into_iter().enumerate() {
                let id = Id::new("gallery-board").with(to);
                let over = ui.animate_bool(id.with("over"), ui.drop_hovered::<Card>(id), Spring::SNAPPY);
                Panel::card().id(id).tint(Color::white(0.06 + 0.16 * over)).grow(1.0).width(0.0).min_height(210.0).gap(8.0).show(ui, |ui| {
                    ui.subheading(name);
                    for (i, card) in d.boxes[to].iter().enumerate() {
                        let show = |ui: &mut Ui| Button::new(*card).icon(icons::GRIP).width(Len::FULL).show(ui);
                        let r = show(ui);
                        ui.drag_source(&r, || Card(to, i), show);
                    }
                });
                if let Some(card) = ui.drop_target::<Card>(id) {
                    moved = Some((card, to));
                }
            }
        });
        if let Some((Card(from, i), to)) = moved.filter(|m| m.0.0 != m.1 && m.0.1 < d.boxes[m.0.0].len()) {
            let card = d.boxes[from].remove(i);
            d.boxes[to].push(card);
        }
    });
}

fn pictures(ui: &mut Ui, d: &mut Data) {
    const FITS: [(&str, Fit); 3] = [("填满", Fit::Cover), ("完整显示", Fit::Contain), ("拉伸", Fit::Stretch)];
    Panel::new().show(ui, |ui| {
        title(ui, "图片", "滚轮缩放，拖动平移，双击放大", |ui| {
            for (i, (name, _)) in FITS.iter().enumerate() {
                let b = Button::new(*name).small();
                if (if i == d.fit { b.prominent() } else { b.plain() }).show(ui).clicked {
                    d.fit = i;
                }
            }
        });
        let fit = FITS.get(d.fit).map_or(Fit::Cover, |f| f.1);
        row().gap(12.0).align(Align::Stretch).show(ui, |ui| {
            ImageView::file(wallpaper("dunes.jpg")).label("可以缩放的沙丘").fit(fit).zoomable().height(280.0).grow(2.0).width(0.0).show(ui);
            column().gap(12.0).grow(1.0).width(0.0).show(ui, |ui| {
                ImageView::file(wallpaper("petals.jpg")).label("花瓣").fit(fit).height(0.0).grow(1.0).show(ui);
                ImageView::file(wallpaper("missing.jpg")).label("找不到的图片").height(0.0).grow(1.0).show(ui);
            });
        });
    });
}

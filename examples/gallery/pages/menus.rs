//! Menus and everything that chooses from a list.

use std::collections::BTreeSet;
use synex_ui::prelude::*;

const SORTS: [(&str, Icon); 3] = [("名称", icons::TAG), ("修改日期", icons::CLOCK), ("文件大小", icons::DATABASE)];
const PHOTOS: [(&str, u32, u32); 4] =
    [("湖边黄昏", 0xFF7E5F, 0x6A3093), ("晨雾山谷", 0x43C6AC, 0x191654), ("沙丘", 0xF6D365, 0xE07A5F), ("极光之夜", 0x00C9A7, 0x3A1C71)];
const WEEK: [&str; 7] = ["星期一", "星期二", "星期三", "星期四", "星期五", "星期六", "星期日"];
const CITIES: [(&str, &str); 14] = [
    ("北京 Beijing", "中国"),
    ("成都 Chengdu", "中国"),
    ("广州 Guangzhou", "中国"),
    ("杭州 Hangzhou", "中国"),
    ("上海 Shanghai", "中国"),
    ("深圳 Shenzhen", "中国"),
    ("东京 Tokyo", "日本"),
    ("京都 Kyoto", "日本"),
    ("大阪 Osaka", "日本"),
    ("巴黎 Paris", "欧洲"),
    ("柏林 Berlin", "欧洲"),
    ("伦敦 London", "欧洲"),
    ("里斯本 Lisbon", "欧洲"),
    ("维也纳 Vienna", "欧洲"),
];

pub struct MenusPage {
    last: String,
    grid: bool,
    snap: bool,
    sidebar: bool,
    zoom: u8,
    sort: usize,
    descending: bool,
    photos: Vec<usize>,
    favourite: BTreeSet<usize>,
    quality: usize,
    /// Files in the menu of recent ones.
    recent: Vec<&'static str>,
    city: Option<usize>,
    repeat: BTreeSet<usize>,
    font: usize,
    year: usize,
    month: usize,
    day: usize,
    hour: usize,
    minute: usize,
    timer: usize,
}

impl Default for MenusPage {
    fn default() -> Self {
        MenusPage {
            last: "还没有选择任何操作".into(),
            grid: true,
            snap: false,
            sidebar: true,
            zoom: 1,
            sort: 1,
            descending: true,
            photos: (0..PHOTOS.len()).collect(),
            favourite: BTreeSet::from([0]),
            quality: 2,
            recent: vec!["湖边黄昏.png", "晨雾山谷.jpg", "旅行计划.md"],
            city: None,
            repeat: BTreeSet::from([0, 1, 2, 3, 4]),
            font: 3,
            year: 6,
            month: 5,
            day: 17,
            hour: 9,
            minute: 41,
            timer: 4,
        }
    }
}

impl MenusPage {
    pub fn show(&mut self, ui: &mut Ui) {
        // A menu only shows its shortcuts; hearing them is up to the page.
        for (key, name) in [('n', "新建"), ('o', "打开"), ('s', "保存"), ('z', "撤销"), ('x', "剪切"), ('c', "拷贝"), ('v', "粘贴"), ('f', "查找")] {
            if ui.shortcut(Modifiers::COMMAND, Key::Char(key)) {
                self.done(name);
            }
        }
        if ui.shortcut(Modifiers::COMMAND.with_shift(), Key::Char('s')) {
            self.done("另存为");
        }
        if ui.shortcut(Modifiers::NONE, Key::F(1)) {
            self.done("使用手册");
        }
        if ui.shortcut(Modifiers::NONE, Key::Char('g')) {
            self.grid = !self.grid;
        }
        self.menu_bar(ui);
        self.buttons(ui);
        self.context(ui);
        self.selects(ui);
        self.wheels(ui);
    }

    fn done(&mut self, what: &str) {
        self.last = format!("刚刚执行：{what}");
    }

    fn menu_bar(&mut self, ui: &mut Ui) {
        let mut close = false;
        Panel::new().padding((14.0, 10.0)).gap(8.0).show(ui, |ui| {
            Container::new(Style::row().gap_xy(12.0, 6.0).wrap()).show(ui, |ui| {
                MenuBar::new().show(ui, |bar| {
                    bar.menu("文件(F)", |m| {
                        if m.item("新建").icon(icons::FILE).shortcut("Ctrl+N").clicked() {
                            self.done("新建");
                        }
                        if m.item("打开…").icon(icons::FOLDER_OPEN).shortcut("Ctrl+O").clicked() {
                            self.done("打开");
                        }
                        m.item("最近打开").icon(icons::CLOCK).submenu(|m| {
                            for name in self.recent.clone() {
                                if m.item(name).clicked() {
                                    self.done(name);
                                }
                            }
                            if self.recent.is_empty() {
                                m.item("没有记录").enabled(false);
                            }
                            m.separator();
                            if m.item("清除记录").danger().enabled(!self.recent.is_empty()).clicked() {
                                self.recent.clear();
                                self.done("清除记录");
                            }
                        });
                        m.separator();
                        if m.item("保存").icon(icons::SAVE).shortcut("Ctrl+S").clicked() {
                            self.done("保存");
                        }
                        m.item("导出").icon(icons::UPLOAD).submenu(|m| {
                            if m.item("PNG 图片").description("无损，适合截图").clicked() {
                                self.done("导出 PNG 图片");
                            }
                            if m.item("JPEG 图片").description("体积小，适合照片").clicked() {
                                self.done("导出 JPEG 图片");
                            }
                            m.item("更多格式").submenu(|m| {
                                for name in ["WebP", "TIFF", "PDF"] {
                                    if m.item(name).clicked() {
                                        self.done(&format!("导出 {name}"));
                                    }
                                }
                            });
                        });
                        m.separator();
                        if m.item("关闭窗口").shortcut("Alt+F4").clicked() {
                            close = true;
                        }
                    });
                    bar.menu("编辑(E)", |m| {
                        if m.item("撤销").icon(icons::UNDO).shortcut("Ctrl+Z").clicked() {
                            self.done("撤销");
                        }
                        m.item("重做").icon(icons::REDO).shortcut("Ctrl+Y").enabled(false);
                        m.separator();
                        for (name, icon, keys) in [("剪切", icons::CUT, "Ctrl+X"), ("拷贝", icons::COPY, "Ctrl+C"), ("粘贴", icons::PASTE, "Ctrl+V")] {
                            if m.item(name).icon(icon).shortcut(keys).clicked() {
                                self.done(name);
                            }
                        }
                        m.separator();
                        if m.item("查找…").icon(icons::SEARCH).shortcut("Ctrl+F").clicked() {
                            self.done("查找");
                        }
                    });
                    bar.menu("视图(V)", |m| {
                        m.toggle("显示网格", &mut self.grid).shortcut("G");
                        m.toggle("对齐到网格", &mut self.snap).enabled(self.grid);
                        m.toggle("显示侧边栏", &mut self.sidebar).keep_open();
                        m.separator();
                        m.header("缩放");
                        for (i, z) in ["50%", "100%", "200%"].into_iter().enumerate() {
                            m.radio(z, &mut self.zoom, i as u8);
                        }
                    });
                    bar.menu("帮助(H)", |m| {
                        if m.item("使用手册").icon(icons::BOOKMARK).shortcut("F1").clicked() {
                            self.done("使用手册");
                        }
                        if m.item("关于 SynexUI").icon(icons::INFO).clicked() {
                            self.done("关于 SynexUI");
                        }
                    });
                });
                ui.spacer();
                ui.caption("按 Alt 或 F10 可用键盘操作");
            });
        });
        if close {
            ui.request_close();
        }
    }

    fn buttons(&mut self, ui: &mut Ui) {
        ui.panel(|ui| {
            head(ui, "按钮菜单", "按下即打开；按住拖到某一项再松手也可以。");
            Container::new(Style::row().gap(12.0).wrap()).show(ui, |ui| {
                MenuButton::new("排序").icon(icons::SORT).show(ui, |m| {
                    m.header("排序方式");
                    for (i, (name, icon)) in SORTS.into_iter().enumerate() {
                        m.radio(name, &mut self.sort, i).icon(icon);
                    }
                    m.separator();
                    m.toggle("降序", &mut self.descending);
                });
                MenuButton::new("共享").icon(icons::SHARE).prominent().show(ui, |m| {
                    for (name, icon) in [("拷贝链接", icons::LINK), ("发送邮件", icons::MAIL), ("发送到手机", icons::PHONE)] {
                        if m.item(name).icon(icon).clicked() {
                            self.done(name);
                        }
                    }
                });
                SplitButton::new("保存").icon(icons::SAVE).menu_label("其他保存方式").show(ui, |m| {
                    if m.item("另存为…").shortcut("Ctrl+Shift+S").clicked() {
                        self.done("另存为");
                    }
                    if m.item("保存全部").clicked() {
                        self.done("保存全部");
                    }
                });
                MenuButton::new("更多").plain().show(ui, |m| {
                    if m.item("重命名").icon(icons::EDIT).clicked() {
                        self.done("重命名");
                    }
                    m.item("移到文件夹").icon(icons::FOLDER).submenu(|m| {
                        for i in 1..=30 {
                            if m.item(format!("文件夹 {i}")).icon(icons::FOLDER).clicked() {
                                self.done(&format!("移到文件夹 {i}"));
                            }
                        }
                    });
                    m.separator();
                    if m.item("移到废纸篓").icon(icons::TRASH).danger().clicked() {
                        self.done("移到废纸篓");
                    }
                });
                MenuButton::icon_only(icons::MORE, "选项").no_chevron().show(ui, |m| {
                    for (name, icon) in [("属性", icons::INFO), ("设置", icons::SETTINGS)] {
                        if m.item(name).icon(icon).clicked() {
                            self.done(name);
                        }
                    }
                });
                MenuButton::new("不可用").enabled(false).show(ui, |_| {});
            });
            ui.caption(self.last.clone());
        });
    }

    fn context(&mut self, ui: &mut Ui) {
        ui.panel(|ui| {
            head(ui, "右键菜单", "在照片上点按右键，或选中后按 Shift+F10。");
            let (mut remove, mut did) = (None, None);
            Container::new(Style::grid_fit(150.0).gap(14.0)).show(ui, |ui| {
                for &i in &self.photos {
                    let Some(&(name, a, b)) = PHOTOS.get(i) else { continue };
                    ui.push_id(i, |ui| {
                        let liked = self.favourite.contains(&i);
                        let photo = photo(ui, name, Color::hex(a), Color::hex(b), liked);
                        if photo.clicked() {
                            did = Some(("打开", name));
                        }
                        photo.context_menu(ui, |m| {
                            m.header(name);
                            if m.item("打开").icon(icons::EXTERNAL).shortcut("Enter").clicked() {
                                did = Some(("打开", name));
                            }
                            if m.item("拷贝").icon(icons::COPY).clicked() {
                                did = Some(("拷贝", name));
                            }
                            let heart = if liked { icons::HEART_FILLED } else { icons::HEART };
                            if m.item(if liked { "取消收藏" } else { "收藏" }).icon(heart).clicked() && !self.favourite.remove(&i) {
                                self.favourite.insert(i);
                            }
                            m.item("共享").icon(icons::SHARE).submenu(|m| {
                                for (way, icon) in [("用邮件共享", icons::MAIL), ("用信息共享", icons::CHAT), ("拷贝链接", icons::LINK)] {
                                    if m.item(way).icon(icon).clicked() {
                                        did = Some((way, name));
                                    }
                                }
                            });
                            m.separator();
                            if m.item("删除").icon(icons::TRASH).danger().clicked() {
                                remove = Some(i);
                            }
                        });
                    });
                }
            });
            if let Some((what, name)) = did {
                self.done(&format!("{what} {name}"));
            }
            if let Some(i) = remove {
                self.photos.retain(|p| *p != i);
            }
            if self.photos.len() < PHOTOS.len() && Button::new("恢复照片").icon(icons::UNDO).small().align_self(Align::Start).show(ui).clicked() {
                self.photos = (0..PHOTOS.len()).collect();
            }
        });
    }

    fn selects(&mut self, ui: &mut Ui) {
        let looks = [
            SelectOption::new("跟随壁纸").icon(icons::SPARKLES).description("根据壁纸明暗自动切换"),
            SelectOption::new("浅色").icon(icons::SUN).description("明亮、清爽"),
            SelectOption::new("深色").icon(icons::MOON).description("夜间更舒适"),
            SelectOption::new("高对比度").icon(icons::EYE).description("需要更新系统").enabled(false),
        ];
        let cities = CITIES.map(|(name, land)| SelectOption::new(name).group(land));
        let fonts: Vec<String> = (8..=96).map(|n| format!("{n} pt")).collect();
        ui.panel(|ui| {
            head(ui, "选择", "列表展开时，当前选项正好盖在控件上。");
            Container::new(columns(ui, 2).gap_xy(36.0, 12.0)).show(ui, |ui| {
                ui.select("画质", &mut self.quality, &["低", "中", "高", "超高"]);
                // The window is what counts: the title bar and the wallpaper picker change it too.
                const SCHEMES: [Scheme; 3] = [Scheme::Auto, Scheme::Light, Scheme::Dark];
                let mut look = SCHEMES.iter().position(|s| *s == ui.scheme()).unwrap_or(0);
                if ui.select("外观", &mut look, &looks).changed() {
                    ui.set_scheme(SCHEMES[look.min(2)]);
                }
                Select::new(&cities)
                    .label("城市")
                    .placeholder("选择城市")
                    .searchable()
                    .search_text("搜索城市")
                    .empty_text("没有匹配的城市")
                    .show(ui, &mut self.city);
                MultiSelect::new(&WEEK).label("重复").placeholder("从不").select_all("每天").summary(|n| format!("已选 {n} 天")).show(ui, &mut self.repeat);
                ui.select("字号", &mut self.font, &fonts);
                Select::new(&["仅此设备"]).label("同步").enabled(false).show(ui, &mut 0);
            });
        });
    }

    fn wheels(&mut self, ui: &mut Ui) {
        ui.panel(|ui| {
            head(ui, "滚轮选择", "拖动、甩动、滚动滚轮，或直接输入数字。");
            Container::new(columns(ui, 3).gap(24.0).align(Align::Start)).show(ui, |ui| {
                Well::new().padding((8.0, 10.0)).radius(20.0).show(ui, |ui| {
                    WheelPickerGroup::new().show(ui, |ui| {
                        WheelPicker::from_fn(20, |y| format!("{}年", 2020 + y)).label("年").grow(1.3).show(ui, &mut self.year);
                        WheelPicker::from_fn(12, |m| format!("{}月", m + 1)).label("月").looping().show(ui, &mut self.month);
                        let days = days_in(2020 + self.year, self.month + 1);
                        WheelPicker::from_fn(days, |d| format!("{}日", d + 1)).label("日").looping().show(ui, &mut self.day);
                    });
                });
                Well::new().padding((8.0, 10.0)).radius(20.0).show(ui, |ui| {
                    WheelPickerGroup::new().show(ui, |ui| {
                        WheelPicker::from_fn(24, |h| format!("{h:02}")).label("小时").unit("时").looping().show(ui, &mut self.hour);
                        WheelPicker::from_fn(60, |m| format!("{m:02}")).label("分钟").unit("分").looping().show(ui, &mut self.minute);
                    });
                });
                Well::new().padding((8.0, 10.0)).radius(20.0).show(ui, |ui| {
                    WheelPicker::new(&["关闭", "5 分钟", "10 分钟", "15 分钟", "30 分钟", "1 小时", "本章结束"]).label("睡眠定时").show(ui, &mut self.timer);
                });
            });
        });
    }
}

/// Equal columns, or a single one in a narrow window.
fn columns(ui: &Ui, n: usize) -> Style {
    Style::grid(if ui.window_size().x < 640.0 { 1 } else { n })
}

fn days_in(year: usize, month: usize) -> usize {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400) => 29,
        2 => 28,
        _ => 31,
    }
}

/// A picture with its name, only as something to right-click.
fn photo(ui: &mut Ui, name: &str, a: Color, b: Color, liked: bool) -> Response {
    let id = ui.make_id("photo");
    let resp = ui.interact(id, Sense::CLICK);
    ui.describe(id, Semantics::new(Role::Image, name));
    let m = PressMotion::new(ui, &resp);
    let t = ui.theme();
    let heart = ui.animate_bool(id.with("heart"), liked, Spring::BOUNCY);
    let label = TextSpec::new(name, t.body_strong.clone()).ellipsis();
    let (hover, ring) = (m.hover, resp.focus_visible.then_some(t.focus));
    ui.leaf(Node::new(id, Style::row().height(104.0)).scale(m.scale + 0.015 * hover).paint(move |p, r| {
        p.shadow(r, 16.0, Shadow::new(Color::black(0.22 + 0.1 * hover), 14.0 + 8.0 * hover, 5.0));
        p.rect(r, 16.0, Fill::Linear { from: a, to: b, angle: 0.9 });
        p.rect(r, 16.0, Fill::vertical(Color::black(0.0), Color::black(0.34)));
        p.stroke(r, 16.0, 1.0, Fill::vertical(Color::white(0.45), Color::white(0.08)));
        let l = p.layout_text(&label, Some(r.w - 24.0));
        p.text(&l, vec2(r.x + 13.0, r.bottom() - l.size.y - 10.0), Color::WHITE);
        if heart > 0.01 {
            let at = Rect::from_center_size(vec2(r.right() - 20.0, r.y + 20.0), Vec2::splat(18.0 * heart));
            p.icon(icons::HEART_FILLED, at, Color::WHITE.fade(heart.min(1.0)));
        }
        if let Some(c) = ring {
            focus_ring(p, r, 16.0, c);
        }
    }));
    resp
}

fn head(ui: &mut Ui, title: &str, hint: &str) {
    column().gap(4.0).show(ui, |ui| {
        ui.heading(title);
        ui.secondary(hint);
    });
}

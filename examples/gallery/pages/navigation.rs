//! Tabs, sidebar, dock, title bar, toolbars and everything else that leads somewhere.
use synex_ui::prelude::*;

#[derive(Default)]
pub struct NavigationPage {
    tabs: TabsDemo,
    bar: BarDemo,
    sidebar: SidebarDemo,
    dock: DockDemo,
    drops: DropsDemo,
    window: WindowDemo,
    path: PathDemo,
}

impl NavigationPage {
    pub fn show(&mut self, ui: &mut Ui) {
        column().gap(20.0).show(ui, |ui| {
            self.tabs.show(ui);
            self.bar.show(ui);
            self.sidebar.show(ui);
            self.dock.show(ui);
            self.drops.show(ui);
            self.window.show(ui);
            self.path.show(ui);
        });
    }
}

fn intro(ui: &mut Ui, title: &str, text: &str) {
    column().gap(4.0).show(ui, |ui| {
        ui.heading(title);
        ui.secondary(text);
    });
}

// --- Tabs --------------------------------------------------------------------

struct TabsDemo {
    section: usize,
    range: usize,
    file: usize,
    files: Vec<String>,
    count: usize,
}
impl Default for TabsDemo {
    fn default() -> Self {
        let files = ["main.rs", "玻璃.wgsl", "theme.rs", "README.md", "layout.rs"].map(String::from).to_vec();
        TabsDemo { section: 0, range: 1, file: 1, files, count: 0 }
    }
}

impl TabsDemo {
    fn show(&mut self, ui: &mut Ui) {
        ui.panel(|ui| {
            intro(ui, "标签页", "玻璃水滴会流向下一个标签；左右方向键同样有效。");
            Tabs::new([
                TabItem::new("概览").icon(icons::HOME),
                TabItem::new("消息").icon(icons::CHAT).badge("12"),
                TabItem::new("成员").icon(icons::USERS),
                TabItem::new("设置").icon(icons::GEAR),
                TabItem::new("归档").enabled(false),
            ])
            .show(ui, &mut self.section);

            ui.space(2.0);
            ui.subheading("可以关闭，也可以拖动排序");
            ui.row(|ui| {
                let items = self.files.iter().map(|f| TabItem::new(f.as_str()).icon(icons::FILE));
                Tabs::new(items).closable().reorderable().show(ui, &mut self.file).apply(&mut self.files);
                if ui.icon_button(icons::PLUS, "新建标签").clicked() {
                    self.count += 1;
                    self.files.push(format!("未命名 {}", self.count));
                    self.file = self.files.len() - 1;
                }
            });

            ui.space(2.0);
            Tabs::new(["今天", "本周", "本月", "全年"]).underline().show(ui, &mut self.range);
            TabView::new().show_pages(ui, self.range, |ui, page| report(ui, *page));
        });
    }
}

/// Some numbers for the page of a tab.
fn report(ui: &mut Ui, page: usize) {
    let numbers = match page {
        0 => ["1,284", "3.2%", "06:41"],
        1 => ["9,730", "3.8%", "05:58"],
        2 => ["41,060", "4.1%", "06:12"],
        _ => ["512,900", "4.4%", "06:20"],
    };
    grid(3).show(ui, |ui| {
        for (label, number) in ["访问量", "转化率", "平均停留"].into_iter().zip(numbers) {
            Panel::card().gap(2.0).show(ui, |ui| {
                ui.caption(label);
                ui.subheading(number);
            });
        }
    });
    if page == 3 {
        ui.secondary("全年数据每天凌晨更新一次，页面的高度会平滑地跟上内容。");
    }
}

// --- Bottom bar --------------------------------------------------------------

#[derive(Default)]
struct BarDemo {
    place: usize,
    compact: bool,
}

impl BarDemo {
    fn show(&mut self, ui: &mut Ui) {
        ui.panel(|ui| {
            intro(ui, "底部栏", "按住并拖动，透明的水滴会放大经过的图标；收起时只剩当前一项。");
            let row = Container::new(Style::row().gap(12.0).justify(Justify::Center).padding((0.0, 10.0)));
            row.show(ui, |ui| {
                let items = [
                    TabItem::new("首页").icon(icons::HOME),
                    TabItem::new("发现").icon(icons::COMPASS),
                    TabItem::new("音乐库").icon(icons::MUSIC).badge("3"),
                    TabItem::new("收藏").icon(icons::HEART),
                    TabItem::new("我的").icon(icons::USER).badge(""),
                ];
                let bar = BottomBar::new(items).compact(self.compact).show(ui, &mut self.place);
                if bar.clicked() && self.compact {
                    self.compact = false;
                } else {
                    let icon = if self.compact { icons::MAXIMIZE } else { icons::MINIMIZE };
                    if ui.icon_button(icon, "收起或展开底部栏").clicked() {
                        self.compact = !self.compact;
                    }
                }
            });
        });
    }
}

// --- Sidebar -----------------------------------------------------------------

#[derive(Default)]
struct SidebarDemo {
    place: usize,
    collapsed: bool,
}

const PLACES: [(&str, &str); 9] = [
    ("收件箱", "三封未读邮件"),
    ("日历", "今天有两个会议"),
    ("星标", "重要的内容都在这里"),
    ("项目", "按项目整理的资料"),
    ("SynexUI", "原生液态玻璃界面库"),
    ("设计稿", "六个画板，昨天更新"),
    ("照片", "1,204 张照片"),
    ("音乐", "正在播放：海边"),
    ("回收站", "三十天后自动清空"),
];

impl SidebarDemo {
    fn show(&mut self, ui: &mut Ui) {
        let all = Container::new(Style::row().gap(16.0).height(520.0).align(Align::Stretch));
        all.show(ui, |ui| {
            Sidebar::new()
                .width(232.0)
                .resizable(200.0, 320.0)
                .collapsible(&mut self.collapsed)
                .header(|ui, open| {
                    ui.sidebar_card(open, "工作台", "", |ui| ui.icon(icons::LAYERS, 22.0));
                })
                .footer(|ui, open| ui.sidebar_card(open, "林小满", "专业版", avatar))
                .show(ui, &mut self.place, |s| {
                    s.item(icons::MAIL, "收件箱").badge("3");
                    s.item(icons::CALENDAR, "日历");
                    s.item(icons::STAR, "星标");
                    s.group("资料库");
                    s.item(icons::FOLDER, "项目");
                    s.nested(|s| {
                        s.item(icons::CODE, "SynexUI").badge("");
                        s.item(icons::PALETTE, "设计稿");
                    });
                    s.item(icons::IMAGE, "照片");
                    s.item(icons::MUSIC, "音乐");
                    s.group("");
                    s.item(icons::TRASH, "回收站");
                });
            Panel::new().grow(1.0).show(ui, |ui| {
                TabView::new().vertical().show_pages(ui, self.place, |ui, place| {
                    let (title, text) = PLACES.get(*place).copied().unwrap_or_default();
                    intro(ui, title, text);
                    for (i, w) in [0.92, 0.78, 0.86, 0.55].into_iter().enumerate() {
                        ui.push_id(i, |ui| placeholder(ui, w));
                    }
                });
                ui.spacer();
                ui.caption("拖动侧栏的边缘可以调整宽度，拖得足够窄会收成一列图标。");
            });
        });
    }
}

fn avatar(ui: &mut Ui) {
    let c = ui.theme().accent;
    ui.canvas(28.0, 28.0, Sense::NONE, move |p, r| {
        p.circle(r.center(), 14.0, Fill::vertical(c.lighten(0.25), c.darken(0.1)));
        p.icon(icons::USER, r.centered_square(16.0), Color::WHITE);
    });
}

/// A line of text that has not loaded yet.
fn placeholder(ui: &mut Ui, width: f32) {
    let c = ui.theme().fill;
    ui.canvas(Len::Pct(width), 12.0, Sense::NONE, move |p, r| p.rect(r, 6.0, c));
}

// --- Dock --------------------------------------------------------------------

#[derive(Default)]
struct DockDemo {
    opened: Vec<&'static str>,
}

impl DockDemo {
    fn show(&mut self, ui: &mut Ui) {
        let apps = [
            (icons::HOME, "访达", 0x2F80ED),
            (icons::COMPASS, "浏览器", 0x14B8D4),
            (icons::MAIL, "邮件", 0x3E7BFA),
            (icons::CHAT, "信息", 0x34C759),
            (icons::IMAGE, "照片", 0xF5A623),
            (icons::MUSIC, "音乐", 0xFA3E5A),
            (icons::TERMINAL, "终端", 0x3A3A44),
        ];
        column().gap(0.0).show(ui, |ui| {
            Panel::new().show(ui, |ui| intro(ui, "程序坞", "图标在指针下鼓起，把邻居推开；点一下没有打开的应用，它会跳两下。"));
            ui.space(64.0);
            Container::new(Style::row().justify(Justify::Center)).show(ui, |ui| {
                Dock::new().show(ui, |d| {
                    for (icon, name, color) in apps {
                        let open = icon == icons::HOME || self.opened.contains(&name);
                        let mut item = DockItem::new(icon, name, Color::hex(color)).running(open);
                        if name == "邮件" {
                            item = item.badge("5");
                        }
                        if d.add(item).clicked() && !open {
                            self.opened.push(name);
                        }
                    }
                    d.separator();
                    d.item(icons::DOWNLOAD, "下载", Color::hex(0x7C8CA5));
                    d.item(icons::TRASH, "废纸篓", Color::hex(0x9AA0AA));
                });
            });
        });
    }
}

// --- Speed dial and liquid toolbar -------------------------------------------

#[derive(Default)]
struct DropsDemo {
    open: bool,
    detached: bool,
    last: Option<&'static str>,
}

impl DropsDemo {
    fn show(&mut self, ui: &mut Ui) {
        const ACTIONS: [(Icon, &str); 3] = [(icons::EDIT, "写笔记"), (icons::CAMERA, "拍照"), (icons::MIC, "录音")];
        Panel::new().horizontal().gap(24.0).height(280.0).show(ui, |ui| {
            Container::new(Style::column().gap(14.0).grow(1.0).height(Len::FULL)).show(ui, |ui| {
                intro(ui, "水滴按钮", "动作像水滴一样从按钮里长出来，拉出细颈再断开；工具栏里的按钮也可以分离。");
                const TOOLS: [(Icon, &str); 4] = [(icons::SHARE, "分享"), (icons::HEART, "喜欢"), (icons::TAG, "标签"), (icons::CHECK, "完成")];
                let bar = TOOLS.iter().fold(LiquidToolbar::new(), |b, (i, l)| b.item(*i, *l)).detached(self.detached).show(ui);
                if let Some(i) = bar.picked {
                    self.last = Some(TOOLS[i].1);
                    self.detached &= i != 3;
                }
                let label = if self.detached { "合并" } else { "分离最后一个按钮" };
                ui.row(|ui| {
                    if ui.button(label).clicked() {
                        self.detached = !self.detached;
                    }
                });
                ui.spacer();
                ui.caption(self.last.map_or("右侧的按钮可以展开。".into(), |l| format!("刚才选择了：{l}")));
            });
            let corner = Container::new(Style::column().height(Len::FULL).justify(Justify::End).padding((0.0, 0.0, 6.0, 6.0)));
            corner.show(ui, |ui| {
                let dial = ACTIONS.iter().fold(SpeedDial::new(icons::PLUS, "新建"), |d, (i, l)| d.action(*i, *l));
                if let Some(i) = dial.show(ui, &mut self.open).picked {
                    self.last = ACTIONS.get(i).map(|a| a.1);
                }
            });
        });
    }
}

// --- Title bar and toolbar ---------------------------------------------------

struct WindowDemo {
    windows: WindowState,
    mac: WindowState,
    note: Option<&'static str>,
    marks: [bool; 3],
    align: usize,
}
impl Default for WindowDemo {
    fn default() -> Self {
        let w = WindowState { focused: true, frameless: true, ..Default::default() };
        WindowDemo { windows: w, mac: w, note: None, marks: [true, false, false], align: 0 }
    }
}

impl WindowDemo {
    fn show(&mut self, ui: &mut Ui) {
        ui.panel(|ui| {
            intro(ui, "标题栏与工具栏", "没有系统边框的窗口由界面自己画标题栏：拖动移动窗口，双击最大化。");
            Panel::card().padding(0.0).gap(0.0).show(ui, |ui| {
                let bar = TitleBar::new("季度总结.md")
                    .icon(icons::FILE_TEXT)
                    .buttons(TitleBarButtons::Windows)
                    .end(|ui| {
                        Button::icon_only(icons::SEARCH, "搜索文档").plain().small().show(ui);
                    })
                    .window(self.windows)
                    .manual()
                    .show(ui);
                self.note = act(&mut self.windows, bar.command).or(self.note);
                ui.separator();
                Container::new(Style::column().padding(12.0)).show(ui, |ui| self.tools(ui));
            });
            Panel::card().padding(0.0).gap(0.0).show(ui, |ui| {
                let bar = TitleBar::new("旅行相册")
                    .buttons(TitleBarButtons::Mac)
                    .end(|ui| {
                        Button::icon_only(icons::SHARE, "分享相册").plain().small().show(ui);
                    })
                    .window(self.mac)
                    .manual()
                    .show(ui);
                self.note = act(&mut self.mac, bar.command).or(self.note);
            });
            ui.caption(self.note.unwrap_or("这里只是演示，按钮不会影响真正的窗口。"));
        });
    }

    fn tools(&mut self, ui: &mut Ui) {
        Toolbar::new().flat().show(ui, |t| {
            t.button(icons::UNDO, "撤销");
            t.disabled(true, |t| {
                t.button(icons::REDO, "重做");
            });
            t.separator();
            t.group(|t| {
                for ((icon, label), on) in [(icons::BOLD, "粗体"), (icons::ITALIC, "斜体"), (icons::UNDERLINE, "下划线")].into_iter().zip(&mut self.marks) {
                    t.toggle(icon, label, on);
                }
            });
            t.group(|t| {
                for (i, (icon, label)) in [(icons::ALIGN_LEFT, "左对齐"), (icons::ALIGN_CENTER, "居中"), (icons::ALIGN_RIGHT, "右对齐")].into_iter().enumerate() {
                    if t.selectable(icon, label, self.align == i).clicked() {
                        self.align = i;
                    }
                }
            });
            t.separator();
            t.button(icons::LINK, "插入链接");
            t.button(icons::IMAGE, "插入图片");
            t.spacer();
            t.button(icons::SHARE, "分享");
        });
    }
}

/// Do to the pretend window what a real one would do.
fn act(w: &mut WindowState, command: Option<WindowCommand>) -> Option<&'static str> {
    Some(match command? {
        WindowCommand::Close => "点击了关闭。",
        WindowCommand::Minimize => "点击了最小化。",
        WindowCommand::ToggleMaximize => {
            w.maximized = !w.maximized;
            if w.maximized { "窗口已最大化。" } else { "窗口已还原。" }
        }
        _ => "移动了窗口。",
    })
}

// --- Breadcrumb, pagination, steps, dots, links ------------------------------

struct PathDemo {
    path: Vec<&'static str>,
    page: usize,
    step: usize,
    dot: usize,
}
impl Default for PathDemo {
    fn default() -> Self {
        PathDemo { path: DEEP.to_vec(), page: 4, step: 2, dot: 1 }
    }
}

const DEEP: [&str; 5] = ["首页", "文档", "设计系统", "组件", "液态玻璃"];

impl PathDemo {
    fn show(&mut self, ui: &mut Ui) {
        ui.panel(|ui| {
            intro(ui, "路径与进度", "面包屑、分页、步骤条、页面圆点和文字链接。");
            ui.row(|ui| {
                let items = self.path.iter().enumerate().map(|(i, l)| match i {
                    0 => BreadcrumbItem::new(*l).icon(icons::HOME),
                    _ => BreadcrumbItem::new(*l),
                });
                if let Some(level) = Breadcrumb::new(items).show(ui).picked {
                    self.path.truncate(level + 1);
                }
                if self.path.len() < DEEP.len() && ui.link("回到最里层").clicked() {
                    self.path = DEEP.to_vec();
                }
            });
            ui.separator();
            ui.pagination(24, &mut self.page);
            ui.separator();
            Steps::new([("购物车", "3 件商品"), ("收货地址", "上海市"), ("支付", "等待付款"), ("完成", "预计明天送达")])
                .clickable()
                .show(ui, &mut self.step);
            ui.row(|ui| {
                if Button::new("上一步").enabled(self.step > 0).show(ui).clicked() {
                    self.step -= 1;
                }
                if Button::new("下一步").prominent().enabled(self.step < 4).show(ui).clicked() {
                    self.step += 1;
                }
                ui.spacer();
                ui.page_dots(5, &mut self.dot);
            });
            ui.separator();
            Container::new(Style::row().wrap().gap(4.0)).show(ui, |ui| {
                ui.secondary("还有疑问？请阅读");
                ui.link("使用指南");
                ui.secondary("，或者到");
                Link::new("社区论坛").external().show(ui);
                ui.secondary("提问。");
            });
        });
        ui.panel(|ui| {
            intro(ui, "时间线", "已经发生的事和接下来会发生的事。");
            Timeline::new().times_first().show(ui, |ui| {
                TimelineEvent::new("已下单").text("3 件商品，共 ¥486").time("09:12").icon(icons::CART).show(ui);
                TimelineEvent::new("已发货").text("同城快运，单号 SX-0817").time("14:30").icon(icons::PACKAGE).tone(Tone::Accent).show(ui);
                TimelineEvent::new("派送中").time("16:05").tone(Tone::Success).show(ui);
                TimelineEvent::new("送达").text("预计今天 18:00 之前").pending(true).show(ui);
            });
        });
    }
}

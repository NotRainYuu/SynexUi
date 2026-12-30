//! The window around the pages: title bar, side bar, wallpapers and commands.
mod pages;

use pages::*;
use std::path::PathBuf;
use synex_ui::prelude::*;

pub fn wallpaper(name: &str) -> PathBuf {
    format!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/wallpapers/{}.jpg"), name).into()
}

/// What the command palette also finds the pages by.
const PAGE_WORDS: [&str; 10] = [
    "shouye home",
    "yetai boli glass",
    "kongjian controls",
    "wenben shuru text",
    "caidan xuanze menus",
    "duihua fankui dialogs",
    "daohang navigation",
    "jihe collections",
    "shuju data",
    "xuanzeqi pickers",
];
const PAGES: [(Icon, &str, &str); 10] = [
    (icons::HOME, "首页", "把组件放在一起的样子"),
    (icons::DROP, "液态玻璃", "材质、层次和融合"),
    (icons::SLIDERS, "控件", "开关、滑块、旋钮和评分"),
    (icons::EDIT, "文本输入", "输入框、验证码、标签和命令面板"),
    (icons::LIST, "菜单与选择", "菜单、下拉、右键和滚轮"),
    (icons::BELL, "对话与反馈", "对话框、侧滑面板、通知和徽标"),
    (icons::COMPASS, "导航", "标签页、侧栏、程序坞和步骤"),
    (icons::LAYERS, "集合", "列表、树、表格、分栏和轮播"),
    (icons::CHART_LINE, "数据", "图表、仪表和进度"),
    (icons::PALETTE, "选择器", "壁纸、颜色、日期和文件"),
];

pub struct Gallery {
    pub page: usize,
    pub wall: Background,
    pub wallpapers: bool,
    pub commands: bool,
    collapsed: bool,
    /// The side bar of a narrow window was opened.
    unfolded: bool,
    included: Vec<PathBuf>,
    own: Vec<PathBuf>,
    started: bool,
    home: home::HomePage,
    glass: glass::GlassPage,
    controls: controls::ControlsPage,
    text: text::TextPage,
    menus: menus::MenusPage,
    dialogs: dialogs::DialogsPage,
    navigation: navigation::NavigationPage,
    collections: collections::CollectionsPage,
    data: data::DataPage,
    pickers: pickers::PickersPage,
}

impl Default for Gallery {
    fn default() -> Self {
        Gallery {
            page: 0,
            wall: Background::file(wallpaper("dusk-lake")).parallax(12.0),
            wallpapers: false,
            commands: false,
            collapsed: false,
            unfolded: false,
            included: ["dusk-lake", "petals", "night-city", "dunes"].map(wallpaper).to_vec(),
            own: Vec::new(),
            started: false,
            home: Default::default(),
            glass: Default::default(),
            controls: Default::default(),
            text: Default::default(),
            menus: Default::default(),
            dialogs: Default::default(),
            navigation: Default::default(),
            collections: Default::default(),
            data: Default::default(),
            pickers: Default::default(),
        }
    }
}

impl Gallery {
    pub fn show(&mut self, ui: &mut Ui) {
        if !std::mem::replace(&mut self.started, true) {
            ui.set_locale(Locale::CHINESE);
        }
        column().fill().gap(0.0).show(ui, |ui| {
            self.title_bar(ui);
            row().grow(1.0).min_height(0.0).gap(0.0).align(Align::Stretch).show(ui, |ui| {
                self.side_bar(ui);
                self.content(ui);
            });
        });
        self.dialogs.watch_toasts(ui);
        self.wallpaper_sheet(ui);
        self.command_palette(ui);
    }

    fn title_bar(&mut self, ui: &mut Ui) {
        TitleBar::new("SynexUI")
            .icon(icons::DROP)
            .end(|ui| {
                if Button::icon_only(icons::SEARCH, "搜索命令").plain().small().show(ui).tooltip(ui, "搜索命令  Ctrl+K").clicked() {
                    self.commands = true;
                }
                let dark = ui.is_dark();
                let (icon, tip) = if dark { (icons::SUN, "切换到浅色") } else { (icons::MOON, "切换到深色") };
                if Button::icon_only(icon, "外观").plain().small().show(ui).tooltip(ui, tip).clicked() {
                    ui.set_scheme(if dark { Scheme::Light } else { Scheme::Dark });
                }
                if Button::icon_only(icons::IMAGE, "壁纸").plain().small().show(ui).tooltip(ui, "壁纸和玻璃").clicked() {
                    self.wallpapers = true;
                }
            })
            .show(ui);
    }

    fn side_bar(&mut self, ui: &mut Ui) {
        // A narrow window has no room for the labels, except while a page is chosen.
        let narrow = ui.window_size().x < 900.0;
        let mut collapsed = if narrow { !self.unfolded } else { self.collapsed };
        let page = self.page;
        column().padding(Edges::new(12.0, 4.0, 0.0, 12.0)).shrink(0.0).align(Align::Stretch).show(ui, |ui| {
            Sidebar::new()
                .width(224.0)
                .resizable(196.0, 320.0)
                .collapsible(&mut collapsed)
                .grow(1.0)
                .header(|ui, open| ui.sidebar_card(open, "组件库", "", |ui| ui.icon(icons::LAYERS, 22.0)))
                .show(ui, &mut self.page, |s| {
                    for (i, (icon, name, _)) in PAGES.into_iter().enumerate() {
                        match i {
                            2 => s.group("组件"),
                            _ => {}
                        }
                        s.item(icon, name);
                    }
                });
        });
        self.unfolded = narrow && !collapsed && self.page == page;
        if !narrow {
            self.collapsed = collapsed;
        }
    }

    fn content(&mut self, ui: &mut Ui) {
        let page = self.page;
        column().grow(1.0).min_width(0.0).min_height(0.0).align(Align::Stretch).show(ui, |ui| {
            TabView::new().vertical().grow(1.0).show_pages(ui, page, |ui, page| {
                ScrollArea::vertical().fill().show(ui, |ui| {
                    // Wide windows keep the lines short.
                    row().width(Len::FULL).justify(Justify::Center).show(ui, |ui| {
                        column().padding(Edges::new(20.0, 10.0, 20.0, 28.0)).gap(18.0).grow(1.0).min_width(0.0).max_width(1180.0).align(Align::Stretch).show(ui, |ui| {
                            if *page != 0 {
                                let (icon, name, about) = PAGES[*page];
                                let narrow = ui.window_size().x < 700.0;
                                Panel::new().horizontal().padding(Edges::xy(22.0, 14.0)).gap(14.0).show(ui, |ui| {
                                    ui.icon(icon, 26.0);
                                    if narrow {
                                        column().gap(2.0).grow(1.0).width(0.0).show(ui, |ui| {
                                            ui.heading(name);
                                            ui.secondary(about);
                                        });
                                    } else {
                                        ui.title(name);
                                        ui.spacer();
                                        ui.secondary(about);
                                    }
                                });
                            }
                            match page {
                                0 => self.home.show(ui),
                                1 => self.glass.show(ui),
                                2 => self.controls.show(ui),
                                3 => self.text.show(ui),
                                4 => self.menus.show(ui),
                                5 => self.dialogs.show(ui),
                                6 => self.navigation.show(ui),
                                7 => self.collections.show(ui),
                                8 => self.data.show(ui),
                                _ => self.pickers.show(ui, &mut self.own),
                            }
                        });
                    });
                });
            });
        });
    }

    fn wallpaper_sheet(&mut self, ui: &mut Ui) {
        Sheet::new(Edge::Right).title("壁纸和玻璃").icon(icons::IMAGE).size(420.0).modeless().show(ui, &mut self.wallpapers, |ui| {
            // Something else may have changed the wallpaper meanwhile.
            self.wall = ui.background().clone();
            WallpaperPicker::new().frameless().default_look(Background::default().parallax(12.0)).files(&self.included).recent(&mut self.own).show(ui, &mut self.wall);
        });
    }

    fn command_palette(&mut self, ui: &mut Ui) {
        if ui.shortcut(Modifiers::COMMAND, Key::Char('k')) {
            self.commands = true;
        }
        const WALLS: [(&str, &str, &str); 4] =
            [("dusk-lake", "暮色湖畔", "muse hupan"), ("petals", "花瓣", "huaban"), ("night-city", "夜色城市", "yese chengshi"), ("dunes", "沙丘", "shaqiu")];
        const SCENES: [(&str, &str); 5] = [("流彩", "liucai"), ("极光", "jiguang"), ("绸缎", "chouduan"), ("光球", "guangqiu"), ("远山", "yuanshan")];
        let mut list: Vec<Command> = PAGES.iter().zip(PAGE_WORDS).map(|((icon, name, about), words)| Command::new(format!("page {name}"), *name).subtitle(*about).icon(*icon).group("前往").keywords(words)).collect();
        list.extend(WALLS.iter().map(|(id, name, words)| Command::new(*id, *name).icon(icons::IMAGE).group("壁纸").keywords(format!("{id} {words}"))));
        list.extend(Scene::ALL.iter().zip(SCENES).map(|(s, (name, words))| Command::new(s.name(), name).icon(icons::SPARKLES).group("动态场景").keywords(format!("{} {words}", s.name()))));
        for (id, name, words, icon) in [
            ("auto", "外观跟随壁纸", "auto waiguan gensui bizhi", icons::SPARKLES),
            ("light", "浅色外观", "light qianse waiguan", icons::SUN),
            ("dark", "深色外观", "dark shense waiguan", icons::MOON),
        ] {
            list.push(Command::new(id, name).icon(icon).group("外观").keywords(words));
        }
        let picked = CommandPalette::new(&list).placeholder("输入页面、壁纸或外观").empty_text("没有匹配的命令").show(ui, &mut self.commands);
        let Some(mut i) = picked else { return };
        if i < PAGES.len() {
            self.page = i;
            return;
        }
        i -= PAGES.len();
        if i < WALLS.len() {
            return ui.set_background(Background::file(wallpaper(WALLS[i].0)).parallax(12.0));
        }
        i -= WALLS.len();
        if i < Scene::ALL.len() {
            return ui.set_background(Background::scene(Scene::ALL[i]));
        }
        ui.set_scheme([Scheme::Auto, Scheme::Light, Scheme::Dark][(i - Scene::ALL.len()).min(2)]);
    }
}

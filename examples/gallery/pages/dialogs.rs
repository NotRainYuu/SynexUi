//! Dialogs, alerts, sheets, toasts, banners, key figures, badges, chips and avatars.
use synex_ui::prelude::*;

const TAGS: [&str; 6] = ["设计", "前端", "液态玻璃", "动效", "Rust", "2026 春季"];
const PEOPLE: [&str; 8] = ["陈晓雨", "Ada Lovelace", "王磊", "林知夏", "Grace Hopper", "赵一鸣", "周宁", "Alan Turing"];

#[derive(Default)]
pub struct DialogsPage {
    project: bool,
    name: String,
    note: String,
    private: bool,
    unsaved: bool,
    terms: bool,
    delete: bool,
    update: bool,
    card: bool,
    following: bool,
    tour: Option<usize>,
    sheet: Option<Edge>,
    sheet_open: bool,
    upload: Option<f64>,
    position: usize,
    closed: [bool; 4],
    round: u32,
    unread: u64,
    filters: [bool; 4],
    removed: Vec<&'static str>,
    log: String,
}

const UNDO: &str = "gallery-undo";
const UPLOAD: &str = "gallery-upload";
const SYSTEM: &str = "gallery-system";
const NEW: &str = "gallery-new-project";
const PERSON: &str = "gallery-person";

impl DialogsPage {
    pub fn show(&mut self, ui: &mut Ui) {
        column().gap(20.0).show(ui, |ui| {
            self.surfaces(ui);
            self.toasts(ui);
            self.banners(ui);
            self.figures(ui);
            self.small_things(ui);
        });
        self.dialogs(ui);
        self.sheets(ui);
        self.guide(ui);
    }

    // --- Panels ---

    fn surfaces(&mut self, ui: &mut Ui) {
        Panel::new().show(ui, |ui| {
            head(ui, "对话框与面板", "先回答，再继续。键盘焦点会移进去，关闭后回到原处；按住面板的边缘可以拖动。");
            row().wrap().show(ui, |ui| {
                self.project |= Button::new("新建项目").icon(icons::PLUS).id(Id::new(NEW)).prominent().show(ui).clicked();
                self.delete |= Button::new("删除文件").icon(icons::TRASH).show(ui).clicked();
                self.update |= Button::new("软件更新").icon(icons::DOWNLOAD).show(ui).clicked();
                self.terms |= Button::new("长内容").icon(icons::FILE_TEXT).show(ui).clicked();
                let more = Button::new("弹出卡片").icon(icons::INFO).show(ui);
                if more.clicked() {
                    self.card = !self.card;
                }
                Popover::new(&more).width(280.0).show(ui, &mut self.card, |ui| {
                    ui.subheading("从按钮里长出来");
                    ui.secondary("里面可以放任何组件。按 Esc、点击外面或再点一次按钮都会收起。");
                });
            });
            row().wrap().show(ui, |ui| {
                for (edge, label, icon) in [
                    (Edge::Left, "从左侧", icons::ARROW_RIGHT),
                    (Edge::Right, "从右侧", icons::ARROW_LEFT),
                    (Edge::Bottom, "从底部", icons::ARROW_UP),
                    (Edge::Top, "从顶部", icons::ARROW_DOWN),
                ] {
                    if Button::new(label).icon(icon).show(ui).clicked() {
                        self.sheet = Some(edge);
                        self.sheet_open = true;
                    }
                }
            });
            row().wrap().show(ui, |ui| {
                if Button::new("新手引导").icon(icons::COMPASS).show(ui).clicked() {
                    self.tour = Some(0);
                }
                let person = Avatar::new("Ada Lovelace").status(AvatarStatus::Online).id(Id::new(PERSON)).show(ui);
                HoverCard::new(&person).width(260.0).show(ui, |ui| {
                    row().gap(12.0).show(ui, |ui| {
                        Avatar::new("Ada Lovelace").size(44.0).show(ui);
                        column().gap(2.0).show(ui, |ui| {
                            ui.subheading("Ada Lovelace");
                            ui.secondary("写下第一个程序的人");
                        });
                    });
                    ui.switch("关注", &mut self.following);
                });
                ui.secondary("把指针停在头像上，出现的卡片可以移进去操作。");
            });
            if !self.log.is_empty() {
                ui.caption(self.log.clone());
            }
        });
    }

    fn guide(&mut self, ui: &mut Ui) {
        let end = Tour::new([
            TourStep::new("欢迎").text("引导会把正在讲的地方照亮，其他地方变暗。左右方向键也能翻页。"),
            TourStep::new("从这里开始").text("新建一个项目，名字以后还能改。").target(Id::new(NEW)),
            TourStep::new("认识一下同事").text("把指针停在头像上，看看是谁。").target(Id::new(PERSON)).side(Side::Right),
        ])
        .show(ui, &mut self.tour);
        match end {
            Some(TourEnd::Finished) => self.log = "看完了引导。".into(),
            Some(TourEnd::Skipped) => self.log = "跳过了引导。".into(),
            None => {}
        }
    }

    fn toasts(&mut self, ui: &mut Ui) {
        const PLACES: [(ToastPosition, &str); 4] = [
            (ToastPosition::BottomRight, "右下角"),
            (ToastPosition::TopRight, "右上角"),
            (ToastPosition::TopCenter, "顶部居中"),
            (ToastPosition::BottomLeft, "左下角"),
        ];
        let (undo, upload) = (Id::new(UNDO), Id::new(UPLOAD));
        Panel::new().show(ui, |ui| {
            head(ui, "通知", "新的在前，旧的像一叠卡片退到后面。指针移上去会展开并暂停计时，向边缘一甩就能关掉。");
            row().wrap().show(ui, |ui| {
                if ui.button("已保存").clicked() {
                    ui.toast("已保存到“我的文档”");
                }
                if ui.button("可撤销").clicked() {
                    ui.show_toast(Toast::success("已移到废纸篓").description("“假期.mov” 和另外 3 个项目").action("撤销").id(undo));
                }
                if ui.button("上传").clicked() {
                    self.upload = Some(ui.time());
                    ui.show_toast(Toast::loading("正在上传…").description("夏日相册，共 24 张").progress(0.0).id(upload));
                }
                if ui.button("出错").clicked() {
                    ui.show_toast(Toast::danger("无法连接服务器").description("请检查网络后重试。"));
                }
                if Button::new("系统通知").icon(icons::BELL).show(ui).clicked() {
                    let sent = Notification::new("来自 SynexUI").body("窗口隐藏时也能看到，点一下会回到这里。").icon(Image::tile(icons::DROP, 64, ui.theme().accent)).id(Id::new(SYSTEM)).show(ui);
                    if !sent {
                        ui.show_toast(Toast::warning("这个系统暂不支持系统通知"));
                    }
                }
            });
            row().gap(8.0).wrap().show(ui, |ui| {
                for (i, (_, label)) in PLACES.into_iter().enumerate() {
                    if Chip::new(label).selected(self.position == i).show(ui).clicked() {
                        self.position = i;
                    }
                }
            });
        });
        ui.set_toast_options(ToastOptions { position: PLACES[self.position.min(PLACES.len() - 1)].0, ..Default::default() });
    }

    /// Toasts stay when the user goes to another page, so this runs in every frame.
    pub fn watch_toasts(&mut self, ui: &mut Ui) {
        let (undo, upload) = (Id::new(UNDO), Id::new(UPLOAD));
        if ui.toast_action(undo) {
            ui.show_toast(Toast::info("已恢复 4 个项目").icon(icons::UNDO));
        }
        if ui.toast_action(upload) {
            ui.toast("这里会打开相册");
        }
        if ui.notification_clicked(Id::new(SYSTEM)) {
            ui.show_toast(Toast::info("你点了系统通知"));
        }
        // Pretend to work for a while, then turn the same toast into good news.
        if let Some(since) = self.upload {
            let done = ((ui.time() - since) / 2.4) as f32;
            if done >= 1.0 {
                self.upload = None;
                ui.show_toast(Toast::success("上传完成").description("夏日相册，共 24 张").action("查看").id(upload));
            } else if ui.has_toast(upload) {
                ui.show_toast(Toast::loading("正在上传…").description("夏日相册，共 24 张").progress(done).id(upload));
            } else {
                // Thrown away. Say so when it is done, but do not bring it back before.
                ui.request_repaint_after(0.1);
            }
        }
    }

    fn banners(&mut self, ui: &mut Ui) {
        Panel::new().show(ui, |ui| {
            row().show(ui, |ui| {
                ui.heading("横幅");
                ui.spacer();
                if self.closed.contains(&true) && Button::new("全部恢复").small().show(ui).clicked() {
                    self.closed = [false; 4];
                }
            });
            let all = [
                Banner::info("新版本已经准备好").text("重新启动后生效，打开的文件会自动保存。").action("重新启动"),
                Banner::success("备份完成").text("刚刚，共 12.4 GB。"),
                Banner::warning("存储空间快满了").text("还剩 1.8 GB。清理废纸篓可以腾出 6.2 GB。").action("清理"),
                Banner::danger("付款没有成功").text("银行拒绝了这张卡，请换一种付款方式。").action("更换"),
            ];
            for (i, b) in all.into_iter().enumerate() {
                let mut open = !self.closed[i];
                ui.push_id(i, |ui| b.show(ui, &mut open));
                self.closed[i] = !open;
            }
        });
    }

    fn figures(&mut self, ui: &mut Ui) {
        let n = self.round as f64;
        let wave = |k: f64| (n * 1.7 + k).sin();
        Panel::new().show(ui, |ui| {
            row().show(ui, |ui| {
                ui.heading("数据与信息");
                ui.spacer();
                if Button::new("刷新").icon(icons::REFRESH).small().show(ui).clicked() {
                    self.round = self.round.wrapping_add(1);
                }
            });
            grid_fit(200.0).show(ui, |ui| {
                let accent = ui.theme().accent;
                let (good, warm) = (ui.theme().success, ui.theme().warning);
                ui.card(|ui| {
                    Stat::new("本月收入", 128_430.0 + 21_000.0 * wave(0.0))
                        .icon(icons::CARD)
                        .prefix("¥")
                        .delta(12.5 + 9.0 * wave(0.0))
                        .note("较上月")
                        .show_with(ui, |ui| sparkline(ui, n, accent))
                });
                ui.card(|ui| {
                    Stat::new("活跃用户", 8_942.0 + 700.0 * wave(2.0))
                        .icon(icons::USERS)
                        .delta(-3.2 + 6.0 * wave(2.0))
                        .note("较上周")
                        .show_with(ui, |ui| sparkline(ui, n + 3.0, good))
                });
                ui.card(|ui| {
                    Stat::new("平均响应", 41.6 + 6.0 * wave(4.0))
                        .icon(icons::ACTIVITY)
                        .decimals(1)
                        .suffix(" ms")
                        .delta(-8.4 + 3.0 * wave(4.0))
                        .lower_is_better()
                        .note("过去 24 小时")
                        .show_with(ui, |ui| sparkline(ui, n + 6.0, warm))
                });
            });
            row().gap(12.0).wrap().align(Align::Stretch).show(ui, |ui| {
                Panel::card().width(300.0).grow(1.0).gap(2.0).show(ui, |ui| {
                    ui.subheading("关于此设备");
                    ui.space(4.0);
                    KeyValue::new("名称", "工作室的电脑").icon(icons::MONITOR).show(ui);
                    ui.separator();
                    KeyValue::new("处理器", "8 核 3.4 GHz").icon(icons::CPU).show(ui);
                    ui.separator();
                    KeyValue::new("壁纸", "黄昏的湖面，由你选择的一张很长很长名字的图片.jpg").icon(icons::IMAGE).show(ui);
                    ui.separator();
                    KeyValue::new("状态", "已连接").icon(icons::WIFI).tone(Tone::Success).show(ui);
                    ui.separator();
                    KeyValue::new("序列号", "SX-7F2A-90D4-11C8").icon(icons::KEY).mono().copyable().show(ui);
                });
                Panel::card().width(300.0).grow(1.0).show(ui, |ui| {
                    let add = EmptyState::new(icons::IMAGE, "还没有照片")
                        .text("把图片拖到这里，或者从电脑中选择。")
                        .action("选择照片")
                        .show(ui);
                    if add.clicked() {
                        ui.toast("这里会打开文件选择窗口");
                    }
                });
            });
        });
    }

    fn small_things(&mut self, ui: &mut Ui) {
        Panel::new().show(ui, |ui| {
            ui.heading("徽标、标签和头像");
            row().gap(22.0).wrap().show(ui, |ui| {
                let mail = ui.icon_button(icons::MAIL, "收件箱");
                Badge::count(self.unread + 3).on(ui, &mail);
                let bell = ui.icon_button(icons::BELL, "提醒");
                Badge::count(self.unread * 40 + 80).on(ui, &bell);
                let chat = ui.icon_button(icons::CHAT, "消息");
                Badge::dot().on(ui, &chat);
                let cart = ui.icon_button(icons::CART, "购物车");
                Badge::count(self.unread).tone(Tone::Accent).on(ui, &cart);
                row().gap(6.0).show(ui, |ui| {
                    if Button::icon_only(icons::MINUS, "减少").small().enabled(self.unread > 0).show(ui).clicked() {
                        self.unread = self.unread.saturating_sub(1);
                    }
                    if Button::icon_only(icons::PLUS, "增加").small().show(ui).clicked() {
                        self.unread += 1;
                    }
                });
                row().gap(6.0).show(ui, |ui| {
                    ui.label("液态玻璃");
                    Badge::text("NEW").tone(Tone::Accent).show(ui);
                    Badge::text("测试版").tone(Tone::Warning).show(ui);
                });
            });
            row().gap(8.0).wrap().show(ui, |ui| {
                let all = [("只看我的", icons::USER), ("已加星标", icons::STAR), ("有附件", icons::PAPERCLIP), ("本周", icons::CALENDAR)];
                for ((label, icon), on) in all.into_iter().zip(&mut self.filters) {
                    Chip::new(label).icon(icon).toggle(ui, on);
                }
            });
            row().gap(8.0).wrap().show(ui, |ui| {
                let tint = [0x0A84FF, 0x30B65A, 0xBF5AF2, 0xFF9F0A, 0xFF5A4F, 0x32ADC4].map(Color::hex);
                for (tag, color) in TAGS.into_iter().zip(tint) {
                    if !self.removed.contains(&tag) && Chip::new(tag).tint(color).removable().show(ui).removed {
                        self.removed.push(tag);
                    }
                }
                if !self.removed.is_empty() && Button::new("恢复标签").small().plain().show(ui).clicked() {
                    self.removed.clear();
                }
            });
            ui.separator();
            row().gap(16.0).wrap().show(ui, |ui| {
                let accent = ui.theme().accent;
                Avatar::new("陈晓雨").size(52.0).status(AvatarStatus::Online).ring(accent).clickable().show(ui);
                Avatar::new("Ada Lovelace").size(44.0).status(AvatarStatus::Away).show(ui);
                Avatar::new("王磊").status(AvatarStatus::Busy).show(ui);
                Avatar::new("").size(36.0).status(AvatarStatus::Offline).show(ui);
                Avatar::new("Grace").size(26.0).show(ui);
                AvatarGroup::new(PEOPLE).max(5).show(ui);
                ui.spacer();
                row().gap(14.0).show(ui, |ui| {
                    ui.kbd("Ctrl+K");
                    ui.kbd("Shift+Up");
                    Kbd::new("Enter").small().show(ui);
                });
            });
        });
    }

    // --- What opens on top ---

    fn dialogs(&mut self, ui: &mut Ui) {
        let (mut close, mut cancel, was) = (false, false, self.project);
        Dialog::new("新建项目").subtitle("项目里的文件会同步到所有设备。").width(440.0).show(ui, &mut self.project, |ui| {
            TextField::new().label("名称").placeholder("例如：夏日相册").show(ui, &mut self.name);
            TextField::new().label("说明").placeholder("可以不填").show(ui, &mut self.note);
            Chip::new("仅自己可见").icon(icons::LOCK).toggle(ui, &mut self.private);
            ui.dialog_footer(|ui| {
                cancel = ui.button("取消").clicked();
                if Button::new("创建").prominent().enabled(!self.name.trim().is_empty()).show(ui).clicked() {
                    close = true;
                    ui.show_toast(Toast::success(format!("已创建“{}”", self.name.trim())));
                }
            });
        });
        // Escape, a click outside or "取消": do not lose what was typed without asking.
        if cancel || (was && !self.project) {
            self.unsaved = !self.name.is_empty() || !self.note.is_empty();
            self.project = self.unsaved;
        }
        let answer = Alert::new("放弃这个项目？").message("已经填写的内容不会保留。").buttons(["继续编辑", "放弃"]).danger().show(ui, &mut self.unsaved);
        close |= answer == Some(1);
        if close {
            (self.project, self.private) = (false, false);
            self.name.clear();
            self.note.clear();
        }

        Dialog::new("使用条款").icon(icons::SHIELD).width(480.0).dismissable(false).show(ui, &mut self.terms, |ui| {
            for i in 1..=9 {
                ui.subheading(format!("第 {i} 条"));
                ui.secondary("壁纸由你选择，只保存在这台设备上。界面会根据它的明暗自动调整颜色，让文字始终清晰。你可以随时更换壁纸、强调色和玻璃的透明程度。");
            }
            ui.dialog_footer(|ui| {
                close = ui.button("不同意").clicked();
                close |= ui.primary_button("同意并继续").clicked();
            });
        });
        if close {
            self.terms = false;
        }

        let answer = Alert::new("删除“假期.mov”？")
            .message("文件会立即从所有设备上删除，无法恢复。")
            .icon(icons::TRASH)
            .danger()
            .buttons(["取消", "删除"])
            .show(ui, &mut self.delete);
        if let Some(i) = answer {
            self.log = if i == 1 { "已删除“假期.mov”。".into() } else { "什么都没有删除。".into() };
        }
        const WHEN: [&str; 3] = ["以后再说", "今晚自动安装", "立即安装"];
        let answer = Alert::new("现在安装更新吗？")
            .message("需要重新启动，大约三分钟。未保存的文件会先保存。")
            .icon(icons::DOWNLOAD)
            .buttons(WHEN)
            .show(ui, &mut self.update);
        if let Some(i) = answer {
            self.log = format!("更新：选择了“{}”。", WHEN[i]);
        }
    }

    fn sheets(&mut self, ui: &mut Ui) {
        let edge = self.sheet.unwrap_or_default();
        for e in [Edge::Left, Edge::Right, Edge::Bottom, Edge::Top] {
            let mut open = self.sheet_open && e == edge;
            let was = open;
            let sheet = Sheet::new(e);
            ui.push_id(e as usize, |ui| match e {
                Edge::Bottom => {
                    sheet.title("接下来播放").subtitle("8 首歌曲").detents([Len::Pct(0.42), Len::Pct(0.92)]).show(ui, &mut open, songs);
                }
                Edge::Top => {
                    sheet.title("快捷操作").max_breadth(520.0).show(ui, &mut open, |ui| {
                        row().gap(8.0).wrap().show(ui, |ui| {
                            for (label, icon) in [("截图", icons::CROP), ("录屏", icons::VIDEO), ("静音", icons::VOLUME_OFF), ("夜间模式", icons::MOON)] {
                                Button::new(label).icon(icon).show(ui);
                            }
                        });
                    });
                }
                _ => {
                    sheet.title("详细信息").show(ui, &mut open, |ui| {
                        row().gap(14.0).show(ui, |ui| {
                            Avatar::new("林知夏").size(56.0).status(AvatarStatus::Away).show(ui);
                            column().gap(2.0).show(ui, |ui| {
                                ui.subheading("林知夏");
                                ui.caption("产品设计师，上海");
                            });
                        });
                        Well::new().gap(2.0).show(ui, |ui| {
                            ui.key_value("邮箱", "zhixia@example.com");
                            ui.key_value("加入时间", "2024 年 3 月");
                            ui.key_value("上次在线", "5 分钟前");
                        });
                        ui.secondary("负责玻璃材质和动效规范，也在维护图标库。");
                        ui.dialog_footer(|ui| {
                            ui.button("发消息");
                            ui.primary_button("关注");
                        });
                    });
                }
            });
            if was && !open {
                self.sheet_open = false;
            }
        }
    }
}

fn songs(ui: &mut Ui) {
    let list = ["湖面的风", "Slow Glass", "凌晨四点", "Dunes", "花瓣与雨", "Night City", "潮汐", "最后一班列车"];
    for (i, name) in list.into_iter().enumerate() {
        ui.push_id(i, |ui| {
            row().gap(12.0).show(ui, |ui| {
                let color = Color::from_hsv(205.0 + 21.0 * i as f32, 0.62, 0.88);
                ui.canvas(40.0, 40.0, Sense::NONE, move |p, r| {
                    p.rect(r, 10.0, Fill::vertical(color.lighten(0.2), color.darken(0.2)));
                    p.icon(icons::MUSIC, r.centered_square(20.0), Color::white(0.92));
                });
                column().gap(0.0).grow(1.0).show(ui, |ui| {
                    ui.label(name);
                    ui.caption(format!("3:{:02}", 12 + i * 5));
                });
                Button::icon_only(icons::MORE, "更多").small().plain().show(ui);
            });
        });
    }
}

/// Stands in for a chart.
fn sparkline(ui: &mut Ui, seed: f64, color: Color) {
    let id = ui.make_id("sparkline");
    let points: Vec<f32> = (0..24)
        .map(|i| {
            let x = i as f64;
            let goal = 0.5 + 0.28 * (x * 0.42 + seed * 1.3).sin() + 0.16 * (x * 1.1 + seed).cos();
            ui.animate(id.with(i), goal as f32, Spring::new(0.5, 0.8))
        })
        .collect();
    ui.leaf(Node::new(id, Style::row().height(34.0)).paint(move |p, r| {
        let last = points.len().max(2) - 1;
        let line: Vec<Vec2> = points.iter().enumerate().map(|(i, v)| r.at(i as f32 / last as f32, 1.0 - v)).collect();
        p.polyline_colored(&line, 2.0, |i| color.fade(0.25 + 0.75 * i as f32 / last as f32));
        if let Some(end) = line.last() {
            p.circle(*end, 3.5, color);
        }
    }));
}

fn head(ui: &mut Ui, title: &str, hint: &str) {
    column().gap(4.0).show(ui, |ui| {
        ui.heading(title);
        ui.secondary(hint);
    });
}

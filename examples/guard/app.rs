#[path = "rules.rs"]
pub mod rules;

use rules::{Act, AntiNsfw, AntiNuke, Indecent, Message, Verdict};
use synex_ui::prelude::*;

const PINK: u32 = 0xFF375F;
const ORANGE: u32 = 0xFF9F0A;
const GREEN: u32 = 0x30D158;
const CHANNELS: [&str; 10] = ["公告", "规则", "闲聊", "游戏", "音乐", "图片", "求助", "语音大厅", "活动", "管理组"];
const ATTACKER: &str = "可疑管理员";

/// The picture beside the clock: grey while nothing is protected.
pub fn badge(on: bool) -> Image {
    Image::tile(icons::SHIELD, 64, Color::hex(if on { 0x0A84FF } else { 0x7A7A80 }))
}

pub fn wallpaper() -> Background {
    Background::file(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/wallpapers/night-city.jpg")).parallax(12.0)
}

struct Entry {
    id: u64,
    icon: Icon,
    color: u32,
    title: String,
    detail: String,
    time: String,
}

pub struct Menu {
    pub nsfw: AntiNsfw,
    pub nuke: AntiNuke,
    /// Which settings are unfolded.
    open: Option<usize>,
    log: Vec<Entry>,
    count: u64,
    pub stopped: usize,
    draft: String,
    adult: bool,
    pictures: usize,
    pub alive: [bool; CHANNELS.len()],
    /// When the attacker goes on.
    attack: Option<f64>,
    badges: [Image; 2],
    /// The user knows that the program goes on without its window.
    told: bool,
}

impl Default for Menu {
    fn default() -> Self {
        Menu {
            nsfw: AntiNsfw::default(),
            nuke: AntiNuke::default(),
            open: Some(0),
            log: Vec::new(),
            count: 0,
            stopped: 0,
            draft: String::new(),
            adult: false,
            pictures: 0,
            alive: [true; CHANNELS.len()],
            attack: None,
            badges: [badge(false), badge(true)],
            told: false,
        }
    }
}

impl Menu {
    pub fn show(&mut self, ui: &mut Ui) {
        self.tray(ui);
        self.go_on(ui);
        column().fill().gap(0.0).align(Align::Stretch).show(ui, |ui| {
            TitleBar::new("守卫").icon(icons::SHIELD).show(ui);
            row().grow(1.0).min_height(0.0).padding(Edges::new(20.0, 6.0, 20.0, 20.0)).gap(20.0).align(Align::Stretch).show(ui, |ui| {
                self.menu(ui);
                self.server(ui);
            });
        });
    }

    /// Beside the clock it goes on protecting while the window is closed.
    fn tray(&mut self, ui: &mut Ui) {
        let on = self.nsfw.on as usize + self.nuke.on as usize;
        let tip = if on == 0 { "守卫：没有开启保护".into() } else { format!("守卫：已开启 {on} 项，拦截 {} 次", self.stopped) };
        let tray = Tray::new(tip).icon(self.badges[(on > 0) as usize].clone()).show(ui, |m| {
            if m.item("打开守卫").bold().clicked() {
                m.ui().show_window();
            }
            m.separator();
            m.toggle("Anti NSFW", &mut self.nsfw.on);
            m.toggle("Anti Nuke", &mut self.nuke.on);
            m.separator();
            if m.item("退出").clicked() {
                m.ui().window_command(WindowCommand::Close);
            }
        });
        if tray.clicked {
            ui.show_window();
        }
        if tray.available && ui.close_requested() {
            ui.keep_open();
            ui.hide_window();
            if !std::mem::replace(&mut self.told, true) {
                Notification::new("守卫仍在保护").body("点击时钟旁边的图标重新打开，右键点击可以退出。").silent().show(ui);
            }
        }
    }

    fn menu(&mut self, ui: &mut Ui) {
        Panel::new().width(440.0).shrink(0.0).min_height(0.0).padding(0.0).appear(0.0).show(ui, |ui| {
            ScrollArea::vertical().fill().show(ui, |ui| {
                column().padding(20.0).gap(14.0).width(Len::FULL).align(Align::Stretch).show(ui, |ui| {
                    let on = self.nsfw.on as usize + self.nuke.on as usize;
                    row().show(ui, |ui| {
                        ui.heading("功能菜单");
                        ui.spacer();
                        ui.secondary(format!("已开启 {on} / 2"));
                    });
                    let mut open = self.open;
                    feature(ui, 0, icons::EYE_OFF, PINK, "Anti NSFW", "拦截色情文字、链接和图片", &mut self.nsfw.on, &mut open);
                    ui.collapse("nsfw", open == Some(0), |ui| nsfw_settings(ui, &mut self.nsfw));
                    ui.separator();
                    feature(ui, 1, icons::ZAP, ORANGE, "Anti Nuke", "阻止短时间内大量删频道、踢人和封禁", &mut self.nuke.on, &mut open);
                    ui.collapse("nuke", open == Some(1), |ui| nuke_settings(ui, &mut self.nuke));
                    self.open = open;
                });
            });
        });
    }

    /// A server to try it on.
    fn server(&mut self, ui: &mut Ui) {
        column().grow(1.0).width(0.0).min_height(0.0).gap(20.0).align(Align::Stretch).show(ui, |ui| {
            Panel::new().shrink(0.0).gap(14.0).appear(0.08).show(ui, |ui| {
                row().show(ui, |ui| {
                    ui.subheading("模拟服务器");
                    ui.spacer();
                    ui.secondary(format!("已拦截 {} 次", self.stopped));
                });
                row().gap(8.0).wrap().show(ui, |ui| {
                    for (i, name) in CHANNELS.iter().enumerate() {
                        let there = ui.animate_bool(Id::new(("channel", i)), self.alive[i], Spring::BOUNCY);
                        let id = ui.make_id(("tile", i));
                        ui.add(Node::new(id, Style::row()).scale(0.8 + 0.2 * there).opacity(0.18 + 0.82 * there), |ui| {
                            Chip::new(format!("# {name}")).show(ui);
                        });
                    }
                });
                row().gap(10.0).show(ui, |ui| {
                    let busy = self.attack.is_some();
                    if ui.disabled(busy, |ui| Button::new("模拟炸服").icon(icons::ZAP).danger(ui).show(ui)).clicked() {
                        self.nuke.forgive(ATTACKER);
                        self.alive = [true; CHANNELS.len()];
                        self.attack = Some(ui.time());
                    }
                    if ui.disabled(busy || self.alive.iter().all(|a| *a), |ui| Button::new("恢复频道").icon(icons::REFRESH).show(ui)).clicked() {
                        self.alive = [true; CHANNELS.len()];
                    }
                });
                ui.separator();
                let mut send = false;
                row().gap(10.0).align(Align::End).show(ui, |ui| {
                    send = TextField::new().label("发一条消息试试").placeholder("例如：n.s.f.w 或普通聊天").icon(icons::CHAT).grow(1.0).width(0.0).show(ui, &mut self.draft).submitted;
                    send |= Button::icon_only(icons::SEND, "发送").prominent().show(ui).clicked();
                });
                row().gap(14.0).show(ui, |ui| {
                    ui.checkbox("发到成人频道", &mut self.adult);
                    ui.spacer();
                    if Button::new("发一张图片").icon(icons::IMAGE).small().show(ui).clicked() {
                        let score = [0.92, 0.35, 0.74][self.pictures % 3];
                        self.pictures += 1;
                        self.receive("", Some(score));
                    }
                });
                if send && !self.draft.trim().is_empty() {
                    let text = std::mem::take(&mut self.draft);
                    self.receive(&text, None);
                }
            });
            self.records(ui);
        });
    }

    fn records(&mut self, ui: &mut Ui) {
        Panel::new().grow(1.0).height(0.0).min_height(0.0).gap(10.0).align(Align::Stretch).appear(0.16).show(ui, |ui| {
            row().show(ui, |ui| {
                ui.subheading("记录");
                ui.spacer();
                if ui.disabled(self.log.is_empty(), |ui| Button::new("清空").plain().small().show(ui)).clicked() {
                    self.log.clear();
                }
            });
            if self.log.is_empty() {
                column().grow(1.0).justify(Justify::Center).show(ui, |ui| _ = EmptyState::new(icons::SHIELD, "一切正常").show(ui));
                return;
            }
            ScrollArea::vertical().grow(1.0).show(ui, |ui| {
                column().gap(6.0).width(Len::FULL).align(Align::Stretch).show(ui, |ui| {
                    for e in &self.log {
                        let id = Id::new(("entry", e.id));
                        let v = ui.animate_from(id.with("in"), 0.0, 1.0, Spring::SNAPPY);
                        ui.add(Node::new(id, Style::row().gap(12.0).padding(Edges::xy(4.0, 6.0)).align(Align::Center)).glide(Spring::SNAPPY).opacity(v).offset(vec2(-24.0 * (1.0 - v), 0.0)), |ui| {
                            tile(ui, e.icon, e.color, 32.0);
                            column().gap(1.0).grow(1.0).width(0.0).show(ui, |ui| {
                                Label::new(&*e.title).weight(600).ellipsis().show(ui);
                                Label::new(&*e.detail).tone(Tone::Secondary).ellipsis().show(ui);
                            });
                            ui.caption(&*e.time);
                        });
                    }
                });
            });
        });
    }

    fn note(&mut self, icon: Icon, color: u32, title: impl Into<String>, detail: impl Into<String>) {
        self.count += 1;
        self.log.insert(0, Entry { id: self.count, icon, color, title: title.into(), detail: detail.into(), time: TimeOfDay::now().to_string() });
        self.log.truncate(60);
    }

    fn receive(&mut self, text: &str, image: Option<f32>) {
        let what = if image.is_some() { "[图片]" } else { text };
        match self.nsfw.check(&Message { text, image, adult_channel: self.adult }) {
            None => self.note(icons::CHECK, GREEN, "消息已放行", what),
            Some(why) => {
                self.stopped += 1;
                let why = match why {
                    Indecent::Word(w) => format!("违禁词“{w}”"),
                    Indecent::Site(s) => format!("违禁网站 {s}"),
                    Indecent::Image(s) => format!("图片可疑度 {:.0}%", s * 100.0),
                };
                self.note(icons::EYE_OFF, PINK, format!("Anti NSFW：{}", AntiNsfw::ACTIONS[self.nsfw.action]), why);
            }
        }
    }

    /// The attacker deletes one channel after the other until somebody stops it.
    fn go_on(&mut self, ui: &mut Ui) {
        let Some(at) = self.attack else { return };
        let now = ui.time();
        if now < at {
            return ui.request_repaint_after((at - now) as f32);
        }
        let Some(i) = self.alive.iter().position(|a| *a) else {
            self.attack = None;
            self.note(icons::WARNING, PINK, "频道全部被删除", "没有功能阻止这次攻击");
            if ui.window_state().hidden {
                ui.notify("频道全部被删除", "Anti Nuke 没有开启。");
            }
            return;
        };
        self.alive[i] = false;
        match self.nuke.record(now, ATTACKER, Act::DeleteChannel) {
            Verdict::Fine => {
                self.note(icons::TRASH, ORANGE, format!("{ATTACKER} 删除了 #{}", CHANNELS[i]), "还在允许的次数以内，或没有受到限制");
                self.attack = Some(now + 0.45);
                ui.request_repaint_after(0.45);
            }
            Verdict::Stop | Verdict::Blocked => {
                self.attack = None;
                self.stopped += 1;
                let lost = self.alive.iter().filter(|a| !**a).count();
                if self.nuke.restore {
                    self.alive = [true; CHANNELS.len()];
                }
                let after = if self.nuke.restore { format!("{lost} 个频道已恢复") } else { format!("{lost} 个频道没有恢复") };
                let title = format!("Anti Nuke：已对{ATTACKER}{}", ["收回全部权限", "执行踢出", "执行封禁"][self.nuke.action]);
                self.note(icons::SHIELD, ORANGE, title.as_str(), after.clone());
                if ui.window_state().hidden {
                    ui.notify("炸服已被阻止", format!("{title}，{after}。"));
                } else {
                    ui.show_toast(Toast::success("炸服已被阻止").description(after));
                }
            }
        }
    }
}

fn tile(ui: &mut Ui, icon: Icon, color: u32, size: f32) {
    let id = ui.make_id("tile");
    let c = Color::hex(color);
    ui.leaf(Node::new(id, Style::row().size(size, size).shrink(0.0)).paint(move |p, r| {
        p.rect(r, size * 0.28, Fill::vertical(c.lerp(Color::WHITE, 0.18), c));
        p.icon(icon, Rect::from_center_size(r.center(), Vec2::splat(size * 0.58)), Color::WHITE);
    }));
}

#[allow(clippy::too_many_arguments)]
fn feature(ui: &mut Ui, i: usize, icon: Icon, color: u32, name: &str, about: &str, on: &mut bool, open: &mut Option<usize>) {
    row().gap(12.0).show(ui, |ui| {
        let lit = ui.animate_bool(Id::new(("lit", i)), *on, Spring::SMOOTH);
        let id = ui.make_id(("lamp", i));
        ui.add(Node::new(id, Style::row()).opacity(0.4 + 0.6 * lit), |ui| tile(ui, icon, color, 40.0));
        Switch::new(name).description(about).tint(Color::hex(GREEN)).grow(1.0).width(0.0).show(ui, on);
        let unfolded = *open == Some(i);
        let label = format!("{name} 设置");
        if Button::icon_only(if unfolded { icons::CHEVRON_UP } else { icons::CHEVRON_DOWN }, label).plain().small().show(ui).clicked() {
            *open = (!unfolded).then_some(i);
        }
    });
}

fn nsfw_settings(ui: &mut Ui, g: &mut AntiNsfw) {
    let on = g.on;
    ui.disabled(!on, |ui| {
        Panel::card().gap(14.0).align(Align::Stretch).show(ui, |ui| {
            TokenField::new().label("违禁词").placeholder("输入后按回车").show(ui, &mut g.words);
            TokenField::new().label("违禁网站").placeholder("例如 example.com").show(ui, &mut g.sites);
            ui.switch("检查图片", &mut g.check_images);
            let images = g.check_images;
            ui.disabled(!images, |ui| {
                Slider::new(0.3..=0.95).step(0.05).label("可疑度达到多少就拦截").default_value(0.7).format(|v| format!("{:.0}%", v * 100.0)).show(ui, &mut g.limit);
            });
            ui.switch("成人频道不检查", &mut g.allow_adult_channels);
            Select::new(&AntiNsfw::ACTIONS).label("处理方式").show(ui, &mut g.action);
        });
    });
}

fn nuke_settings(ui: &mut Ui, g: &mut AntiNuke) {
    let on = g.on;
    ui.disabled(!on, |ui| {
        Panel::card().gap(12.0).align(Align::Stretch).show(ui, |ui| {
            ui.caption("每个人在时间窗内最多允许几次，再多一次就处理");
            for ((_, name), n) in Act::ALL.iter().zip(&mut g.limits) {
                Stepper::new(0..=20).label(*name).small().show(ui, n);
            }
            Slider::new(5.0..=60.0).step(5.0).label("时间窗").default_value(10.0).format(|v| format!("{v:.0} 秒")).show(ui, &mut g.window);
            Select::new(&AntiNuke::ACTIONS).label("处理方式").show(ui, &mut g.action);
            TokenField::new().label("信任的人").placeholder("不受限制").icon(icons::USER).show(ui, &mut g.trusted);
            ui.switch("自动恢复被删的频道", &mut g.restore);
        });
    });
}

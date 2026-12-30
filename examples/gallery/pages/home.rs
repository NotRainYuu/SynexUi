//! A few everyday panels, built only from what the library offers.
use synex_ui::prelude::*;

pub struct HomePage {
    volume: f32,
    wifi: bool,
    bluetooth: bool,
    focus: bool,
    flight: bool,
    playing: bool,
    track: usize,
    at: f32,
    seeking: bool,
    liked: bool,
    rings: [f32; 3],
    todo: Vec<(&'static str, bool)>,
}

impl Default for HomePage {
    fn default() -> Self {
        HomePage {
            volume: 0.45,
            wifi: true,
            bluetooth: true,
            focus: false,
            flight: false,
            playing: false,
            track: 0,
            at: 72.0,
            seeking: false,
            liked: true,
            rings: [0.82, 0.64, 0.91],
            todo: vec![("把新图标交给开发", true), ("给阳台的薄荷浇水", false), ("预订周五的高铁票", false), ("回复摄影展的邀请", false)],
        }
    }
}

const TRACKS: [(&str, &str, f32, [u32; 2]); 3] = [
    ("海边的信", "林远", 243.0, [0xFF8A5C, 0x5B2A86]),
    ("午夜电车", "北岸乐队", 198.0, [0x39D9FF, 0x1B2A6B]),
    ("玻璃花园", "Mira Holt", 305.0, [0x7CF29C, 0x0E5E6F]),
];

/// Two hours apart, starting now. `None` is a clear sky.
const SKY: [(Option<Icon>, i32); 7] = [(None, 24), (None, 26), (Some(icons::CLOUD), 25), (Some(icons::WIND), 22), (Some(icons::RAIN), 19), (Some(icons::RAIN), 18), (None, 17)];

impl HomePage {
    pub fn show(&mut self, ui: &mut Ui) {
        today(ui);
        Container::new(Style::grid_fit(290.0).gap(18.0).align(Align::Stretch)).show(ui, |ui| {
            self.controls(ui);
            self.player(ui);
            self.activity(ui);
            self.tasks(ui);
            week(ui);
        });
    }

    fn controls(&mut self, ui: &mut Ui) {
        Panel::new().appear(0.05).show(ui, |ui| {
            ui.subheading("控制中心");
            row().gap(14.0).align(Align::Stretch).grow(1.0).show(ui, |ui| {
                column().gap(12.0).grow(1.0).justify(Justify::SpaceBetween).show(ui, |ui| {
                    let state = |on: bool, yes: &'static str| if on { yes } else { "已关闭" };
                    for (icon, name, on, yes) in [
                        (icons::WIFI, "无线局域网", &mut self.wifi, "Studio-5G"),
                        (icons::BLUETOOTH, "蓝牙", &mut self.bluetooth, "耳机已连接"),
                        (icons::MOON, "专注模式", &mut self.focus, "到今晚八点"),
                        (icons::SEND, "飞行模式", &mut self.flight, "已打开"),
                    ] {
                        row().gap(12.0).show(ui, |ui| {
                            ToggleButton::icon_only(icon, name).large().show(ui, on);
                            column().gap(0.0).grow(1.0).min_width(0.0).show(ui, |ui| {
                                Label::new(name).weight(600).ellipsis().show(ui);
                                ui.caption(state(*on, yes));
                            });
                        });
                    }
                });
                // Asked every time: the wallpaper sheet and the commands change it as well.
                let mut brightness = 1.0 - ui.background().dimming() / 0.8;
                if ThickSlider::new(0.0..=1.0).label("亮度").icon(icons::SUN).thickness(48.0).height(212.0).show(ui, &mut brightness).changed() {
                    let wall = ui.background().clone().dim((1.0 - brightness) * 0.8);
                    ui.set_background(wall);
                }
                ThickSlider::new(0.0..=1.0).label("音量").icon(icons::VOLUME).thickness(48.0).height(212.0).show(ui, &mut self.volume);
            });
        });
    }

    fn player(&mut self, ui: &mut Ui) {
        // Not while the bar is held, or it would push one song after the other to its end.
        if self.playing && !self.seeking {
            self.at += ui.dt();
            if self.at >= TRACKS[self.track].2 {
                self.skip(1);
            }
        }
        let (name, artist, length, colors) = TRACKS[self.track];
        Panel::new().appear(0.1).show(ui, |ui| {
            row().gap(16.0).show(ui, |ui| {
                self.cover(ui, colors);
                column().gap(2.0).grow(1.0).min_width(0.0).show(ui, |ui| {
                    ui.caption("正在播放");
                    ui.page_transition(self.track, |ui| {
                        Label::new(name).font(ui.theme().title2.clone()).ellipsis().show(ui);
                        ui.secondary(artist);
                    });
                });
                ToggleButton::icon_only(if self.liked { icons::HEART_FILLED } else { icons::HEART }, "喜欢").tint(Color::hex(0xFF375F)).show(ui, &mut self.liked);
            });
            ui.spacer();
            let time = |s: f32| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
            self.seeking = Slider::new(0.0..=length).label("进度").hide_value().format(time).show(ui, &mut self.at).pressed;
            row().show(ui, |ui| {
                ui.caption(time(self.at));
                ui.spacer();
                ui.caption(format!("-{}", time(length - self.at)));
            });
            row().gap(14.0).justify(Justify::Center).show(ui, |ui| {
                if Button::icon_only(icons::PREVIOUS, "上一首").large().show(ui).clicked() {
                    if self.at > 3.0 { self.at = 0.0 } else { self.skip(TRACKS.len() - 1) }
                }
                let (icon, label) = if self.playing { (icons::PAUSE, "暂停") } else { (icons::PLAY, "播放") };
                if Button::icon_only(icon, label).prominent().large().size(58.0, 58.0).show(ui).clicked() {
                    self.playing = !self.playing;
                }
                if Button::icon_only(icons::NEXT, "下一首").large().show(ui).clicked() {
                    self.skip(1);
                }
            });
        });
    }

    fn skip(&mut self, by: usize) {
        self.track = (self.track + by) % TRACKS.len();
        self.at = 0.0;
    }

    /// A record sleeve that grows while the music plays, with bars that dance to it.
    fn cover(&self, ui: &mut Ui, colors: [u32; 2]) {
        let id = ui.make_id("cover");
        let on = ui.animate_bool(id.with("on"), self.playing, Spring::BOUNCY);
        let a = ui.animate_color(id.with("a"), Color::hex(colors[0]), Spring::SMOOTH);
        let b = ui.animate_color(id.with("b"), Color::hex(colors[1]), Spring::SMOOTH);
        let t = self.at;
        if self.playing {
            ui.request_repaint_endless();
        }
        ui.leaf(Node::new(id, Style::row().size(92.0, 92.0).shrink(0.0)).scale(0.92 + 0.08 * on).paint(move |p, r| {
            p.shadow(r, 20.0, Shadow::new(b.with_alpha(0.5), 12.0 + 10.0 * on, 6.0 + 4.0 * on));
            p.rect(r, 20.0, Fill::Linear { from: a, to: b, angle: 0.8 });
            p.with_clip(r, 20.0, |p| {
                for i in 0..4 {
                    p.stroke(Rect::from_center_size(r.min() + vec2(66.0, 24.0), Vec2::splat(44.0 + 34.0 * i as f32)), Radii::PILL, 1.0, Color::white(0.22 - 0.04 * i as f32));
                }
            });
            for i in 0..5 {
                let k = i as f32;
                let beat = (t * (5.2 + k * 1.3) + k * 1.7).sin() * (t * (2.1 + k * 0.6) + k).cos();
                let h = 5.0 + on.clamp(0.0, 1.0) * (9.0 + 13.0 * beat.abs());
                p.rect(rect(r.x + 14.0 + k * 7.5, r.bottom() - 14.0 - h, 4.5, h), 2.25, Color::white(0.92));
            }
        }));
    }

    fn activity(&mut self, ui: &mut Ui) {
        const GOALS: [(&str, &str, f32, u32, u32); 3] = [("活动", "千卡", 520.0, 0xFF375F, 0xFF7A9A), ("锻炼", "分钟", 45.0, 0x30D158, 0xB6F36A), ("站立", "小时", 12.0, 0x0AC8FF, 0x7DF0FF)];
        Panel::new().appear(0.15).show(ui, |ui| {
            ui.subheading("今日活动");
            row().gap(20.0).grow(1.0).show(ui, |ui| {
                let id = ui.make_id("rings");
                let shares: Vec<f32> = (0..3).map(|i| ui.animate_from(id.with(i), 0.0, self.rings[i], Spring::new(0.9 + 0.15 * i as f32, 0.85))).collect();
                ui.leaf(Node::new(id, Style::row().size(142.0, 142.0).shrink(0.0)).paint(move |p, r| {
                    for (i, share) in shares.iter().enumerate() {
                        let (radius, c) = (61.0 - 19.0 * i as f32, GOALS[i]);
                        p.arc(r.center(), radius, 16.0, 0.0, std::f32::consts::TAU, Color::hex(c.3).fade(0.2));
                        let top = -std::f32::consts::FRAC_PI_2;
                        let end = share.max(0.001) * std::f32::consts::TAU;
                        p.arc(r.center(), radius, 16.0, top, end.min(std::f32::consts::TAU), Fill::vertical(Color::hex(c.4), Color::hex(c.3)));
                    }
                }));
                column().gap(10.0).grow(1.0).show(ui, |ui| {
                    for (i, (name, unit, goal, color, _)) in GOALS.into_iter().enumerate() {
                        column().gap(0.0).show(ui, |ui| {
                            let ink = ui.theme().ink(Color::hex(color));
                            Label::new(name).text_size(12.0).color(ink).weight(600).show(ui);
                            CountUp::new((self.rings[i] * goal).round() as f64).suffix(format!("/{goal:.0} {unit}")).font(ui.theme().body_strong.clone().size(16.0)).id(id.with(("count", i))).show(ui);
                        });
                    }
                });
            });
            if Button::new("记录一次散步").icon(icons::ACTIVITY).width(Len::FULL).show(ui).clicked() {
                // Goals may be exceeded; standing counts once an hour.
                self.rings = [self.rings[0] + 60.0 / 520.0, self.rings[1] + 15.0 / 45.0, (self.rings[2] + 1.0 / 12.0).min(1.0)];
                let done = self.rings.iter().all(|r| *r >= 1.0);
                ui.show_toast(Toast::success("散步 15 分钟").description(if done { "今天的目标全部完成了。" } else { "圆环又向前走了一点。" }));
            }
        });
    }

    fn tasks(&mut self, ui: &mut Ui) {
        Panel::new().appear(0.2).show(ui, |ui| {
            let done = self.todo.iter().filter(|t| t.1).count();
            row().show(ui, |ui| {
                ui.subheading("待办");
                ui.spacer();
                ui.secondary(format!("{done} / {}", self.todo.len()));
            });
            ProgressBar::new(done as f32 / self.todo.len() as f32).thickness(6.0).show(ui);
            for (name, on) in &mut self.todo {
                ui.checkbox(*name, on);
            }
        });
    }
}

fn today(ui: &mut Ui) {
    let (now, date) = (TimeOfDay::now(), Date::today());
    // Wake up for the next minute, not more often.
    ui.request_repaint_after(20.0);
    let clear = |hour: usize| if (6..19).contains(&hour) { icons::SUN } else { icons::MOON };
    let hello = match now.hour() {
        5..=10 => "早上好",
        11..=13 => "中午好",
        14..=17 => "下午好",
        18..=22 => "晚上好",
        _ => "夜深了",
    };
    Panel::new().appear(0.0).show(ui, |ui| {
        row().gap(28.0).wrap().show(ui, |ui| {
            column().gap(0.0).grow(1.0).min_width(250.0).show(ui, |ui| {
                Label::new(now.to_string()).font(TextStyle { size: 68.0, weight: 600, ..ui.theme().large_title.clone() }).show(ui);
                let l = ui.locale();
                ui.secondary(format!("{hello}，今天是{}月{}日，{}", date.month(), date.day(), l.weekdays[date.weekday().index()]));
            });
            column().gap(12.0).width(460.0).max_width(Len::FULL).show(ui, |ui| {
                row().gap(10.0).show(ui, |ui| {
                    ui.icon_colored(clear(now.hour() as usize), 26.0, Color::hex(0xFFC83D));
                    ui.heading("24°  晴转小雨");
                    ui.spacer();
                    ui.secondary("最高 26°  最低 17°");
                });
                Panel::card().horizontal().padding(12.0).gap(0.0).justify(Justify::SpaceBetween).show(ui, |ui| {
                    for (i, (icon, degrees)) in SKY.into_iter().enumerate() {
                        let hour = (now.hour() as usize + i * 2) % 24;
                        column().gap(6.0).align(Align::Center).show(ui, |ui| {
                            ui.caption(if i == 0 { "现在".into() } else { format!("{hour}时") });
                            ui.icon(icon.unwrap_or(clear(hour)), 20.0);
                            Label::new(format!("{degrees}°")).weight(600).show(ui);
                        });
                    }
                });
            });
        });
    });
}

fn week(ui: &mut Ui) {
    Panel::new().appear(0.25).col_span(2).show(ui, |ui| {
        row().show(ui, |ui| {
            ui.subheading("本周专注");
            ui.spacer();
            ui.secondary("共 27 小时");
        });
        BarChart::new()
            .series(ChartSeries::new("专注", [3.5, 5.2, 4.1, 6.0, 4.6, 2.2, 1.4]))
            .labels(["周一", "周二", "周三", "周四", "周五", "周六", "周日"])
            .legend(ChartLegend::Hidden)
            .format(|v| format!("{v} 小时"))
            .format_axis(|v| format!("{v:.0}"))
            .height(170.0)
            .show(ui);
    });
}

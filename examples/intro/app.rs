//! The window behind the opening: choose, change, play again.

use synex_ui::prelude::*;

pub fn wallpaper() -> Background {
    Background::bytes(include_bytes!("../../assets/wallpapers/dusk-lake.jpg").as_slice())
}

/// An ending of this app: a gear, drawn by a few lines of shader. `shape` is the only function it
/// needs; `color` and `light` are there because they look good.
const GEAR: &str = "
fn shape(p: vec2f, grow: f32, time: f32) -> f32 {
    let q = intro_turn(p, time * 0.8);
    let teeth = 0.07 * smoothstep(-0.35, 0.35, cos(atan2(q.y, q.x) * 9.0));
    let wheel = length(q) - (0.52 + teeth) * grow - intro_leave() * 0.4;
    return max(wheel, 0.24 * grow - length(q));
}
fn color(p: vec2f, d: f32, grow: f32, time: f32) -> vec4f {
    let q = intro_turn(p, time * 0.8);
    let metal = 0.80 + 0.20 * intro_noise(vec2f(length(q) * 60.0, 3.0));
    let edge = exp(-max(-d, 0.0) / 0.02);
    let col = mix(intro_glow_color(), intro_shape_color(), 0.55 - 0.35 * p.y) * metal + 0.35 * edge;
    return vec4f(col, 1.0);
}
fn light(p: vec2f, grow: f32, time: f32) -> vec4f {
    return vec4f(intro_glow_color() * 0.5 * grow * (1.0 - intro_leave()) * exp(-length(p) / 0.14), 0.0);
}";

/// Particles of this app: bubbles that rise and sway, each at its own pace.
fn bubble(p: ParticleSeed, time: f32) -> Particle {
    let speed = 0.05 + 0.10 * p.depth;
    let sway = (time * (0.6 + p.random) + p.random * 40.0).sin() * 0.012;
    Particle::at(p.x + sway, 1.1 - (p.y + time * speed).fract() * 1.2).size(3.0 + 9.0 * p.depth).alpha(0.25 + 0.5 * p.random)
}

type Choice<T> = (Icon, &'static str, &'static str, T);

pub fn endings() -> Vec<Choice<Ending>> {
    vec![
        (icons::SNOW, "雪花", "结晶，默认效果", Ending::Snowflake),
        (icons::DROP, "水滴", "一滴水，随后散开", Ending::Drop),
        (icons::WIND, "直接散开", "没有造型", Ending::Plain),
        (icons::HEART, "花开", "花瓣一层层绽放", Ending::Bloom),
        (icons::ZAP, "超新星", "收成一点，然后爆开", Ending::Nova),
        (icons::RECORD, "涟漪", "落进水里，界面随波起伏", Ending::Ripple),
        (icons::GLOBE, "行星", "带光环的星球", Ending::Planet),
        (icons::EDIT, "水墨", "在宣纸上晕开", Ending::Ink),
        (icons::ROCKET, "自定义图标", "Ending::icon(icons::ROCKET)", Ending::icon(icons::ROCKET)),
        (icons::GEAR, "自定义着色器", "Ending::shader(GEAR)", Ending::shader(GEAR)),
    ]
}

pub fn particles() -> Vec<Choice<Particles>> {
    vec![
        (icons::SNOW, "雪", "默认效果", Particles::Snow),
        (icons::HEART, "花瓣", "翻转着飘落", Particles::Petals),
        (icons::RAIN, "雨", "细密的雨丝", Particles::Rain),
        (icons::ZAP, "火星", "从下面升起", Particles::Embers),
        (icons::SUN, "萤火虫", "漫游，一明一暗", Particles::Fireflies),
        (icons::STAR, "星空", "闪烁，偶尔有流星", Particles::Stars),
        (icons::CLOSE, "无", "只有文字和造型", Particles::None),
        (icons::MUSIC, "自定义图标", "Particles::icon(icons::MUSIC)", Particles::icon(icons::MUSIC)),
        (icons::ARROW_UP, "自定义运动", "Particles::custom(bubble)", Particles::custom(bubble)),
    ]
}

pub struct Studio {
    pub ending: Option<usize>,
    pub particles: Option<usize>,
    text: String,
    speed: f32,
    amount: f32,
    read: f32,
    /// Colours of the app's own; without them every ending has its own.
    own_colors: bool,
    color: Color,
    glow: Color,
    ring: bool,
    /// Plays all endings one after the other, and is at this one.
    tour: Option<usize>,
    endings: Vec<Choice<Ending>>,
    kinds: Vec<Choice<Particles>>,
}

impl Default for Studio {
    fn default() -> Self {
        Self {
            ending: Some(0),
            particles: Some(0),
            text: "Claude".into(),
            speed: 1.0,
            amount: 1.0,
            read: IntroTiming::default().read,
            own_colors: false,
            color: Color::hex(0xFFE9C7),
            glow: Color::hex(0xFF9F43),
            ring: true,
            tour: None,
            endings: endings(),
            kinds: particles(),
        }
    }
}

impl Studio {
    /// The opening as it is chosen now.
    pub fn intro(&self) -> Intro {
        let ending = self.endings[self.ending.unwrap_or(0)].3.clone();
        let particles = self.kinds[self.particles.unwrap_or(0)].3.clone();
        let mut intro = Intro::new(self.text.as_str())
            .ending(ending)
            .particles(particles)
            .speed(self.speed)
            .particle_amount(self.amount)
            .timing(IntroTiming { read: self.read, ..Default::default() });
        if self.own_colors {
            intro = intro.color(self.color).shape_color(self.color).glow(self.glow);
        }
        if !self.ring {
            intro = intro.ring(Color::TRANSPARENT);
        }
        intro
    }

    /// What an app would write for it. Only what differs from the defaults.
    pub fn code(&self) -> String {
        let (e, p) = (self.ending.unwrap_or(0), self.particles.unwrap_or(0));
        let (ending, kind) = (&self.endings[e], &self.kinds[p]);
        let mut parts = Vec::new();
        if e != 0 {
            let builtin = Ending::ALL.contains(&ending.3);
            parts.push(if builtin { format!(".ending(Ending::{})", ending.3.name()) } else { format!(".ending({})", ending.2) });
        }
        if p != 0 {
            let builtin = Particles::ALL.contains(&kind.3);
            parts.push(if builtin { format!(".particles(Particles::{})", kind.3.name()) } else { format!(".particles({})", kind.2) });
        }
        if self.own_colors {
            let c = |c: Color| format!("Color::hex(0x{})", &c.to_hex()[1..]);
            parts.push(format!(".color({0}).shape_color({0}).glow({1})", c(self.color), c(self.glow)));
        }
        if (self.speed - 1.0).abs() > 0.01 {
            parts.push(format!(".speed({:.1})", self.speed));
        }
        if (self.amount - 1.0).abs() > 0.01 {
            parts.push(format!(".particle_amount({:.1})", self.amount));
        }
        if (self.read - IntroTiming::default().read).abs() > 0.01 {
            parts.push(format!(".timing(IntroTiming {{ read: {:.1}, ..Default::default() }})", self.read));
        }
        if !self.ring {
            parts.push(".ring(Color::TRANSPARENT)".into());
        }
        let text = format!("{:?}", self.text);
        if parts.is_empty() { format!(".intro({text})") } else { format!(".intro(Intro::new({text}){})", parts.concat()) }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        // The next one of the tour begins as soon as the last is over.
        if let Some(i) = self.tour
            && !ui.intro_playing()
        {
            self.tour = (i + 1 < self.endings.len()).then_some(i + 1);
            if let Some(next) = self.tour {
                self.ending = Some(next);
                self.particles = Some(next % self.kinds.len());
                ui.play_intro(self.intro());
            }
        }
        column().fill().gap(0.0).show(ui, |ui| {
            TitleBar::new("启动动画").icon(icons::SPARKLES).show(ui);
            row().grow(1.0).min_height(0.0).gap(16.0).padding((20.0, 8.0, 20.0, 20.0)).align(Align::Stretch).show(ui, |ui| {
                let mut play = false;
                play |= choose(ui, "结尾", &self.endings, &mut self.ending);
                play |= choose(ui, "背景粒子", &self.kinds, &mut self.particles);
                self.settings(ui, play);
            });
        });
    }

    fn settings(&mut self, ui: &mut Ui, mut play: bool) {
        Panel::new().width(340.0).shrink(0.0).min_height(0.0).padding(0.0).gap(0.0).appear(0.12).show(ui, |ui| {
            ScrollArea::vertical().grow(1.0).show(ui, |ui| {
                column().gap(14.0).padding(20.0).show(ui, |ui| {
                    TextField::new().label("文字").show(ui, &mut self.text);
                    let times = |v: f32| format!("{v:.1}×");
                    Slider::new(0.5..=3.0).label("速度").step(0.1).default_value(1.0).format(times).show(ui, &mut self.speed);
                    Slider::new(0.0..=3.0).label("粒子数量").step(0.1).default_value(1.0).format(times).show(ui, &mut self.amount);
                    let read = IntroTiming::default().read;
                    Slider::new(0.0..=3.0).label("文字停留").step(0.1).default_value(read).format(|v| format!("{v:.1} 秒")).show(ui, &mut self.read);
                    ui.switch("散开时的光环", &mut self.ring);
                    ui.switch("自己的颜色", &mut self.own_colors);
                    if self.own_colors {
                        row().gap(10.0).show(ui, |ui| {
                            ui.color_well("文字颜色", &mut self.color);
                            ui.secondary("文字和造型");
                            ui.spacer();
                            ui.color_well("光的颜色", &mut self.glow);
                            ui.secondary("光");
                        });
                    }
                    ui.separator();
                    let code = self.code();
                    row().show(ui, |ui| {
                        ui.secondary("对应的代码");
                        ui.spacer();
                        if ui.icon_button(icons::COPY, "复制代码").clicked() {
                            ui.copy_text(code.as_str());
                            ui.toast("已复制");
                        }
                    });
                    ui.code(code.as_str());
                });
            });
            column().gap(8.0).padding((20.0, 4.0, 20.0, 20.0)).show(ui, |ui| {
                play |= Button::new("播放").icon(icons::PLAY).prominent().width(Len::FULL).show(ui).clicked();
                if Button::new("依次播放全部").icon(icons::REPEAT).width(Len::FULL).show(ui).clicked() {
                    self.tour = Some(0);
                    (self.ending, self.particles) = (Some(0), Some(0));
                    play = true;
                }
                ui.secondary("播放时点击或按 Esc 跳过");
            });
        });
        if play {
            ui.play_intro(self.intro());
        }
    }
}

/// A column of choices; tells whether one was double-clicked, which plays it.
fn choose<T: Clone + 'static>(ui: &mut Ui, title: &str, all: &[Choice<T>], now: &mut Option<usize>) -> bool {
    let mut open = false;
    Panel::new().grow(1.0).width(0.0).min_height(0.0).padding(0.0).gap(0.0).appear(0.0).show(ui, |ui| {
        column().padding((20.0, 18.0, 20.0, 8.0)).show(ui, |ui| ui.heading(title));
        ScrollArea::vertical().grow(1.0).show(ui, |ui| {
            column().padding((10.0, 0.0, 10.0, 12.0)).show(ui, |ui| {
                let before = *now;
                let out = List::new().label(title).show(ui, now, &all.iter().enumerate().map(|(i, c)| (i, c.0, c.1, c.2)).collect::<Vec<_>>(), |c| c.0, |ui, c, _| {
                    ListRow::new(c.2).detail(c.3).icon(c.1).show(ui);
                });
                // One is always chosen.
                *now = now.or(before);
                open = out.activated.is_some();
            });
        });
    });
    open
}

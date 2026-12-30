use std::path::PathBuf;
use synex_ui::prelude::*;

pub fn asset(name: &str) -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "assets", name].iter().collect()
}

/// How often it runs, and how many pictures there are at most in a second.
const REPEATS: [(&str, Repeat); 3] = [("一直", Repeat::Forever), ("一次", Repeat::Times(1)), ("三次", Repeat::Times(3))];
const RATES: [(&str, f32); 3] = [("全部", 0.0), ("30", 30.0), ("15", 15.0)];

/// Lights that wander around, painted by the program itself on a thread of its own.
struct Lights(f32);

impl FrameSource for Lights {
    fn size(&self) -> (u32, u32) {
        (160, 90)
    }
    fn next(&mut self, pixels: &mut [u8]) -> Option<f32> {
        self.0 += 1.0 / 30.0;
        let t = self.0;
        let lights = [(0.9, 0.0, [255.0, 96.0, 150.0]), (0.6, 2.1, [80.0, 120.0, 255.0]), (0.75, 4.2, [60.0, 220.0, 190.0])];
        let at = lights.map(|(speed, phase, c)| (80.0 + 58.0 * (t * speed + phase).sin(), 45.0 + 30.0 * (t * speed * 0.8 + phase).cos(), c));
        for (i, p) in pixels.chunks_exact_mut(4).enumerate() {
            let (x, y) = ((i % 160) as f32, (i / 160) as f32);
            let mut c = [14.0, 16.0, 34.0];
            for (lx, ly, light) in at {
                let near = (-((x - lx).powi(2) + (y - ly).powi(2)) / 900.0).exp();
                (0..3).for_each(|k| c[k] += light[k] * near * 0.8);
            }
            p.copy_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, 255]);
        }
        Some(1.0 / 30.0)
    }
}

/// Runs on the graphics card.
const DUNES: &str = "
fn wallpaper(uv: vec2f, time: f32) -> vec3f {
    let p = vec2f(uv.x * aspect(), uv.y);
    var c = mix(color(0), color(1), smoothstep(0.0, 0.8, uv.y));
    for (var i = 0; i < 4; i++) {
        let k = f32(i);
        let top = 0.35 + k * 0.17 + 0.09 * sin(p.x * (2.2 - k * 0.3) + time * (0.10 + k * 0.05) + k * 1.7);
        let hill = smoothstep(top, top + 0.004, uv.y);
        let shade = mix(color(2), color(3), k / 3.0) * (1.0 - 0.5 * smoothstep(top, top + 0.3, uv.y));
        c = mix(c, shade, hill);
    }
    return c;
}";

pub struct Demo {
    pub wall: Background,
    files: Vec<PathBuf>,
    own: Vec<PathBuf>,
    lights: Background,
    dunes: Background,
    repeat: usize,
    rate: usize,
    part: (f32, f32),
    /// What the choices above belong to.
    of: Option<PathBuf>,
}

impl Demo {
    pub fn new(file: Option<PathBuf>) -> Self {
        let files: Vec<PathBuf> = ["moving/dusk-lake.mp4", "moving/rain.gif", "wallpapers/petals.jpg", "wallpapers/dunes.jpg"].map(asset).to_vec();
        let first = file.clone().unwrap_or(files[0].clone());
        let sand = [0x1B1C3A, 0xE8875B, 0x8A4B6B, 0x2A1B3D].map(Color::hex);
        Demo {
            wall: Background::file(first.clone()),
            files,
            own: file.into_iter().collect(),
            // Made once and kept: every call makes another wallpaper.
            lights: Background::frames_from(|| Lights(0.0)),
            dunes: Background::shader(DUNES, sand),
            repeat: 0,
            rate: 0,
            part: (0.0, 1.0),
            of: Some(first),
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        column().fill().gap(0.0).align(Align::Stretch).show(ui, |ui| {
            TitleBar::new("动态背景").icon(icons::SPARKLES).pin_button().show(ui);
            row().grow(1.0).min_height(0.0).padding(Edges::new(20.0, 6.0, 20.0, 20.0)).gap(18.0).align(Align::Start).show(ui, |ui| {
                Panel::new().width(330.0).shrink(0.0).appear(0.0).show(ui, |ui| self.player(ui));
                column().grow(1.0).width(0.0).height(Len::FULL).align(Align::Stretch).show(ui, |ui| {
                    ScrollArea::vertical().fill().show(ui, |ui| {
                        WallpaperPicker::new()
                            .files(&self.files)
                            .recent(&mut self.own)
                            .picture("程序画的光", self.lights.clone())
                            .picture("着色器沙丘", self.dunes.clone())
                            .show(ui, &mut self.wall);
                    });
                });
            });
        });
        // Another file starts with everything as usual.
        if self.wall.path() != self.of.as_deref() {
            self.of = self.wall.path().map(Into::into);
            (self.repeat, self.rate, self.part) = (0, 0, (0.0, 1.0));
        }
    }

    fn player(&mut self, ui: &mut Ui) {
        ui.heading("播放");
        // Everything there is, and more in the list at the right.
        let (film, gif) = (Background::file(self.files[0].clone()), Background::file(self.files[1].clone()));
        for pair in [[("视频", film), ("GIF", gif)], [("程序画的光", self.lights.clone()), ("着色器沙丘", self.dunes.clone())]] {
            ui.row(|ui| {
                for (name, wall) in pair {
                    if Button::new(name).grow(1.0).width(0.0).show(ui).clicked() {
                        self.wall = wall;
                        ui.set_background(self.wall.clone());
                    }
                }
            });
        }
        ui.separator();
        let name = self.wall.path().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned());
        let Some(p) = ui.background_playback() else {
            ui.secondary(match (ui.background_error(), ui.background_loading()) {
                (Some(e), _) => format!("放不出来：{e}"),
                (_, true) => "正在读取…".into(),
                _ => "这张背景没有时间轴。在右边选一个视频或 GIF，也可以把文件直接拖进窗口。".into(),
            });
            return;
        };
        Label::new(name.unwrap_or("程序自己画的".into())).max_lines(1).show(ui);
        ui.secondary(format!("{:.0} × {:.0}", p.size.x, p.size.y));

        let mut at = p.position;
        ui.row(|ui| {
            let (icon, what) = match p {
                _ if p.ended => (icons::PLAY, "从头播放"),
                _ if p.playing => (icons::PAUSE, "暂停"),
                _ => (icons::PLAY, "继续播放"),
            };
            if ui.icon_button(icon, what).clicked() {
                if p.ended {
                    ui.seek_background(0.0);
                } else {
                    self.set(ui, |w| w.playing(!p.playing));
                }
            }
            if let Some(length) = p.length.filter(|l| *l > 0.0)
                && Slider::new(0.0..=length).hidden_label("位置").hide_value().width(0.0).min_width(0.0).grow(1.0).show(ui, &mut at).changed()
            {
                ui.seek_background(at);
            }
            let all = p.length.map_or(String::new(), |l| format!(" / {l:.1}"));
            Label::new(format!("{at:.1}{all} 秒")).color(ui.theme().text_secondary).max_lines(1).shrink(0.0).show(ui);
        });
        // What the program paints itself has neither an end nor parts.
        let Some(length) = p.length.filter(|_| self.wall.path().is_some()) else { return };

        ui.separator();
        if RangeSlider::new(0.0..=1.0).label("只放这一段").min_gap(0.05).format(move |v| format!("{:.1} 秒", v * length)).show(ui, &mut self.part).changed() {
            let (a, b) = self.part;
            self.set(ui, |w| w.part(a * length, if b >= 1.0 { f32::INFINITY } else { b * length }));
        }
        ui.secondary("放几遍");
        if Segmented::new(REPEATS.map(|r| r.0)).label("放几遍").width(Len::FULL).show(ui, &mut self.repeat).changed() {
            let r = REPEATS[self.repeat].1;
            self.set(ui, |w| w.repeat(r));
        }
        ui.secondary("每秒最多几张，越少越省电");
        if Segmented::new(RATES.map(|r| r.0)).label("每秒最多几张").width(Len::FULL).show(ui, &mut self.rate).changed() {
            let r = RATES[self.rate].1;
            self.set(ui, |w| w.max_fps(r));
        }
        ui.secondary("窗口看不见时画面会停下，不占用显卡。");
    }

    /// Another look or pace. The file goes on where it is.
    fn set(&mut self, ui: &mut Ui, change: impl FnOnce(Background) -> Background) {
        self.wall = change(self.wall.clone());
        ui.set_background_with(self.wall.clone(), Transition::None);
    }
}

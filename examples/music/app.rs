use std::f32::consts::TAU;
use synex_ui::prelude::*;

pub struct Song {
    name: &'static str,
    artist: &'static str,
    album: &'static str,
    /// A picture in `assets/wallpapers`, or nothing for the northern lights.
    picture: Option<&'static str>,
    length: f32,
    lyrics: [&'static str; 12],
}

pub const SONGS: [Song; 5] = [
    Song {
        name: "湖心的灯",
        artist: "林远",
        album: "暮色湖畔",
        picture: Some("dusk-lake"),
        length: 68.0,
        lyrics: ["♪", "天色慢慢沉进水里", "山把影子还给了我", "船桨划开一道橙色", "你在对岸点起了灯", "风停下来听我呼吸", "星星一颗一颗醒着", "如果夜晚有个名字", "我想把它叫作此刻", "等到湖面不再摇晃", "就让倒影替我回答", "♪"],
    },
    Song {
        name: "末班电车",
        artist: "北岸乐队",
        album: "夜色城市",
        picture: Some("night-city"),
        length: 62.0,
        lyrics: ["♪", "霓虹落在肩膀上", "电车穿过第九街", "玻璃里有两个我", "一个醒着一个睡", "耳机音量再大些", "把城市都关在外", "下一站没有名字", "下一站也没有你", "只剩路灯数着我", "一盏一盏送回家", "♪"],
    },
    Song {
        name: "花瓣落在琴键上",
        artist: "Mira Holt",
        album: "四月来信",
        picture: Some("petals"),
        length: 74.0,
        lyrics: ["♪", "窗户忘了关", "春天就走了进来", "第一片落在 C", "第二片落在你的手背", "我们谁也没有说话", "让颜色自己去唱", "唱一首很短的歌", "短到来不及难过", "等风翻过这一页", "满地都是音符", "♪"],
    },
    Song {
        name: "沙的形状",
        artist: "苏南",
        album: "无人地带",
        picture: Some("dunes"),
        length: 70.0,
        lyrics: ["♪", "风在写一封长信", "写了一千年还没写完", "我把脚印借给它", "当作一个逗号", "太阳走得很慢", "影子走得更慢", "没有路的地方", "每一步都是方向", "天亮以前沙会抹平", "我来过的形状", "♪"],
    },
    Song {
        name: "极光来信",
        artist: "北岸乐队",
        album: "六十七度",
        picture: None,
        length: 66.0,
        lyrics: ["♪", "收音机里全是雪", "你的声音是绿色的", "从很北的地方来", "绕过整个冬天", "我不敢眨眼睛", "怕它忽然就暗下去", "请再亮一会儿", "再亮一小会儿", "等我把回信写好", "寄给会发光的夜", "♪"],
    },
];

const BANDS: [&str; 7] = ["60", "150", "400", "1k", "2.4k", "6k", "15k"];
const PRESETS: [(&str, [f32; 7]); 4] = [
    ("平直", [0.0; 7]),
    ("低音增强", [6.0, 4.5, 2.0, 0.0, 0.0, 0.5, 1.0]),
    ("人声", [-2.5, -1.0, 1.5, 4.0, 4.0, 1.5, -1.0]),
    ("现场", [3.5, 2.0, -0.5, 1.0, 2.0, 3.5, 5.0]),
];
const LINE: f32 = 60.0;

impl Song {
    fn file(&self) -> Option<String> {
        self.picture.map(|p| format!("{}/assets/wallpapers/{p}.jpg", env!("CARGO_MANIFEST_DIR")))
    }
    pub fn wallpaper(&self) -> Background {
        match self.file() {
            Some(f) => Background::file(f).parallax(16.0),
            None => Background::scene(Scene::Aurora),
        }
    }
    /// Seconds that one line of the lyrics takes.
    fn line(&self) -> f32 {
        self.length / self.lyrics.len() as f32
    }
    fn cover(&self) -> Image {
        // Much smaller than the wallpaper: a cover is never drawn larger than this.
        let small = |f: String| Image::open(f).ok().map(|i| shrink(&i, 560));
        self.file().and_then(small).unwrap_or_else(northern_lights)
    }
}

/// The middle square of a picture, made smaller by averaging.
fn shrink(img: &Image, side: usize) -> Image {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let cut = w.min(h);
    let (left, top) = ((w - cut) / 2, (h - cut) / 2);
    let side = side.min(cut);
    let mut out = Vec::with_capacity(side * side * 4);
    for y in 0..side {
        for x in 0..side {
            let range = |i: usize| i * cut / side..((i + 1) * cut / side).max(i * cut / side + 1);
            let (mut sum, mut n) = ([0u32; 4], 0);
            for sy in range(y) {
                for sx in range(x) {
                    let at = ((top + sy) * w + left + sx) * 4;
                    (0..4).for_each(|c| sum[c] += img.pixels()[at + c] as u32);
                    n += 1;
                }
            }
            out.extend(sum.map(|s| (s / n) as u8));
        }
    }
    Image::from_rgba(side as u32, side as u32, out).expect("the size fits")
}

/// A cover for the song without a picture.
fn northern_lights() -> Image {
    let side = 400;
    let mut out = Vec::with_capacity(side * side * 4);
    for y in 0..side {
        for x in 0..side {
            let (u, v) = (x as f32 / side as f32, y as f32 / side as f32);
            let mut c = [0.02 + 0.05 * v, 0.04 + 0.05 * v, 0.14 + 0.10 * v];
            for (k, tint) in [[0.15, 0.95, 0.60], [0.20, 0.60, 0.95], [0.55, 0.25, 0.90]].into_iter().enumerate() {
                let k = k as f32;
                let edge = 0.72 - 0.17 * k + 0.09 * (u * 6.0 + k * 2.1).sin() + 0.04 * (u * 15.0 + k).sin();
                let up = edge - v;
                let light = if up > 0.0 { (-up * 4.2).exp() } else { (up * 38.0).exp() };
                let light = light * (0.62 + 0.38 * (u * 42.0 + 3.0 * (u * 9.0 + k).sin()).sin().abs()) * 0.8;
                (0..3).for_each(|i| c[i] += tint[i] * light);
            }
            out.extend(c.map(|v| (v.min(1.0) * 255.0) as u8));
            out.push(255);
        }
    }
    Image::from_rgba(side as u32, side as u32, out).expect("the size fits")
}

pub struct Player {
    pub song: usize,
    pub at: f32,
    pub playing: bool,
    pub tab: usize,
    volume: f32,
    liked: [bool; SONGS.len()],
    bands: [f32; 7],
    preset: Option<usize>,
    seeking: bool,
    shuffle: bool,
    repeat: bool,
    covers: Vec<Image>,
    /// Goes on only while music plays, so that everything that dances stands still in a pause.
    beat: f32,
    /// How far the record has turned.
    turn: f32,
}

impl Default for Player {
    fn default() -> Self {
        Player {
            song: 0,
            at: 0.0,
            playing: true,
            tab: 0,
            volume: 0.6,
            liked: [true, false, true, false, false],
            bands: PRESETS[0].1,
            preset: Some(0),
            seeking: false,
            shuffle: false,
            repeat: false,
            covers: SONGS.iter().map(Song::cover).collect(),
            beat: 0.0,
            turn: 0.0,
        }
    }
}

impl Player {
    pub fn show(&mut self, ui: &mut Ui) {
        if ui.shortcut(Modifiers::NONE, Key::Space) {
            self.playing = !self.playing;
        }
        if ui.shortcut(Modifiers::COMMAND, Key::Right) {
            self.next(ui, 1);
        }
        if ui.shortcut(Modifiers::COMMAND, Key::Left) {
            self.next(ui, SONGS.len() - 1);
        }
        self.advance(ui);
        column().fill().gap(0.0).align(Align::Stretch).show(ui, |ui| {
            self.title_bar(ui);
            row().grow(1.0).min_height(0.0).padding(Edges::new(20.0, 6.0, 20.0, 14.0)).gap(20.0).align(Align::Stretch).show(ui, |ui| {
                self.now_playing(ui);
                self.stage(ui);
            });
            row().justify(Justify::Center).shrink(0.0).padding(Edges::new(20.0, 0.0, 20.0, 16.0)).show(ui, |ui| self.shelf(ui));
        });
    }

    fn advance(&mut self, ui: &mut Ui) {
        // The record speeds up and slows down instead of stopping dead.
        let speed = ui.animate_bool(Id::new("speed"), self.playing, Spring::new(0.9, 1.0)).max(0.0);
        self.turn = (self.turn + ui.dt() * speed * 1.5) % TAU;
        self.beat += ui.dt() * speed;
        if !self.playing {
            return;
        }
        ui.request_repaint_endless();
        // Not while the bar is held, or the song would run away from the finger.
        if !self.seeking {
            self.at += ui.dt();
        }
        if self.at >= SONGS[self.song].length {
            if self.repeat { self.at = 0.0 } else { self.next(ui, 1) }
        }
    }

    fn next(&mut self, ui: &mut Ui, by: usize) {
        let by = if self.shuffle { 1 + (ui.time() * 1000.0) as usize % (SONGS.len() - 1) } else { by };
        self.open(ui, (self.song + by) % SONGS.len());
    }

    fn open(&mut self, ui: &mut Ui, song: usize) {
        self.at = 0.0;
        if song != self.song {
            self.song = song;
            // The new wallpaper spreads out from the pointer, and the glass refracts it on the way.
            ui.set_background(SONGS[song].wallpaper());
        }
    }

    fn title_bar(&mut self, ui: &mut Ui) {
        TitleBar::new("听见")
            .icon(icons::MUSIC)
            .end(|ui| {
                let dark = ui.is_dark();
                let (icon, tip) = if dark { (icons::SUN, "切换到浅色") } else { (icons::MOON, "切换到深色") };
                if Button::icon_only(icon, "外观").plain().small().show(ui).tooltip(ui, tip).clicked() {
                    ui.set_scheme(if dark { Scheme::Light } else { Scheme::Dark });
                }
            })
            .show(ui);
    }

    fn now_playing(&mut self, ui: &mut Ui) {
        let song = &SONGS[self.song];
        Panel::new().width(360.0).shrink(0.0).padding(24.0).gap(14.0).appear(0.0).show(ui, |ui| {
            let (covers, turn) = (&self.covers, self.turn);
            let out = ui.animate_bool(Id::new("record"), self.playing, Spring::BOUNCY);
            TabView::new().distance(60.0).show_pages(ui, self.song, |ui, i| sleeve(ui, &covers[*i], out, turn));
            ui.spacer();
            row().gap(12.0).show(ui, |ui| {
                column().gap(2.0).grow(1.0).min_width(0.0).show(ui, |ui| {
                    ui.page_transition(self.song, |ui| {
                        Label::new(song.name).font(ui.theme().title1.clone()).ellipsis().show(ui);
                        ui.secondary(format!("{} · {}", song.artist, song.album));
                    });
                });
                let liked = &mut self.liked[self.song];
                let icon = if *liked { icons::HEART_FILLED } else { icons::HEART };
                if ToggleButton::icon_only(icon, "喜欢").tint(Color::hex(0xFF375F)).show(ui, liked).changed() && *liked {
                    ui.show_toast(Toast::success("已加入我喜欢的音乐").description(song.name));
                }
            });
            let time = |s: f32| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
            column().gap(2.0).align(Align::Stretch).show(ui, |ui| {
                self.seeking = Slider::new(0.0..=song.length).hidden_label("进度").hide_value().format(time).show(ui, &mut self.at).pressed;
                row().show(ui, |ui| {
                    ui.caption(time(self.at));
                    ui.spacer();
                    ui.caption(format!("-{}", time((song.length - self.at).max(0.0))));
                });
            });
            let mut go = None;
            row().gap(12.0).justify(Justify::Center).show(ui, |ui| {
                ToggleButton::icon_only(icons::SHUFFLE, "随机播放").show(ui, &mut self.shuffle);
                if Button::icon_only(icons::PREVIOUS, "上一首").large().show(ui).clicked() {
                    go = Some(SONGS.len() - 1);
                }
                let (icon, label) = if self.playing { (icons::PAUSE, "暂停") } else { (icons::PLAY, "播放") };
                if Button::icon_only(icon, label).prominent().large().size(64.0, 64.0).show(ui).clicked() {
                    self.playing = !self.playing;
                }
                if Button::icon_only(icons::NEXT, "下一首").large().show(ui).clicked() {
                    go = Some(1);
                }
                ToggleButton::icon_only(icons::REPEAT, "单曲循环").show(ui, &mut self.repeat);
            });
            let icon = if self.volume > 0.0 { icons::VOLUME } else { icons::VOLUME_OFF };
            ThickSlider::new(0.0..=1.0).label("音量").icon(icon).horizontal().thickness(40.0).width(Len::FULL).show(ui, &mut self.volume);
            if let Some(by) = go {
                self.next(ui, by);
            }
        });
    }

    /// Lyrics or equaliser, above the dancing spectrum.
    fn stage(&mut self, ui: &mut Ui) {
        Panel::new().grow(1.0).width(0.0).min_height(0.0).padding(Edges::new(28.0, 20.0, 28.0, 20.0)).gap(12.0).align(Align::Stretch).appear(0.08).show(ui, |ui| {
            row().justify(Justify::Center).show(ui, |ui| {
                Segmented::new(["歌词", "均衡器"]).fit().show(ui, &mut self.tab);
            });
            TabView::new().grow(1.0).min_height(0.0).show(ui, self.tab, |ui| {
                if self.tab == 0 { self.lyrics(ui) } else { self.equaliser(ui) }
            });
            self.spectrum(ui);
        });
    }

    fn lyrics(&mut self, ui: &mut Ui) {
        let song = &SONGS[self.song];
        let id = ui.make_id(("lyrics", self.song));
        let each = song.line();
        let now = ((self.at / each) as usize).min(song.lyrics.len() - 1);
        let height = ui.rect_of(id).map_or(400.0, |r| r.h);
        // The line that is sung stays a little above the middle.
        let target = now as f32 * LINE + LINE / 2.0 - height * 0.42;
        let y = ui.animate_from(id.with("y"), target + 120.0, target, Spring::new(0.75, 0.82));
        let theme = ui.theme();
        let mut jump = None;
        ui.add(Node::new(id, Style::column().fill().min_height(0.0).gap(0.0)).clip(0.0).clip_fade(Edges::xy(0.0, 70.0)).scroll(vec2(0.0, y)), |ui| {
            for (i, text) in song.lyrics.iter().enumerate() {
                let line = id.with(i);
                let r = ui.interact(line, Sense::TAP);
                if r.hovered() {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                if r.clicked() {
                    jump = Some(i as f32 * each + 0.01);
                }
                let far = (i as f32 - now as f32).abs();
                let on = ui.animate_bool(line.with("on"), i == now, Spring::new(0.5, 0.75));
                let seen = ui.animate(line.with("seen"), if r.hovered() { 1.0 } else { (1.0 - far * 0.16).max(0.25) }, Spring::SMOOTH);
                let sung = if i == now { (self.at / each - i as f32) * 1.15 } else if i < now { 1.0 } else { 0.0 };
                let spec = TextSpec::new(*text, TextStyle { size: 32.0, weight: 700, ..theme.title1.clone() });
                let (ink, dim) = (theme.text, theme.text.with_alpha(0.45));
                ui.describe(line, Semantics::new(Role::Button, *text));
                ui.leaf(Node::new(line, Style::row().width(Len::FULL).height(LINE).shrink(0.0)).origin(0.0, 0.5).scale(0.80 + 0.20 * on).opacity(seen).paint(move |p, r| {
                    let layout = p.layout_text(&spec, None);
                    let at = vec2(r.x + 4.0, r.center().y - layout.size.y / 2.0);
                    p.text(&layout, at, dim);
                    // The part that was sung already is brighter. It fades out with the line.
                    let w = layout.size.x * sung.clamp(0.0, 1.0);
                    if w > 0.0 {
                        p.with_opacity(on.clamp(0.0, 1.0), |p| p.with_clip(rect(at.x, r.y, w, r.h), 0.0, |p| p.text(&layout, at, ink)));
                    }
                }));
            }
        });
        if let Some(at) = jump {
            self.at = at;
            self.playing = true;
        }
    }

    fn equaliser(&mut self, ui: &mut Ui) {
        column().fill().gap(18.0).justify(Justify::Center).align(Align::Stretch).show(ui, |ui| {
            Panel::card().padding(Edges::new(20.0, 20.0, 20.0, 14.0)).show(ui, |ui| {
                row().justify(Justify::SpaceBetween).align(Align::Start).show(ui, |ui| {
                    for (name, v) in BANDS.into_iter().zip(&mut self.bands) {
                        let r = Slider::new(-8.0..=8.0).label(name).vertical().height(210.0).fill_from(0.0).default_value(0.0).format(|v| format!("{v:+.1} dB")).show(ui, v);
                        if r.changed() {
                            self.preset = None;
                        }
                    }
                });
            });
            row().gap(10.0).justify(Justify::Center).show(ui, |ui| {
                for (i, (name, _)) in PRESETS.iter().enumerate() {
                    if Chip::new(*name).selected(self.preset == Some(i)).show(ui).clicked() {
                        self.preset = Some(i);
                    }
                }
            });
            // The sliders travel to a chosen setting.
            if let Some(i) = self.preset {
                for (k, v) in self.bands.iter_mut().enumerate() {
                    let id = Id::new(("band", k));
                    *v = ui.animate_from(id, *v, PRESETS[i].1[k], Spring::BOUNCY).clamp(-8.0, 8.0);
                }
            } else {
                for (k, v) in self.bands.iter().enumerate() {
                    ui.set_animation(Id::new(("band", k)), *v);
                }
            }
        });
    }

    fn spectrum(&self, ui: &mut Ui) {
        let id = ui.make_id("spectrum");
        let loud = ui.animate_bool(id.with("on"), self.playing, Spring::SMOOTH).clamp(0.0, 1.0) * (0.35 + 0.65 * self.volume);
        let accent = ui.animate_color(id.with("accent"), ui.theme().accent, Spring::SMOOTH);
        let top = if ui.theme().is_dark() { accent.lerp(Color::WHITE, 0.45) } else { accent.lerp(Color::BLACK, 0.25) };
        let (t, bands, seed) = (self.beat, self.bands, self.song as f32 * 1.7);
        ui.leaf(Node::new(id, Style::row().width(Len::FULL).height(84.0).shrink(0.0)).paint(move |p, r| {
            let n = (r.w / 11.0) as usize;
            let step = r.w / n as f32;
            for i in 0..n {
                let x = i as f32 / (n - 1) as f32;
                // Between two sliders of the equaliser.
                let at = x * 6.0;
                let k = (at as usize).min(5);
                let gain = bands[k] + (bands[k + 1] - bands[k]) * (at - k as f32);
                let kick = (1.0 - (t * 1.9 + seed).fract()).powi(3) * (1.0 - x).powi(2);
                let wave = ((t * 3.1 + x * 17.0 + seed).sin() * (t * 2.3 - x * 29.0).cos()).abs() * (1.0 - 0.45 * x);
                let shimmer = ((t * 7.7 + i as f32 * 2.4).sin() * 0.5 + 0.5) * 0.22;
                let h = 4.0 + (r.h - 4.0) * ((0.6 * kick + 0.55 * wave + shimmer) * loud * 1.35 * 1.13_f32.powf(gain)).clamp(0.0, 1.0);
                let bar = rect(r.x + i as f32 * step + step * 0.2, r.bottom() - h, step * 0.6, h);
                p.rect(bar, step * 0.3, Fill::vertical(top, accent.with_alpha(0.7)));
            }
        }));
    }

    /// All records. They grow below the pointer.
    fn shelf(&mut self, ui: &mut Ui) {
        let mut chosen = None;
        Dock::new().tile_size(60.0).show(ui, |d| {
            for (i, song) in SONGS.iter().enumerate() {
                if d.add(DockItem::picture(self.covers[i].clone(), song.name).running(i == self.song)).clicked() {
                    chosen = Some(i);
                }
            }
        });
        if let Some(i) = chosen {
            self.playing = true;
            self.open(ui, i);
        }
    }
}

/// A cover with the record that slides out of it and turns.
fn sleeve(ui: &mut Ui, cover: &Image, out: f32, turn: f32) {
    let id = ui.make_id("sleeve");
    let (cover, shine) = (cover.clone(), ui.theme().accent);
    ui.leaf(Node::new(id, Style::row().width(Len::FULL).height(236.0).shrink(0.0)).paint(move |p, r| {
        let side = 224.0;
        let left = r.x + (r.w - side) / 2.0 - 36.0 * out;
        let sleeve = rect(left, r.y + 4.0, side, side);
        let radius = side * 0.47;
        let c = vec2(sleeve.center().x + 78.0 * out, sleeve.center().y);
        let disc = Rect::from_center_size(c, Vec2::splat(radius * 2.0));
        p.shadow(disc, Radii::PILL, Shadow::new(Color::black(0.45), 18.0, 8.0));
        p.circle(c, radius, Color::hex(0x101014));
        for i in 0..9 {
            p.stroke(Rect::from_center_size(c, Vec2::splat(radius * (1.92 - 0.12 * i as f32))), Radii::PILL, 1.0, Color::white(0.07));
        }
        // Light on the grooves shows that it turns.
        for i in 0..2 {
            for (w, a) in [(0.55, 0.05), (0.30, 0.07), (0.12, 0.09)] {
                p.arc(c, radius * 0.68, radius * 0.5, turn + i as f32 * TAU / 2.0 - w / 2.0, w, Color::white(a));
            }
        }
        p.circle(c, radius * 0.32, shine);
        p.arc(c, radius * 0.24, 3.0, turn, 1.6, Color::white(0.6));
        p.circle(c, 5.0, Color::hex(0x101014));
        p.shadow(sleeve, 22.0, Shadow::new(Color::black(0.40), 26.0, 12.0));
        p.image(&cover, sleeve, 22.0, Fit::Cover);
        p.stroke(sleeve, 22.0, 1.0, Color::white(0.28));
    }));
}

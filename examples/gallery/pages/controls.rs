//! Switches, choices, sliders and other controls.
use synex_ui::prelude::*;

#[derive(Default)]
pub struct ControlsPage {
    data: Option<Data>,
}

/// Everything the controls on the page edit.
struct Data {
    wifi: bool,
    bluetooth: bool,
    airplane: bool,
    focus: bool,
    photos: [bool; 3],
    sync: Option<bool>,
    quality: usize,
    view: usize,
    layout: usize,
    period: usize,
    speed: usize,
    format: [bool; 5],
    favourite: bool,
    muted: bool,
    pinned: bool,
    volume: f32,
    size: f32,
    balance: f32,
    price: (f32, f32),
    bands: [f32; 5],
    bright: f32,
    sound: f32,
    warmth: f32,
    guests: i32,
    delay: i32,
    stars: f32,
    gain: f32,
    mix: f32,
    tone: f32,
}

impl Default for Data {
    fn default() -> Self {
        Data {
            wifi: true,
            bluetooth: false,
            airplane: false,
            focus: true,
            photos: [true, true, false],
            sync: None,
            quality: 1,
            view: 1,
            layout: 0,
            period: 1,
            speed: 1,
            format: [true, true, false, false, false],
            favourite: true,
            muted: false,
            pinned: false,
            volume: 0.62,
            size: 16.0,
            balance: 18.0,
            price: (120.0, 380.0),
            bands: [4.0, 2.0, -1.0, 3.0, 5.0],
            bright: 0.72,
            sound: 0.45,
            warmth: 0.3,
            guests: 9,
            delay: 250,
            stars: 4.0,
            gain: 3.0,
            mix: 64.0,
            tone: 0.4,
        }
    }
}

impl ControlsPage {
    pub fn show(&mut self, ui: &mut Ui) {
        let d = self.data.get_or_insert_with(Data::default);
        section(ui, "开关与选择", "按住滑块试试：它会鼓起来，变成一滴透明的玻璃。", |ui| choices(ui, d));
        section(ui, "分段与切换按钮", "高亮是一滴会流动的玻璃，也可以直接拖着走。", |ui| segments(ui, d));
        section(ui, "滑块", "细滑块拖动时显示数值，双击音量、字号、平衡和均衡器恢复默认，拉过头会回弹。", |ui| sliders(ui, d));
        section(ui, "数值与评分", "按住加减号会越来越快，旋钮支持拖动、滚轮和方向键。", |ui| numbers(ui, d));
    }
}

fn section(ui: &mut Ui, title: &str, hint: &str, f: impl FnOnce(&mut Ui)) {
    Panel::new().show(ui, |ui| {
        column().gap(4.0).show(ui, |ui| {
            ui.heading(title);
            ui.secondary(hint);
        });
        f(ui);
    });
}

/// Two columns, or one when it gets narrow.
fn columns(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    let n = if ui.window_size().x < 640.0 { 1 } else { 2 };
    grid(n).gap(16.0).show(ui, f);
}

fn choices(ui: &mut Ui, d: &mut Data) {
    columns(ui, |ui| {
        Panel::card().gap(6.0).show(ui, |ui| {
            Switch::new("无线局域网").description(if d.wifi { "已连接到 Studio-5G" } else { "未连接" }).show(ui, &mut d.wifi);
            ui.separator();
            ui.switch("蓝牙", &mut d.bluetooth);
            ui.separator();
            let green = ui.theme().success;
            Switch::new("专注模式").description("只允许重要联系人打扰").tint(green).show(ui, &mut d.focus);
            ui.separator();
            Switch::new("飞行模式").enabled(false).show(ui, &mut d.airplane);
        });
        Panel::card().gap(2.0).show(ui, |ui| {
            let n = d.photos.iter().filter(|p| **p).count();
            let mut all = n == d.photos.len();
            if Checkbox::new("备份全部相册").mixed(n > 0 && !all).show(ui, &mut all).changed() {
                d.photos.fill(all);
            }
            column().gap(2.0).padding((30.0, 0.0, 0.0, 0.0)).show(ui, |ui| {
                for (name, on) in ["冰岛之旅", "家人", "截屏"].into_iter().zip(&mut d.photos) {
                    ui.checkbox(name, on);
                }
            });
            ui.separator();
            Checkbox::new("使用移动网络同步").description("可能产生流量费用").show_mixed(ui, &mut d.sync);
        });
        Panel::card().gap(8.0).show(ui, |ui| {
            ui.caption("导出画质");
            RadioGroup::new(["标准", "高清", "无损"])
                .label("导出画质")
                .descriptions(["文件最小，适合分享", "推荐", "保留所有细节"])
                .show(ui, &mut d.quality);
        });
        Panel::card().gap(8.0).show(ui, |ui| {
            ui.caption("外观");
            let mut scheme = ui.scheme();
            for (name, this) in [("跟随壁纸", Scheme::Auto), ("浅色", Scheme::Light), ("深色", Scheme::Dark)] {
                ui.radio(name, &mut scheme, this);
            }
            ui.set_scheme(scheme);
        });
    });
}

fn segments(ui: &mut Ui, d: &mut Data) {
    Segmented::new(["日", "周", "月", "年"]).label("时间范围").show(ui, &mut d.view);
    row().gap(16.0).wrap().show(ui, |ui| {
        Segmented::new(["列表", "网格", "分栏"])
            .icons([icons::LIST, icons::GRID, icons::COLUMNS])
            .label("布局")
            .show(ui, &mut d.layout);
        Segmented::new(["列表", "日程", "图表"])
            .icons([icons::MENU, icons::CALENDAR, icons::CHART_BAR])
            .label("视图")
            .hide_labels()
            .tinted()
            .show(ui, &mut d.period);
        Segmented::new(["慢", "正常", "快一点点"]).label("速度").fit().small().show(ui, &mut d.speed);
    });
    row().gap(16.0).wrap().show(ui, |ui| {
        ToggleGroup::new().label("文字格式").show(ui, |bar| {
            let [bold, italic, underline, list, link] = &mut d.format;
            bar.toggle(icons::BOLD, "粗体", bold);
            bar.toggle(icons::ITALIC, "斜体", italic);
            bar.toggle(icons::UNDERLINE, "下划线", underline);
            bar.separator();
            bar.toggle(icons::LIST, "项目符号", list);
            bar.toggle(icons::LINK, "链接", link);
        });
        ToggleButton::new("收藏").icon(if d.favourite { icons::HEART_FILLED } else { icons::HEART }).show(ui, &mut d.favourite);
        ToggleButton::new("静音").icon(if d.muted { icons::VOLUME_OFF } else { icons::VOLUME }).show(ui, &mut d.muted);
        ToggleButton::icon_only(icons::BOOKMARK, "置顶").show(ui, &mut d.pinned);
    });
}

fn sliders(ui: &mut Ui, d: &mut Data) {
    let percent = |v: f32| format!("{:.0}%", v * 100.0);
    columns(ui, |ui| {
        Panel::card().gap(14.0).show(ui, |ui| {
            Slider::new(0.0..=1.0)
                .label("音量")
                .icons(icons::VOLUME_OFF, icons::VOLUME)
                .format(percent)
                .default_value(0.5)
                .show(ui, &mut d.volume);
            Slider::new(10.0..=24.0).label("字号").default_value(16.0).step(2.0).ticks().format(|v| format!("{v:.0} px")).show(ui, &mut d.size);
            Slider::new(-50.0..=50.0).label("左右平衡").fill_from(0.0).default_value(0.0).show(ui, &mut d.balance);
            RangeSlider::new(0.0..=500.0).label("价格区间").step(5.0).format(|v| format!("¥{v:.0}")).show(ui, &mut d.price);
        });
        Panel::card().show(ui, |ui| {
            row().gap(16.0).justify(Justify::SpaceBetween).align(Align::Start).wrap().show(ui, |ui| {
                ThickSlider::new(0.0..=1.0).label("亮度").icon(icons::SUN).format(percent).show(ui, &mut d.bright);
                let icon = if d.sound > 0.0 { icons::VOLUME } else { icons::VOLUME_OFF };
                ThickSlider::new(0.0..=1.0).label("媒体音量").icon(icon).format(percent).show(ui, &mut d.sound);
                row().gap(2.0).align(Align::Start).show(ui, |ui| {
                    for (name, v) in ["60", "250", "1k", "4k", "16k"].into_iter().zip(&mut d.bands) {
                        Slider::new(-6.0..=6.0)
                            .label(name)
                            .vertical()
                            .height(168.0)
                            .fill_from(0.0)
                            .default_value(0.0)
                            .format(|v| format!("{v:+.1} dB"))
                            .show(ui, v);
                    }
                });
            });
            let warm = Color::hex(0xFFB340);
            ThickSlider::new(0.0..=1.0).label("色温").icon(icons::MOON).horizontal().tint(warm).show(ui, &mut d.warmth);
        });
    });
}

fn numbers(ui: &mut Ui, d: &mut Data) {
    columns(ui, |ui| {
        Panel::card().show(ui, |ui| {
            Stepper::new(1..=20).label("入住人数").description("最多 20 位").show(ui, &mut d.guests);
            ui.separator();
            Stepper::new(0..=5000).label("延迟").step(50).format(|v| format!("{v} ms")).show(ui, &mut d.delay);
            ui.separator();
            row().justify(Justify::SpaceBetween).show(ui, |ui| {
                ui.label("你的评分");
                ui.rating("评分", &mut d.stars);
            });
            row().justify(Justify::SpaceBetween).show(ui, |ui| {
                ui.secondary("2,184 人平均");
                Rating::new(5).label("平均分").star_size(16.0).read_only().show(ui, &mut 4.3);
            });
        });
        Panel::card().justify(Justify::Center).show(ui, |ui| {
            row().justify(Justify::SpaceEvenly).wrap().show(ui, |ui| {
                Knob::new(-12.0..=12.0)
                    .label("增益 dB")
                    .fill_from(0.0)
                    .default_value(0.0)
                    .step(0.5)
                    .format(|v| format!("{v:+.1}"))
                    .show(ui, &mut d.gain);
                Knob::new(0.0..=100.0).label("混响 %").step(1.0).default_value(50.0).diameter(96.0).show(ui, &mut d.mix);
                ui.knob("音色", &mut d.tone, 0.0..=1.0);
            });
        });
    });
}

use synex_ui::prelude::*;

/// What a surface can be made of. The last three do not look at what is behind them.
pub const MATERIALS: [(&str, &str, Material); 9] = [
    ("液态玻璃", "边缘弯曲背后的画面", Material::LIQUID),
    ("毛玻璃", "均匀柔和，不弯曲", Material::FROSTED),
    ("纯净玻璃", "几乎透明", Material::CLEAR),
    ("黑玻璃", "深色，浅色字", Material::BLACK),
    ("白玻璃", "浅色，深色字", Material::WHITE),
    ("蓝玻璃", "任意颜色都可以", Material::tinted(Color::hex(0x0A6CFF))),
    ("干净薄片", "柔光和细亮边，最省资源", Material::CLEAN),
    ("纯色", "不看背后", Material::solid(Color::hex(0x1B1E26))),
    ("渐变", "从一种颜色到另一种", Material::gradient(Color::hex(0x1E3A8A), Color::hex(0x7C3AED), 0.9)),
];

pub fn wallpaper() -> Background {
    Background::file(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/wallpapers/dusk-lake.jpg")).focus(0.75, 0.0).zoom(1.25).parallax(12.0)
}

pub struct Demo {
    pub material: usize,
    /// Above other programs instead of inside this window.
    pub desktop: bool,
    pub panel: bool,
    pub button: bool,
    pub talking: bool,
    /// Until when the words that were spoken are worked on.
    busy: f64,
    name: String,
    volume: f32,
    size: f32,
    night: bool,
    tab: usize,
}

impl Default for Demo {
    fn default() -> Self {
        Demo { material: 0, desktop: false, panel: true, button: true, talking: false, busy: 0.0, name: String::new(), volume: 0.6, size: 24.0, night: true, tab: 0 }
    }
}

impl Demo {
    pub fn show(&mut self, ui: &mut Ui) {
        self.talk(ui);
        column().fill().gap(0.0).align(Align::Stretch).show(ui, |ui| {
            TitleBar::new("材质与悬浮").icon(icons::SPARKLES).pin_button().show(ui);
            row().grow(1.0).min_height(0.0).padding(Edges::new(20.0, 6.0, 20.0, 20.0)).gap(18.0).align(Align::Start).show(ui, |ui| {
                Panel::new().width(300.0).shrink(0.0).appear(0.0).show(ui, |ui| self.materials(ui));
                Panel::new().grow(1.0).width(0.0).appear(0.06).show(ui, |ui| self.widgets(ui));
                Panel::new().width(300.0).shrink(0.0).appear(0.12).show(ui, |ui| self.floating(ui));
            });
        });
        self.float(ui);
    }

    /// Hold the space bar to speak. `shortcut` leaves it to a text field while somebody types.
    fn talk(&mut self, ui: &mut Ui) {
        let pressed = ui.shortcut(Modifiers::NONE, Key::Space);
        let (now, before) = (ui.time(), self.talking);
        self.talking = (before || pressed) && ui.is_key_down(Key::Space);
        if before && !self.talking {
            self.busy = now + 1.4;
        }
        let busy = now < self.busy;
        // There is no microphone in this demo, so somebody makes it up.
        let level = if self.talking { (0.55 + 0.45 * (now * 5.3).sin() * (now * 2.1).cos()) as f32 } else { 0.0 };
        if self.talking || busy {
            ui.request_repaint();
        } else if std::mem::take(&mut self.busy) > 0.0 {
            ui.show_capsule(Capsule::text("已输入到光标处").icon(icons::CHECK).material(Material::CLEAN).on_desktop(self.desktop));
        }
        let wave = Waveform::new(level).thinking(busy).label("正在听");
        Capsule::new().wave(wave).material(Material::CLEAN).on_desktop(self.desktop).show(ui, self.talking || busy);
    }

    fn materials(&mut self, ui: &mut Ui) {
        ui.heading("材质");
        for (i, (name, about, m)) in MATERIALS.iter().enumerate() {
            let on = self.material == i;
            let b = Button::new(*name).material(*m).width(Len::FULL);
            if if on { b.icon(icons::CHECK) } else { b }.show(ui).tooltip(ui, *about).clicked() {
                self.material = i;
                ui.set_material(*m);
            }
        }
        ui.secondary("整个程序一起换，也可以只换一块或一个组件。");
    }

    fn widgets(&mut self, ui: &mut Ui) {
        ui.heading("组件");
        Segmented::new(["概览", "声音", "外观"]).label("页面").width(Len::FULL).show(ui, &mut self.tab);
        TextField::new().label("名字").placeholder("在这里打字").show(ui, &mut self.name);
        Slider::new(0.0..=1.0).label("音量").format(|v| format!("{:.0} %", v * 100.0)).show(ui, &mut self.volume);
        ui.card(|ui| {
            Switch::new("夜间模式").show(ui, &mut self.night);
            ProgressBar::new(self.volume).show(ui);
        });
        ui.row(|ui| {
            if ui.primary_button("复制").clicked() {
                ui.show_capsule(Capsule::text("已复制").icon(icons::CHECK).on_desktop(self.desktop));
            }
            if ui.button("通知").clicked() {
                ui.toast("已保存");
            }
            // This one stays as it is, whatever the others are made of.
            Button::new("总是渐变").material(MATERIALS[8].2).show(ui);
        });
    }

    fn floating(&mut self, ui: &mut Ui) {
        ui.heading("悬浮");
        let can = ui.has_desktop();
        Switch::new("浮到桌面上").description("盖在其他程序上面").enabled(can).show(ui, &mut self.desktop);
        Switch::new("工具面板").show(ui, &mut self.panel);
        Switch::new("悬浮按钮").show(ui, &mut self.button);
        let mut top = ui.is_always_on_top();
        if Switch::new("窗口总在最前").show(ui, &mut top).changed() {
            ui.set_always_on_top(top);
        }
        ui.separator();
        ui.row(|ui| {
            Kbd::new("空格").show(ui);
            Label::new("按住说话，松开就输入").grow(1.0).show(ui);
        });
        // Without the button on the desktop nobody could bring it back.
        let back = self.desktop && self.button;
        if Button::new("隐藏窗口").enabled(back).show(ui).tooltip(ui, "点桌面上的悬浮按钮回来").clicked() {
            ui.hide_window();
        }
        ui.secondary("隐藏 8 秒后显存还给系统，回来时完全一样。");
    }

    fn float(&mut self, ui: &mut Ui) {
        FloatingPanel::new("画笔").id(Id::new("brush")).icon(icons::PALETTE).place(FloatPlace::BottomRight).collapsible(FloatCollapse::Bubble).on_desktop(self.desktop).show(
            ui,
            &mut self.panel,
            |ui| {
                Slider::new(1.0..=80.0).label("大小").show(ui, &mut self.size);
                Switch::new("夜间模式").show(ui, &mut self.night);
            },
        );
        let b = FloatingButton::new(icons::SPARKLES, "更多")
            .id(Id::new("more"))
            .place(FloatPlace::BottomLeft)
            // In the window beside the list of materials, on the desktop in the corner.
            .margin(Edges::new(if self.desktop { 20.0 } else { 340.0 }, 20.0, 20.0, 20.0))
            .draggable(true)
            .visible(self.button)
            .action(icons::HOME, "显示窗口")
            .action(icons::COPY, "复制")
            .on_desktop(self.desktop)
            .show(ui);
        match b.picked {
            Some(0) => ui.show_window(),
            Some(1) => ui.show_capsule(Capsule::text("已复制").icon(icons::CHECK).on_desktop(self.desktop)),
            _ => {}
        }
    }
}

//! Wallpapers, colours, dates and files.
use std::path::PathBuf;
use synex_ui::prelude::*;

fn wallpaper(name: &str) -> PathBuf {
    format!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/wallpapers/{}.jpg"), name).into()
}

#[derive(Default)]
pub struct PickersPage {
    started: bool,
    wall: Background,
    included: Vec<PathBuf>,
    brush: Color,
    ink: Color,
    glow: Color,
    day: Option<Date>,
    trip: Option<DateRange>,
    deadline: Option<Date>,
    time: TimeOfDay,
    files: Vec<PathBuf>,
    saved: Option<PathBuf>,
}

impl PickersPage {
    /// `own`: the pictures the user added, here or in the sheet with the wallpapers.
    pub fn show(&mut self, ui: &mut Ui, own: &mut Vec<PathBuf>) {
        if !self.started {
            self.started = true;
            ui.set_locale(Locale::CHINESE);
            self.included = ["dusk-lake", "dunes", "petals", "night-city"].iter().map(|n| wallpaper(n)).collect();
            self.brush = Color::hex(0x2F6BFF).with_alpha(0.85);
            self.ink = Color::WHITE;
            self.glow = Color::hex(0x39D9FF);
            let today = Date::today();
            self.day = Some(today.add_days(2));
            self.trip = Some(DateRange::new(today.add_days(-4), today.add_days(6)));
            self.time = TimeOfDay::new(9, 30);
        }
        // Something else may have changed the wallpaper meanwhile.
        self.wall = ui.background().clone();
        WallpaperPicker::new().default_look(Background::default().parallax(12.0)).files(&self.included).recent(own).show(ui, &mut self.wall);
        self.colors(ui);
        self.dates(ui);
        self.files(ui);
    }

    fn colors(&mut self, ui: &mut Ui) {
        Panel::new().show(ui, |ui| {
            ui.heading("颜色");
            row().gap(32.0).wrap().align(Align::Start).show(ui, |ui| {
                ColorPicker::new().alpha(true).show(ui, &mut self.brush);
                column().width(300.0).grow(1.0).gap(14.0).show(ui, |ui| {
                    ui.subheading("便签配色");
                    ui.secondary("左边改的是底色。点开色块可以单独调整文字和光晕，便签会立刻跟着变。");
                    self.note(ui);
                    for (name, color) in [("文字", &mut self.ink), ("光晕", &mut self.glow)] {
                        row().show(ui, |ui| {
                            ui.label(name);
                            ui.spacer();
                            ui.color_well(name, color);
                        });
                    }
                    row().show(ui, |ui| {
                        ui.label("底色");
                        ui.spacer();
                        ColorWell::new("底色").alpha(true).size(56.0, 32.0).show(ui, &mut self.brush);
                    });
                });
            });
        });
    }

    /// What the colours are for.
    fn note(&self, ui: &mut Ui) {
        let (fill, ink, glow) = (self.brush, self.ink, self.glow);
        let id = ui.make_id("note");
        let node = Node::new(id, Style::column().padding((20.0, 18.0)).gap(4.0)).paint(move |p, r| {
            p.shadow(r, 18.0, Shadow::new(glow.with_alpha(0.55), 26.0, 0.0));
            p.rect(r, 18.0, fill);
            p.stroke(r, 18.0, 1.0, Color::white(0.25));
        });
        ui.add(node, |ui| {
            Label::new("周五前把样张寄出").text_size(17.0).weight(650).color(ink).show(ui);
            Label::new("别忘了附上两张色卡").text_size(13.0).color(ink.fade(0.75)).show(ui);
        });
    }

    fn dates(&mut self, ui: &mut Ui) {
        Panel::new().show(ui, |ui| {
            ui.heading("日期与时间");
            row().gap(32.0).wrap().align(Align::Start).show(ui, |ui| {
                ui.calendar(&mut self.day);
                Calendar::new()
                    .week_numbers(true)
                    .width(326.0)
                    .disabled(|d| d.weekday() == Weekday::Sunday)
                    .show_range(ui, &mut self.trip);
            });
            ui.separator();
            row().gap(32.0).wrap().align(Align::Start).show(ui, |ui| {
                column().width(294.0).show(ui, |ui| {
                    ui.subheading("提醒时间");
                    ui.caption("拖动、滚动或按方向键，数字会在镜片下停稳。");
                    ui.time_picker(&mut self.time);
                });
                column().width(326.0).show(ui, |ui| {
                    ui.subheading("截止日期");
                    ui.caption("点开后可以选某一天，也可以清除。");
                    ui.date_picker("截止日期", &mut self.deadline);
                    DatePicker::new("出行").width(290.0).show_range(ui, &mut self.trip);
                });
            });
        });
    }

    fn files(&mut self, ui: &mut Ui) {
        Panel::new().show(ui, |ui| {
            ui.heading("文件");
            let drop = DropZone::new().title("把附件拖到这里").hint("或者点击选择，可以一次选多个").show(ui);
            if !drop.files.is_empty() {
                self.saved = None;
            }
            self.files.extend(drop.files);
            let save = ui.make_id("save");
            row().show(ui, |ui| {
                match (&self.saved, self.files.last()) {
                    (Some(f), _) => ui.secondary(format!("已另存为 {}", f.display())),
                    (_, Some(f)) => ui.secondary(format!("已添加 {} 个，最后一个是 {}", self.files.len(), f.display())),
                    _ => ui.secondary("还没有附件"),
                }
                ui.spacer();
                if Button::new("另存为…").icon(icons::SAVE).show(ui).clicked() {
                    ui.open_file_dialog(save, FileDialog::save().title("另存为").file_name("便签.txt").filter("文本", &["txt"]));
                }
            });
            if let Some(chosen) = ui.file_dialog_result(save) {
                self.saved = chosen.into_iter().next();
            }
        });
    }
}

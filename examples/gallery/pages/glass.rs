//! The material itself: drops you can push together, and every property of the glass.
use synex_ui::prelude::*;

pub struct GlassPage {
    drops: [Vec2; 4],
    held: Option<usize>,
    /// Which kind is chosen; none after a slider was moved.
    preset: usize,
    glass: Glass,
    merge: f32,
}

impl Default for GlassPage {
    fn default() -> Self {
        GlassPage {
            drops: [vec2(0.20, 0.40), vec2(0.36, 0.62), vec2(0.62, 0.46), vec2(0.84, 0.56)],
            held: None,
            preset: 0,
            glass: Glass::CLEAR,
            merge: 44.0,
        }
    }
}

const SIZES: [Vec2; 4] = [vec2(132.0, 132.0), vec2(84.0, 84.0), vec2(190.0, 96.0), vec2(64.0, 64.0)];

impl GlassPage {
    pub fn show(&mut self, ui: &mut Ui) {
        self.playground(ui);
        Container::new(Style::grid_fit(300.0).gap(18.0).align(Align::Start)).show(ui, |ui| {
            self.material(ui);
            layers(ui);
        });
    }

    fn playground(&mut self, ui: &mut Ui) {
        let id = ui.make_id("playground");
        let resp = ui.interact(id, Sense::DRAG);
        let r = resp.rect;
        // In a narrow window everything gets smaller, or the drops would bury the words.
        let k = if r.w > 0.0 { (r.w / 620.0).clamp(0.5, 1.0) } else { 1.0 };
        // Which drop is under the pointer, topmost first.
        let hit = resp.pointer.and_then(|p| {
            (0..4).rev().find(|i| ((p - r.min() - self.drops[*i] * r.size()) / (SIZES[*i] * k * 0.5)).length() < 1.1)
        });
        if resp.press_started {
            self.held = hit;
        }
        if !resp.pressed {
            self.held = None;
        }
        if let (Some(i), true) = (self.held, r.w > 0.0) {
            let to = self.drops[i] + resp.drag_delta / r.size();
            self.drops[i] = to.max(Vec2::splat(0.04)).min(Vec2::splat(0.96));
            ui.set_cursor(CursorIcon::Grabbing);
        } else if hit.is_some() {
            ui.set_cursor(CursorIcon::Grab);
        }

        let at: Vec<Blob> = (0..4)
            .map(|i| {
                let d = id.with(("drop", i));
                let to = self.drops[i] * r.size();
                let spring = Spring::new(0.34, 0.62);
                let c = vec2(ui.animate(d.with("x"), to.x, spring), ui.animate(d.with("y"), to.y, spring));
                // Stretch along the direction of travel, as a drop would.
                let v = vec2(ui.velocity(d.with("x")), ui.velocity(d.with("y"))) / 9000.0;
                let grow = ui.animate_bool(d.with("held"), self.held == Some(i), Spring::BOUNCY) * 0.10 + 1.0;
                let s = SIZES[i] * k * grow * vec2(1.0 + v.x.abs().min(0.22) - v.y.abs().min(0.12), 1.0 + v.y.abs().min(0.22) - v.x.abs().min(0.12));
                Blob::new(Rect::from_min_size(c - s * 0.5, s), Radii::PILL)
            })
            .collect();
        let text = ui.on_wallpaper(Rect::from_center_size(r.center(), vec2(320.0, 120.0) * k), |ui| ui.theme().text);
        let (glass, merge) = (self.glass, self.merge);
        let font = TextStyle { size: 76.0 * k, weight: 700, ..ui.theme().large_title.clone() };
        let note = ui.theme().body_strong.clone();
        let touch = resp.pointer.filter(|_| resp.hovered).map(|p| (p, if resp.pressed { 1.0 } else { 0.35 }));
        ui.leaf(Node::new(id, Style::column().width(Len::FULL).height(110.0 + 220.0 * k)).paint(move |p, r| {
            p.text_centered(&TextSpec::new("液态玻璃", font), r.translate(vec2(0.0, -16.0)), text);
            let below = rect(r.x, r.center().y + 44.0 * k, r.w, 30.0);
            p.text_centered(&TextSpec::new("拖动水滴，把它们推到一起", note), below, text.fade(0.8));
            p.raised(|p| {
                let blobs: Vec<Blob> = at.into_iter().map(|b| Blob { rect: b.rect.translate(r.min()), ..b }).collect();
                p.glass_group(&blobs, merge, &glass, GlassState { amount: 1.0, touch });
            });
        }));
    }

    fn material(&mut self, ui: &mut Ui) {
        Panel::new().show(ui, |ui| {
            ui.subheading("材质");
            let t = ui.theme();
            let presets = [Glass::CLEAR, t.glass_panel, t.glass_overlay];
            Segmented::new(["清透", "面板", "浮层"]).label("材质").show(ui, &mut self.preset);
            if let Some(p) = presets.get(self.preset) {
                self.glass = *p;
            }
            let g = &mut self.glass;
            for (label, value, max) in [
                ("模糊", &mut g.blur, 40.0),
                ("折射", &mut g.refraction, 120.0),
                ("边缘宽度", &mut g.bezel, 60.0),
                ("色散", &mut g.dispersion, 1.0),
                ("饱和度", &mut g.saturation, 2.0),
                ("边缘高光", &mut g.rim, 2.0),
            ] {
                if Slider::new(0.0..=max).label(label).show(ui, value).changed() {
                    self.preset = usize::MAX;
                }
            }
            Slider::new(0.0..=120.0).label("融合距离").show(ui, &mut self.merge);
        });
    }
}

/// The three levels of glass, one on top of the other.
fn layers(ui: &mut Ui) {
    Panel::new().show(ui, |ui| {
        ui.subheading("层次");
        ui.secondary("壁纸在最下面。每一层玻璃都会折射它下面的一切，包括下面的玻璃，所以层次一眼就能分清。");
        ui.card(|ui| {
            ui.label("卡片：第二层");
            ui.caption("放在面板上，比面板更亮、更薄。");
            ui.row(|ui| {
                ui.primary_button("控件：第三层");
                ui.button("取消");
            });
        });
        Well::new().show(ui, |ui| ui.caption("凹槽：没有玻璃，只用来安静地分组。"));
        Panel::card().hover_lift().show(ui, |ui| {
            ui.label("把指针移过来");
            ui.caption("玻璃会亮起、抬高，光点跟着指针走。");
        });
    });
}

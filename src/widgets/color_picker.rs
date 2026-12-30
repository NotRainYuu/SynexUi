//! Choosing colours: the full [`ColorPicker`], and the small [`ColorWell`] that opens it.

use super::list::row_scale;
use super::{Button, Popover, PressMotion, focus_ring, styled};
use crate::anim::Spring;
use crate::color::{Color, Fill};
use crate::geom::{Radii, Rect, Vec2, lerp, rect, vec2};
use crate::icons;
use crate::id::Id;
use crate::input::{CursorIcon, Key, Modifiers};
use crate::paint::{GlassState, Painter, Shadow};
use crate::style::{Len, Style, Styled};
use crate::text::TextSpec;
use crate::theme::Glass;
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui};
use std::rc::Rc;
use std::sync::Arc;

/// Words the colour picker uses. Part of [`Locale`](super::Locale).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColorText {
    pub shade: &'static str,
    pub hue: &'static str,
    pub opacity: &'static str,
    pub copy: &'static str,
    pub copied: &'static str,
    pub presets: &'static str,
    pub recent: &'static str,
    pub from_wallpaper: &'static str,
}

impl ColorText {
    pub const ENGLISH: ColorText = ColorText {
        shade: "Saturation and brightness",
        hue: "Hue",
        opacity: "Opacity",
        copy: "Copy",
        copied: "Copied",
        presets: "Presets",
        recent: "Recent",
        from_wallpaper: "From the wallpaper",
    };
    pub const CHINESE: ColorText = ColorText {
        shade: "饱和度和明度",
        hue: "色相",
        opacity: "不透明度",
        copy: "复制",
        copied: "已复制",
        presets: "预设",
        recent: "最近使用",
        from_wallpaper: "来自壁纸",
    };
}

/// Swatches offered unless you pass your own.
const PRESETS: [u32; 9] = [0xFF453A, 0xFF9F0A, 0xFFD60A, 0x30D158, 0x40C8E0, 0x0A84FF, 0x5E5CE6, 0xBF5AF2, 0xFF375F];

/// Recent colours are shared by all pickers of an app.
const RECENT: &str = "synex-recent-colors";
const RECENT_MAX: usize = 9;

/// The colour as the picker sees it. Greys have no hue and black has no saturation, so
/// these are kept here; otherwise the handles would jump when passing through.
#[derive(Clone, Default)]
struct PickerState {
    h: f32,
    s: f32,
    v: f32,
    a: f32,
    /// The colour this stands for, to notice changes from outside.
    is: Option<Color>,
    /// A handle is being held.
    editing: bool,
    copied_at: Option<f64>,
    /// What is being typed as a hex value.
    typed: Option<String>,
}

impl PickerState {
    fn load(&mut self, c: Color) {
        if self.is == Some(c) {
            return;
        }
        let (h, s, v) = c.to_hsv();
        if s > 0.001 && v > 0.001 {
            self.h = h;
        }
        if v > 0.001 {
            self.s = s;
        }
        (self.v, self.a, self.is) = (v, c.a, Some(c));
    }
    fn color(&self) -> Color {
        Color::from_hsv(self.h, self.s, self.v).with_alpha(self.a)
    }
}

/// A field for saturation and brightness, a bar for the hue, and swatches.
///
/// Every part works with the arrow keys; Shift makes the steps larger.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, brush: &mut Color) {
/// if ColorPicker::new().alpha(true).show(ui, brush).changed() {
///     println!("{}", brush.to_hex());
/// }
/// # }
/// ```
pub struct ColorPicker {
    alpha: bool,
    presets: Vec<Color>,
    recent: bool,
    wallpaper: bool,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}
styled!(ColorPicker);

impl Default for ColorPicker {
    fn default() -> Self {
        ColorPicker::new()
    }
}

impl ColorPicker {
    pub fn new() -> Self {
        ColorPicker {
            alpha: false,
            presets: PRESETS.map(Color::hex).to_vec(),
            recent: true,
            wallpaper: true,
            enabled: true,
            id: None,
            style: Style::column().gap(12.0).width(272.0).max_width(Len::FULL).designed(),
        }
    }
    /// Let the user change the opacity too. Without this it stays as it is.
    pub fn alpha(mut self, on: bool) -> Self {
        self.alpha = on;
        self
    }
    /// Your own swatches; none hide the row.
    pub fn presets(mut self, c: impl IntoIterator<Item = Color>) -> Self {
        self.presets = c.into_iter().collect();
        self
    }
    /// Show the colours chosen lately. On by default.
    pub fn recent(mut self, on: bool) -> Self {
        self.recent = on;
        self
    }
    /// Show colours found in the wallpaper. On by default.
    pub fn wallpaper_colors(mut self, on: bool) -> Self {
        self.wallpaper = on;
        self
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// `false` fades it and makes it ignore the user.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    pub fn show(mut self, ui: &mut Ui, color: &mut Color) -> Response {
        crate::widgets::dressed!(self, ui, show(color));
        if !self.enabled {
            return ui.disabled(true, |ui| self.enabled(true).show(ui, color));
        }
        let id = self.id.unwrap_or_else(|| ui.make_id("color-picker"));
        let words = ui.locale().color;
        let mut resp = ui.interact(id, Sense::HOVER);
        let before = *color;
        let mut s: PickerState = ui.state(id);
        s.load(sane(*color));
        let recent: Rc<Vec<Color>> = ui.state(Id::new(RECENT));

        let mut held = false;
        let mut picked = None;
        let k = row_scale(ui);
        ui.add(Node::new(id, self.style.scaled(k)), |ui| {
            held |= shade_field(ui, id.with("shade"), &words, &mut s);
            let bars = Style::row().gap(12.0 * k);
            ui.add(Node::new(id.with("bars"), bars), |ui| {
                let (c, r) = (s.color(), ui.theme().radius_sm + 2.0 * k);
                let size = if self.alpha { 42.0 * k } else { 26.0 * k };
                ui.leaf(Node::new(id.with("now"), Style::row().size(size, size).shrink(0.0)).paint(move |p, at| paint_swatch(p, at, r, c, k)));
                ui.add(Node::new(id.with("tracks"), Style::column().grow(1.0)), |ui| {
                    held |= hue_bar(ui, id.with("hue"), &words, &mut s);
                    if self.alpha {
                        held |= alpha_bar(ui, id.with("alpha"), &words, &mut s);
                    }
                });
            });
            values(ui, id, &words, self.alpha, &mut s);
            let from_wall = if self.wallpaper { super::wallpaper::wallpaper_colors(ui) } else { Vec::new() };
            let none = Vec::new();
            let recent: &Vec<Color> = if self.recent { &recent } else { &none };
            for (key, title, colors) in
                [("presets", words.presets, &self.presets), ("wallpaper", words.from_wallpaper, &from_wall), ("recent", words.recent, recent)]
            {
                if !colors.is_empty() {
                    picked = picked.or(swatches(ui, id.with(key), title, colors, s.color()));
                }
            }
        });
        let new = s.color();
        if let Some(c) = picked {
            // Swatches do not know about opacity unless it can be changed here.
            *color = if self.alpha { c } else { c.with_alpha(s.a) };
            s.load(sane(*color));
        } else if new.to_u8() != sane(before).to_u8() {
            *color = new;
        }
        s.is = Some(sane(*color));
        if s.editing && !held {
            remember_color(ui, *color);
        }
        s.editing = held;
        ui.describe(id, Semantics::new(Role::Group, color.to_hex()));
        ui.set_state(id, s);
        resp.changed = *color != before;
        resp
    }
}

/// Hex, red, green and blue, and hue, saturation and brightness.
fn values(ui: &mut Ui, id: Id, words: &ColorText, alpha: bool, s: &mut PickerState) {
    let (t, k) = (ui.theme(), row_scale(ui));
    let c = s.color();
    let hex = if alpha { c } else { c.with_alpha(1.0) }.to_hex();
    ui.add(Node::new(id.with("hex"), Style::row().gap(6.0 * k)), |ui| {
        let mut text = s.typed.clone().unwrap_or_else(|| hex.clone());
        let mut field = super::TextField::new()
            .id(id.with("hex-field"))
            .placeholder("#RRGGBB")
            .font(t.mono.clone().size(13.5 * k).weight(500))
            .filter(|c| c == '#' || c.is_ascii_hexdigit())
            .max_length(9)
            .min_width(0.0)
            .grow(1.0);
        if alpha {
            field = field.suffix(percent(s.a));
        }
        let r = field.show(ui, &mut text);
        if r.changed {
            s.typed = Some(text);
        }
        let done = r.submitted || !r.focused;
        if let Some(text) = &s.typed && (r.changed || done) {
            // Follow along while it is a whole colour. The short form of three digits counts
            // only at the end, because it is also the beginning of the long one.
            let digits = text.trim_start_matches('#').len();
            if let Some(c) = Color::parse_hex(text).filter(|_| done || digits >= 6) {
                s.load(if alpha && digits == 8 { c } else { c.with_alpha(s.a) });
            }
        }
        if done {
            s.typed = None;
        }
        let now = ui.time();
        let left = s.copied_at.map_or(0.0, |at| 1.4 - (now - at));
        let done = left > 0.0;
        if done {
            ui.request_repaint_after(left as f32 + 0.01);
        }
        let (icon, name) = if done { (icons::CHECK, words.copied) } else { (icons::COPY, words.copy) };
        let r = Button::icon_only(icon, name).id(id.with("copy")).plain().small().show(ui);
        if r.clicked {
            ui.copy_text(hex);
            s.copied_at = Some(now);
            ui.request_repaint();
        }
        r.tooltip(ui, name);
    });
    let [r, g, b, _] = c.to_u8();
    let texts = [
        ("R", r.to_string()),
        ("G", g.to_string()),
        ("B", b.to_string()),
        ("H", format!("{:.0}°", s.h.rem_euclid(360.0))),
        ("S", percent(s.s)),
        ("V", percent(s.v)),
    ];
    let line = texts.iter().map(|(n, v)| format!("{n} {v}")).collect::<Vec<_>>().join(", ");
    ui.describe(id.with("numbers"), Semantics::new(Role::Label, line));
    let (font, small) = (t.body.clone().size(13.0 * k).weight(500), t.caption.clone().size(10.5 * k));
    let (text, faint, edge) = (t.text, t.text_tertiary, t.separator);
    ui.leaf(Node::new(id.with("numbers"), Style::row().height(35.0 * k).shrink(0.0)).paint(move |p, r| {
        let w = r.w / 6.0;
        for (i, (name, value)) in texts.iter().enumerate() {
            let x = r.x + i as f32 * w;
            p.text_centered(&TextSpec::new(value.as_str(), font.clone()), rect(x, r.y, w, 20.0 * k), text);
            p.text_centered(&TextSpec::new(*name, small.clone()), rect(x, r.y + 19.0 * k, w, 15.0 * k), faint);
        }
        p.rect(rect(r.center().x, r.y + 5.0 * k, 1.0 / p.scale_factor(), r.h - 10.0 * k), 0.0, edge);
    }));
}

/// Add a colour to the front of the list all pickers share.
fn remember_color(ui: &mut Ui, c: Color) {
    let id = Id::new(RECENT);
    let mut list: Vec<Color> = ui.state::<Rc<Vec<Color>>>(id).to_vec();
    list.retain(|o| o.to_u8() != c.to_u8());
    list.insert(0, c);
    list.truncate(RECENT_MAX);
    ui.set_state(id, Rc::new(list));
}

/// Numbers a caller got wrong would freeze the handles.
fn sane(c: Color) -> Color {
    let f = |v: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
    Color::rgba(f(c.r), f(c.g), f(c.b), f(c.a))
}

fn percent(v: f32) -> String {
    format!("{:.0}%", v * 100.0)
}

/// Step for arrow keys along one axis: -1, 0 or 1, ten times as much with Shift.
fn arrows(ui: &mut Ui, less: Key, more: Key) -> f32 {
    let mut d = 0.0;
    for (mods, k) in [(Modifiers::NONE, 1.0), (Modifiers::SHIFT, 10.0)] {
        d += k * (ui.consume_key(mods, more) as i32 - ui.consume_key(mods, less) as i32) as f32;
    }
    d
}

/// The round glass handle: a lens that holds the chosen colour.
struct Knob {
    at: Vec2,
    radius: f32,
    /// The scale of the theme.
    k: f32,
    color: Color,
}

impl Knob {
    /// `size` is the diameter at rest. It grows under the pointer and more when held.
    fn new(ui: &mut Ui, resp: &Response, at: Vec2, size: f32, grown: f32, color: Color) -> Self {
        let target = if resp.pressed { grown } else if resp.hovered { size + 3.0 } else { size };
        let d = ui.animate(resp.id.with("knob"), target, if resp.pressed { Spring::BOUNCY } else { Spring::SNAPPY });
        let k = row_scale(ui);
        Knob { at, radius: d.max(4.0) * 0.5 * k, k, color }
    }
    fn paint(&self, p: &mut Painter, lens: &Glass, focus: Option<Color>) {
        let r = Rect::from_center_size(self.at, Vec2::splat(self.radius * 2.0));
        let (color, rim) = (self.color, 3.5 * self.k);
        let inner = self.radius - rim;
        p.raised(|p| {
            p.glass(r, self.radius, lens, GlassState::default());
            p.circle(self.at, inner, color.with_alpha(1.0));
            // A thin edge keeps the disc apart from a field of the same colour.
            let edge = if color.luminance() > 0.6 { Color::black(0.16) } else { Color::white(0.30) };
            p.stroke(r.expand(-rim), inner, 1.0, edge);
            if let Some(c) = focus {
                focus_ring(p, r, self.radius, c);
            }
        });
    }
}

fn knob_glass(ui: &Ui) -> Glass {
    let g = ui.theme().glass_control;
    Glass { blur: 0.0, refraction: 9.0, bezel: 6.0, tint: Color::white(0.42), legibility: 0.0, rim: 1.2, ..g }.shadow(0.34, 9.0, 2.5)
}

/// Saturation from left to right, brightness from bottom to top. Returns whether it is held.
fn shade_field(ui: &mut Ui, id: Id, words: &ColorText, s: &mut PickerState) -> bool {
    let t = ui.theme();
    let resp = ui.interact(id, Sense::DRAG | Sense::FOCUS);
    if resp.hovered {
        ui.set_cursor(CursorIcon::Crosshair);
    }
    if resp.pressed && let Some(p) = resp.pointer && !resp.rect.is_empty() {
        s.s = ((p.x - resp.rect.x) / resp.rect.w).clamp(0.0, 1.0);
        s.v = 1.0 - ((p.y - resp.rect.y) / resp.rect.h).clamp(0.0, 1.0);
    }
    if resp.focused {
        s.s = (s.s + arrows(ui, Key::Left, Key::Right) * 0.01).clamp(0.0, 1.0);
        s.v = (s.v + arrows(ui, Key::Down, Key::Up) * 0.01).clamp(0.0, 1.0);
    }
    ui.describe(id, Semantics::new(Role::Slider, words.shade).value(format!("{}, {}", percent(s.s), percent(s.v))));
    let spring = if resp.pressed { Spring::new(0.08, 1.0) } else { Spring::SNAPPY };
    let (x, y) = (ui.animate(id.with("x"), s.s, spring), ui.animate(id.with("y"), 1.0 - s.v, spring));
    let hue = Color::from_hsv(s.h, 1.0, 1.0);
    // What is really below the lens while it is on its way.
    let below = Color::from_hsv(s.h, x.clamp(0.0, 1.0), (1.0 - y).clamp(0.0, 1.0));
    let knob = Knob::new(ui, &resp, Vec2::ZERO, 24.0, 42.0, below);
    let (radius, lens, k) = (t.radius_md, knob_glass(ui), row_scale(ui));
    let (focus, edge) = (resp.focus_visible.then_some(t.focus), t.outline);
    ui.leaf(Node::new(id, Style::row().height(172.0 * k).shrink(0.0)).paint(move |p, r| {
        // Two gradients over the pure hue give exactly the colour for every point.
        p.rect(r, radius, hue);
        p.rect(r, radius, Fill::horizontal(Color::white(1.0), Color::white(0.0)));
        p.rect(r, radius, Fill::vertical(Color::black(0.0), Color::black(1.0)));
        p.stroke(r, radius, 1.0 / p.scale_factor(), edge);
        Knob { at: r.at(x, y), ..knob }.paint(p, &lens, focus);
    }));
    resp.pressed
}

/// Shared by both bars. `v` is 0..=1.
fn track(ui: &mut Ui, resp: &Response, v: &mut f32, step: f32) {
    if resp.hovered {
        ui.set_cursor(CursorIcon::ResizeH);
    }
    if resp.pressed && let Some(p) = resp.pointer {
        let bar = BAR * row_scale(ui);
        *v = ((p.x - resp.rect.x - bar * 0.5) / (resp.rect.w - bar).max(1.0)).clamp(0.0, 1.0);
    }
    if resp.focused {
        let d = arrows(ui, Key::Left, Key::Right) + arrows(ui, Key::Down, Key::Up);
        *v = (*v + d * step).clamp(0.0, 1.0);
        for (key, to) in [(Key::Home, 0.0), (Key::End, 1.0)] {
            if ui.consume_key(Modifiers::NONE, key) {
                *v = to;
            }
        }
    }
}

/// Thickness of a bar.
const BAR: f32 = 14.0;

fn hue_bar(ui: &mut Ui, id: Id, words: &ColorText, s: &mut PickerState) -> bool {
    let t = ui.theme();
    let resp = ui.interact(id, Sense::DRAG | Sense::FOCUS);
    let mut v = s.h / 360.0;
    let before = v;
    track(ui, &resp, &mut v, 1.0 / 360.0);
    if v != before {
        s.h = v * 360.0;
    }
    ui.describe(id, Semantics::new(Role::Slider, words.hue).value(format!("{:.0}°", s.h)));
    let x = ui.animate(id.with("x"), v, if resp.pressed { Spring::new(0.08, 1.0) } else { Spring::SNAPPY });
    let knob = Knob::new(ui, &resp, Vec2::ZERO, 22.0, 28.0, Color::from_hsv(x * 360.0, 1.0, 1.0));
    let (lens, focus, k) = (knob_glass(ui), resp.focus_visible.then_some(t.focus), row_scale(ui));
    ui.leaf(Node::new(id, Style::row().height(26.0 * k).shrink(0.0)).paint(move |p, r| {
        let thick = BAR * k;
        let bar = Rect::from_center_size(r.center(), vec2(r.w, thick));
        let (lo, span) = (bar.x + thick * 0.5, (bar.w - thick).max(1.0));
        p.with_clip(bar, Radii::PILL, |p| {
            // Between neighbouring pure hues the blend is linear, so seven columns are exact.
            let mut v = Vec::with_capacity(18);
            for i in -1..=7 {
                let x = match i {
                    -1 => bar.x,
                    7 => bar.right(),
                    _ => lo + span * i as f32 / 6.0,
                };
                let c = Color::from_hsv(i.clamp(0, 6) as f32 * 60.0, 1.0, 1.0);
                v.extend([(vec2(x, bar.y), c), (vec2(x, bar.bottom()), c)]);
            }
            let idx: Vec<u32> = (0..8u32).flat_map(|i| [0, 1, 2, 1, 3, 2].map(|k| i * 2 + k)).collect();
            p.mesh(&v, &idx);
        });
        p.inset_shadow(bar, Radii::PILL, Shadow::new(Color::black(0.28), 3.0, 1.0));
        Knob { at: vec2(lo + span * x, bar.center().y), ..knob }.paint(p, &lens, focus);
    }));
    resp.pressed
}

fn alpha_bar(ui: &mut Ui, id: Id, words: &ColorText, s: &mut PickerState) -> bool {
    let t = ui.theme();
    let resp = ui.interact(id, Sense::DRAG | Sense::FOCUS);
    track(ui, &resp, &mut s.a, 0.01);
    ui.describe(id, Semantics::new(Role::Slider, words.opacity).value(percent(s.a)));
    let x = ui.animate(id.with("x"), s.a, if resp.pressed { Spring::new(0.08, 1.0) } else { Spring::SNAPPY });
    let solid = s.color().with_alpha(1.0);
    let knob = Knob::new(ui, &resp, Vec2::ZERO, 22.0, 28.0, solid);
    let (lens, focus, k) = (knob_glass(ui), resp.focus_visible.then_some(t.focus), row_scale(ui));
    ui.leaf(Node::new(id, Style::row().height(26.0 * k).shrink(0.0)).paint(move |p, r| {
        let thick = BAR * k;
        let bar = Rect::from_center_size(r.center(), vec2(r.w, thick));
        p.with_clip(bar, Radii::PILL, |p| {
            checkerboard(p, bar, thick * 0.5);
            p.rect(bar, 0.0, Fill::horizontal(solid.with_alpha(0.0), solid));
        });
        p.inset_shadow(bar, Radii::PILL, Shadow::new(Color::black(0.28), 3.0, 1.0));
        let at = vec2(bar.x + thick * 0.5 + (bar.w - thick).max(1.0) * x, bar.center().y);
        Knob { at, ..knob }.paint(p, &lens, focus);
    }));
    resp.pressed
}

/// The pattern that stands for "nothing here".
fn checkerboard(p: &mut Painter, r: Rect, size: f32) {
    p.rect(r, 0.0, Color::hex(0xF4F4F6));
    let (cols, rows) = ((r.w / size).ceil().min(200.0) as u32, (r.h / size).ceil().min(200.0) as u32);
    let mut v = Vec::new();
    let mut idx = Vec::new();
    let c = Color::hex(0xB9BAC2);
    for y in 0..rows {
        for x in (0..cols).filter(|x| (x + y) % 2 == 1) {
            let at = rect(r.x + x as f32 * size, r.y + y as f32 * size, size, size).intersect(&r);
            let n = v.len() as u32;
            v.extend([(at.min(), c), (at.at(1.0, 0.0), c), (at.at(0.0, 1.0), c), (at.max(), c)]);
            idx.extend([0, 1, 2, 1, 3, 2].map(|k| n + k));
        }
    }
    p.mesh(&v, &idx);
}

/// A patch of colour. What is transparent about it shows over a checkerboard.
fn paint_swatch(p: &mut Painter, r: Rect, radius: f32, c: Color, k: f32) {
    if c.a < 0.999 {
        p.with_clip(r, radius, |p| {
            checkerboard(p, r, (r.w / 6.0).clamp(4.0 * k, 7.0 * k));
            p.rect(r, 0.0, c);
            // One half without the transparency, to compare.
            let solid = c.with_alpha(1.0);
            p.mesh(&[(r.min(), solid), (r.at(1.0, 0.0), solid), (r.at(0.0, 1.0), solid)], &[0, 1, 2]);
        });
    } else {
        p.rect(r, radius, c);
    }
    p.stroke(r, radius, 1.0, Fill::vertical(Color::white(0.38), Color::white(0.10)));
}

/// One row of colours. The arrow keys move within it, so it takes a single Tab stop.
fn swatches(ui: &mut Ui, id: Id, title: &'static str, colors: &[Color], current: Color) -> Option<Color> {
    let (t, size) = (ui.theme(), row_scale(ui));
    let resp = ui.interact(id, Sense::FOCUS);
    let mut at: usize = ui.state::<usize>(id).min(colors.len() - 1);
    let mut picked = None;
    if resp.focused {
        for (key, to) in [(Key::Left, at.saturating_sub(1)), (Key::Right, (at + 1).min(colors.len() - 1)), (Key::Home, 0), (Key::End, colors.len() - 1)] {
            if ui.consume_key(Modifiers::NONE, key) {
                at = to;
            }
        }
        if ui.consume_key(Modifiers::NONE, Key::Enter) || ui.consume_key(Modifiers::NONE, Key::Space) {
            picked = Some(colors[at]);
        }
    }
    let group = Style::column().gap(7.0 * size);
    let mut active = None;
    ui.add(Node::new(id, group), |ui| {
        let caption = id.with("title");
        ui.text_node(caption, Style::row(), TextSpec::new(title, t.caption.clone().size(11.5 * size)).ellipsis(), t.text_tertiary);
        ui.add(Node::new(id.with("row"), Style::row().gap_xy(9.0 * size, 8.0 * size).wrap()), |ui| {
            for (i, c) in colors.iter().enumerate().take(256) {
                let hex = c.to_hex();
                let one = id.with(hex.as_str()).with(colors[..i].iter().filter(|o| o.to_u8() == c.to_u8()).count());
                let r = ui.interact(one, Sense::TAP);
                active = active.or((at == i).then_some(one));
                let on = c.with_alpha(1.0).to_u8()[..3] == current.to_u8()[..3];
                ui.describe(one, Semantics::new(Role::Button, hex).toggled(on));
                if r.hovered {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                if r.clicked {
                    (picked, at) = (Some(*c), i);
                }
                let m = PressMotion::new(ui, &r);
                let grown = ui.animate_from(one.with("in"), 0.0, 1.0, Spring::BOUNCY);
                let ring = ui.animate_bool(one.with("on"), on, Spring::SNAPPY);
                let focus = (resp.focus_visible && at == i).then_some(t.focus);
                let (c, accent) = (*c, t.text);
                let node = Node::new(one, Style::row().size(22.0 * size, 22.0 * size).shrink(0.0)).glide(Spring::SNAPPY);
                ui.leaf(node.scale(m.scale * (1.0 + 0.14 * m.hover) * lerp(0.4, 1.0, grown)).opacity(grown.clamp(0.0, 1.0)).paint(move |p, r| {
                    // Chosen: the patch shrinks and a ring opens around it.
                    let k = ring.clamp(0.0, 1.2);
                    paint_swatch(p, r.expand(-2.5 * k * size), 11.0 * size, c, size);
                    if k > 0.01 {
                        p.stroke(r.expand((2.0 * k - 0.5) * size), 14.0 * size, 1.75 * size, accent.fade(k.min(1.0) * 0.9));
                    }
                    if let Some(f) = focus {
                        focus_ring(p, r.expand(1.5 * size), 13.0 * size, f);
                    }
                }));
            }
        });
    });
    ui.describe(id, Semantics::new(Role::Group, title).active(active));
    ui.set_state(id, at);
    picked
}

/// A small patch of colour that opens a [`ColorPicker`].
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, brush: &mut Color) {
/// ui.color_well("Brush", brush);
/// ColorWell::new("Fill").alpha(true).size(44.0, 28.0).show(ui, brush);
/// # }
/// ```
pub struct ColorWell {
    label: Arc<str>,
    alpha: bool,
    presets: Option<Vec<Color>>,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}
styled!(ColorWell);

impl ColorWell {
    /// The label is for assistive technology; it is not shown.
    pub fn new(label: impl Into<Arc<str>>) -> Self {
        ColorWell { label: label.into(), alpha: false, presets: None, enabled: true, id: None, style: Style::row().size(32.0, 32.0).shrink(0.0).designed() }
    }
    /// Let the user change the opacity too.
    pub fn alpha(mut self, on: bool) -> Self {
        self.alpha = on;
        self
    }
    /// Your own swatches.
    pub fn presets(mut self, c: impl IntoIterator<Item = Color>) -> Self {
        self.presets = Some(c.into_iter().collect());
        self
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// `false` fades it and makes it ignore the user.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    pub fn show(mut self, ui: &mut Ui, color: &mut Color) -> Response {
        crate::widgets::dressed!(self, ui, show(color));
        if !self.enabled {
            return ui.disabled(true, |ui| self.enabled(true).show(ui, color));
        }
        let id = self.id.unwrap_or_else(|| ui.make_id(("color-well", &self.label)));
        let (t, k) = (ui.theme(), row_scale(ui));
        let mut resp = ui.interact(id, Sense::CLICK);
        let mut open: bool = ui.state(id);
        if resp.clicked {
            open = !open;
        }
        ui.describe(id, Semantics::new(Role::Button, &*self.label).value(color.to_hex()).expanded(open));
        if resp.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }
        let m = PressMotion::new(ui, &resp);
        let o = ui.animate_bool(id.with("open"), open, Spring::SNAPPY);
        let shown = ui.animate_color(id.with("color"), sane(*color), Spring::SMOOTH);
        let glass = m.light(t.glass_control);
        let (accent, focus) = (t.focus, resp.focus_visible.then_some(t.focus));
        let state = m.glass_state(&resp);
        let node = Node::new(id, self.style.scaled(k)).scale(m.scale * (1.0 + 0.05 * m.hover)).glass(glass, Radii::PILL, state).paint(move |p, r| {
            let inner = r.expand((-4.0 + 0.5 * m.hover) * k);
            paint_swatch(p, inner, inner.h.min(inner.w) * 0.5, sane(shown), k);
            if o > 0.01 {
                p.stroke(r, Radii::PILL, 2.0, accent.fade(o.min(1.0)));
            }
            if let Some(c) = focus {
                focus_ring(p, r, Radii::PILL, c);
            }
        });
        ui.leaf(node);
        let picker = ColorPicker { alpha: self.alpha, id: Some(id.with("picker")), ..ColorPicker::new() };
        let picker = ColorPicker { presets: self.presets.unwrap_or(picker.presets), ..picker };
        Popover::new(&resp).distance(8.0 * k).show(ui, &mut open, |ui| {
            resp.changed |= picker.show(ui, color).changed;
        });
        ui.set_state(id, open);
        resp
    }
}

impl Ui {
    /// Choose a colour, without changing its opacity.
    pub fn color_picker(&mut self, color: &mut Color) -> Response {
        ColorPicker::new().show(self, color)
    }
    /// A small patch of colour that opens a picker.
    pub fn color_well(&mut self, label: impl Into<Arc<str>>, color: &mut Color) -> Response {
        ColorWell::new(label).show(self, color)
    }
}

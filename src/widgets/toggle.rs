//! Choices: switches, checkboxes, radio buttons, segmented controls and toggle buttons.

use super::button::{ControlSize, PressMotion, focus_ring, tinted_glass};
use super::list::row_scale;
use crate::anim::Spring;
use crate::color::{Color, Fill};
use crate::geom::{Radii, Rect, Vec2, lerp, rect, vec2};
use crate::icons::Icon;
use crate::id::Id;
use crate::input::{CursorIcon, Key, Modifiers};
use crate::paint::{Blob, GlassState, Painter};
use crate::style::{Align, Justify, Len, Style};
use crate::text::{TextSpec, TextStyle};
use crate::theme::{Body, Glass, Theme};
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui};
use std::sync::Arc;

/// Modifiers shared by every builder that has `enabled`, `id` and `style` fields.
macro_rules! control {
    ($($t:ident),* $(,)?) => {
        $crate::widgets::styled!($($t),*);
        $(impl $t {
            /// `false` fades the control and makes it ignore the user.
            pub fn enabled(mut self, on: bool) -> Self {
                self.enabled = on;
                self
            }
            /// Use this id instead of one made from the label.
            pub fn id(mut self, id: $crate::id::Id) -> Self {
                self.id = Some(id);
                self
            }
        })*
    };
}
pub(crate) use control;

control!(Switch, Checkbox, Radio, RadioGroup, Segmented, ToggleButton, ToggleGroup);

// --- Drops of glass ----------------------------------------------------------

/// The material of a knob: bright and solid at rest, and at `lift` 1 a clear lens that
/// shows what it slides over.
pub(crate) fn drop_glass(t: &Theme, lift: f32) -> Glass {
    if let Some(g) = t.glass_knob {
        // It rises a little instead of turning into a lens.
        let lift = lift.clamp(0.0, 1.0);
        return g.shadow(g.shadow, g.shadow_blur * lerp(1.0, 1.8, lift), g.shadow_y * lerp(1.0, 2.0, lift));
    }
    lens_glass(t, lift)
}
/// The same whatever [`Theme::glass_knob`](crate::theme::Theme) says, for drops with words below them.
fn lens_glass(t: &Theme, lift: f32) -> Glass {
    // Where nothing else shows what is behind it, a lens would look lost and cost the most.
    if t.glass_control.is_fill() {
        let lift = lift.clamp(0.0, 1.0);
        let top = Color::white(lerp(1.0, 0.94, t.dark) * lerp(1.0, 0.62, lift));
        return Glass { rim: 0.5, ..Glass::solid(top) }.shadow(lerp(0.24, 0.36, t.dark), lerp(7.0, 13.0, lift), lerp(2.0, 4.0, lift));
    }
    let rest = Glass {
        blur: 3.0,
        refraction: 6.0,
        bezel: 7.0,
        dispersion: 0.0,
        tint: Color::white(lerp(1.0, 0.95, t.dark)),
        saturation: 1.0,
        brightness: 0.0,
        rim: 0.5,
        glow: 0.3,
        shadow: lerp(0.24, 0.36, t.dark),
        shadow_blur: 7.0,
        shadow_y: 2.0,
        legibility: 0.0,
        grain: 0.0,
        body: Body::Glass,
    };
    let clear = Glass {
        blur: 0.0,
        refraction: 30.0,
        bezel: 15.0,
        dispersion: 0.9,
        tint: Color::white(lerp(0.08, 0.05, t.dark)),
        saturation: 1.15,
        brightness: 0.02,
        rim: 0.95,
        glow: 0.5,
        shadow: lerp(0.22, 0.34, t.dark),
        shadow_blur: 16.0,
        shadow_y: 6.0,
        legibility: 0.0,
        grain: 0.0,
        body: Body::Glass,
    };
    rest.lerp(&clear, lift.clamp(0.0, 1.0))
}

/// Outline of a drop that moves at `speed` pixels per second along one axis: it stretches
/// that way and gets slimmer, so its volume seems to stay the same.
pub(crate) fn drop_rect(center: Vec2, size: Vec2, speed: f32, vertical: bool) -> Rect {
    let along = if vertical { size.y } else { size.x };
    let limit = (along * 0.45).max(0.1);
    let stretch = limit * (1.0 - (-speed.abs() * 0.035 / limit).exp());
    let slim = (along / (along + stretch)).powf(0.6);
    Rect::from_center_size(center, if vertical { vec2(size.x * slim, size.y + stretch) } else { vec2(size.x + stretch, size.y * slim) })
}

/// Follows a pull past the end of its way, but ever less willingly: never further than
/// `limit`.
pub(crate) fn rubber(pull: f32, limit: f32) -> f32 {
    let x = pull.abs() * 0.45 / limit.max(0.1);
    (1.0 - 1.0 / (x + 1.0)) * limit * pull.signum()
}

/// Moves something to where the pointer holds it, or on its own with `rest`. It catches up smoothly
/// at first, because it may have been touched far from its middle, and then stays under the hand: a
/// spring alone is always late by a third of its response. `px` is what one unit is worth. Returns
/// the place and the speed. A mouse moves in small jumps, and glass that stretched with each of them
/// would tremble, so the speed is a calmer one.
pub(crate) fn follow(ui: &mut Ui, key: Id, target: f32, held: bool, rest: Spring, px: f32) -> (f32, f32) {
    const FIRST: f32 = 0.10;
    const THEN: f32 = 0.025;
    let caught = ui.animate_bool(key.with("caught"), held, Spring::new(0.16, 1.0)).clamp(0.0, 1.0);
    let spring = if held { Spring::new(lerp(FIRST, THEN, caught), 1.0) } else { rest };
    let at = ui.animate_px(key, target, spring, px);
    let mut speed = ui.velocity(key);
    let was: Option<f32> = ui.state(key.with("was"));
    let now = (caught > 0.0).then_some(at);
    if now != was {
        ui.set_state(key.with("was"), now);
    }
    if caught > 0.0 {
        // How far it really went: at the end of a picture a tight spring has already slowed down.
        if let Some(was) = was.filter(|_| ui.dt() > 0.0) {
            speed = (at - was) / ui.dt();
        }
        // In thousandths, so that it comes to rest as soon as everything else.
        let calm = ui.animate(key.with("speed"), speed / 1000.0, Spring::new(0.10, 1.0)) * 1000.0;
        speed = lerp(speed, calm, caught);
    }
    (at, speed)
}

/// How fast a drop swells when it is touched and calms down afterwards.
pub(crate) fn lift_spring(up: bool) -> Spring {
    if up { Spring::new(0.24, 0.72) } else { Spring::new(0.42, 0.74) }
}

/// Name and explanation of a control. Adds nothing when both are empty.
fn text_block(ui: &mut Ui, id: Id, label: &Arc<str>, description: Option<Arc<str>>) {
    let description = description.filter(|d| !d.is_empty());
    if label.is_empty() && description.is_none() {
        return;
    }
    let t = ui.theme();
    ui.add(Node::new(id.with("text"), Style::column().gap(2.0 * row_scale(ui)).min_width(0.0)), |ui| {
        if !label.is_empty() {
            ui.text_node(id.with("label"), Style::row(), TextSpec::new(label.clone(), t.body.clone()).wrap(), t.text);
        }
        if let Some(d) = description {
            ui.text_node(id.with("description"), Style::row(), TextSpec::new(d, t.caption.clone()).wrap(), t.text_secondary);
        }
    });
}

/// In a column, be as wide as the content instead of filling the line, so that a click
/// far to the right of a short label hits nothing.
fn hug(ui: &Ui, style: Style) -> Style {
    if ui.parent_is_row() || style.t.align_self.is_some() {
        return style;
    }
    let style = style.align_self(Align::Start);
    if style.t.max_size.width.is_auto() { style.max_width(Len::FULL) } else { style }
}

// --- Switch ------------------------------------------------------------------

const TRACK: Vec2 = vec2(54.0, 28.0);
const KNOB: Vec2 = vec2(32.0, 22.0);

/// An on/off switch. The knob is a drop of glass that can be clicked or dragged; while it
/// is held it swells, turns clear and bends the track below it.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, wifi: &mut bool, dnd: &mut bool) {
/// if ui.switch("Wi-Fi", wifi).changed() {
///     println!("now {wifi}");
/// }
/// Switch::new("Do not disturb").description("Hide notifications").show(ui, dnd);
/// # }
/// ```
pub struct Switch {
    label: Arc<str>,
    description: Option<Arc<str>>,
    label_end: bool,
    tint: Option<Color>,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}

impl Switch {
    /// The label is shown in front of the switch. It may be empty, but then assistive
    /// technology has no name for it.
    pub fn new(label: impl Into<Arc<str>>) -> Self {
        Switch {
            label: label.into(),
            description: None,
            label_end: false,
            tint: None,
            enabled: true,
            id: None,
            style: Style::row().gap(12.0).min_height(32.0).designed(),
        }
    }
    /// A quieter line below the label.
    pub fn description(mut self, text: impl Into<Arc<str>>) -> Self {
        self.description = Some(text.into());
        self
    }
    /// Put the label behind the switch.
    pub fn label_end(mut self) -> Self {
        self.label_end = true;
        self
    }
    /// Colour of the track when on; the accent colour by default.
    pub fn tint(mut self, c: Color) -> Self {
        self.tint = Some(c);
        self
    }

    /// Show it. A click or a drag flips `on`.
    pub fn show(mut self, ui: &mut Ui, on: &mut bool) -> Response {
        crate::widgets::dressed!(self, ui, show(on));
        let enabled = self.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, on))
    }

    fn build(self, ui: &mut Ui, on: &mut bool) -> Response {
        let id = self.id.unwrap_or_else(|| ui.make_id(("switch", &self.label)));
        let track = id.with("track");
        let row = ui.interact(id, Sense::CLICK);
        let grip = ui.interact(track, Sense::TAP | Sense::DRAG_SIDEWAYS);
        let mut resp = row.union(&grip);

        // Where the knob is pulled to, 0 to 1 and a little beyond.
        let k = row_scale(ui);
        let (track_size, knob) = (TRACK * k, KNOB * k);
        let travel = track_size.x - track_size.y + knob.y - knob.x;
        let mut pull: f32 = ui.state(track);
        if grip.drag_started {
            pull = *on as u8 as f32;
        }
        if grip.dragged || grip.drag_stopped {
            pull += grip.drag_delta.x / travel;
        }
        ui.set_state(track, pull);
        let next = if grip.drag_stopped { pull > 0.5 } else { *on ^ resp.clicked };
        resp.changed = next != *on;
        *on = next;
        ui.describe(id, Semantics::new(Role::Switch, &*self.label).toggled(*on));
        if resp.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }

        let target = if grip.dragged {
            let inside = pull.clamp(0.0, 1.0);
            inside + rubber((pull - inside) * travel, 5.0 * k) / travel
        } else {
            *on as u8 as f32
        };
        let (v, speed) = follow(ui, id.with("v"), target, grip.dragged, Spring::new(0.36, 0.72), 600.0);
        let speed = speed * travel;
        let held = resp.pressed || (v - target).abs() > 0.1;
        let lift = ui.animate_bool(id.with("lift"), held, lift_spring(held));
        let hover = ui.animate_bool(id.with("hover"), resp.hovered, Spring::SMOOTH);

        let t = ui.theme();
        let accent = self.tint.unwrap_or(t.accent);
        let focus = resp.focus_visible;
        let slot = Node::new(track, Style::row().size(track_size.x, track_size.y).shrink(0.0)).paint(move |p, r| {
            let on = v.clamp(0.0, 1.0);
            p.rect(r, Radii::PILL, t.fill_pressed.lerp(t.fill, 0.35 * (1.0 - hover)));
            // The colour flows in behind the knob.
            let full = rect(r.x, r.y, lerp(r.h, r.w, on), r.h);
            let c = accent.fade((on * 1.7).min(1.0));
            p.rect(full, Radii::PILL, Fill::vertical(c.darken(0.06), c.lighten(0.06 + 0.06 * hover)));
            p.stroke(r, Radii::PILL, 1.0 / p.scale_factor(), Fill::vertical(Color::black(0.16), Color::white(0.14)));
            if focus {
                focus_ring(p, r, Radii::PILL, t.focus);
            }
            let inset = (r.h - knob.y) * 0.5;
            let c = vec2(r.x + inset + knob.x * 0.5 + travel * v, r.center().y);
            let size = knob * (1.0 + 0.03 * hover) + vec2(11.0, 13.0) * (lift * k);
            // Bends less than other drops, so that the edges of the track stay visible.
            let mut g = drop_glass(&t, lift);
            g.refraction *= 0.6;
            p.raised(|p| p.glass(drop_rect(c, size, speed, false), Radii::PILL, &g, GlassState::default()));
        });

        let end = self.label_end;
        let style = self.style.scaled(k);
        let style = if end { hug(ui, style) } else { style.justify(Justify::SpaceBetween) };
        ui.add(Node::new(id, style), |ui| {
            if !end {
                text_block(ui, id, &self.label, self.description.clone());
            }
            ui.leaf(slot);
            if end {
                text_block(ui, id, &self.label, self.description);
            }
        });
        resp
    }
}

// --- Checkbox and radio button -----------------------------------------------

const BOX: f32 = 20.0;

/// The part checkboxes and radio buttons share: a small glass box in front of a text.
struct BoxRow {
    label: Arc<str>,
    description: Option<Arc<str>>,
    /// Without the scale of the theme.
    radius: f32,
    /// How much of the box is filled with the accent colour, with overshoot.
    fill: f32,
    style: Style,
}

impl BoxRow {
    /// `mark` draws what is inside the box, given its rectangle and colour.
    fn show(self, ui: &mut Ui, resp: &Response, mark: impl FnOnce(&mut Painter, Rect, Color) + 'static) {
        let id = resp.id;
        if resp.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }
        let press = ui.animate_bool(id.with("press"), resp.pressed, if resp.pressed { Spring::TIGHT } else { Spring::BOUNCY });
        let pop = ui.animate(id.with("pop"), 1.0, Spring::BOUNCY);
        if resp.changed {
            ui.impulse(id.with("pop"), 3.2);
        }
        let hover = ui.animate_bool(id.with("hover"), resp.hovered, Spring::SMOOTH);

        let (t, k) = (ui.theme(), row_scale(ui));
        let (radius, size, fill, focus) = (self.radius * k, BOX * k, self.fill, resp.focus_visible);
        let control = ui.control_glass();
        let square = Node::new(id.with("box"), Style::row().size(size, size).shrink(0.0)).scale(pop - 0.12 * press).paint(move |p, r| {
            let on = fill.clamp(0.0, 1.0);
            let mut g = Glass { bezel: 6.0, refraction: 9.0, shadow_blur: 6.0, shadow_y: 1.5, ..control };
            g.brightness += 0.05 * hover;
            g.glow += 0.3 * hover;
            if focus {
                focus_ring(p, r, radius, t.focus);
            }
            p.raised(|p| {
                // An empty box needs an edge that is visible on any glass.
                p.glass(r, radius, &g.tint(g.tint.lerp(t.accent.with_alpha(0.85), on)), GlassState::default());
                p.stroke(r, radius, 1.0, t.text_tertiary.fade((0.62 + 0.38 * hover) * (1.0 - on)));
                if fill > 0.01 {
                    let c = t.accent;
                    let s = Rect::from_center_size(r.center(), r.size() * fill.max(0.0));
                    p.rect(s, radius * fill, Fill::vertical(c.lighten(0.14 + 0.1 * hover), c.darken(0.04)));
                    p.stroke(s, radius * fill, 1.0, Fill::vertical(Color::white(0.45), Color::white(0.12)));
                }
                mark(p, r, t.on_accent);
            });
        });

        // With a second line the box belongs to the first one.
        let two = self.description.as_ref().is_some_and(|d| !d.is_empty());
        let style = self.style.scaled(k);
        let style = if two { style.align(Align::Start) } else { style };
        let style = hug(ui, style);
        ui.add(Node::new(id, style), |ui| {
            ui.leaf(square);
            text_block(ui, id, &self.label, self.description);
        });
    }
}

fn box_style() -> Style {
    Style::row().gap(10.0).padding((0.0, 4.0)).min_height(28.0).designed()
}

/// A box to tick. The check mark is drawn like with a pen.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, files: &mut [bool]) {
/// // Ticks or clears all files, and shows a dash while only some are ticked.
/// let n = files.iter().filter(|f| **f).count();
/// let mut all = n == files.len();
/// if Checkbox::new("All files").mixed(n > 0 && !all).show(ui, &mut all).changed() {
///     files.fill(all);
/// }
/// # }
/// ```
pub struct Checkbox {
    label: Arc<str>,
    description: Option<Arc<str>>,
    mixed: bool,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}

impl Checkbox {
    /// A box with this label.
    pub fn new(label: impl Into<Arc<str>>) -> Self {
        Checkbox { label: label.into(), description: None, mixed: false, enabled: true, id: None, style: box_style() }
    }
    /// A quieter line below the label.
    pub fn description(mut self, text: impl Into<Arc<str>>) -> Self {
        self.description = Some(text.into());
        self
    }
    /// Show a dash that means "partly", whatever the value is. A click then ticks the box.
    pub fn mixed(mut self, on: bool) -> Self {
        self.mixed = on;
        self
    }
    /// Show it. A click flips `on`.
    pub fn show(mut self, ui: &mut Ui, on: &mut bool) -> Response {
        crate::widgets::dressed!(self, ui, show(on));
        let enabled = self.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, on))
    }
    /// For a value that can be on, off or partly on (`None`). Clicks lead from `None` to on.
    pub fn show_mixed(mut self, ui: &mut Ui, value: &mut Option<bool>) -> Response {
        crate::widgets::dressed!(self, ui, show_mixed(value));
        self.mixed = value.is_none();
        let mut on = value.unwrap_or(false);
        let resp = self.show(ui, &mut on);
        if resp.changed {
            *value = Some(on);
        }
        resp
    }

    fn build(self, ui: &mut Ui, on: &mut bool) -> Response {
        let id = self.id.unwrap_or_else(|| ui.make_id(("checkbox", &self.label)));
        let mut resp = ui.interact(id, Sense::CLICK);
        let mut mixed = self.mixed;
        if resp.clicked {
            *on = mixed || !*on;
            mixed = false;
            resp.changed = true;
        }
        let mut s = Semantics::new(Role::Checkbox, &*self.label);
        s = if mixed { s.value(&*ui.tr("mixed")) } else { s.toggled(*on) };
        ui.describe(id, s);

        let shown = *on || mixed;
        let fill = ui.animate_bool(id.with("fill"), shown, if shown { Spring::new(0.3, 0.62) } else { Spring::new(0.2, 1.0) });
        // The pen starts once there is something to write on, and is quick to take it back.
        let pen = ui.animate_bool(id.with("pen"), shown, if shown { Spring::new(0.46, 0.95) } else { Spring::new(0.16, 1.0) });
        let dash = ui.animate_bool(id.with("dash"), mixed, Spring::SNAPPY);
        let t = ui.theme();
        // As sharp as other controls, but never so round that it looks like a radio button.
        let k = row_scale(ui);
        let radius = t.control_radius.map_or(6.5, |r| (r / k).min(6.5));
        let pencil = 2.2 * k;
        let row = BoxRow { label: self.label, description: self.description, radius, fill, style: self.style };
        row.show(ui, &resp, move |p, r, color| {
            const TICK: [Vec2; 3] = [vec2(0.255, 0.525), vec2(0.43, 0.70), vec2(0.755, 0.325)];
            const DASH: [Vec2; 3] = [vec2(0.27, 0.5), vec2(0.5, 0.5), vec2(0.73, 0.5)];
            let pts: Vec<Vec2> = (0..3).map(|i| TICK[i].lerp(DASH[i], dash)).map(|q| r.at(q.x, q.y)).collect();
            p.polyline(&trimmed(&pts, (pen * 1.3 - 0.3).clamp(0.0, 1.0)), pencil, color);
        });
        resp
    }
}

/// The first part of a line, `k` of its length.
fn trimmed(pts: &[Vec2], k: f32) -> Vec<Vec2> {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = total * k;
    let mut out: Vec<Vec2> = pts.iter().take(1).copied().collect();
    for w in pts.windows(2) {
        let d = w[0].distance(w[1]);
        if left <= 0.0 {
            break;
        }
        out.push(if left >= d { w[1] } else { w[0].lerp(w[1], left / d) });
        left -= d;
    }
    out
}

/// One of several options that exclude each other. For a plain list of options,
/// [`RadioGroup`] is shorter and also understands the arrow keys.
pub struct Radio {
    label: Arc<str>,
    description: Option<Arc<str>>,
    sense: Sense,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}

impl Radio {
    /// One option with this label.
    pub fn new(label: impl Into<Arc<str>>) -> Self {
        Radio { label: label.into(), description: None, sense: Sense::CLICK, enabled: true, id: None, style: box_style() }
    }
    /// A quieter line below the label.
    pub fn description(mut self, text: impl Into<Arc<str>>) -> Self {
        self.description = Some(text.into());
        self
    }
    /// Selected while `value` equals `this`; a click sets it.
    pub fn show<T: PartialEq + Clone>(mut self, ui: &mut Ui, value: &mut T, this: T) -> Response {
        crate::widgets::dressed!(self, ui, show(value, this));
        let resp = self.show_selected(ui, *value == this);
        if resp.changed {
            *value = this;
        }
        resp
    }
    /// Without a value: `changed` of the response is set when the user picks it.
    pub fn show_selected(mut self, ui: &mut Ui, selected: bool) -> Response {
        crate::widgets::dressed!(self, ui, show_selected(selected));
        let enabled = self.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, selected))
    }

    fn build(self, ui: &mut Ui, selected: bool) -> Response {
        let id = self.id.unwrap_or_else(|| ui.make_id(("radio", &self.label)));
        let mut resp = ui.interact(id, self.sense);
        resp.changed = resp.clicked && !selected;
        let on = selected || resp.changed;
        ui.describe(id, Semantics::new(Role::Radio, &*self.label).toggled(on));
        let fill = ui.animate_bool(id.with("fill"), on, if on { Spring::new(0.3, 0.66) } else { Spring::new(0.22, 1.0) });
        // The dot comes a moment later and swings more.
        let dot = ui.animate_bool(id.with("dot"), on, if on { Spring::new(0.44, 0.5) } else { Spring::new(0.18, 1.0) });
        let size = BOX * 0.2 * row_scale(ui);
        let row = BoxRow { label: self.label, description: self.description, radius: BOX * 0.5, fill, style: self.style };
        row.show(ui, &resp, move |p, r, color| {
            if dot > 0.02 {
                p.circle(r.center(), size * dot, color);
            }
        });
        resp
    }
}

/// Several [radio buttons](Radio) for one choice. Tab enters and leaves the group, the
/// arrow keys move inside it.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, quality: &mut usize) {
/// RadioGroup::new(["Low", "Medium", "High"]).label("Quality").show(ui, quality);
/// # }
/// ```
pub struct RadioGroup {
    options: Vec<Arc<str>>,
    off: Vec<usize>,
    descriptions: Vec<Arc<str>>,
    label: Arc<str>,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}

impl RadioGroup {
    /// One radio button per option.
    pub fn new(options: impl IntoIterator<Item = impl Into<Arc<str>>>) -> Self {
        RadioGroup {
            options: options.into_iter().map(Into::into).collect(),
            off: Vec::new(),
            descriptions: Vec::new(),
            label: "".into(),
            enabled: true,
            id: None,
            style: RadioGroup::upright(),
        }
    }
    fn upright() -> Style {
        Style::column().gap(4.0).designed()
    }
    /// Name of the whole group for assistive technology.
    pub fn label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self
    }
    /// A quieter line below each option.
    pub fn descriptions(mut self, texts: impl IntoIterator<Item = impl Into<Arc<str>>>) -> Self {
        self.descriptions = texts.into_iter().map(Into::into).collect();
        self
    }
    /// These options are shown faintly and cannot be chosen.
    pub fn disabled_options(mut self, which: impl IntoIterator<Item = usize>) -> Self {
        self.off = which.into_iter().collect();
        self
    }
    /// Options side by side, wrapping when there is no room.
    pub fn horizontal(mut self) -> Self {
        self.style = self.style.turned(&RadioGroup::upright(), Style::row().gap_xy(20.0, 4.0).wrap());
        self
    }
    /// `selected` is the index of the chosen option; anything out of range selects none.
    pub fn show(mut self, ui: &mut Ui, selected: &mut usize) -> Response {
        crate::widgets::dressed!(self, ui, show(selected));
        let enabled = self.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, selected))
    }

    fn build(self, ui: &mut Ui, selected: &mut usize) -> Response {
        let id = self.id.unwrap_or_else(|| ui.make_id("radio-group"));
        let n = self.options.len();
        let mut resp = ui.interact(id, Sense::NONE);
        let option = |i: usize| id.with(("option", i));
        let at = ui.focused().and_then(|f| (0..n).find(|i| option(*i) == f));
        if let Some(i) = at
            && let Some(to) = arrow_target(ui, Some(i), n, true, |i| !self.off.contains(&i))
        {
            resp.changed = *selected != to;
            *selected = to;
            ui.focus(option(to));
        }
        let mut s = Semantics::new(Role::Group, &*self.label);
        if let Some(l) = self.options.get(*selected) {
            s = s.value(&**l);
        }
        ui.describe(id, s);
        ui.add(Node::new(id, self.style.scaled(row_scale(ui))), |ui| {
            // Only one of them is a stop for the Tab key.
            let usable = |i: &usize| !self.off.contains(i);
            let stop = Some(*selected).filter(|i| *i < n && usable(i)).or_else(|| (0..n).find(usable)).unwrap_or(0);
            let mut picked = None;
            for (i, label) in self.options.into_iter().enumerate() {
                let mut r = Radio::new(label).id(option(i));
                r.description = self.descriptions.get(i).cloned();
                r.sense = if i == stop { Sense::CLICK } else { Sense::TAP };
                r.enabled = !self.off.contains(&i);
                let r = r.show_selected(ui, i == *selected);
                if r.changed {
                    picked = Some(i);
                }
                if r.clicked {
                    ui.focus(r.id);
                }
                resp = resp.union(&r);
            }
            if let Some(i) = picked {
                *selected = i;
                ui.request_repaint();
            }
        });
        resp
    }
}

/// Where the arrow keys, Home and End lead from option `at` of `n`, passing over those that
/// cannot be used.
fn arrow_target(ui: &mut Ui, at: Option<usize>, n: usize, wrap: bool, usable: impl Fn(usize) -> bool) -> Option<usize> {
    let ok = |i: &usize| usable(*i);
    let (first, last) = ((0..n).find(ok)?, (0..n).rev().find(ok)?);
    let back = at.map_or(last, |i| (0..i.min(n)).rev().find(ok).unwrap_or(if wrap { last } else { first }));
    let forth = at.map_or(first, |i| (i + 1..n).find(ok).unwrap_or(if wrap { first } else { last }));
    let keys = [
        (Key::Left, back),
        (Key::Up, back),
        (Key::Right, forth),
        (Key::Down, forth),
        (Key::Home, first),
        (Key::End, last),
    ];
    keys.into_iter().filter(|(k, _)| ui.consume_key(Modifiers::NONE, *k)).last().map(|(_, to)| to)
}

// --- Segmented control -------------------------------------------------------

/// A row of options, one of which is chosen. The highlight is a drop of glass that flows
/// to the new option and can be dragged across all of them.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, view: &mut usize) {
/// Segmented::new(["Day", "Week", "Month"]).show(ui, view);
/// Segmented::new(["List", "Grid"]).icons([icons::LIST, icons::GRID]).hide_labels().show(ui, view);
/// # }
/// ```
pub struct Segmented {
    options: Vec<Arc<str>>,
    off: Vec<usize>,
    icons: Vec<Icon>,
    label: Arc<str>,
    hide_labels: bool,
    fit: bool,
    tinted: bool,
    size: ControlSize,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}

#[derive(Clone, Copy, Debug, Default)]
struct SegmentedState {
    /// Option the press began on.
    down: Option<usize>,
    /// Distance from the middle of the highlight to the pointer when it was grabbed.
    grab: f32,
    /// Width of the control in the last frame.
    width: f32,
}

impl Segmented {
    /// One segment per option.
    pub fn new(options: impl IntoIterator<Item = impl Into<Arc<str>>>) -> Self {
        Segmented {
            options: options.into_iter().map(Into::into).collect(),
            off: Vec::new(),
            icons: Vec::new(),
            label: "".into(),
            hide_labels: false,
            fit: false,
            tinted: false,
            size: ControlSize::Medium,
            enabled: true,
            id: None,
            style: Style::row(),
        }
    }
    /// One icon per option, in front of its label.
    pub fn icons(mut self, icons: impl IntoIterator<Item = Icon>) -> Self {
        self.icons = icons.into_iter().collect();
        self
    }
    /// Show only the icons. Options without an icon keep their label.
    pub fn hide_labels(mut self) -> Self {
        self.hide_labels = true;
        self
    }
    /// Name of the control for assistive technology.
    pub fn label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self
    }
    /// These options are shown faintly and cannot be chosen.
    pub fn disabled_options(mut self, which: impl IntoIterator<Item = usize>) -> Self {
        self.off = which.into_iter().collect();
        self
    }
    /// Every option as wide as its content. By default all are equally wide.
    pub fn fit(mut self) -> Self {
        self.fit = true;
        self
    }
    /// Highlight in the accent colour.
    pub fn tinted(mut self) -> Self {
        self.tinted = true;
        self
    }
    /// Height and text size.
    pub fn control_size(mut self, s: ControlSize) -> Self {
        self.size = s;
        self
    }
    /// For tight places.
    pub fn small(self) -> Self {
        self.control_size(ControlSize::Small)
    }
    /// For the main control of a view.
    pub fn large(self) -> Self {
        self.control_size(ControlSize::Large)
    }
    /// `selected` is the index of the chosen option; anything out of range selects none.
    pub fn show(mut self, ui: &mut Ui, selected: &mut usize) -> Response {
        crate::widgets::dressed!(self, ui, show(selected));
        let enabled = self.enabled && (self.options.is_empty() || (0..self.options.len()).any(|i| !self.off.contains(&i)));
        ui.disabled(!enabled, |ui| self.build(ui, selected))
    }

    fn build(self, ui: &mut Ui, selected: &mut usize) -> Response {
        let k = row_scale(ui);
        let inset = 3.0 * k;
        let id = self.id.unwrap_or_else(|| ui.make_id("segmented"));
        let n = self.options.len();
        let option = |i: usize| id.with(("option", i));
        let mut resp = ui.interact(id, Sense::CLICK | Sense::DRAG_SIDEWAYS);
        let mut s: SegmentedState = ui.state(id);

        // Middle and width of every option, relative to the control. Known from the
        // second frame on.
        let spots: Vec<(f32, f32)> = (0..n).map_while(|i| ui.rect_of(option(i))).map(|r| (r.center().x - resp.rect.x, r.w)).collect();
        let spots = if spots.len() == n { spots } else { Vec::new() };
        let off = &self.off;
        let nearest = |x: f32| (0..spots.len()).filter(|i| !off.contains(i)).min_by(|a, b| (spots[*a].0 - x).abs().total_cmp(&(spots[*b].0 - x).abs()));
        let under = |x: f32| match spots.iter().position(|(c, w)| (x - c).abs() <= w * 0.5) {
            Some(i) => Some(i).filter(|i| !off.contains(i)),
            None => nearest(x),
        };
        let x = resp.pointer.map_or(0.0, |p| p.x - resp.rect.x);

        let before = *selected;
        if resp.press_started {
            s.down = under(x);
            s.grab = if s.down == Some(*selected) { x - spots[*selected].0 } else { 0.0 };
        }
        if resp.clicked
            && let Some(i) = s.down
        {
            *selected = i;
        }
        // What begins on an option that cannot be chosen goes nowhere.
        let dragged = resp.dragged && s.down.is_some();
        if resp.drag_stopped
            && s.down.is_some()
            && let Some(i) = nearest(x - s.grab)
        {
            *selected = i;
        }
        if resp.focused
            && let Some(i) = arrow_target(ui, (*selected < n).then_some(*selected), n, false, |i| !off.contains(&i))
        {
            *selected = i;
        }
        resp.changed = *selected != before;
        if resp.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }

        // --- The highlight ---
        let chosen = spots.get(*selected).copied();
        let (kx, kw) = (id.with("x"), id.with("w"));
        let mut target = chosen;
        let mut spring = Spring::new(0.36, 0.76);
        if dragged && !spots.is_empty() {
            // Follow the pointer, with a width in between those of the neighbours.
            let (lo, hi) = (spots[0].0, spots[n - 1].0);
            let at = (x - s.grab).clamp(lo, hi.max(lo));
            let i = spots.partition_point(|(c, _)| *c < at).min(n - 1);
            let (a, b) = (spots[i.saturating_sub(1)], spots[i]);
            let part = if b.0 > a.0 { (at - a.0) / (b.0 - a.0) } else { 0.0 };
            target = Some((at + rubber(x - s.grab - at, 14.0 * k), lerp(a.1, b.1, part)));
            spring = Spring::new(0.12, 0.95);
        }
        let shown = ui.animate_bool(id.with("shown"), target.is_some() || (chosen.is_none() && *selected < n), Spring::SMOOTH);
        let mut highlight = None;
        if let Some((tx, tw)) = target {
            // A new size of the window is not a motion of its own.
            if s.width != resp.rect.w {
                ui.set_animation(kx, tx);
                ui.set_animation(kw, tw);
            }
            let ((cx, speed), w) = (follow(ui, kx, tx, dragged, spring, 600.0), ui.animate(kw, tw, spring));
            highlight = Some((cx, w, speed, (cx - tx).abs() > 6.0 * k));
        }
        s.width = resp.rect.w;
        let held = dragged || (resp.pressed && s.down.is_some() && s.down == Some(*selected)) || highlight.is_some_and(|h| h.3);
        let lift = ui.animate_bool(id.with("lift"), held, lift_spring(held));
        let over = (resp.hovered && !resp.dragged).then(|| under(x)).flatten();
        if !resp.pressed {
            s.down = None;
        }
        ui.set_state(id, s);

        let mut sem = Semantics::new(Role::Group, if self.label.is_empty() { "Options" } else { &*self.label });
        if let Some(l) = self.options.get(*selected) {
            sem = sem.value(&**l);
        }
        ui.describe(id, sem);

        // --- Drawing ---
        let t = ui.theme();
        let (h, pad, text_size, icon_size) = self.size.metrics(&t);
        let track = Glass {
            tint: t.glass_control.tint.lerp(t.fill, 0.5).fade(0.7),
            shadow: t.glass_control.shadow * 0.5,
            rim: t.glass_control.rim * 0.7,
            ..t.glass_control
        };
        // A grid makes the options equal without making long labels shorter than need be.
        let inner = if self.fit { Style::row() } else { Style::grid(n) };
        let mut style = self.style.height(h).padding(inset).justify(inner_justify(self.fit));
        (style.t.display, style.t.grid_template_columns) = (inner.t.display, inner.t.grid_template_columns);
        let radii = t.control_corners();
        let mut node = Node::new(id, style).glass(track, radii, GlassState::default());
        let hover = ui.animate_bool(id.with("hover"), resp.hovered, Spring::SMOOTH);
        if let Some((cx, w, speed, _)) = highlight {
            let tint = if self.tinted { t.accent.with_alpha(0.85) } else { Color::white(lerp(0.86, 0.22, t.dark)) };
            let rest = Glass { tint, glow: t.glass_control.glow + 0.2 * hover, ..t.glass_control };
            let mut clear = lens_glass(&t, 1.0);
            // It lies on words, which its rim must not reach when both are smaller.
            (clear.refraction, clear.bezel) = (clear.refraction * k, clear.bezel * k);
            if self.tinted {
                clear.tint = t.accent.with_alpha(0.16);
            }
            // One of a plain colour would hide the text if that went below it.
            let g = if rest.is_fill() { rest } else { rest.lerp(&clear, lift.clamp(0.0, 1.0)) };
            let dark = t.dark;
            node = node.paint(move |p, r| {
                let c = vec2(r.x + cx, r.center().y);
                let size = vec2(w, r.h - inset * 2.0) + vec2(8.0, 12.0) * (lift * k);
                let state = GlassState { amount: shown, touch: Some((c, lerp(0.2, 0.45, dark) * lift.clamp(0.0, 1.0))) };
                p.raised(|p| p.glass(drop_rect(c, size, speed, false), radii.inset(inset), &g, state));
            });
        }
        if resp.focus_visible {
            let c = t.focus;
            node = node.paint_over(move |p, r| focus_ring(p, r, radii, c));
        }
        let font = TextStyle { size: text_size - 0.5 * k, weight: 500, ..t.body.clone() };
        let on_highlight = if self.tinted { t.on_accent } else { t.text };
        ui.add(node, |ui| {
            for (i, label) in self.options.into_iter().enumerate() {
                let oid = option(i);
                let usable = !self.off.contains(&i);
                ui.describe(oid, Semantics { enabled: usable, ..Semantics::new(Role::Radio, &*label).toggled(i == *selected) });
                let hover = ui.animate_bool(oid.with("hover"), over == Some(i) && i != *selected, Spring::SMOOTH);
                let press = ui.animate_bool(oid.with("press"), s.down == Some(i) && i != *selected, Spring::TIGHT);
                // How much of this option the highlight covers.
                let cover = match (highlight, spots.get(i)) {
                    (Some((cx, w, ..)), Some((c, ow))) => {
                        let overlap = (cx + w * 0.5).min(c + ow * 0.5) - (cx - w * 0.5).max(c - ow * 0.5);
                        (overlap / ow.max(1.0)).clamp(0.0, 1.0) * shown
                    }
                    _ => 0.0,
                };
                // Under a clear drop the text is below the glass, so the drop bends it. At
                // rest it is on top and sharp.
                let above = if t.glass_control.is_fill() { cover } else { cover * (1.0 - lift.clamp(0.0, 1.0)) };
                let quiet = t.text_secondary.lerp(t.text, (hover * 0.8 + cover).min(1.0)).fade(1.0 - 0.3 * press);
                let draw = Segment { above, below: quiet, on: on_highlight };
                let icon = self.icons.get(i).copied();
                let text = !label.is_empty() && !(self.hide_labels && icon.is_some());
                let pad = if self.fit { pad } else { pad * 0.6 };
                let style = Style::row().gap(6.0 * k).padding((pad, 0.0)).height(h - inset * 2.0).justify(Justify::Center).min_width(0.0);
                let seen = if usable || !ui.is_enabled() { 1.0 } else { t.disabled_opacity };
                ui.add(Node::new(oid, style).scale(1.0 - 0.04 * press).opacity(seen), |ui| {
                    if let Some(icon) = icon {
                        let node = Node::new(oid.with("icon"), Style::row().size(icon_size, icon_size).shrink(0.0));
                        ui.leaf(node.paint(move |p, r| draw.paint(p, |p, c| p.icon(icon, r, c))));
                    }
                    if text {
                        let spec = TextSpec::new(label, font.clone()).ellipsis();
                        let node = Node::new(oid.with("label"), Style::row()).measure_text(spec.clone());
                        ui.leaf(node.paint(move |p, r| {
                            let l = p.layout_text(&spec, Some(r.w + 0.5));
                            let at = r.min() + vec2(0.0, ((r.h - l.size.y) * 0.5).max(0.0));
                            draw.paint(p, |p, c| p.text(&l, at, c));
                        }));
                    }
                });
            }
        });
        resp
    }
}

fn inner_justify(fit: bool) -> Justify {
    if fit { Justify::SpaceBetween } else { Justify::Start }
}

/// Text or icon of a segment: part of it is drawn below the highlight, the rest above.
#[derive(Clone, Copy)]
struct Segment {
    above: f32,
    below: Color,
    on: Color,
}

impl Segment {
    fn paint(self, p: &mut Painter, mut draw: impl FnMut(&mut Painter, Color)) {
        draw(p, self.below.fade(1.0 - self.above));
        if self.above > 0.0 {
            p.raised(|p| draw(p, self.on.fade(self.above)));
        }
    }
}

// --- Toggle buttons ----------------------------------------------------------

/// A glass button that stays lit until it is pressed again.
pub struct ToggleButton {
    label: Arc<str>,
    icon: Option<Icon>,
    icon_only: bool,
    size: ControlSize,
    radius: Option<f32>,
    tint: Option<Color>,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}

impl ToggleButton {
    /// A button with this label.
    pub fn new(label: impl Into<Arc<str>>) -> Self {
        ToggleButton {
            label: label.into(),
            icon: None,
            icon_only: false,
            size: ControlSize::Medium,
            radius: None,
            tint: None,
            enabled: true,
            id: None,
            style: Style::row().gap(8.0).justify(Justify::Center).shrink(0.0).designed(),
        }
    }
    /// A round button with only an icon. The label is for screen readers.
    pub fn icon_only(icon: Icon, label: impl Into<Arc<str>>) -> Self {
        ToggleButton { icon: Some(icon), icon_only: true, ..ToggleButton::new(label) }
    }
    /// Icon before the text.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// Colour while on; the accent colour by default.
    pub fn tint(mut self, c: Color) -> Self {
        self.tint = Some(c);
        self
    }
    /// Height and text size.
    pub fn control_size(mut self, s: ControlSize) -> Self {
        self.size = s;
        self
    }
    /// For tight places.
    pub fn small(self) -> Self {
        self.control_size(ControlSize::Small)
    }
    /// For the main control of a view.
    pub fn large(self) -> Self {
        self.control_size(ControlSize::Large)
    }
    /// Corner radius. Unless set it is that of the theme, which is fully round by default.
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }
    /// Show it. A click flips `on`.
    pub fn show(mut self, ui: &mut Ui, on: &mut bool) -> Response {
        crate::widgets::dressed!(self, ui, show(on));
        let enabled = self.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, on))
    }

    fn build(self, ui: &mut Ui, on: &mut bool) -> Response {
        let id = self.id.unwrap_or_else(|| ui.make_id(("toggle-button", &self.label)));
        let t = ui.theme();
        let mut resp = ui.interact(id, Sense::CLICK);
        if resp.clicked {
            *on = !*on;
            resp.changed = true;
        }
        ui.describe(id, Semantics::new(Role::Button, &*self.label).toggled(*on));
        if resp.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }
        let m = PressMotion::new(ui, &resp);
        let v = ui.animate_bool(id.with("on"), *on, Spring::SNAPPY).clamp(0.0, 1.0);
        let pop = icon_pop(ui, id, resp.changed);
        let (h, pad, text_size, icon_size) = self.size.metrics(&t);
        let radii = self.radius.map_or(t.control_corners(), Radii::all);
        let accent = self.tint.unwrap_or(t.accent);

        let mut glass = m.light(t.glass_control.lerp(&tinted_glass(t.glass_control, accent), v));
        // A lit button lies deeper in the surface.
        glass.shadow *= 1.0 - 0.45 * v;
        let k = row_scale(ui);
        let mut style = self.style.scaled(k).height(h);
        style = if self.icon_only { style.width(h) } else { style.padding((if self.icon.is_some() { pad - 3.0 * k } else { pad }, 0.0, pad, 0.0)) };
        let mut n = Node::new(id, style).scale(m.scale).glass(glass, radii, m.glass_state(&resp));
        if resp.focus_visible {
            let c = t.focus;
            n = n.paint_over(move |p, r| focus_ring(p, r, radii, c));
        }
        let fg = t.text.lerp(accent.on_color(), v);
        let font = TextStyle { size: text_size, ..t.body_strong.clone() };
        ui.add(n, |ui| {
            if let Some(i) = self.icon {
                let node = Node::new(id.with("icon"), Style::row().size(icon_size, icon_size).shrink(0.0)).scale(pop);
                ui.leaf(node.paint(move |p, r| p.icon(i, r, fg)));
            }
            if !self.icon_only {
                ui.text_node(id.with("label"), Style::row(), TextSpec::new(self.label, font).ellipsis(), fg);
            }
        });
        resp
    }
}

/// Scale of an icon that jumps a little when its toggle changes.
fn icon_pop(ui: &mut Ui, id: Id, now: bool) -> f32 {
    let id = id.with("pop");
    let v = ui.animate(id, 1.0, Spring::BOUNCY);
    if now {
        ui.impulse(id, 3.5);
    }
    v
}

/// Independent toggles side by side in one bar of glass, as for text formatting.
/// Neighbours that are on flow together into one drop.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, bold: &mut bool, italic: &mut bool) {
/// ToggleGroup::new().show(ui, |bar| {
///     bar.toggle(icons::BOLD, "Bold", bold);
///     bar.toggle(icons::ITALIC, "Italic", italic);
/// });
/// # }
/// ```
pub struct ToggleGroup {
    size: ControlSize,
    label: Arc<str>,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}

impl Default for ToggleGroup {
    fn default() -> Self {
        ToggleGroup::new()
    }
}

impl ToggleGroup {
    /// An empty bar.
    pub fn new() -> Self {
        ToggleGroup { size: ControlSize::Medium, label: "".into(), enabled: true, id: None, style: Style::row().gap(2.0).shrink(0.0).designed() }
    }
    /// Name of the bar for assistive technology.
    pub fn label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self
    }
    /// Height and text size.
    pub fn control_size(mut self, s: ControlSize) -> Self {
        self.size = s;
        self
    }
    /// Add the toggles inside `f`.
    pub fn show<R>(mut self, ui: &mut Ui, f: impl FnOnce(&mut ToggleGroupBar) -> R) -> R {
        crate::widgets::dressed!(self, ui, show(f));
        let enabled = self.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, f))
    }

    fn build<R>(self, ui: &mut Ui, f: impl FnOnce(&mut ToggleGroupBar) -> R) -> R {
        let id = self.id.unwrap_or_else(|| ui.make_id("toggle-group"));
        let (t, k) = (ui.theme(), row_scale(ui));
        if !self.label.is_empty() {
            ui.describe(id, Semantics::new(Role::Group, &*self.label));
        }
        let h = self.size.metrics(&t).0;
        let node = Node::new(id, self.style.scaled(k).height(h).padding((3.0 * k, 0.0))).glass(t.glass_control, t.control_corners(), GlassState::default());
        let bar = ui.rect_of(id).unwrap_or_default();
        ui.add(node, |ui| {
            ui.with_scope(id, |ui| {
                let mut g = ToggleGroupBar { ui, size: self.size, lit: Vec::new() };
                let r = f(&mut g);
                let lit = g.lit;
                // Drawn last but, being glass, below the icons of the same layer.
                let placed = lit.iter().filter_map(|(id, v)| ui.rect_of(*id).map(|r| (r.translate(-bar.min()), *v)));
                // Neighbours that are on and at rest are one long drop.
                let full = |v: f32| (v - 1.0).abs() < 0.01;
                let mut lit: Vec<(Rect, f32)> = Vec::new();
                for (r, v) in placed {
                    match lit.last_mut() {
                        Some((a, va)) if full(*va) && full(v) && r.x - a.right() < 6.0 * k => *a = a.union(&r),
                        _ => lit.push((r, v)),
                    }
                }
                let radii = t.control_corners().inset(3.0 * k);
                // Only the width overshoots, so that neighbours always meet at the same height.
                let mut drops: Vec<Blob> = lit
                    .iter()
                    .map(|(r, v)| (r, v, 1.0 - (1.0 - v.min(1.0)).powi(2)))
                    .map(|(r, v, tall)| Blob::new(Rect::from_center_size(r.center(), vec2(r.w * v, r.h * tall)), radii))
                    .collect();
                // On the way there they are joined by a bridge that fills up with them.
                for w in lit.windows(2) {
                    let ((a, va), (b, vb)) = (w[0], w[1]);
                    if b.x - a.right() < 6.0 * k {
                        let v = va.min(vb).clamp(0.0, 1.0);
                        let gap = rect(a.center().x, a.y, b.center().x - a.center().x, a.h);
                        drops.push(Blob::new(gap.expand2(0.0, -a.h * 0.5 * (1.0 - v * v * (3.0 - 2.0 * v))), Radii::ZERO));
                    }
                }
                drops.retain(|b| b.rect.h > 1.0);
                // Liquid while something moves; at rest the outline is a plain pill.
                let merge = 9.0 * k * lit.iter().map(|(_, v)| 1.0 - (2.0 * v.clamp(0.0, 1.0) - 1.0).abs()).fold(0.0, f32::max);
                let glass = Glass { shadow: t.glass_control.shadow * 0.6, ..tinted_glass(t.glass_control, t.accent) };
                let fill = Style::row().absolute(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
                ui.leaf(Node::new(id.with("drops"), fill).paint(move |p, r| {
                    p.raised(|p| {
                        for some in drops.chunks(16) {
                            let some: Vec<Blob> = some.iter().map(|b| Blob { rect: b.rect.translate(r.min()), ..*b }).collect();
                            p.glass_group(&some, merge, &glass, GlassState::default());
                        }
                    });
                }));
                r
            })
        })
    }
}

/// Adds toggles to a [`ToggleGroup`].
pub struct ToggleGroupBar<'a> {
    ui: &'a mut Ui,
    size: ControlSize,
    /// Every toggle and how far it is on.
    lit: Vec<(Id, f32)>,
}

impl ToggleGroupBar<'_> {
    /// One toggle. The label is for screen readers.
    pub fn toggle(&mut self, icon: Icon, label: impl Into<Arc<str>>, on: &mut bool) -> Response {
        let label = label.into();
        let ui = &mut *self.ui;
        let id = ui.make_id(("toggle", &label));
        let (t, k) = (ui.theme(), row_scale(ui));
        let (h, _, _, icon_size) = self.size.metrics(&t);
        let mut resp = ui.interact(id, Sense::CLICK);
        if resp.clicked {
            *on = !*on;
            resp.changed = true;
        }
        ui.describe(id, Semantics::new(Role::Button, &*label).toggled(*on));
        if resp.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }
        let m = PressMotion::new(ui, &resp);
        let v = ui.animate_bool(id.with("on"), *on, Spring::new(0.34, 0.68));
        let pop = icon_pop(ui, id, resp.changed);
        self.lit.push((id, v));
        let fg = t.text.lerp(t.on_accent, v.clamp(0.0, 1.0));
        let light = t.fill_hover.fade(m.hover * (1.0 - v.clamp(0.0, 1.0)) + m.press * 0.6);
        let (focus, ring, radii) = (resp.focus_visible, t.focus, t.control_corners().inset(3.0 * k));
        let node = Node::new(id, Style::row().size(h + 2.0 * k, h - 6.0 * k).justify(Justify::Center).shrink(0.0)).raised().paint(move |p, r| {
            p.rect(r, radii, light);
            if focus {
                p.stroke(r, radii, 2.0, ring);
            }
        });
        ui.add(node, |ui| {
            let node = Node::new(id.with("icon"), Style::row().size(icon_size, icon_size).shrink(0.0)).scale(pop * m.scale);
            ui.leaf(node.paint(move |p, r| p.icon(icon, r, fg)));
        });
        resp
    }
    /// A thin line between groups of toggles.
    pub fn separator(&mut self) {
        let id = self.ui.make_id("line");
        let (c, k) = (self.ui.theme().separator, row_scale(self.ui));
        self.ui.leaf(Node::new(id, Style::row().size(1.0, 18.0 * k).margin((4.0 * k, 0.0)).shrink(0.0)).paint(move |p, r| p.rect(r, 0.0, c)));
    }
}

impl Ui {
    /// An on/off switch behind a label. See [`Switch`].
    pub fn switch(&mut self, label: impl Into<Arc<str>>, on: &mut bool) -> Response {
        Switch::new(label).show(self, on)
    }
    /// A box to tick. See [`Checkbox`].
    pub fn checkbox(&mut self, label: impl Into<Arc<str>>, on: &mut bool) -> Response {
        Checkbox::new(label).show(self, on)
    }
    /// One of several options: selected while `value` equals `this`. See [`Radio`].
    pub fn radio<T: PartialEq + Clone>(&mut self, label: impl Into<Arc<str>>, value: &mut T, this: T) -> Response {
        Radio::new(label).show(self, value, this)
    }
    /// A button that stays lit until it is pressed again. See [`ToggleButton`].
    pub fn toggle_button(&mut self, label: impl Into<Arc<str>>, on: &mut bool) -> Response {
        ToggleButton::new(label).show(self, on)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Harness;

    const DT: f32 = 1.0 / 165.0;
    const REST: Spring = Spring::new(0.36, 0.76);

    /// One frame of something at `target`.
    fn step(t: &mut Harness, target: f32, held: bool) -> (f32, f32) {
        let mut out = (0.0, 0.0);
        t.step(DT, &mut |ui: &mut Ui| out = follow(ui, Id::new("thing"), target, held, REST, 600.0));
        out
    }

    #[test]
    fn what_is_held_stays_under_the_hand() {
        let mut t = Harness::new(100.0, 100.0);
        step(&mut t, 0.0, false);
        // 800 px per second for a while.
        let (mut target, mut at) = (0.0, 0.0);
        for _ in 0..80 {
            target += 800.0 * DT;
            at = step(&mut t, target, true).0;
        }
        let late = (target - at) / 800.0;
        assert!((0.0..0.012).contains(&late), "{late} s late");
    }

    #[test]
    fn what_is_touched_far_from_its_middle_does_not_jump() {
        let mut t = Harness::new(100.0, 100.0);
        step(&mut t, 0.0, false);
        let way: Vec<f32> = (0..60).map(|_| step(&mut t, 200.0, true).0).collect();
        let largest = way.windows(2).map(|w| w[1] - w[0]).fold(way[0], f32::max);
        assert!(largest < 50.0, "{largest} px in one picture");
        assert!((way[59] - 200.0).abs() < 0.5);
    }

    /// A mouse that reports less often than the screen shows pictures.
    #[test]
    fn small_jumps_of_a_mouse_do_not_make_glass_tremble() {
        let mut t = Harness::new(100.0, 100.0);
        step(&mut t, 0.0, false);
        let mut speeds = Vec::new();
        for i in 0..160 {
            let target = (i / 2) as f32 * 2.0 * 800.0 * DT;
            speeds.push(step(&mut t, target, true).1);
        }
        let (lo, hi) = speeds[100..].iter().fold((f32::MAX, 0.0f32), |(a, b), v| (a.min(*v), b.max(*v)));
        assert!(lo > 700.0 && hi < 900.0, "{lo} to {hi}");
    }

    #[test]
    fn what_was_let_go_comes_to_rest() {
        let mut t = Harness::new(100.0, 100.0);
        for i in 0..40 {
            step(&mut t, i as f32 * 5.0, true);
        }
        let mut out = (0.0, 0.0);
        let mut ui = |ui: &mut Ui| out = follow(ui, Id::new("thing"), 80.0, false, REST, 600.0);
        t.settle(&mut ui);
        assert_eq!(t.idle(20.0, &mut ui), 0);
        assert_eq!(out, (80.0, 0.0));
    }
}

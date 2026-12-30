//! Telling the user how things are: banners, key figures, empty states, facts and keys.

use super::button::icon_node;
use super::list::row_scale;
use super::{Button, Label, Tone, styled};
use crate::anim::{Easing, Spring};
use crate::color::{Color, Fill};
use crate::geom::{Edges, Radii, Rect, rect, vec2};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::input::CursorIcon;
use crate::paint::{GlassState, Shadow};
use crate::style::{Align, Justify, Len, Style, Styled};
use crate::text::{TextAlign, TextSpec, TextStyle};
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui};
use std::sync::Arc;
use taffy::prelude as tf;

/// How good or bad the news is. Used by [`Banner`] and [`Toast`](super::Toast).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StatusKind {
    #[default]
    Info,
    Success,
    Warning,
    Danger,
}

impl StatusKind {
    /// The colour of this kind in the current theme.
    pub fn color(self, ui: &Ui) -> Color {
        let t = ui.theme();
        match self {
            StatusKind::Info => t.accent,
            StatusKind::Success => t.success,
            StatusKind::Warning => t.warning,
            StatusKind::Danger => t.danger,
        }
    }
    /// The sign of this kind.
    pub fn icon(self) -> Icon {
        match self {
            StatusKind::Info => icons::INFO,
            StatusKind::Success => icons::SUCCESS,
            StatusKind::Warning => icons::WARNING,
            StatusKind::Danger => icons::ERROR,
        }
    }
}

// --- Banner --------------------------------------------------------------------

/// A message inside a page that stays until it is dealt with.
///
/// The response is `clicked` when the action was pressed and `changed` when the banner
/// was closed. Keep calling `show` while it is closed, so that its space can close up.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, open: &mut bool) {
/// let offline = Banner::warning("You are offline")
///     .text("Changes are kept on this device for now.")
///     .action("Try again")
///     .show(ui, open);
/// if offline.clicked() {
///     // reconnect
/// }
/// # }
/// ```
pub struct Banner {
    kind: StatusKind,
    title: Arc<str>,
    text: Option<Arc<str>>,
    action: Option<Arc<str>>,
    icon: Option<Icon>,
    closable: bool,
    id: Option<Id>,
    style: Style,
}
styled!(Banner);

impl Banner {
    /// A banner of any kind; see also the four shortcuts.
    pub fn new(kind: StatusKind, title: impl Into<Arc<str>>) -> Self {
        Banner { kind, title: title.into(), text: None, action: None, icon: None, closable: true, id: None, style: Style::column().shrink(0.0) }
    }
    /// Something worth knowing, in blue.
    pub fn info(title: impl Into<Arc<str>>) -> Self {
        Banner::new(StatusKind::Info, title)
    }
    /// Something that worked, in green.
    pub fn success(title: impl Into<Arc<str>>) -> Self {
        Banner::new(StatusKind::Success, title)
    }
    /// Something to look at, in orange.
    pub fn warning(title: impl Into<Arc<str>>) -> Self {
        Banner::new(StatusKind::Warning, title)
    }
    /// Something that failed, in red.
    pub fn danger(title: impl Into<Arc<str>>) -> Self {
        Banner::new(StatusKind::Danger, title)
    }
    /// Details below the title.
    pub fn text(mut self, t: impl Into<Arc<str>>) -> Self {
        self.text = Some(t.into());
        self
    }
    /// A button that helps.
    pub fn action(mut self, label: impl Into<Arc<str>>) -> Self {
        self.action = Some(label.into());
        self
    }
    /// Instead of the icon that belongs to the kind.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// Whether there is a cross to close it. On by default.
    pub fn closable(mut self, on: bool) -> Self {
        self.closable = on;
        self
    }
    /// Its identity. By default that comes from the order or label; set one when several look the same or come and go.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Make it, and what is in it, of another material than the rest. See
    /// [`Styled::material`](crate::style::Styled::material).
    pub fn material(self, m: impl Into<crate::material::Material>) -> Self {
        Styled::material(self, m)
    }
    /// The response is `clicked` when the action was pressed and `changed` when the banner was closed.
    pub fn show(mut self, ui: &mut Ui, open: &mut bool) -> Response {
        crate::widgets::dressed!(self, ui, show(open));
        let id = self.id.unwrap_or_else(|| ui.make_id("banner"));
        let mut resp = ui.interact(id, Sense::HOVER);
        let v = ui.animate_bool(id.with("open"), *open, if *open { Spring::new(0.38, 0.8) } else { Spring::new(0.28, 1.0) });
        if !*open && v < 0.004 {
            return resp;
        }
        ui.describe(id, Semantics::new(Role::Alert, &*self.title).value(self.text.as_deref().unwrap_or_default()));

        let color = self.kind.color(ui);
        let (t, k) = (ui.theme(), row_scale(ui));
        let content = id.with("content");
        let mut style = self.style;
        if v != 1.0 {
            // The glass itself gets lower; its content stays where it is and is cut off.
            let h = ui.rect_of(content).map_or(0.0, |r| r.h);
            let gap = ui.parent_gaps().y;
            let (m, p, part) = (sides(style.t.margin), sides(style.t.padding), v.min(1.0));
            let h = style.t.size.height.into_option().unwrap_or(h + p.top + p.bottom).max(px(style.t.min_size.height));
            style = style.height((h * v).max(0.0)).min_height(0.0).padding((p.left, p.top * part, p.right, p.bottom * part));
            style = style.margin((m.left, m.top * part, m.right, m.bottom * part - gap * (1.0 - part)));
        }
        let mut g = ui.card_glass();
        g.tint = if ui.on_glass() {
            color.with_alpha(if t.is_dark() { 0.24 } else { 0.16 })
        } else {
            g.tint.with_alpha(0.62).lerp(color.with_alpha(0.62), if t.is_dark() { 0.26 } else { 0.18 })
        };
        let n = Node::new(id, style)
            .glass(g, t.radius_md + 2.0 * k, GlassState { amount: v.clamp(0.0, 1.0), touch: None })
            .opacity((v * 1.6).clamp(0.0, 1.0))
            .scale(0.96 + 0.04 * v)
            .origin(0.5, 0.0)
            .inert(!*open);
        let edge = color.with_alpha(0.55);
        let radius = t.radius_md + 2.0 * k;
        let n = n.paint(move |p, r| p.stroke(r, radius, 1.0, Fill::vertical(edge, edge.fade(0.35))));

        // Beside the text there is only room for the button in a wide banner.
        let wide = resp.rect.w >= 420.0 * k;
        let ink = if t.is_dark() { color.lighten(0.42) } else { color.darken(0.18) };
        ui.add(n, |ui| {
            let clip = Node::new(id.with("clip"), Style::column().height(Len::FULL)).clip(radius);
            ui.add(clip, |ui| {
                let row = Style::row().align(Align::Start).gap(12.0 * k).padding((14.0 * k, 12.0 * k, 10.0 * k, 12.0 * k)).shrink(0.0);
                ui.add(Node::new(content, row).opacity(v.clamp(0.0, 1.0)), |ui| {
                    ui.with_scope(id.with("scope"), |ui| {
                        // Centred on the first line.
                        super::column().padding((0.0, 4.0 * k, 0.0, 0.0)).shrink(0.0).show(ui, |ui| icon_node(ui, self.icon.unwrap_or(self.kind.icon()), 20.0 * k, ink));
                        let mut action = None;
                        let button = |ui: &mut Ui, l: Arc<str>| Button::new(l).small().show(ui).clicked();
                        super::column().gap(2.0 * k).grow(1.0).padding((0.0, 4.0 * k, 0.0, 4.0 * k)).show(ui, |ui| {
                            Label::new(self.title).font(t.body_strong.clone()).show(ui);
                            if let Some(text) = self.text {
                                Label::new(text).text_size(13.0 * k).tone(Tone::Secondary).show(ui);
                            }
                            if let Some(l) = self.action {
                                if wide {
                                    action = Some(l);
                                } else {
                                    super::row().padding((0.0, 8.0 * k, 0.0, 2.0 * k)).show(ui, |ui| resp.clicked |= button(ui, l));
                                }
                            }
                        });
                        if let Some(l) = action {
                            resp.clicked |= button(ui, l);
                        }
                        if self.closable && Button::icon_only(icons::CLOSE, "Close").small().plain().show(ui).clicked() {
                            *open = false;
                            resp.changed = true;
                        }
                    })
                });
            });
        });
        resp
    }
}

/// A length of a style in pixels. One that depends on the space around counts as none.
fn px(v: impl Into<tf::LengthPercentageAuto>) -> f32 {
    v.into().resolve_to_option(0.0, |_, _| 0.0).unwrap_or(0.0)
}
/// The same for a margin or a padding.
fn sides(r: tf::Rect<impl Into<tf::LengthPercentageAuto>>) -> Edges {
    Edges::new(px(r.left), px(r.top), px(r.right), px(r.bottom))
}

// --- CountUp -------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
struct CountState {
    from: f64,
    to: f64,
    /// Goes up with every new target, to start a new animation.
    run: u32,
}

type NumberFormat = Arc<dyn Fn(f64) -> String>;

/// A number that runs from its old value to the new one.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, revenue: f64) {
/// CountUp::new(revenue).prefix("$").decimals(2).show(ui);
/// # }
/// ```
pub struct CountUp {
    value: f64,
    from: f64,
    decimals: usize,
    prefix: Arc<str>,
    suffix: Arc<str>,
    format: Option<NumberFormat>,
    secs: f32,
    font: Option<TextStyle>,
    tone: Tone,
    align: TextAlign,
    id: Option<Id>,
    style: Style,
}
styled!(CountUp);

impl CountUp {
    /// Runs to this number, and on to the next one when it changes.
    pub fn new(value: f64) -> Self {
        CountUp {
            value,
            from: 0.0,
            decimals: 0,
            prefix: "".into(),
            suffix: "".into(),
            format: None,
            secs: 0.9,
            font: None,
            tone: Tone::Primary,
            align: TextAlign::Start,
            id: None,
            style: Style::row(),
        }
    }
    /// Where to start when it is shown for the first time. 0 unless set; the value itself
    /// means no animation.
    pub fn from(mut self, v: f64) -> Self {
        self.from = v;
        self
    }
    /// Digits after the point, at most 9.
    pub fn decimals(mut self, n: usize) -> Self {
        self.decimals = n.min(9);
        self
    }
    /// Put before the number, for example a currency.
    pub fn prefix(mut self, s: impl Into<Arc<str>>) -> Self {
        self.prefix = s.into();
        self
    }
    /// Put after the number, for example a unit.
    pub fn suffix(mut self, s: impl Into<Arc<str>>) -> Self {
        self.suffix = s.into();
        self
    }
    /// Write the number yourself, for example as "1.2 k" or as a time.
    pub fn format(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Some(Arc::new(f));
        self
    }
    /// Seconds the change takes. 0.9 unless set.
    pub fn duration(mut self, secs: f32) -> Self {
        self.secs = if secs.is_finite() { secs.max(0.0) } else { 0.9 };
        self
    }
    /// The large title font unless set.
    pub fn font(mut self, f: TextStyle) -> Self {
        self.font = Some(f);
        self
    }
    /// The colour of the text.
    pub fn tone(mut self, t: Tone) -> Self {
        self.tone = t;
        self
    }
    /// Where the number stands when there is more room than it needs.
    pub fn text_align(mut self, a: TextAlign) -> Self {
        self.align = a;
        self
    }
    /// Its identity. By default that comes from the order or label; set one when several look the same or come and go.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    fn write(&self, v: f64) -> String {
        if !v.is_finite() {
            return "\u{2013}".into();
        }
        match &self.format {
            Some(f) => f(v),
            None => format!("{}{}{}", self.prefix, group_digits(v, self.decimals), self.suffix),
        }
    }

    /// Screen readers and tests see the final number right away.
    pub fn show(mut self, ui: &mut Ui) {
        crate::widgets::dressed!(self, ui, show());
        let id = self.id.unwrap_or_else(|| ui.make_id("count-up"));
        let old: Option<CountState> = ui.state(id);
        let t_of = |s: &CountState| id.with(("t", s.run));
        let curve = Easing::OutQuint;
        let mut s = match old {
            Some(s) => s,
            None => CountState { from: if self.from.is_finite() { self.from } else { 0.0 }, to: self.value, run: 0 },
        };
        if s.to != self.value && !(s.to.is_nan() && self.value.is_nan()) {
            // Go on from whatever is shown right now.
            let k = ui.tween_from(t_of(&s), 0.0, 1.0, self.secs, curve) as f64;
            let now = s.from + (s.to - s.from) * k;
            s = CountState { from: if now.is_finite() { now } else { self.value }, to: self.value, run: s.run.wrapping_add(1) };
        }
        ui.set_state(id, Some(s));
        let k = ui.tween_from(t_of(&s), 0.0, 1.0, self.secs, curve) as f64;
        let shown = if k >= 1.0 || !s.to.is_finite() { s.to } else { s.from + (s.to - s.from) * k };

        let end: Arc<str> = self.write(s.to).into();
        let text: Arc<str> = if k >= 1.0 { end.clone() } else { self.write(shown).into() };
        ui.describe(id, Semantics::new(Role::Label, &*end));
        let font = self.font.clone().unwrap_or_else(|| ui.theme().title1.clone());
        let color = self.tone.color(ui);
        let align = self.align;
        // Room for the final number from the start, so that the neighbours keep still.
        let size = ui.layout_text(&TextSpec::new(end, font.clone()), None).size;
        let spec = TextSpec::new(text, font);
        let pad = sides(self.style.t.padding);
        ui.leaf(Node::new(id, self.style).content_size(vec2(size.x.ceil(), size.y)).paint(move |p, r| {
            let r = r.inset(pad);
            let mut l = p.layout_text(&spec, None);
            // Long numbers in a narrow box get smaller rather than cut off.
            let k = (r.w / l.size.x.max(1.0)).min(1.0);
            if k < 0.995 {
                let mut small = spec.clone();
                small.style.size *= k;
                l = p.layout_text(&small, None);
            }
            let x = match align {
                TextAlign::Start => 0.0,
                TextAlign::Center => (r.w - l.size.x) * 0.5,
                TextAlign::End => r.w - l.size.x,
            };
            p.text(&l, r.min() + vec2(x, (r.h - l.size.y) * 0.5), color);
        }));
    }
}

/// `1234567.891` with one decimal is `1,234,567.9`.
fn group_digits(v: f64, decimals: usize) -> String {
    let s = format!("{:.*}", decimals, v.abs());
    let (whole, rest) = s.split_at(s.find('.').unwrap_or(s.len()));
    let mut out = String::with_capacity(s.len() + s.len() / 3 + 1);
    // No minus in front of something that is rounded to zero.
    if v < 0.0 && s.bytes().any(|b| (b'1'..=b'9').contains(&b)) {
        out.push('\u{2212}');
    }
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out + rest
}

// --- Stat ----------------------------------------------------------------------

/// A key figure: a label, a large number that counts up and how much it changed.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// Stat::new("Revenue", 128_430.0).prefix("$").delta(12.5).show(ui);
/// // with something below the number, a small chart for example
/// Stat::new("Latency", 42.0).suffix(" ms").delta(-8.0).lower_is_better().show_with(ui, |ui| ui.caption("last 24 hours"));
/// # }
/// ```
pub struct Stat {
    label: Arc<str>,
    number: CountUp,
    icon: Option<Icon>,
    delta: Option<f64>,
    delta_suffix: Arc<str>,
    note: Option<Arc<str>>,
    lower_is_better: bool,
    style: Style,
}
styled!(Stat);

impl Stat {
    /// What is counted, and how much of it.
    pub fn new(label: impl Into<Arc<str>>, value: f64) -> Self {
        Stat {
            label: label.into(),
            number: CountUp::new(value),
            icon: None,
            delta: None,
            delta_suffix: "%".into(),
            note: None,
            lower_is_better: false,
            style: Style::column().gap(4.0).designed(),
        }
    }
    /// Shown before the label.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// See [`CountUp::prefix`].
    pub fn prefix(mut self, s: impl Into<Arc<str>>) -> Self {
        self.number = self.number.prefix(s);
        self
    }
    /// See [`CountUp::suffix`].
    pub fn suffix(mut self, s: impl Into<Arc<str>>) -> Self {
        self.number = self.number.suffix(s);
        self
    }
    /// See [`CountUp::decimals`].
    pub fn decimals(mut self, n: usize) -> Self {
        self.number = self.number.decimals(n);
        self
    }
    /// See [`CountUp::format`].
    pub fn format(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.number = self.number.format(f);
        self
    }
    /// Change since last time, shown with an arrow. In percent unless
    /// [`Stat::delta_suffix`] says otherwise.
    pub fn delta(mut self, d: f64) -> Self {
        self.delta = Some(d);
        self
    }
    /// Put after the change instead of the percent sign.
    pub fn delta_suffix(mut self, s: impl Into<Arc<str>>) -> Self {
        self.delta_suffix = s.into();
        self
    }
    /// Quiet words after the change, such as "vs. last month".
    pub fn note(mut self, s: impl Into<Arc<str>>) -> Self {
        self.note = Some(s.into());
        self
    }
    /// A falling number is good news.
    pub fn lower_is_better(mut self) -> Self {
        self.lower_is_better = true;
        self
    }

    /// Draws no background; put it into a card.
    pub fn show(mut self, ui: &mut Ui) {
        crate::widgets::dressed!(self, ui, show());
        self.build(ui, None::<fn(&mut Ui)>);
    }
    /// With something of your own below the number.
    pub fn show_with(mut self, ui: &mut Ui, slot: impl FnOnce(&mut Ui)) {
        crate::widgets::dressed!(self, ui, show_with(slot));
        self.build(ui, Some(slot));
    }

    fn build(self, ui: &mut Ui, slot: Option<impl FnOnce(&mut Ui)>) {
        let id = ui.make_id(("stat", &self.label));
        ui.describe(id, Semantics::new(Role::Group, &*self.label).value(self.number.write(self.number.value)));
        let (t, k) = (ui.theme(), row_scale(ui));
        ui.add(Node::new(id, self.style.scaled(k)), |ui| {
            ui.with_scope(id.with("scope"), |ui| {
                super::row().gap(6.0 * k).show(ui, |ui| {
                    if let Some(i) = self.icon {
                        icon_node(ui, i, 15.0 * k, t.text_secondary);
                    }
                    let font = TextStyle { size: 13.0 * k, ..t.body.clone() };
                    ui.text_node(id.with("name"), Style::row().min_width(0.0), TextSpec::new(self.label, font).ellipsis(), t.text_secondary);
                });
                let has_note = self.note.is_some();
                self.number.id(id.with("number")).show(ui);
                if self.delta.is_some() || has_note {
                    super::row().gap(7.0 * k).padding((0.0, 2.0 * k, 0.0, 0.0)).show(ui, |ui| {
                        if let Some(d) = self.delta {
                            delta_pill(ui, id.with("delta"), d, &self.delta_suffix, self.lower_is_better);
                        }
                        if let Some(n) = self.note {
                            Label::new(n).font(t.caption.clone()).tone(Tone::Secondary).ellipsis().min_width(0.0).show(ui);
                        }
                    });
                }
                if let Some(f) = slot {
                    ui.add(Node::new(id.with("slot"), Style::column().padding((0.0, 6.0 * k, 0.0, 0.0))), f);
                }
            })
        });
    }
}

/// An arrow and a percentage, green for good and red for bad news.
fn delta_pill(ui: &mut Ui, id: Id, d: f64, suffix: &str, lower_is_better: bool) {
    let d = if d.is_finite() { d } else { 0.0 };
    let (t, k) = (ui.theme(), row_scale(ui));
    // What rounds to zero has not changed.
    let flat = d.abs() < 0.05;
    let up = d > 0.0;
    let color = match (flat, up != lower_is_better) {
        (true, _) => t.text_secondary,
        (false, true) => t.success,
        (false, false) => t.danger,
    };
    let color = ui.animate_color(id.with("color"), color, Spring::SMOOTH);
    // Turns over instead of being replaced.
    let turn = ui.animate(id.with("turn"), if flat { 0.0 } else if up { -0.62 } else { 0.62 }, Spring::BOUNCY);
    let digits = if d.abs() >= 100.0 || d.abs().fract() < 0.05 { 0 } else { 1 };
    let text: Arc<str> = format!("{}{}{suffix}", if up && !flat { "+" } else { "" }, group_digits(if flat { 0.0 } else { d }, digits)).into();
    ui.describe(id, Semantics::new(Role::Label, &*text));
    // On dark the pill is a deeper shade, so that it also reads over an orange or green wallpaper.
    let (ink, back) = if t.is_dark() {
        (color.lighten(0.40), color.darken(0.62).with_alpha(0.46 * color.a))
    } else {
        (color.darken(0.16), color.with_alpha(0.16 * color.a))
    };
    let style = Style::row().gap(3.0 * k).padding((5.0 * k, 0.0, 8.0 * k, 0.0)).height(20.0 * k).shrink(0.0);
    let n = Node::new(id, style).paint(move |p, r| p.rect(r, Radii::PILL, back));
    ui.add(n, |ui| {
        ui.leaf(Node::new(id.with("arrow"), Style::row().size(13.0 * k, 13.0 * k).shrink(0.0)).paint(move |p, r| p.icon_rotated(icons::ARROW_RIGHT, r, ink, turn)));
        ui.text_node(id.with("text"), Style::row(), TextSpec::new(text, TextStyle::new(12.0 * k, 600)), ink);
    });
}

// --- EmptyState ----------------------------------------------------------------

/// What to show where a list has nothing in it: what this place is for and what to do.
/// The response is `clicked` when the action was pressed.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// let add = EmptyState::new(icons::IMAGE, "No photos yet")
///     .text("Drop pictures here or choose some.")
///     .action("Choose photos")
///     .show(ui);
/// # }
/// ```
pub struct EmptyState {
    icon: Icon,
    title: Arc<str>,
    text: Option<Arc<str>>,
    action: Option<Arc<str>>,
    action_icon: Option<Icon>,
    style: Style,
}
styled!(EmptyState);

impl EmptyState {
    /// What belongs here, and the news that there is none of it.
    pub fn new(icon: Icon, title: impl Into<Arc<str>>) -> Self {
        EmptyState {
            icon,
            title: title.into(),
            text: None,
            action: None,
            action_icon: None,
            style: Style::column().align(Align::Center).justify(Justify::Center).gap(6.0).padding((16.0, 28.0)).designed(),
        }
    }
    /// What the user can do about it.
    pub fn text(mut self, t: impl Into<Arc<str>>) -> Self {
        self.text = Some(t.into());
        self
    }
    /// The button that fills the place.
    pub fn action(mut self, label: impl Into<Arc<str>>) -> Self {
        self.action = Some(label.into());
        self
    }
    /// Shown on that button.
    pub fn action_icon(mut self, i: Icon) -> Self {
        self.action_icon = Some(i);
        self
    }

    /// The response is `clicked` when the action was pressed.
    pub fn show(mut self, ui: &mut Ui) -> Response {
        crate::widgets::dressed!(self, ui, show());
        let id = ui.make_id(("empty", &self.title));
        let mut resp = ui.interact(id, Sense::HOVER);
        ui.describe(id, Semantics::new(Role::Group, &*self.title).value(self.text.as_deref().unwrap_or_default()));
        let (t, k) = (ui.theme(), row_scale(ui));
        // Arrives from the icon downwards, a moment apart.
        let stage = |ui: &mut Ui, i: usize| {
            let delay = 0.05 * i as f32;
            let on = ui.tween_from(id.with(("wait", i)), 0.0, 1.0, delay, Easing::Linear) >= 1.0;
            ui.animate_from(id.with(("stage", i)), 0.0, if on { 1.0 } else { 0.0 }, if i == 0 { Spring::new(0.5, 0.6) } else { Spring::new(0.4, 0.9) })
        };
        let part = |v: f32, key: &str| Node::new(id.with(key), Style::column().align(Align::Center).shrink(0.0)).opacity(v.clamp(0.0, 1.0)).offset(vec2(0.0, 10.0 * k * (1.0 - v)));
        ui.add(Node::new(id, self.style.scaled(k)), |ui| {
            ui.with_scope(id.with("scope"), |ui| {
                let v = stage(ui, 0);
                let icon = self.icon;
                let (fill, fg, line) = (t.fill, t.text_secondary, t.outline);
                let style = Style::row().size(72.0 * k, 72.0 * k).margin((0.0, 0.0, 0.0, 10.0 * k)).shrink(0.0);
                ui.leaf(Node::new(id.with("icon"), style).scale(0.6 + 0.4 * v).opacity(v.clamp(0.0, 1.0)).paint(move |p, r| {
                    // Two rings that get fainter, like something calling into the room.
                    p.stroke(r.expand(14.0 * k), Radii::PILL, 1.0, line.fade(0.30));
                    p.stroke(r.expand(6.0 * k), Radii::PILL, 1.0, line.fade(0.55));
                    p.rect(r, Radii::PILL, Fill::vertical(fill.fade(1.7), fill.fade(0.8)));
                    p.stroke(r, Radii::PILL, 1.0, Fill::vertical(line.fade(1.5), line.fade(0.4)));
                    p.icon(icon, r.centered_square(32.0 * k), fg);
                }));
                let v = stage(ui, 1);
                ui.add(part(v, "title"), |ui| {
                    Label::new(self.title).font(t.title3.clone()).text_align(TextAlign::Center).show(ui);
                });
                if let Some(text) = self.text {
                    let v = stage(ui, 2);
                    ui.add(part(v, "text"), |ui| {
                        Label::new(text).tone(Tone::Secondary).text_align(TextAlign::Center).max_width(320.0 * k).show(ui);
                    });
                }
                if let Some(label) = self.action {
                    let v = stage(ui, 3);
                    ui.add(part(v, "action"), |ui| {
                        ui.space(10.0 * k);
                        let mut b = Button::new(label).prominent();
                        if let Some(i) = self.action_icon {
                            b = b.icon(i);
                        }
                        resp.clicked = b.show(ui).clicked();
                    });
                }
            })
        });
        resp
    }
}

// --- KeyValue ------------------------------------------------------------------

/// One fact: what it is on the left, its value on the right.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// ui.key_value("Version", "1.4.2");
/// KeyValue::new("Checksum", "9f86d081884c7d65").mono().copyable().show(ui);
/// # }
/// ```
pub struct KeyValue {
    key: Arc<str>,
    value: Arc<str>,
    icon: Option<Icon>,
    tone: Tone,
    mono: bool,
    copyable: bool,
    id: Option<Id>,
    style: Style,
}
styled!(KeyValue);

impl KeyValue {
    /// A name on the left and its value on the right.
    pub fn new(key: impl Into<Arc<str>>, value: impl Into<Arc<str>>) -> Self {
        let style = Style::row().gap(12.0).min_height(32.0).padding((0.0, 5.0)).designed();
        KeyValue { key: key.into(), value: value.into(), icon: None, tone: Tone::Primary, mono: false, copyable: false, id: None, style }
    }
    /// Shown before the key.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// Colour of the value.
    pub fn tone(mut self, t: Tone) -> Self {
        self.tone = t;
        self
    }
    /// Write the value with letters of equal width.
    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }
    /// A click copies the value.
    pub fn copyable(mut self) -> Self {
        self.copyable = true;
        self
    }
    /// Its identity. By default that comes from the order or label; set one when several look the same or come and go.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// The response is `clicked` when a copyable value was copied.
    pub fn show(mut self, ui: &mut Ui) -> Response {
        crate::widgets::dressed!(self, ui, show());
        let id = self.id.unwrap_or_else(|| ui.make_id(("key-value", &self.key)));
        let resp = ui.interact(id, if self.copyable { Sense::CLICK } else { Sense::HOVER });
        let role = if self.copyable { Role::Button } else { Role::Label };
        ui.describe(id, Semantics::new(role, &*self.key).value(&*self.value));
        let (t, k) = (ui.theme(), row_scale(ui));
        let copied = id.with("copied");
        if self.copyable {
            if resp.clicked {
                ui.copy_text(&*self.value);
                ui.set_state(copied, Some(ui.time()));
            }
            if resp.hovered {
                ui.set_cursor(CursorIcon::Pointer);
            }
        }
        // A tick for a moment after copying.
        let since = ui.state::<Option<f64>>(copied).map(|at| (ui.time() - at) as f32);
        let done = since.is_some_and(|s| s < 1.4);
        if let Some(s) = since.filter(|_| done) {
            ui.request_repaint_after(1.41 - s);
        }
        let hover = ui.animate_bool(id.with("hover"), (resp.hovered || resp.focus_visible || done) && self.copyable, Spring::SMOOTH).clamp(0.0, 1.0);
        let press = ui.animate_bool(id.with("press"), resp.pressed, Spring::TIGHT).clamp(0.0, 1.0);
        let tick = ui.animate_bool(id.with("tick"), done, Spring::new(0.3, 0.6));
        let focus = resp.focus_visible.then_some(t.focus);
        let (fill, fg, ok) = (t.fill, t.text_secondary, t.success);
        let n = Node::new(id, self.style.scaled(k)).paint(move |p, r| {
            let r = r.expand2(8.0 * k, 0.0);
            p.rect(r, 9.0 * k, fill.fade(hover * (0.8 + 0.6 * press)));
            if let Some(c) = focus {
                p.stroke(r, 9.0 * k, 2.0, c);
            }
        });
        ui.add(n, |ui| {
            if let Some(i) = self.icon {
                icon_node(ui, i, 16.0 * k, t.text_secondary);
            }
            // The key gives way last, but it may not push the value out.
            let key = Style::row().shrink(0.5).min_width(0.0);
            ui.text_node(id.with("key"), key, TextSpec::new(self.key, t.body.clone()).ellipsis(), t.text_secondary);
            let mut font = if self.mono { t.mono.clone() } else { t.body.clone() };
            font.weight = font.weight.max(500);
            let value = TextSpec::new(self.value, font).ellipsis().align(TextAlign::End);
            let color = self.tone.color(ui);
            // The copy sign slides in and pushes the value a little.
            super::row().gap(0.0).grow(1.0).justify(Justify::End).show(ui, |ui| {
                ui.text_node(id.with("value"), Style::row().min_width(0.0), value, color);
                if self.copyable {
                    ui.leaf(Node::new(id.with("copy"), Style::row().size(22.0 * k * hover, 16.0 * k).shrink(0.0)).opacity(hover).paint(move |p, r| {
                        let r = rect(r.right() - 15.0 * k, r.y + 0.5 * k, 15.0 * k, 15.0 * k);
                        let v = tick.clamp(0.0, 1.0);
                        p.icon(icons::COPY, r.scale_about(r.center(), 1.0 - 0.4 * v), fg.fade(1.0 - v));
                        p.icon(icons::CHECK, r.scale_about(r.center(), 0.5 + 0.6 * tick), ok.fade(v));
                    }));
                }
            });
        });
        resp
    }
}

// --- Kbd -----------------------------------------------------------------------

/// Key caps for a shortcut: `Kbd::new("Ctrl+Shift+K")`.
///
/// Names of arrow keys, Enter and the like become their signs.
pub struct Kbd {
    keys: Vec<Arc<str>>,
    pressed: bool,
    small: bool,
    style: Style,
}
styled!(Kbd);

impl Kbd {
    /// Keys joined by `+`. A plus key itself is written last, as in `Ctrl++`.
    pub fn new(shortcut: impl AsRef<str>) -> Self {
        let s = shortcut.as_ref().trim();
        let (s, plus) = match s.strip_suffix('+') {
            Some(rest) => (rest.strip_suffix('+').unwrap_or(rest), true),
            None => (s, false),
        };
        let mut keys: Vec<Arc<str>> = s.split('+').map(str::trim).filter(|k| !k.is_empty()).map(key_sign).collect();
        if plus {
            keys.push("+".into());
        }
        Kbd { keys, pressed: false, small: false, style: Style::row().gap(4.0).shrink(0.0).designed() }
    }
    /// Draw the caps pushed down, for example while the keys are held.
    pub fn pressed(mut self, on: bool) -> Self {
        self.pressed = on;
        self
    }
    /// For menus and tooltips.
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }

    /// Draws one key cap after the other.
    pub fn show(mut self, ui: &mut Ui) {
        crate::widgets::dressed!(self, ui, show());
        let id = ui.make_id("kbd");
        ui.describe(id, Semantics::new(Role::Label, self.keys.join("+")));
        let t = ui.theme();
        let down = ui.animate_bool(id.with("down"), self.pressed, Spring::TIGHT).clamp(0.0, 1.2);
        let k = row_scale(ui);
        let (h, size) = if self.small { (18.0 * k, 10.5 * k) } else { (23.0 * k, 12.0 * k) };
        let dark = t.is_dark();
        // A lip below the cap makes it look like something to press.
        let (cap, lip, edge) = if dark {
            (Fill::vertical(Color::white(0.20), Color::white(0.12)), Color::black(0.38), Color::white(0.22))
        } else {
            (Fill::vertical(Color::white(0.92), Color::white(0.66)), Color::rgba(0.05, 0.06, 0.1, 0.26), Color::rgba(0.05, 0.06, 0.1, 0.13))
        };
        ui.add(Node::new(id, self.style.scaled(k)), |ui| {
            for (i, key) in self.keys.into_iter().enumerate() {
                let font = TextStyle::new(size, 600).line_height(1.0);
                let spec = TextSpec::new(key, font);
                let w = ui.layout_text(&spec, None).size.x;
                let style = Style::row().size((w + h * 0.52).max(h), h + 2.0 * k).shrink(0.0);
                let fg = t.text.fade(0.88);
                ui.leaf(Node::new(id.with(i), style).paint(move |p, r| {
                    let radius = h * 0.28;
                    let top: Rect = rect(r.x, r.y + 1.5 * k * down, r.w, h);
                    p.rect(rect(r.x, r.y + 2.0 * k, r.w, h), radius, lip.fade(1.0 - 0.5 * down));
                    p.shadow(top, radius, Shadow::new(Color::black(0.16), 4.0, 2.0));
                    p.rect(top, radius, if dark { Color::hex(0x3A3B44).with_alpha(0.55) } else { Color::white(0.55) });
                    p.rect(top, radius, cap);
                    p.stroke(top, radius, 1.0 / p.scale_factor(), Fill::vertical(edge.fade(1.4), edge.fade(0.7)));
                    p.text_centered(&spec, top, fg);
                }));
            }
        });
    }
}

fn key_sign(k: &str) -> Arc<str> {
    match k.to_ascii_lowercase().as_str() {
        "up" => "↑".into(),
        "down" => "↓".into(),
        "left" => "←".into(),
        "right" => "→".into(),
        "enter" | "return" => "↵".into(),
        "backspace" => "⌫".into(),
        "escape" => "Esc".into(),
        "delete" => "Del".into(),
        "cmd" | "command" => "⌘".into(),
        _ if k.chars().count() == 1 => k.to_uppercase().into(),
        _ => k.into(),
    }
}

impl Ui {
    /// One fact: `ui.key_value("Version", "1.4.2")`.
    pub fn key_value(&mut self, key: impl Into<Arc<str>>, value: impl Into<Arc<str>>) -> Response {
        KeyValue::new(key, value).show(self)
    }
    /// Key caps: `ui.kbd("Ctrl+K")`.
    pub fn kbd(&mut self, shortcut: impl AsRef<str>) {
        Kbd::new(shortcut).show(self);
    }
    /// A number that counts to its new value when it changes.
    pub fn count_up(&mut self, value: f64) {
        CountUp::new(value).show(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_are_grouped() {
        for (v, d, s) in [
            (0.0, 0, "0"),
            (999.0, 0, "999"),
            (1000.0, 0, "1,000"),
            (1234567.891, 1, "1,234,567.9"),
            (-1234.5, 2, "\u{2212}1,234.50"),
            (-0.001, 1, "0.0"),
            (999.96, 1, "1,000.0"),
        ] {
            assert_eq!(group_digits(v, d), s);
        }
    }

    #[test]
    fn shortcuts_are_split() {
        let keys = |s: &str| Kbd::new(s).keys.iter().map(|k| k.to_string()).collect::<Vec<_>>();
        assert_eq!(keys("Ctrl+k"), ["Ctrl", "K"]);
        assert_eq!(keys("Ctrl++"), ["Ctrl", "+"]);
        assert_eq!(keys("+"), ["+"]);
        assert_eq!(keys("Shift + Up"), ["Shift", "↑"]);
        assert!(keys("").is_empty());
    }
}

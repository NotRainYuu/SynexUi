//! Small things that carry a little information: badges, chips and avatars.

use super::button::icon_node;
use super::list::row_scale;
use super::{PressMotion, Tone, Tooltip, focus_ring, styled};
use crate::anim::Spring;
use crate::color::{Color, Fill};
use crate::geom::{Edges, Radii, Vec2, vec2};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::image_data::{Fit, Image};
use crate::input::{CursorIcon, Key, Modifiers};
use crate::paint::Shadow;
use crate::style::{Align, Style};
use crate::text::{TextSpec, TextStyle};
use crate::ui::{Node, Response, Role, Semantics, Sense, Side, Ui};
use std::sync::Arc;

// --- Badge ---------------------------------------------------------------------

/// The corner of a widget a [`Badge`] sits on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BadgeCorner {
    #[default]
    TopRight,
    TopLeft,
    BottomRight,
    BottomLeft,
}

#[derive(Clone, Debug, PartialEq)]
enum BadgeContent {
    Dot,
    Count(u64),
    Text(Arc<str>),
}

/// A dot, a number or a word that asks for attention. It pops when the number changes
/// and disappears at zero.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, unread: u64) {
/// let inbox = ui.icon_button(icons::MAIL, "Inbox");
/// Badge::count(unread).on(ui, &inbox);
/// // or somewhere in a row:
/// Badge::text("NEW").tone(Tone::Accent).show(ui);
/// # }
/// ```
pub struct Badge {
    content: BadgeContent,
    tone: Tone,
    max: u64,
    zero: bool,
    visible: bool,
    corner: BadgeCorner,
    offset: Vec2,
    id: Option<Id>,
    /// Only where it is shown by itself.
    style: Style,
}
styled!(Badge);

impl Badge {
    fn with(content: BadgeContent) -> Self {
        Badge {
            content,
            tone: Tone::Danger,
            max: 99,
            zero: false,
            visible: true,
            corner: BadgeCorner::TopRight,
            offset: Vec2::ZERO,
            id: None,
            style: Style::row(),
        }
    }
    /// Only a dot: there is something new, no matter how much.
    pub fn dot() -> Self {
        Badge::with(BadgeContent::Dot)
    }
    /// A number; hidden at zero.
    pub fn count(n: u64) -> Self {
        Badge::with(BadgeContent::Count(n))
    }
    /// A short word such as "NEW".
    pub fn text(s: impl Into<Arc<str>>) -> Self {
        Badge::with(BadgeContent::Text(s.into()))
    }
    /// Red unless set.
    pub fn tone(mut self, t: Tone) -> Self {
        self.tone = t;
        self
    }
    /// Larger numbers are shown as this one with a plus. 99 unless set.
    pub fn max(mut self, m: u64) -> Self {
        self.max = m.max(1);
        self
    }
    /// Show a zero instead of hiding.
    pub fn show_zero(mut self) -> Self {
        self.zero = true;
        self
    }
    /// Pops in and out.
    pub fn visible(mut self, on: bool) -> Self {
        self.visible = on;
        self
    }
    /// Where [`Badge::on`] puts it.
    pub fn corner(mut self, c: BadgeCorner) -> Self {
        self.corner = c;
        self
    }
    /// Move it from its usual place on the corner.
    pub fn offset(mut self, x: f32, y: f32) -> Self {
        self.offset = vec2(x, y);
        self
    }
    /// Its identity. By default that comes from the order or label; set one when several look the same or come and go.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Attach it to a corner of a widget that was just shown.
    pub fn on(self, ui: &mut Ui, widget: &Response) {
        let id = self.id.unwrap_or_else(|| widget.id.with("badge"));
        // Its middle lies on the edge of a round button, and a little further out on
        // corners that are less round.
        let out = match self.content {
            BadgeContent::Dot => 0.0,
            _ => -5.0 * ui.theme().scale,
        };
        let (x, y) = (out + self.offset.x, out + self.offset.y);
        let s = Style::row();
        let place = match self.corner {
            BadgeCorner::TopRight => s.absolute(None, Some(out + self.offset.y), Some(out - self.offset.x), None),
            BadgeCorner::TopLeft => s.absolute(Some(x), Some(y), None, None),
            BadgeCorner::BottomRight => s.absolute(None, None, Some(out - self.offset.x), Some(out - self.offset.y)),
            BadgeCorner::BottomLeft => s.absolute(Some(x), None, None, Some(out - self.offset.y)),
        };
        // A child of the widget, so it goes along when the widget moves or gives way.
        ui.extend_node(widget.id, |ui| self.build(ui, id, place, true));
    }

    /// Show it by itself, in a row for example.
    pub fn show(mut self, ui: &mut Ui) {
        crate::widgets::dressed!(self, ui, show());
        let id = self.id.unwrap_or_else(|| ui.make_id("badge"));
        let style = std::mem::take(&mut self.style);
        self.build(ui, id, style, false);
    }

    fn build(self, ui: &mut Ui, id: Id, style: Style, attached: bool) {
        let count = if let BadgeContent::Count(n) = self.content { Some(n) } else { None };
        let on = self.visible && (count != Some(0) || self.zero);
        // Only what changes while the app runs moves; what is there from the start is just there.
        let v = ui.animate_bool(id.with("on"), on, if on { Spring::new(0.4, 0.55) } else { Spring::new(0.2, 1.0) });
        let pop = id.with("pop");
        let bump = ui.animate(pop, 0.0, Spring::new(0.38, 0.42));
        let before: Option<BadgeContent> = ui.state(id);
        if on && before.as_ref().is_some_and(|b| *b != self.content) {
            if v > 0.5 {
                ui.impulse(pop, 7.0);
            }
            if let (Some(BadgeContent::Count(a)), Some(b)) = (&before, count) {
                ui.set_animation(id.with("roll"), if b > *a { 1.0 } else { -1.0 });
                ui.set_state(id.with("old"), Some(badge_label(*a, self.max)));
            }
        }
        if on || before.is_none() {
            ui.set_state(id, Some(self.content.clone()));
        }
        if !on && v < 0.01 {
            return;
        }
        // While it leaves it keeps showing the last number.
        let shown = if on { self.content } else { before.unwrap_or(self.content) };
        let color = badge_color(ui, self.tone);
        let scale = (v * (1.0 + 0.28 * bump)).max(0.0);
        let opacity = (v * 2.0).clamp(0.0, 1.0);
        let style = style.shrink(0.0);
        let k = ui.theme().scale;
        let raise = |n: Node| if attached { n.raised() } else { n };
        let label: Arc<str> = match shown {
            BadgeContent::Dot => {
                let n = Node::new(id, style.size(10.0 * k, 10.0 * k)).scale(scale).opacity(opacity);
                ui.leaf(raise(n).paint(move |p, r| badge_fill(p, r, color)));
                return;
            }
            BadgeContent::Count(n) => badge_label(n, self.max),
            BadgeContent::Text(s) => s,
        };
        ui.describe(id, Semantics::new(Role::Label, &*label));
        let font = TextStyle::new(11.0 * k, 700).line_height(1.0);
        let width = ui.layout_text(&TextSpec::new(label.clone(), font.clone()), None).size.x;
        let width = ui.animate(id.with("width"), (width + 10.0 * k).max(18.0 * k), Spring::SNAPPY);
        let roll = ui.animate(id.with("roll"), 0.0, Spring::new(0.34, 0.8));
        let old: Option<Arc<str>> = if roll == 0.0 { None } else { ui.state(id.with("old")) };
        let fg = color.on_color();
        let n = Node::new(id, style.size(width.max(1.0), 18.0 * k)).scale(scale).opacity(opacity);
        ui.leaf(raise(n).paint(move |p, r| {
            badge_fill(p, r, color);
            // The new number pushes the old one out.
            p.with_clip(r, Radii::PILL, |p| {
                let mut line = |text: Arc<str>, y: f32, a: f32| {
                    let l = p.layout_text(&TextSpec::new(text, font.clone()), None);
                    p.text(&l, r.center() - l.size * 0.5 + vec2(0.0, y), fg.fade(a.clamp(0.0, 1.0)));
                };
                line(label, roll * 14.0 * k, 1.0 - roll.abs());
                if let Some(o) = old {
                    line(o, (roll.abs() - 1.0) * roll.signum() * 14.0 * k, roll.abs());
                }
            });
        }));
    }
}

fn badge_label(n: u64, max: u64) -> Arc<str> {
    if n > max { format!("{max}+").into() } else { n.to_string().into() }
}

pub(crate) fn badge_color(ui: &Ui, tone: Tone) -> Color {
    let t = ui.theme();
    match tone {
        // The text colours of these are tuned for reading, not for filling.
        Tone::Accent => t.accent,
        Tone::Danger => t.danger,
        Tone::Success => t.success,
        Tone::Warning => t.warning,
        t => t.color(ui).with_alpha(1.0),
    }
}

fn badge_fill(p: &mut crate::paint::Painter, r: crate::geom::Rect, c: Color) {
    p.shadow(r, Radii::PILL, Shadow::new(Color::black(0.30), 5.0, 1.5));
    p.rect(r, Radii::PILL, Fill::vertical(c.lighten(0.14), c.darken(0.05)));
    p.stroke(r, Radii::PILL, 1.0 / p.scale_factor(), Fill::vertical(Color::white(0.5), Color::white(0.12)));
}

// --- Chip ----------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
struct ChipState {
    leaving: bool,
}

/// What happened to a [`Chip`].
#[derive(Clone, Copy, Debug)]
pub struct ChipResponse {
    /// Pointer and keyboard on the chip itself.
    pub response: Response,
    /// The chip was removed and has finished leaving: take it out of your list now.
    pub removed: bool,
}

impl ChipResponse {
    /// Short for `response.clicked`.
    pub fn clicked(&self) -> bool {
        self.response.clicked
    }
}

/// A small pill for tags, filters and choices.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, only_mine: &mut bool, tags: &mut Vec<String>) {
/// Chip::new("Only mine").icon(icons::USER).toggle(ui, only_mine);
/// tags.retain(|tag| !Chip::new(tag.as_str()).removable().show(ui).removed);
/// # }
/// ```
pub struct Chip {
    label: Arc<str>,
    icon: Option<Icon>,
    tint: Option<Color>,
    selected: bool,
    removable: bool,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}
styled!(Chip);

impl Chip {
    /// A chip with this label, which also is its identity.
    pub fn new(label: impl Into<Arc<str>>) -> Self {
        Chip {
            label: label.into(),
            icon: None,
            tint: None,
            selected: false,
            removable: false,
            enabled: true,
            id: None,
            style: Style::row().gap(6.0).designed(),
        }
    }
    /// Shown before the label.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// A colour of its own instead of the neutral fill and the accent colour.
    pub fn tint(mut self, c: Color) -> Self {
        self.tint = Some(c);
        self
    }
    /// Filled with the accent colour or its tint. For choices you keep yourself; see also [`Chip::toggle`].
    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }
    /// Adds a cross. Delete and Backspace work too. The chip shrinks away first and then
    /// reports [`ChipResponse::removed`].
    pub fn removable(mut self) -> Self {
        self.removable = true;
        self
    }
    /// Its identity. By default that comes from the order or label; set one when several look the same or come and go.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Switch `on` with every click.
    pub fn toggle(mut self, ui: &mut Ui, on: &mut bool) -> ChipResponse {
        crate::widgets::dressed!(self, ui, toggle(on));
        if !self.enabled {
            return ui.disabled(true, |ui| self.enabled(true).toggle(ui, on));
        }
        let id = self.id.unwrap_or_else(|| ui.make_id(("chip", &self.label)));
        let mut resp = ui.interact(id, Sense::CLICK);
        if resp.clicked {
            *on = !*on;
            resp.changed = true;
        }
        self.selected = *on;
        self.build(ui, resp, true)
    }

    /// `false` fades it and makes it ignore the user.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    /// Show it and learn whether it was clicked or removed.
    pub fn show(mut self, ui: &mut Ui) -> ChipResponse {
        crate::widgets::dressed!(self, ui, show());
        if !self.enabled {
            return ui.disabled(true, |ui| self.enabled(true).show(ui));
        }
        let id = self.id.unwrap_or_else(|| ui.make_id(("chip", &self.label)));
        let resp = ui.interact(id, Sense::CLICK);
        self.build(ui, resp, false)
    }

    fn build(self, ui: &mut Ui, resp: Response, toggles: bool) -> ChipResponse {
        let id = resp.id;
        let mut s: ChipState = ui.state(id);
        // A chip that comes back after it was removed starts over.
        if s.leaving && ui.rect_of(id).is_none() {
            s = ChipState::default();
            ui.set_animation(id.with("in"), 0.0);
        }
        let cross = id.with("cross");
        let cross_resp = self.removable.then(|| ui.interact(cross, Sense::TAP));
        let keys = self.removable && resp.focused && (ui.consume_key(Modifiers::NONE, Key::Delete) || ui.consume_key(Modifiers::NONE, Key::Backspace));
        if !s.leaving && (keys || cross_resp.is_some_and(|c| c.clicked)) {
            s.leaving = true;
            if keys {
                // Keep the focus nearby, so that several can be removed in a row.
                let all = ui.focusable_in(Id::ROOT);
                let at = all.iter().position(|f| *f == id);
                if let Some(next) = at.and_then(|i| all.get(i + 1).or(all.get(i.wrapping_sub(1)))) {
                    ui.focus(*next);
                }
            }
        }
        ui.set_state(id, s);

        let v = ui.animate_from(id.with("in"), 0.0, if s.leaving { 0.0 } else { 1.0 }, if s.leaving { Spring::new(0.24, 1.0) } else { Spring::new(0.4, 0.66) });
        let removed = s.leaving && v < 0.02;
        let mut desc = Semantics::new(Role::Button, &*self.label);
        if toggles {
            desc = Semantics::new(Role::Checkbox, &*self.label).toggled(self.selected);
        }
        ui.describe(id, desc);
        if resp.hovered && !s.leaving {
            ui.set_cursor(CursorIcon::Pointer);
        }

        let t = ui.theme();
        let m = PressMotion::new(ui, &resp);
        let on = ui.animate_bool(id.with("selected"), self.selected, Spring::SNAPPY).clamp(0.0, 1.0);
        let strong = self.tint.unwrap_or(t.accent);
        // The colour as text: lighter on dark, darker on light.
        let ink = if t.is_dark() { strong.lighten(0.62) } else { strong.darken(0.38) };
        let (rest, rest_fg) = match self.tint {
            Some(c) => (c.with_alpha(0.20 + 0.06 * m.hover), ink),
            None => (t.fill.lerp(t.fill_hover, m.hover), t.text),
        };
        let edge = match self.tint {
            Some(c) => c.lighten(0.2 * t.dark).with_alpha(0.38),
            None => t.outline.fade(0.7),
        };
        let fill = rest.lerp(strong.with_alpha(0.88 + 0.08 * m.hover), on);
        let fg = rest_fg.lerp(strong.on_color(), on);
        let edge = edge.lerp(Color::white(0.35), on);

        let mut style = self.style.scaled(row_scale(ui));
        if !ui.parent_is_row() {
            // Keep its natural width in a column.
            style = style.align_self(Align::Start);
        }
        let (k, radii) = (t.scale, t.control_corners());
        let lead = if self.icon.is_some() { 10.0 } else { 13.0 } * k;
        style = style.height(30.0 * k).shrink(0.0).padding((lead, 0.0, if self.removable { 5.0 } else { 13.0 } * k, 0.0));
        let mut width = None;
        if s.leaving {
            // Give up the space, and the gap that belonged to it.
            let w = ui.with_state(id.with("width"), |w: &mut f32| {
                if *w <= 0.0 {
                    *w = resp.rect.w;
                }
                *w
            });
            let gap = ui.parent_gaps().x;
            style = style.width((w * v).max(0.0)).padding(0.0).margin(Edges::new(0.0, 0.0, -gap * (1.0 - v), 0.0));
            width = Some(w);
        } else {
            ui.set_state(id.with("width"), 0.0f32);
        }
        let focus = resp.focus_visible.then_some(t.focus);
        let n = Node::new(id, style)
            .scale(m.scale * (0.7 + 0.3 * v))
            .opacity((v * 1.5).clamp(0.0, 1.0))
            .inert(s.leaving)
            .glide(Spring::SNAPPY)
            .paint(move |p, r| {
                p.rect(r, radii, fill);
                p.stroke(r, radii, 1.0 / p.scale_factor(), Fill::vertical(edge.fade(1.35), edge.fade(0.6)));
            })
            .paint_over(move |p, r| {
                if let Some(c) = focus {
                    focus_ring(p, r, radii, c);
                }
            });
        let n = if s.leaving { n.clip(radii) } else { n };
        ui.add(n, |ui| {
            // Once it leaves, the content no longer decides the size.
            let inner = match width {
                Some(w) => Style::row().gap(6.0 * k).absolute(Some(lead), Some(0.0), None, Some(0.0)).max_width(w),
                None => Style::row().gap(6.0 * k).shrink(1.0).min_width(0.0),
            };
            ui.add(Node::new(id.with("inner"), inner), |ui| {
                if let Some(i) = self.icon {
                    icon_node(ui, i, 15.0 * k, fg);
                }
                let font = TextStyle { size: 13.0 * k, ..TextStyle::new(13.0, 500) };
                ui.text_node(id.with("text"), Style::row().min_width(0.0), TextSpec::new(self.label, font).ellipsis(), fg);
                if let Some(c) = cross_resp {
                    let h = ui.animate_bool(cross.with("hover"), c.hovered, Spring::SMOOTH).clamp(0.0, 1.0);
                    ui.leaf(Node::new(cross, Style::row().size(20.0 * k, 20.0 * k).shrink(0.0)).paint(move |p, r| {
                        p.circle(r.center(), 10.0 * k, fg.fade(0.16 * h));
                        p.icon(icons::CLOSE, r.centered_square(12.0 * k), fg.fade(0.6 + 0.4 * h));
                    }));
                }
            });
        });
        ChipResponse { response: resp, removed }
    }
}

// --- Avatar --------------------------------------------------------------------

/// Whether somebody can be reached; the dot on an [`Avatar`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AvatarStatus {
    Online,
    Away,
    Busy,
    Offline,
}

/// A round picture of a person, or their initials on a colour that belongs to the name.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// Avatar::new("Ada Lovelace").size(48.0).status(AvatarStatus::Online).show(ui);
/// # }
/// ```
#[derive(Clone)]
pub struct Avatar {
    name: Arc<str>,
    image: Option<Image>,
    size: Option<f32>,
    status: Option<AvatarStatus>,
    ring: Option<Color>,
    color: Option<Color>,
    clickable: bool,
    id: Option<Id>,
    /// Only where it is shown by itself.
    style: Style,
}
styled!(Avatar);

impl Avatar {
    /// The name decides the initials and the colour.
    pub fn new(name: impl Into<Arc<str>>) -> Self {
        Avatar {
            name: name.into(),
            image: None,
            size: None,
            status: None,
            ring: None,
            color: None,
            clickable: false,
            id: None,
            style: Style::row(),
        }
    }
    /// A picture instead of the initials.
    pub fn image(mut self, i: Image) -> Self {
        self.image = Some(i);
        self
    }
    /// Diameter, 40 unless set.
    pub fn size(mut self, s: f32) -> Self {
        self.size = s.is_finite().then(|| s.clamp(12.0, 1000.0));
        self
    }
    /// A coloured dot at the lower right.
    pub fn status(mut self, s: AvatarStatus) -> Self {
        self.status = Some(s);
        self
    }
    /// A coloured ring with a gap, for a story or whoever is speaking.
    pub fn ring(mut self, c: Color) -> Self {
        self.ring = Some(c);
        self
    }
    /// Instead of the colour derived from the name.
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
    /// React to clicks and take the keyboard focus.
    pub fn clickable(mut self) -> Self {
        self.clickable = true;
        self
    }
    /// Its identity. By default that comes from the order or label; set one when several look the same or come and go.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// The response only reports clicks when it is [`clickable`](Avatar::clickable).
    pub fn show(mut self, ui: &mut Ui) -> Response {
        crate::widgets::dressed!(self, ui, show());
        let id = self.id.unwrap_or_else(|| ui.make_id(("avatar", &self.name)));
        let style = std::mem::take(&mut self.style);
        self.build(ui, id, style, Vec2::ZERO, None)
    }

    /// `cut` is for overlapping avatars: the colour of a gap around it, how far to move the
    /// initials into the part that is not covered, and the scale that goes with their size.
    fn build(self, ui: &mut Ui, id: Id, style: Style, offset: Vec2, cut: Option<(Color, f32, f32)>) -> Response {
        let resp = ui.interact(id, if self.clickable { Sense::CLICK } else { Sense::HOVER });
        let mut desc = Semantics::new(if self.clickable { Role::Button } else { Role::Image }, &*self.name);
        if let Some(s) = self.status {
            desc = desc.value(&*ui.tr(match s {
                AvatarStatus::Online => "online",
                AvatarStatus::Away => "away",
                AvatarStatus::Busy => "busy",
                AvatarStatus::Offline => "offline",
            }));
        }
        ui.describe(id, desc);
        let t = ui.theme();
        let mut scale = 1.0;
        let mut light = 0.0;
        if self.clickable {
            let m = PressMotion::new(ui, &resp);
            scale = m.scale * (1.0 + 0.05 * m.hover);
            light = m.hover;
            if resp.hovered {
                ui.set_cursor(CursorIcon::Pointer);
            }
        }
        // One of a given size looks as it does at the usual scale.
        let (size, u) = self.size.map_or((40.0 * row_scale(ui), row_scale(ui)), |s| (s, cut.map_or(1.0, |c| c.2)));
        let (top, bottom) = match self.color {
            Some(c) => (c.lighten(0.14), c.darken(0.14)),
            None => name_colors(&self.name),
        };
        // Overlapping ones only show part of themselves.
        let text = initials(&self.name, if cut.is_some() { 0.0 } else { size / u });
        let on = self.ring.is_some();
        let ring = ui.animate_bool(id.with("ring"), on, Spring::SNAPPY).clamp(0.0, 1.3);
        let ring_color = self.ring.unwrap_or(t.accent);
        let status = self.status;
        let color_of = |s: AvatarStatus| match s {
            // The same everywhere, because people know them by heart.
            AvatarStatus::Online => Color::hex(0x32CD5B),
            AvatarStatus::Away => Color::hex(0xFFA51F),
            AvatarStatus::Busy => Color::hex(0xFF4438),
            AvatarStatus::Offline => Color::hex(0x8E8E93),
        };
        let has_status = ui.animate_bool(id.with("status"), status.is_some(), Spring::new(0.4, 0.6));
        let last: Option<AvatarStatus> = ui.state(id);
        let status = status.or(last);
        ui.set_state(id, status);
        let dot = ui.animate_color(id.with("dot"), color_of(status.unwrap_or(AvatarStatus::Offline)), Spring::SMOOTH);
        let hollow = ui.animate_bool(id.with("hollow"), status == Some(AvatarStatus::Offline), Spring::SMOOTH);
        let gap_color = cut.map_or(cutout(ui), |c| c.0);
        let image = self.image;
        let focus = resp.focus_visible.then_some(t.focus);

        let n = Node::new(id, style.size(size, size).shrink(0.0)).scale(scale).offset(offset).paint(move |p, r| {
            if let Some((c, ..)) = cut {
                p.circle(r.center(), size * 0.5 + 1.75 * u, c);
            }
            // The ring needs room: the picture shrinks inside its box.
            let line = (size * 0.055).clamp(1.5 * u, 4.0 * u);
            let r_in = r.expand(-ring * line * 2.0);
            if ring > 0.01 {
                let c = ring_color.fade(ring.min(1.0));
                p.stroke(r, Radii::PILL, line, Fill::vertical(c.lighten(0.25), c));
            }
            match &image {
                Some(i) => p.image(i, r_in, Radii::PILL, Fit::Cover),
                None => {
                    p.rect(r_in, Radii::PILL, Fill::Linear { from: top, to: bottom, angle: 1.2 });
                    match &text {
                        Some(s) => {
                            let k = if s.chars().count() > 1 { 0.36 } else { 0.44 };
                            let font = TextStyle::new((r_in.w * k).max(8.0 * u), 600).line_height(1.0);
                            p.text_centered(&TextSpec::new(s.clone(), font), r_in.translate(vec2(cut.map_or(0.0, |c| c.1), 0.0)), Color::white(0.97));
                        }
                        None => p.icon(icons::USER, r_in.centered_square(size * 0.5), Color::white(0.95)),
                    }
                }
            }
            // A thin light edge, like the rim of a lens.
            p.stroke(r_in, Radii::PILL, 1.0, Fill::vertical(Color::white(0.38 + 0.2 * light), Color::white(0.05)));
            if has_status > 0.01 {
                let d = (size * 0.27).clamp(8.0 * u, 26.0 * u);
                let line = (size * 0.045).clamp(1.5 * u, 3.5 * u);
                // On the edge of the circle, at half past four.
                let c = r.center() + Vec2::splat((size * 0.5 - d * 0.18) * std::f32::consts::FRAC_1_SQRT_2);
                p.with_scale(c, has_status, |p| {
                    p.circle(c, d * 0.5 + line, gap_color);
                    p.circle(c, d * 0.5, dot);
                    p.circle(c, d * 0.24 * hollow, gap_color);
                });
            }
            if let Some(c) = focus {
                focus_ring(p, r, Radii::PILL, c);
            }
        });
        ui.leaf(n);
        resp
    }
}

/// The colour of a gap between things that overlap. Glass cannot be cut out, so this is
/// roughly what a panel looks like.
fn cutout(ui: &Ui) -> Color {
    let t = ui.theme();
    Color::rgba(0.97, 0.97, 0.98, 0.95).lerp(Color::rgba(0.13, 0.12, 0.17, 0.86), t.dark)
}

/// Two colours for a name; the same ones every time.
fn name_colors(name: &str) -> (Color, Color) {
    const PAIRS: [(u32, u32); 12] = [
        (0xFF8A7A, 0xE5484D),
        (0xFFB35C, 0xEC7A1C),
        (0xF2C14E, 0xCF8E12),
        (0x8FD06A, 0x3F9B45),
        (0x5CCFAE, 0x15917A),
        (0x5AC8E8, 0x1487B8),
        (0x6EA8FF, 0x2D66E0),
        (0x8E92FF, 0x5449D6),
        (0xB98CFF, 0x7F3FD8),
        (0xE07FE8, 0xAC35B8),
        (0xFF8AB8, 0xD93A7C),
        (0x9FB0C6, 0x5B6F8C),
    ];
    // FNV-1a: unlike the standard hasher it will never change between versions.
    let h = name.trim().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    let (a, b) = PAIRS[((h ^ (h >> 32)) % PAIRS.len() as u64) as usize];
    (Color::hex(a), Color::hex(b))
}

/// One or two characters for a name, or `None` when there is nothing to show.
fn initials(name: &str, size: f32) -> Option<Arc<str>> {
    let is_cjk = |c: char| matches!(c as u32, 0x3040..=0x30ff | 0x3400..=0x9fff | 0xac00..=0xd7af | 0xf900..=0xfaff | 0x20000..=0x3ffff);
    let name = name.trim();
    let first = name.chars().next()?;
    if is_cjk(first) {
        let all: Vec<char> = name.chars().filter(|c| is_cjk(*c)).collect();
        // The given name, as Chinese apps do; a small circle only has room for one.
        let n = if size < 30.0 { 1 } else { 2 };
        return Some(all[all.len().saturating_sub(n)..].iter().collect::<String>().into());
    }
    let mut words = name.split_whitespace().filter_map(|w| w.chars().find(|c| c.is_alphanumeric()));
    let a = words.next().unwrap_or(first);
    let b = words.next_back().filter(|_| size >= 24.0);
    Some([Some(a), b].into_iter().flatten().flat_map(char::to_uppercase).collect::<String>().into())
}

/// Several avatars that overlap to save space and spread out under the pointer.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// AvatarGroup::new(["Ada", "Grace", "Alan", "Edsger", "Barbara"]).max(4).show(ui);
/// # }
/// ```
pub struct AvatarGroup {
    people: Vec<Avatar>,
    size: Option<f32>,
    max: usize,
    id: Option<Id>,
    style: Style,
}
styled!(AvatarGroup);

impl AvatarGroup {
    /// Takes names; use [`AvatarGroup::avatars`] for pictures.
    pub fn new<T: Into<Arc<str>>>(names: impl IntoIterator<Item = T>) -> Self {
        AvatarGroup::avatars(names.into_iter().map(Avatar::new))
    }
    /// Takes finished avatars, with pictures or colours of their own.
    pub fn avatars(people: impl IntoIterator<Item = Avatar>) -> Self {
        AvatarGroup { people: people.into_iter().collect(), size: None, max: 5, id: None, style: Style::row() }
    }
    /// Diameter of each avatar, 36 unless set.
    pub fn avatar_size(mut self, s: f32) -> Self {
        self.size = s.is_finite().then(|| s.clamp(16.0, 200.0));
        self
    }
    /// Show this many at most and the number of the others in a last circle. 5 unless set.
    pub fn max(mut self, n: usize) -> Self {
        self.max = n.max(1);
        self
    }
    /// Its identity. By default that comes from the order or label; set one when several look the same or come and go.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// The response tells whether the group as a whole is hovered or clicked.
    pub fn show(mut self, ui: &mut Ui) -> Response {
        crate::widgets::dressed!(self, ui, show());
        let id = self.id.unwrap_or_else(|| ui.make_id("avatar-group"));
        let resp = ui.interact(id, Sense::TAP);
        let total = self.people.len();
        let more = total.saturating_sub(self.max);
        ui.describe(id, Semantics::new(Role::Group, format!("{total}")));
        let t = ui.theme();
        // Those of a given size look as they do at the usual scale.
        let (size, k) = self.size.map_or((36.0 * row_scale(ui), row_scale(ui)), |s| (s, 1.0));
        let shown = total - more + usize::from(more > 0);
        let gap = cutout(ui);
        let (folded, spread) = (size * 0.70, size + 5.0 * k);
        // Each one follows its left neighbour a moment later.
        let mut x = 0.0;
        let mut places = Vec::with_capacity(shown);
        // The left part of all but the first is covered.
        let mut shifts = Vec::with_capacity(shown);
        let mut shift = 0.0;
        for i in 0..shown {
            places.push(x);
            shifts.push(shift);
            let spring = Spring::new(0.34 + 0.05 * i as f32, 0.72);
            let step = ui.animate(id.with(("step", i)), if resp.hovered { spread } else { folded }, spring);
            shift = ((size - step) * 0.36).max(0.0);
            x += step;
        }
        let width = places.last().map_or(0.0, |l| l + size);
        ui.add(Node::new(id, self.style.size(width.max(0.0), size).shrink(0.0)), |ui| {
            ui.with_scope(id.with("scope"), |ui| {
                // The first one is on top, so names read from the front.
                let mut kids: Vec<(usize, Avatar)> = self.people.into_iter().take(self.max).enumerate().collect();
                kids.reverse();
                let place = |i: usize| Style::row().absolute(Some(places.get(i).copied().unwrap_or(0.0)), Some(0.0), None, None);
                if more > 0 {
                    let mid = id.with("more");
                    let font = TextStyle::new((size * 0.34).max(9.0 * k), 600).line_height(1.0);
                    let label: Arc<str> = format!("+{more}").into();
                    ui.describe(mid, Semantics::new(Role::Label, &*label));
                    let (fill, fg, line) = (t.fill_pressed, t.text, t.outline);
                    let shift = shifts.last().copied().unwrap_or(0.0);
                    ui.leaf(Node::new(mid, place(shown - 1).size(size, size)).paint(move |p, r| {
                        p.circle(r.center(), size * 0.5 + 1.75 * k, gap);
                        p.rect(r, Radii::PILL, fill);
                        p.stroke(r, Radii::PILL, 1.0, line);
                        p.text_centered(&TextSpec::new(label, font), r.translate(vec2(shift, 0.0)), fg);
                    }));
                }
                for (i, a) in kids {
                    let aid = ui.make_id((&a.name, "avatar"));
                    let rise = ui.interact(aid, Sense::HOVER).hovered;
                    let lift = ui.animate_bool(aid.with("lift"), rise, Spring::new(0.35, 0.6));
                    let name = a.name.clone();
                    let r = a.size(size).build(ui, aid, place(i), vec2(0.0, -3.0 * k * lift), Some((gap, shifts.get(i).copied().unwrap_or(0.0), k)));
                    if !name.is_empty() {
                        Tooltip::new(&r).side(Side::Bottom).delay(0.25).text(ui, name);
                    }
                }
            })
        });
        resp
    }
}

impl Ui {
    /// A pill that is on or off. See [`Chip`] for icons, colours and removing.
    pub fn chip(&mut self, label: impl Into<Arc<str>>, on: &mut bool) -> Response {
        Chip::new(label).toggle(self, on).response
    }
    /// A round avatar with the initials of a name.
    pub fn avatar(&mut self, name: impl Into<Arc<str>>) -> Response {
        Avatar::new(name).show(self)
    }
}

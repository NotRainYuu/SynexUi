//! Buttons.

use super::list::row_scale;
use super::{Spinner, styled};
use crate::anim::Spring;
use crate::color::Color;
use crate::geom::{Radii, Rect};
use crate::icons::Icon;
use crate::id::Id;
use crate::input::CursorIcon;
use crate::paint::{GlassState, Painter};
use crate::style::{Justify, Len, Style};
use crate::text::{TextSpec, TextStyle};
use crate::theme::{Glass, Theme};
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui};
use std::sync::Arc;

/// What a button is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Finish {
    #[default]
    Glass,
    Tinted(Option<Color>),
    Danger,
    Own(Glass),
    Plain,
}

impl Finish {
    /// The surface, if it has one, and the colour of what is on it.
    pub fn dress(self, t: &Theme) -> (Option<Glass>, Color) {
        let tinted = |c: Color| (Some(tinted_glass(t.glass_control, c)), c.on_color());
        match self {
            Finish::Glass => (Some(t.glass_control), t.text),
            Finish::Tinted(c) => tinted(c.unwrap_or(t.accent)),
            Finish::Danger => tinted(t.danger),
            Finish::Own(g) => (Some(g), t.text_on(&g)),
            Finish::Plain => (None, t.text),
        }
    }
}

/// Size of a control.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControlSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl ControlSize {
    /// Height, horizontal padding, text size and icon size.
    pub(crate) fn metrics(self, t: &Theme) -> (f32, f32, f32, f32) {
        let (more, pad, text, icon) = match self {
            ControlSize::Small => (-8.0, 12.0, 12.5, 15.0),
            ControlSize::Medium => (0.0, 16.0, 14.0, 17.0),
            ControlSize::Large => (10.0, 22.0, 16.0, 20.0),
        };
        let k = if t.scale.is_finite() { t.scale.clamp(0.1, 20.0) } else { 1.0 };
        ((t.control_height + more * k).max(1.0), pad * k, text * k, icon * k)
    }
}

/// A push button made of glass. It lights up under the pointer, gives way when
/// pressed and wobbles back.
pub struct Button {
    label: Arc<str>,
    icon: Option<Icon>,
    trailing: Option<Icon>,
    icon_only: bool,
    finish: Finish,
    size: ControlSize,
    height: Option<f32>,
    radius: Option<f32>,
    enabled: bool,
    loading: bool,
    focusable: bool,
    id: Option<Id>,
    style: Style,
}
styled!(Button);

impl Button {
    pub fn new(label: impl Into<Arc<str>>) -> Self {
        Button {
            label: label.into(),
            icon: None,
            trailing: None,
            icon_only: false,
            finish: Finish::Glass,
            size: ControlSize::Medium,
            height: None,
            radius: None,
            enabled: true,
            loading: false,
            focusable: true,
            id: None,
            style: Style::row().gap(8.0).justify(Justify::Center).shrink(0.0).designed(),
        }
    }
    /// A round button with only an icon. The label is for screen readers.
    pub fn icon_only(icon: Icon, label: impl Into<Arc<str>>) -> Self {
        Button { icon: Some(icon), icon_only: true, ..Button::new(label) }
    }
    /// Icon before the text.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// Icon after the text.
    pub fn trailing_icon(mut self, i: Icon) -> Self {
        self.trailing = Some(i);
        self
    }
    /// The main action: glass tinted with the accent colour.
    pub fn prominent(mut self) -> Self {
        self.finish = Finish::Tinted(None);
        self
    }
    /// An action that destroys something.
    pub fn danger(mut self, ui: &Ui) -> Self {
        self.finish = Finish::Tinted(Some(ui.theme().danger));
        self
    }
    /// Glass in your own colour.
    pub fn tinted(mut self, c: Color) -> Self {
        self.finish = Finish::Tinted(Some(c));
        self
    }
    /// No surface until the pointer is over it.
    pub fn plain(mut self) -> Self {
        self.finish = Finish::Plain;
        self
    }
    /// Your own glass or colour for it. The words are light or dark to match. To change what
    /// it is made of and keep the rest, use [`Styled::material`](crate::style::Styled::material).
    pub fn glass(mut self, g: impl Into<Glass>) -> Self {
        self.finish = Finish::Own(g.into());
        self
    }
    /// Another height than the three sizes have. Words, icon and padding follow.
    pub fn control_height(mut self, h: f32) -> Self {
        self.height = Some(h).filter(|h| h.is_finite()).map(|h| h.max(8.0));
        self
    }
    /// Something is going on: a spinner takes the place of the words, and clicks do nothing. The
    /// button stays as large as it is.
    pub fn loading(mut self, on: bool) -> Self {
        self.loading = on;
        self
    }
    pub fn control_size(mut self, s: ControlSize) -> Self {
        self.size = s;
        self
    }
    pub fn small(self) -> Self {
        self.control_size(ControlSize::Small)
    }
    pub fn large(self) -> Self {
        self.control_size(ControlSize::Large)
    }
    /// Corner radius; buttons are fully round by default. For all of them there is
    /// [`Theme::control_radius`](crate::theme::Theme::control_radius).
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Leave it out of the Tab order, for buttons that repeat what a key does.
    pub(crate) fn no_focus(mut self) -> Self {
        self.focusable = false;
        self
    }

    pub fn show(mut self, ui: &mut Ui) -> Response {
        crate::widgets::dressed!(self, ui, show());
        let enabled = self.enabled;
        ui.disabled(!enabled, |ui| self.build(ui))
    }

    fn build(self, ui: &mut Ui) -> Response {
        let id = self.id.unwrap_or_else(|| ui.make_id(("button", &self.label)));
        let t = ui.theme();
        let sense = match (self.loading, self.focusable) {
            (true, _) => Sense::HOVER,
            (_, true) => Sense::CLICK,
            _ => Sense::TAP,
        };
        let mut resp = ui.interact(id, sense);
        let mut what = Semantics::new(Role::Button, &*self.label);
        if self.loading {
            // It may have been pressed before.
            resp = Response { pressed: false, press_started: false, clicked: false, double_clicked: false, ..resp };
            what = Semantics { enabled: false, ..what.value(&*ui.tr("Loading")) };
        }
        ui.describe(id, what);
        if resp.hovered && !self.loading {
            ui.set_cursor(CursorIcon::Pointer);
        }
        let mut m = PressMotion::new(ui, &resp);
        let busy = ui.animate_bool(id.with("loading"), self.loading, Spring::SMOOTH).clamp(0.0, 1.0);
        m.hover *= 1.0 - busy;
        let (mut h, mut pad, mut text_size, mut icon_size) = self.size.metrics(&t);
        if let Some(own) = self.height {
            let k = own / h;
            (h, pad, text_size, icon_size) = (own, pad * k, text_size * k, icon_size * k);
        }
        let radii = self.radius.map_or(t.control_corners(), Radii::all);
        let (glass, ink) = self.finish.dress(&t);
        let fg = ink.fade(1.0 - busy);
        let k = row_scale(ui);
        let mut style = self.style.scaled(k).height(h);
        if self.icon_only {
            style = style.width(h);
        } else {
            let (l, r) = (if self.icon.is_some() { pad - 3.0 * k } else { pad }, if self.trailing.is_some() { pad - 4.0 * k } else { pad });
            style = style.padding((l, 0.0, r, 0.0));
        }
        let mut n = Node::new(id, style).scale(m.scale);
        let (hover, press) = (m.hover, m.press);
        match glass {
            Some(g) => n = n.glass(m.light(g), radii, m.glass_state(&resp)),
            None => {
                let fill = t.fill_hover;
                n = n.paint(move |p, r| p.rect(r, radii, fill.fade((hover + press * 0.5).min(1.3))));
            }
        }
        if resp.focus_visible {
            let c = t.focus;
            n = n.paint_over(move |p, r| focus_ring(p, r, radii, c));
        }
        let font = TextStyle { size: text_size, ..t.body_strong.clone() };
        ui.add(n, |ui| {
            if let Some(i) = self.icon {
                icon_node(ui, i, icon_size, fg);
            }
            if !self.icon_only {
                let id = ui.make_id("button-text");
                ui.text_node(id, Style::row(), TextSpec::new(self.label, font).ellipsis(), fg);
            }
            if let Some(i) = self.trailing {
                icon_node(ui, i, icon_size, fg.fade(0.8));
            }
            if busy > 0.0 {
                let over = Style::row().absolute(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).justify(Justify::Center);
                ui.add(Node::new(id.with("busy"), over).opacity(busy), |ui| {
                    Spinner::new().id(id.with("spinner")).size(icon_size).color(ink).show(ui);
                });
            }
        });
        resp
    }
}

/// Glass strongly coloured with `c`, still showing what is below it.
pub(crate) fn tinted_glass(g: Glass, c: Color) -> Glass {
    // White words need a deeper colour below them, the more so the more light the glass adds.
    let (on, need) = (c.on_color(), 4.3 + 2.6 * g.tint.a);
    let deep = if on == Color::WHITE { (0..12).map(|i| c.darken(i as f32 * 0.04)).find(|c| c.contrast(on) >= need) } else { None };
    let alpha = if g.is_fill() { 1.0 } else { 0.88 };
    Glass { tint: deep.unwrap_or(c).with_alpha(alpha), saturation: 1.3, ..g }
}

/// The shared feel of everything that can be pressed.
#[derive(Clone, Copy, Debug)]
pub struct PressMotion {
    /// 0..1, pointer over it.
    pub hover: f32,
    /// 0..1, held down.
    pub press: f32,
    /// Scale to draw at.
    pub scale: f32,
}

impl PressMotion {
    pub fn new(ui: &mut Ui, resp: &Response) -> Self {
        let hover = ui.animate_bool(resp.id.with("hover"), resp.hovered, Spring::SMOOTH);
        let press = ui.animate_bool(resp.id.with("press"), resp.pressed, Spring::TIGHT);
        // Small things may shrink more than wide ones: about 3 px on each side.
        let k = row_scale(ui);
        let side = resp.rect.w.max(24.0 * k);
        let depth = (6.0 * k / side).min(0.08);
        let target = if resp.pressed { 1.0 - depth } else { 1.0 };
        let id = resp.id.with("scale");
        let scale = ui.animate(id, target, if resp.pressed { Spring::TIGHT } else { Spring::BOUNCY });
        if resp.clicked {
            // A quick click would hardly be visible otherwise.
            ui.impulse(id, -depth * 9.0);
        }
        PressMotion { hover: hover.clamp(0.0, 1.0), press: press.clamp(0.0, 1.0), scale }
    }
    /// Glass brightens on hover.
    pub fn light(&self, mut g: Glass) -> Glass {
        g.brightness += 0.035 * self.hover - 0.02 * self.press;
        g.glow += 0.3 * self.hover;
        g.shadow_y *= 1.0 - 0.5 * self.press;
        g.shadow_blur *= 1.0 - 0.35 * self.press;
        g
    }
    /// Light and a dent under the pointer.
    pub fn glass_state(&self, resp: &Response) -> GlassState {
        let at = resp.pointer.unwrap_or(resp.rect.center());
        GlassState { amount: 1.0, touch: Some((at, 0.25 * self.hover + 0.75 * self.press)) }
    }
}

/// A ring around a widget that has keyboard focus.
pub fn focus_ring(p: &mut Painter, r: Rect, radii: impl Into<Radii>, color: Color) {
    let radii = Radii(radii.into().0.map(|v| v + 3.0));
    p.stroke(r.expand(3.0), radii, 2.0, color);
}

/// An icon as a node of its own.
pub(crate) fn icon_node(ui: &mut Ui, icon: Icon, size: f32, color: Color) {
    let id = ui.make_id("icon");
    ui.leaf(Node::new(id, Style::row().size(size, size).shrink(0.0)).paint(move |p, r| p.icon(icon, r, color)));
}

impl Ui {
    pub fn button(&mut self, label: impl Into<Arc<str>>) -> Response {
        Button::new(label).show(self)
    }
    /// The main action of a view.
    pub fn primary_button(&mut self, label: impl Into<Arc<str>>) -> Response {
        Button::new(label).prominent().show(self)
    }
    /// A round button with an icon. The label is for screen readers.
    pub fn icon_button(&mut self, icon: Icon, label: impl Into<Arc<str>>) -> Response {
        Button::icon_only(icon, label).show(self)
    }
    /// An icon in the text colour.
    pub fn icon(&mut self, icon: Icon, size: f32) {
        let c = self.theme().text;
        icon_node(self, icon, size, c);
    }
    pub fn icon_colored(&mut self, icon: Icon, size: f32, color: Color) {
        icon_node(self, icon, size, color);
    }
    /// An empty box you draw into yourself.
    pub fn canvas(&mut self, w: impl Into<Len>, h: impl Into<Len>, sense: Sense, draw: impl FnOnce(&mut Painter, Rect) + 'static) -> Response {
        let id = self.make_id("canvas");
        let resp = self.interact(id, sense);
        self.leaf(Node::new(id, Style::row().size(w, h)).paint(draw));
        resp
    }
}

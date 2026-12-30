//! Things that fold away: a height animation for anything, single disclosures, and
//! accordions made of several of them.

use super::list::{row_scale, title_room};
use super::{Label, Tone, focus_ring, icon_node, styled};
use crate::anim::Spring;
use crate::color::{Color, Fill};
use crate::geom::{Edges, rect, vec2};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::input::{CursorIcon, Key, Modifiers};
use crate::paint::GlassState;
use crate::style::Style;
use crate::theme::Glass;
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui};
use std::f32::consts::FRAC_PI_2;
use std::hash::Hash;
use std::sync::Arc;

impl Ui {
    /// Show something while `open`. Its height springs between nothing and whatever the
    /// content needs, and everything below moves along. Nothing is built while closed.
    ///
    /// ```no_run
    /// # use synex_ui::prelude::*;
    /// # fn demo(ui: &mut Ui, details: &mut bool) {
    /// if ui.button("Details").clicked() {
    ///     *details = !*details;
    /// }
    /// ui.collapse("details", *details, |ui| ui.label("A long explanation"));
    /// # }
    /// ```
    pub fn collapse<R>(&mut self, key: impl Hash, open: bool, f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        let id = self.make_id(("collapse", key));
        let gap = 10.0 * row_scale(self);
        fold(self, id, open, Style::column().gap(gap), f)
    }
}

/// The body of [`Ui::collapse`] with an arrangement for the content.
pub(crate) fn fold<R>(ui: &mut Ui, id: Id, open: bool, content: Style, f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let spring = if open { Spring::new(0.36, 0.82) } else { Spring::new(0.26, 1.0) };
    let v = ui.animate_bool(id.with("open"), open, spring);
    let inner = id.with("content");
    // While it is closed the last known height is the best guess for the next time.
    let height = match ui.rect_of(inner) {
        Some(r) => {
            ui.set_state(id, r.h);
            r.h
        }
        None => ui.state::<f32>(id),
    };
    if !open && height * v < 0.5 {
        return None;
    }
    let mut style = Style::column().shrink(0.0);
    let mut inside = Node::new(inner, content.shrink(0.0));
    let done = v == 1.0;
    let k = row_scale(ui);
    if !done {
        // Appearing also adds the gap of the parent; take that back at first.
        let gap = ui.parent_gap();
        style = style.height((height * v).max(0.0)).margin(Edges::new(0.0, -gap * (1.0 - v), 0.0, 0.0));
        let shown = ((v - 0.12) / 0.75).clamp(0.0, 1.0);
        inside = inside.opacity(shown * shown * (3.0 - 2.0 * shown)).offset(vec2(0.0, -12.0 * k * (1.0 - v)));
    }
    let mut node = Node::new(id, style).inert(!open);
    if !done {
        node = node.clip(0.0).clip_bleed(28.0, 0.0).clip_fade(Edges::new(0.0, 0.0, 0.0, (28.0 * k * (1.0 - v)).clamp(0.0, 16.0 * k)));
    }
    Some(ui.add(node, |ui| ui.add(inside, |ui| ui.with_scope(id, f))))
}

/// A heading that unfolds what belongs to it. Also describes one section of an
/// [`Accordion`].
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, open: &mut bool) {
/// Collapsible::new("Advanced").icon(icons::SLIDERS).show(ui, open, |ui| {
///     ui.label("Rarely needed settings");
/// });
/// # }
/// ```
#[derive(Clone)]
pub struct Collapsible {
    title: Arc<str>,
    subtitle: Option<Arc<str>>,
    value: Option<Arc<str>>,
    icon: Option<Icon>,
    icon_color: Option<Color>,
    key: Option<Id>,
    plain: bool,
    style: Style,
}
styled!(Collapsible);

impl Collapsible {
    pub fn new(title: impl Into<Arc<str>>) -> Self {
        Collapsible {
            title: title.into(),
            subtitle: None,
            value: None,
            icon: None,
            icon_color: None,
            key: None,
            plain: false,
            style: Style::column(),
        }
    }
    /// A quieter second line.
    pub fn subtitle(mut self, s: impl Into<Arc<str>>) -> Self {
        self.subtitle = Some(s.into());
        self
    }
    /// A short summary at the end of the heading, for example the current setting.
    pub fn value(mut self, s: impl Into<Arc<str>>) -> Self {
        self.value = Some(s.into());
        self
    }
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// Put the icon on a small coloured tile.
    pub fn icon_tile(mut self, i: Icon, c: Color) -> Self {
        (self.icon, self.icon_color) = (Some(i), Some(c));
        self
    }
    /// Tells apart sections with the same title, and keeps the state when a title changes.
    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Id::new(key));
        self
    }
    /// Without a box around it, the arrow in front.
    pub fn plain(mut self) -> Self {
        self.plain = true;
        self
    }

    /// `changed` is set when the user opened or closed it.
    pub fn show(mut self, ui: &mut Ui, open: &mut bool, f: impl FnOnce(&mut Ui)) -> Response {
        crate::widgets::dressed!(self, ui, show(open, f));
        let id = match self.key {
            Some(k) => ui.make_id(("collapsible", k)),
            None => ui.make_id(("collapsible", &self.title)),
        };
        let t = ui.theme();
        let k = row_scale(ui);
        let (r, plain) = (t.radius_md, self.plain);
        let mut resp = ui.interact(id.with("head"), Sense::CLICK);
        if resp.clicked() {
            *open = !*open;
            resp.changed = true;
        }
        let mut node = Node::new(id, self.style.clone().padding(if plain { 0.0 } else { 4.0 * k }));
        if !plain {
            let (fill, edge) = (t.fill, t.separator);
            node = node.paint(move |p, b| {
                p.rect(b, r, fill);
                p.stroke(b, r, 1.0 / p.scale_factor(), Fill::vertical(edge.fade(1.3), edge.fade(0.5)));
            });
        }
        ui.add(node, |ui| {
            heading(ui, &self, &resp, *open, r - 4.0 * k, resp.focus_visible);
            let pad = if plain { Edges::new(30.0 * k, 2.0 * k, 0.0, 6.0 * k) } else { Edges::new(12.0 * k, 4.0 * k, 12.0 * k, 12.0 * k) };
            fold(ui, id.with("body"), *open, Style::column().gap(10.0 * k).padding(pad), f);
        });
        resp
    }
}

impl<S: Into<Arc<str>>> From<S> for Collapsible {
    fn from(title: S) -> Self {
        Collapsible::new(title)
    }
}

/// The row that is clicked to open and close a section.
fn heading(ui: &mut Ui, c: &Collapsible, resp: &Response, open: bool, radius: f32, ring: bool) {
    let t = ui.theme();
    let k = row_scale(ui);
    let id = resp.id;
    ui.describe(id, Semantics::new(Role::Button, &*c.title).expanded(open));
    if resp.hovered {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let hover = ui.animate_bool(id.with("hover"), resp.hovered, Spring::SMOOTH);
    let press = ui.animate_bool(id.with("press"), resp.pressed, Spring::TIGHT);
    let turn = ui.animate_bool(id.with("turn"), open, Spring::new(0.38, 0.68));
    let (fill, focus) = (t.fill_hover, t.focus);
    let style = Style::row().gap(10.0 * k).min_height(if c.subtitle.is_some() { 52.0 } else { 40.0 } * k).shrink(0.0);
    let style = style.padding(if c.plain { (8.0 * k, 5.0 * k) } else { (12.0 * k, 6.0 * k) });
    let node = Node::new(id, style).paint(move |p, r| {
        p.rect(r, radius, fill.fade((0.75 * hover + 0.5 * press).clamp(0.0, 1.2)));
        if ring {
            focus_ring(p, r.expand(-3.0), radius - 3.0, focus);
        }
    });
    let chevron = |ui: &mut Ui| {
        let color = t.text_secondary.lerp(t.text, hover.clamp(0.0, 1.0));
        let id = ui.make_id("chevron");
        ui.leaf(Node::new(id, Style::row().size(16.0 * k, 16.0 * k).shrink(0.0)).paint(move |p, r| {
            p.icon_rotated(icons::CHEVRON_RIGHT, r, color, turn * FRAC_PI_2);
        }));
    };
    ui.add(node, |ui| {
        if c.plain {
            chevron(ui);
        }
        match (c.icon, c.icon_color) {
            (Some(i), Some(tile)) => icon_tile(ui, i, tile, 28.0 * k),
            (Some(i), None) => icon_node(ui, i, 18.0 * k, t.text_secondary.lerp(t.text, 0.5)),
            _ => {}
        }
        let id = ui.make_id("titles");
        let room = title_room(ui, &c.title, &t.body_strong);
        ui.add(Node::new(id, Style::column().grow(1.0).min_width(room)), |ui| {
            Label::new(c.title.clone()).font(t.body_strong.clone()).ellipsis().show(ui);
            if let Some(s) = &c.subtitle {
                Label::new(s.clone()).font(t.caption.clone()).tone(Tone::Secondary).ellipsis().show(ui);
            }
        });
        if let Some(v) = &c.value {
            Label::new(v.clone()).font(t.caption.clone()).tone(Tone::Secondary).ellipsis().show(ui);
        }
        if !c.plain {
            chevron(ui);
        }
    });
}

/// A white icon on a small coloured tile, as in the settings of a phone.
pub(crate) fn icon_tile(ui: &mut Ui, icon: Icon, color: Color, size: f32) {
    let id = ui.make_id("icon-tile");
    ui.leaf(Node::new(id, Style::row().size(size, size).shrink(0.0)).paint(move |p, r| {
        let radius = size * 0.29;
        p.rect(r, radius, Fill::vertical(color.lighten(0.14), color.darken(0.08)));
        p.stroke(r, radius, 1.0 / p.scale_factor(), Fill::vertical(Color::white(0.40), Color::white(0.08)));
        // White like on every other tile, unless it could not be seen at all.
        let ink = if color.luminance() > 0.72 { color.on_color() } else { Color::WHITE };
        p.icon(icon, r.centered_square(size * 0.62), ink);
    }));
}

/// Which sections of an [`Accordion`] are open. Sections are known by their title, or by
/// their [key](Collapsible::key) if they have one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccordionOpen(Vec<Id>);

impl AccordionOpen {
    /// Start with this section open.
    pub fn with(mut self, key: impl Hash) -> Self {
        self.set(key, true);
        self
    }
    pub fn is_open(&self, key: impl Hash) -> bool {
        self.0.contains(&Id::new(key))
    }
    pub fn set(&mut self, key: impl Hash, open: bool) {
        self.set_id(Id::new(key), open);
    }
    pub fn close_all(&mut self) {
        self.0.clear();
    }
    fn set_id(&mut self, id: Id, open: bool) {
        self.0.retain(|k| *k != id);
        if open {
            self.0.push(id);
        }
    }
}

/// Sections in one sheet of glass that unfold below their headings.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, open: &mut AccordionOpen) {
/// Accordion::new().exclusive().show(ui, open, |a| {
///     a.section("General", |ui| ui.label("..."));
///     a.section(Collapsible::new("Network").icon(icons::WIFI).value("Connected"), |ui| ui.label("..."));
/// });
/// # }
/// ```
pub struct Accordion {
    exclusive: bool,
    glass: Option<Glass>,
    radius: Option<f32>,
    id: Option<Id>,
    style: Style,
}
styled!(Accordion);

impl Default for Accordion {
    fn default() -> Self {
        Accordion::new()
    }
}

impl Accordion {
    pub fn new() -> Self {
        Accordion { exclusive: false, glass: None, radius: None, id: None, style: Style::column().padding(6.0).designed() }
    }
    /// Opening one section closes the others.
    pub fn exclusive(mut self) -> Self {
        self.exclusive = true;
        self
    }
    /// The material; a card by default.
    pub fn glass(mut self, g: Glass) -> Self {
        self.glass = Some(g);
        self
    }
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// `changed` is set when the user opened or closed a section.
    pub fn show(mut self, ui: &mut Ui, open: &mut AccordionOpen, f: impl FnOnce(&mut AccordionUi)) -> Response {
        crate::widgets::dressed!(self, ui, show(open, f));
        let id = self.id.unwrap_or_else(|| ui.make_id("accordion"));
        let t = ui.theme();
        let k = row_scale(ui);
        let radius = self.radius.unwrap_or(t.radius_lg);
        let mut resp = ui.interact(id, Sense::HOVER);
        let heads: Vec<Id> = ui.state(id.with("heads"));
        // The arrow keys go from heading to heading.
        let mut keyed: bool = ui.state(id.with("keyed"));
        let at = heads.iter().position(|h| ui.has_focus(*h));
        if let Some(at) = at {
            let last = heads.len() - 1;
            for (key, to) in [(Key::Up, at.saturating_sub(1)), (Key::Down, (at + 1).min(last)), (Key::Home, 0), (Key::End, last)] {
                if ui.consume_key(Modifiers::NONE, key) {
                    ui.focus(heads[to]);
                    ui.scroll_into_view(heads[to]);
                    keyed = true;
                }
            }
        } else {
            keyed = false;
        }
        let node = Node::new(id, self.style.scaled(k)).glass(self.glass.unwrap_or_else(|| ui.card_glass()), radius, GlassState::default());
        let (heads, changed) = ui.add(node, |ui| {
            let mut a = AccordionUi {
                ui,
                id,
                open,
                exclusive: self.exclusive,
                radius: (radius - 6.0 * k).max(0.0),
                heads: Vec::new(),
                keyed,
                changed: false,
                calm: 0.0,
            };
            f(&mut a);
            (a.heads, a.changed)
        });
        ui.set_state(id.with("heads"), heads);
        ui.set_state(id.with("keyed"), keyed && !resp.pressed);
        resp.changed = changed;
        resp
    }
}

/// Adds sections to an [`Accordion`].
pub struct AccordionUi<'a> {
    ui: &'a mut Ui,
    id: Id,
    open: &'a mut AccordionOpen,
    exclusive: bool,
    radius: f32,
    heads: Vec<Id>,
    /// The focus was moved with the arrow keys, so it must be visible.
    keyed: bool,
    changed: bool,
    /// How visible the line above the next section may be.
    calm: f32,
}

impl AccordionUi<'_> {
    /// A heading and what it unfolds. Pass a title, or a [`Collapsible`] with an icon and
    /// more. The content is only built while it can be seen.
    pub fn section(&mut self, head: impl Into<Collapsible>, f: impl FnOnce(&mut Ui)) -> Response {
        let head = head.into();
        let key = head.key.unwrap_or(Id::new(&*head.title));
        let ui = &mut *self.ui;
        let id = ui.with_scope(self.id, |ui| ui.make_id(("section", key)));
        let t = ui.theme();
        let k = row_scale(ui);
        let mut resp = ui.interact(id.with("head"), Sense::CLICK);
        let mut open = self.open.0.contains(&key);
        if resp.clicked() {
            open = !open;
            if self.exclusive {
                self.open.0.clear();
            }
            self.open.set_id(key, open);
            (resp.changed, self.changed) = (true, true);
        }
        let on = ui.animate_bool(id.with("on"), open, Spring::SMOOTH).clamp(0.0, 1.0);
        let hover = ui.animate_bool(id.with("line"), resp.hovered, Spring::SMOOTH).clamp(0.0, 1.0);
        let quiet = 1.0 - on.max(hover);
        // Lines only where two plain sections meet.
        let line = if self.heads.is_empty() { 0.0 } else { self.calm.min(quiet) };
        self.calm = quiet;
        self.heads.push(resp.id);
        let (radius, fill, sep) = (self.radius, t.fill.fade(0.75 * on), t.separator.fade(line));
        let node = Node::new(id, head.style.clone()).paint(move |p, r| {
            p.rect(r, radius, fill);
            let w = 1.0 / p.scale_factor();
            p.rect(rect(r.x + 12.0 * k, r.y - w * 0.5, (r.w - 24.0 * k).max(0.0), w), 0.0, sep);
        });
        let ring = resp.focus_visible || (resp.focused && self.keyed);
        ui.add(node, |ui| {
            heading(ui, &Collapsible { plain: false, ..head }, &resp, open, radius, ring);
            let pad = Edges::new(12.0 * k, 2.0 * k, 12.0 * k, 14.0 * k);
            fold(ui, id.with("body"), open, Style::column().gap(10.0 * k).padding(pad), f);
        });
        resp
    }
}

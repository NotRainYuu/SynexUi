//! Boxes that arrange other widgets: rows, columns, grids, panels and cards.

use super::list::row_scale;
use super::styled;
use crate::anim::Spring;
use crate::color::{Color, Fill};
use crate::geom::{Edges, Radii, Rect, vec2};
use crate::id::Id;
use crate::paint::{GlassState, Painter};
use crate::style::{Len, Style, Styled};
use crate::text::TextSpec;
use crate::theme::Glass;
use crate::ui::{Node, Role, Semantics, Sense, Ui};
use std::sync::Arc;

/// An invisible box that arranges its children.
pub struct Container {
    style: Style,
    id: Option<Id>,
    glide: bool,
}
styled!(Container);

impl Container {
    pub fn new(style: Style) -> Self {
        Container { style, id: None, glide: false }
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }
    /// Glide to the new place when the layout changes. Give it a stable id.
    pub fn glide(mut self) -> Self {
        self.glide = true;
        self
    }
    pub fn show<R>(mut self, ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
        crate::widgets::dressed!(self, ui, show(f));
        let id = self.id.unwrap_or_else(|| ui.make_id("box"));
        let mut n = Node::new(id, self.style.scaled(row_scale(ui)));
        if self.glide {
            n = n.glide(Spring::SNAPPY);
        }
        ui.add(n, f)
    }
}

/// Children side by side, 10 px apart. Like every gap and padding that a widget brings along, it
/// grows with [`Theme::scaled`](crate::theme::Theme::scaled); one of your own is taken as it is.
pub fn row() -> Container {
    Container::new(Style::row().gap(10.0).designed())
}
/// Children below each other, 10 px apart.
pub fn column() -> Container {
    Container::new(Style::column().gap(10.0).designed())
}
/// Children on top of each other.
pub fn stack() -> Container {
    Container::new(Style::stack())
}
/// Equal columns.
pub fn grid(columns: usize) -> Container {
    Container::new(Style::grid(columns).gap(12.0).designed())
}
/// As many equal columns as fit, each at least `min` wide.
pub fn grid_fit(min: f32) -> Container {
    Container::new(Style::grid_fit(min).gap(12.0).designed())
}

/// How a glass container looks.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Panel,
    Card,
    Custom(Glass),
}

/// A sheet of liquid glass.
///
/// [`Panel::new`] makes a large surface that sits on the wallpaper, [`Panel::card`]
/// a smaller one that sits on a panel and bends it in turn.
pub struct Panel {
    style: Style,
    kind: Kind,
    radii: Option<Radii>,
    tint: Option<Color>,
    id: Option<Id>,
    hover_lift: bool,
    appear: Option<f32>,
}
styled!(Panel);

impl Default for Panel {
    fn default() -> Self {
        Panel::new()
    }
}

impl Panel {
    fn with(kind: Kind, padding: f32, gap: f32) -> Self {
        Panel {
            style: Style::column().padding(padding).gap(gap).designed(),
            kind,
            radii: None,
            tint: None,
            id: None,
            hover_lift: false,
            appear: None,
        }
    }
    pub fn new() -> Self {
        Panel::with(Kind::Panel, 24.0, 14.0)
    }
    pub fn card() -> Self {
        Panel::with(Kind::Card, 16.0, 10.0)
    }
    /// Use your own material.
    pub fn glass(mut self, g: Glass) -> Self {
        self.kind = Kind::Custom(g);
        self
    }
    pub fn radius(mut self, r: impl Into<Radii>) -> Self {
        self.radii = Some(r.into());
        self
    }
    /// Colour the glass; the alpha is the strength.
    pub fn tint(mut self, c: Color) -> Self {
        self.tint = Some(c);
        self
    }
    /// Arrange the children in a row instead of a column.
    pub fn horizontal(self) -> Self {
        self.styled(|s| {
            let gap = s.t.gap;
            let mut s = s.turned(&Style::column(), Style::row());
            s.t.gap = gap;
            s
        })
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }
    /// Rise slightly towards the pointer.
    pub fn hover_lift(mut self) -> Self {
        self.hover_lift = true;
        self
    }
    /// Condense out of the wallpaper when first shown, `delay` seconds late. Use
    /// growing delays to let several panels arrive one after another.
    pub fn appear(mut self, delay: f32) -> Self {
        self.appear = Some(delay.max(0.0));
        self
    }

    pub fn show<R>(mut self, ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
        crate::widgets::dressed!(self, ui, show(f));
        let id = self.id.unwrap_or_else(|| ui.make_id("panel"));
        let (t, k) = (ui.theme(), row_scale(ui));
        let (mut g, r) = match self.kind {
            Kind::Panel => (t.glass_panel, t.radius_xl),
            Kind::Card => (ui.card_glass(), t.radius_lg),
            Kind::Custom(g) => (g, t.radius_lg),
        };
        if let Some(c) = self.tint {
            g.tint = c;
        }
        let mut n = Node::new(id, self.style.scaled(k));
        let mut state = GlassState::default();
        if let Some(delay) = self.appear {
            // A clock that starts with the first frame, then a spring after the delay.
            let clock = ui.tween_from(id.with("clock"), 0.0, delay, delay, crate::anim::Easing::Linear);
            let on = clock >= delay;
            let v = ui.animate_from(id.with("appear"), 0.0, if on { 1.0 } else { 0.0 }, Spring::new(0.6, 0.72));
            state.amount = v;
            n = n.opacity((v * 1.4).min(1.0)).scale(0.94 + 0.06 * v).offset(vec2(0.0, 18.0 * k * (1.0 - v)));
        }
        if self.hover_lift {
            let resp = ui.interact(id, Sense::HOVER);
            let h = ui.animate_bool(id.with("lift"), resp.hovered, Spring::SNAPPY);
            g.shadow_y += 6.0 * h;
            g.shadow_blur += 12.0 * h;
            g.glow += 0.25 * h;
            n = n.scale(1.0 + 0.012 * h);
            let at = resp.pointer.unwrap_or(resp.rect.center());
            state.touch = Some((at, 0.35 * h));
        }
        let n = n.glass(g, self.radii.unwrap_or(Radii::all(r)), state);
        ui.add(n, |ui| ui.with_scope(id, f))
    }
}

/// A quiet box without glass, for grouping things inside a panel.
pub struct Well {
    style: Style,
    radius: Option<f32>,
}
styled!(Well);

impl Default for Well {
    fn default() -> Self {
        Well::new()
    }
}

impl Well {
    pub fn new() -> Self {
        Well { style: Style::column().padding(14.0).gap(10.0).designed(), radius: None }
    }
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }
    pub fn show<R>(mut self, ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
        crate::widgets::dressed!(self, ui, show(f));
        let id = ui.make_id("well");
        let t = ui.theme();
        let radius = self.radius.unwrap_or(t.radius_md);
        let (fill, edge) = (t.well, t.separator);
        ui.add(
            Node::new(id, self.style.scaled(row_scale(ui))).paint(move |p, r| {
                p.rect(r, radius, fill);
                p.stroke(r, radius, 1.0 / p.scale_factor(), Fill::vertical(edge.fade(0.4), edge.fade(1.3)));
            }),
            f,
        )
    }
}

impl Ui {
    /// Children side by side, vertically centred.
    pub fn row<R>(&mut self, f: impl FnOnce(&mut Ui) -> R) -> R {
        row().show(self, f)
    }
    /// Children below each other.
    pub fn column<R>(&mut self, f: impl FnOnce(&mut Ui) -> R) -> R {
        column().show(self, f)
    }
    /// Equal columns.
    pub fn grid<R>(&mut self, columns: usize, f: impl FnOnce(&mut Ui) -> R) -> R {
        grid(columns).show(self, f)
    }
    /// A large glass surface on the wallpaper.
    pub fn panel<R>(&mut self, f: impl FnOnce(&mut Ui) -> R) -> R {
        Panel::new().show(self, f)
    }
    /// A smaller glass surface on a panel.
    pub fn card<R>(&mut self, f: impl FnOnce(&mut Ui) -> R) -> R {
        Panel::card().show(self, f)
    }
    /// Put something in the middle of the free space.
    pub fn centered<R>(&mut self, f: impl FnOnce(&mut Ui) -> R) -> R {
        use crate::style::{Align, Justify};
        Container::new(Style::column().grow(1.0).align(Align::Center).justify(Justify::Center)).show(self, f)
    }
    /// A thin line between groups: horizontal in a column, vertical in a row.
    pub fn separator(&mut self) {
        let id = self.make_id("separator");
        let color = self.theme().separator;
        let vertical = self.parent_is_row();
        let style = if vertical {
            Style::row().width(1.0).height(Len::Auto).align_self(crate::style::Align::Stretch)
        } else {
            Style::row().height(1.0).margin(Edges::xy(0.0, 2.0 * row_scale(self)))
        };
        self.leaf(Node::new(id, style.shrink(0.0)).paint(move |p, r| p.rect(r, 0.0, color)));
    }
    /// A thin line with a few quiet words in the middle, such as "or" between two ways to sign in.
    /// In a row the line is upright.
    pub fn separator_with(&mut self, label: impl Into<Arc<str>>) {
        use crate::style::Align;
        let label = label.into();
        let id = self.make_id(("separator", &label));
        let (t, k) = (self.theme(), row_scale(self));
        let color = t.separator;
        let vertical = self.parent_is_row();
        let (style, line) = if vertical {
            (Style::column().align_self(Align::Stretch).gap(6.0 * k), Style::row().width(1.0).min_height(4.0 * k))
        } else {
            (Style::row().margin(Edges::xy(0.0, 2.0 * k)).gap(12.0 * k), Style::row().height(1.0).min_width(8.0 * k))
        };
        self.describe(id, Semantics::new(Role::Label, &*label));
        self.add(Node::new(id, style.align(Align::Center).shrink(0.0)), |ui| {
            let half = |ui: &mut Ui, key: &str| {
                // Two short stubs would look like dirt.
                let draw = move |p: &mut Painter, r: Rect| if r.w.max(r.h) >= 8.0 * k { p.rect(r, 0.0, color) };
                ui.leaf(Node::new(id.with(key), line.clone().grow(1.0)).paint(draw));
            };
            half(ui, "before");
            ui.text_node(id.with("label"), Style::row(), TextSpec::new(label, t.caption.clone()).ellipsis(), t.text_secondary);
            half(ui, "after");
        });
    }
}

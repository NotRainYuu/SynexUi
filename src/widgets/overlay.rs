//! Things that float above the rest: popovers and tooltips.

use super::list::row_scale;
use super::{ScrollArea, styled};
use crate::anim::Spring;
use crate::geom::{Vec2, vec2};
use crate::id::Id;
use crate::paint::GlassState;
use crate::style::{Style, Styled};
use crate::text::TextSpec;
use crate::theme::Glass;
use crate::ui::{Node, Placement, Response, Role, Semantics, Side, Ui};
use std::sync::Arc;

/// A sheet of glass above everything else that condenses out of the place it
/// belongs to. [`Popover`], [`Tooltip`] and
/// [`HoverCard`](crate::widgets::HoverCard) are built on this; use it directly for your own
/// floating widgets.
pub struct Floating {
    id: Id,
    placement: Placement,
    /// The distance to the widget is the one of the design.
    own_gap: bool,
    style: Style,
    glass: Option<Glass>,
    radius: Option<f32>,
    priority: i32,
    dismissable: bool,
    inert: bool,
    spring: Spring,
    close_spring: Spring,
}
styled!(Floating);

impl Floating {
    pub fn new(id: Id, placement: Placement) -> Self {
        Floating {
            id,
            placement,
            own_gap: false,
            style: Style::column().padding(6.0).gap(2.0).designed(),
            glass: None,
            radius: None,
            priority: 0,
            dismissable: true,
            inert: false,
            spring: Spring::new(0.32, 0.74),
            close_spring: Spring::new(0.14, 1.0),
        }
    }
    /// Next to a widget, starts or centres or ends aligned (0, 0.5, 1).
    pub fn beside(id: Id, anchor: Id, side: Side, align: f32) -> Self {
        Floating { own_gap: true, ..Floating::new(id, Placement::Anchor { to: anchor, side, align, gap: 8.0, match_width: false }) }
    }
    pub fn glass(mut self, g: Glass) -> Self {
        self.glass = Some(g);
        self
    }
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }
    pub fn priority(mut self, p: i32) -> Self {
        self.priority = p;
        self
    }
    /// Leave [`Ui::dismissed`] and the pointer alone, as tooltips do.
    pub fn passive(mut self) -> Self {
        self.dismissable = false;
        self.inert = true;
        self
    }
    /// How it comes in.
    pub fn spring(mut self, s: Spring) -> Self {
        self.spring = s;
        self
    }
    /// How it leaves; by default quickly. It never comes back on the way, so only the time counts.
    pub fn close_spring(mut self, s: Spring) -> Self {
        self.close_spring = s;
        self
    }

    /// Show the content while `open`, and while it fades out afterwards. Returns
    /// `None` when nothing is drawn.
    pub fn show<R>(mut self, ui: &mut Ui, open: bool, f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        crate::widgets::dressed!(self, ui, show(open, f));
        let id = self.id;
        // `presence` makes it a little shorter.
        let spring = if open { self.spring } else { Spring::new(self.close_spring.response / 0.7, 1.0) };
        let v = ui.presence(id.with("presence"), open, spring)?;
        let (t, k) = (ui.theme(), row_scale(ui));
        if let (true, Placement::Anchor { gap, .. }) = (self.own_gap, &mut self.placement) {
            *gap *= k;
        }
        // Grow out of the anchor, whichever side there was room on.
        let (origin, from) = match self.placement {
            Placement::Fill => (vec2(0.5, 0.5), Vec2::ZERO),
            Placement::At(_) => (vec2(0.0, 0.0), vec2(0.0, -6.0)),
            Placement::Anchor { side, align, .. } => match ui.overlay_side(id).unwrap_or(side) {
                Side::Bottom => (vec2(align, 0.0), vec2(0.0, -8.0)),
                Side::Top => (vec2(align, 1.0), vec2(0.0, 8.0)),
                Side::Right => (vec2(0.0, align), vec2(-8.0, 0.0)),
                Side::Left => (vec2(1.0, align), vec2(8.0, 0.0)),
            },
        };
        let mut n = Node::new(id, self.style.scaled(k))
            .overlay(self.placement)
            .priority(self.priority)
            .glass(self.glass.unwrap_or(t.glass_overlay), self.radius.unwrap_or(t.radius_lg), GlassState { amount: v, touch: None })
            .opacity((v * 1.6).clamp(0.0, 1.0))
            .scale(0.86 + 0.14 * v)
            .origin(origin.x, origin.y)
            .offset(from * k * (1.0 - v))
            .inert(self.inert || !open);
        if self.dismissable && open {
            n = n.dismissable();
        }
        Some(ui.add(n, |ui| ui.with_scope(id, f)))
    }
}

/// A floating panel attached to a widget, usually a button.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, open: &mut bool) {
/// let button = ui.button("Options");
/// if button.clicked() {
///     *open = !*open;
/// }
/// Popover::new(&button).show(ui, open, |ui| ui.label("Anything goes here"));
/// # }
/// ```
pub struct Popover {
    anchor: Id,
    side: Side,
    align: f32,
    gap: Option<f32>,
    match_width: bool,
    glass: Option<Glass>,
    radius: Option<f32>,
    springs: [Option<Spring>; 2],
    style: Style,
}
styled!(Popover);

impl Popover {
    pub fn new(anchor: &Response) -> Self {
        Popover {
            anchor: anchor.id,
            side: Side::Bottom,
            align: 0.5,
            gap: None,
            match_width: false,
            glass: None,
            radius: None,
            springs: [None; 2],
            style: Style::column().padding(16.0).gap(10.0).designed(),
        }
    }
    /// Preferred side; the opposite one is used when there is no room.
    pub fn side(mut self, s: Side) -> Self {
        self.side = s;
        self
    }
    /// 0 lines up the starts, 0.5 the centres, 1 the ends.
    pub fn align_to(mut self, a: f32) -> Self {
        self.align = a;
        self
    }
    pub fn distance(mut self, gap: f32) -> Self {
        self.gap = Some(gap);
        self
    }
    /// At least as wide as the anchor.
    pub fn match_width(mut self) -> Self {
        self.match_width = true;
        self
    }
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }
    /// Your own glass for it.
    pub fn glass(mut self, g: Glass) -> Self {
        self.glass = Some(g);
        self
    }
    /// How it comes in.
    pub fn spring(mut self, s: Spring) -> Self {
        self.springs[0] = Some(s);
        self
    }
    /// How it leaves.
    pub fn close_spring(mut self, s: Spring) -> Self {
        self.springs[1] = Some(s);
        self
    }
    /// Closes itself (by setting `open` to false) on Escape and on clicks outside, when it is
    /// disabled and when its widget is scrolled out of sight. Then the widget gets the keyboard
    /// focus back.
    pub fn show<R>(mut self, ui: &mut Ui, open: &mut bool, f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        crate::widgets::dressed!(self, ui, show(open, f));
        let id = self.anchor.with("popover");
        let gone = ui.rect_of(self.anchor).is_some_and(|r| !r.is_empty()) && ui.screen_rect(self.anchor).is_some_and(|r| r.is_empty());
        if *open && (gone || !ui.is_enabled() || ui.dismissed(id, Some(self.anchor))) {
            *open = false;
        }
        let (was_open, mut before): (bool, Option<Id>) = ui.state(id);
        if *open && !was_open {
            before = ui.focused();
        } else if was_open && !*open && ui.focused().is_none_or(|f| ui.focusable_in(id).contains(&f)) {
            // Unless the user went on to something else.
            let back = [Some(self.anchor), before].into_iter().flatten().find(|b| ui.can_focus(*b));
            match back {
                Some(b) => ui.focus(b),
                None => ui.clear_focus(),
            }
        }
        ui.set_state(id, (*open, before));
        let k = row_scale(ui);
        let place = Placement::Anchor { to: self.anchor, side: self.side, align: self.align, gap: self.gap.unwrap_or(10.0 * k), match_width: self.match_width };
        // Higher than the window: the content scrolls. Nothing changes for what fits.
        let tight = ui.rect_of(id).is_some_and(|r| r.h > ui.window_size().y - 17.0);
        let style = self.style.scaled(k);
        let mut inner = style.clone();
        let mut fl = Floating::new(id, place).styled(|_| style);
        (fl.glass, fl.radius) = (self.glass, self.radius);
        fl.spring = self.springs[0].unwrap_or(fl.spring);
        fl.close_spring = self.springs[1].unwrap_or(fl.close_spring);
        fl.show(ui, *open, |ui| {
            if !tight {
                return f(ui);
            }
            let auto = Style::default().t;
            (inner.t.size, inner.t.min_size, inner.t.max_size) = (auto.size, auto.min_size, auto.max_size);
            (inner.t.padding, inner.t.margin) = (auto.padding, auto.margin);
            ScrollArea::vertical().content(|_| inner).show(ui, |ui| ui.with_scope(id, f))
        })
    }
}

/// When tooltips may appear: after a pause, or at once while moving from one to the next.
#[derive(Clone, Copy, Default)]
struct TooltipClock {
    since: Option<f64>,
}

/// Explains a widget while the pointer rests on it or the keyboard is at it.
pub struct Tooltip {
    anchor: Response,
    side: Side,
    delay: f32,
    material: Option<std::rc::Rc<crate::material::Material>>,
}

impl Tooltip {
    pub fn new(anchor: &Response) -> Self {
        Tooltip { anchor: *anchor, side: Side::Top, delay: 0.5, material: None }
    }
    pub fn side(mut self, s: Side) -> Self {
        self.side = s;
        self
    }
    /// Seconds the pointer must rest first, 0.5 unless set.
    pub fn delay(mut self, secs: f32) -> Self {
        self.delay = secs;
        self
    }
    pub fn text(mut self, ui: &mut Ui, text: impl Into<Arc<str>>) {
        crate::widgets::dressed!(self.material, self, ui, text(text));
        let text = text.into();
        let id = self.anchor.id.with("tooltip");
        self.show(ui, |ui| {
            let (t, k) = (ui.theme(), row_scale(ui));
            ui.describe(id, Semantics::new(Role::Tooltip, &*text));
            let id = ui.make_id("text");
            ui.text_node(id, Style::row().max_width(280.0 * k), TextSpec::new(text, t.caption.clone()).wrap(), t.text);
        });
    }
    /// Make it, and what is in it, of another material than the rest. See
    /// [`Styled::material`](crate::style::Styled::material).
    pub fn material(mut self, m: impl Into<crate::material::Material>) -> Self {
        self.material = Some(std::rc::Rc::new(m.into()));
        self
    }
    /// A tooltip with any content. It cannot be interacted with.
    pub fn show(mut self, ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
        crate::widgets::dressed!(self.material, self, ui, show(f));
        let a = self.anchor;
        let id = a.id.with("tooltip");
        let warm = Id::new("synex-tooltip-warm");
        let now = ui.time();
        let mut clock: TooltipClock = ui.state(id);
        // A disabled widget does not react, but may be the one that needs an explanation.
        let wanted = (a.hovered || a.focus_visible || (!a.enabled && ui.is_under_pointer(a.id))) && !a.pressed;
        if wanted {
            clock.since.get_or_insert(now);
        } else {
            clock.since = None;
        }
        // A press hides it until the pointer comes back.
        if a.press_started || a.clicked {
            clock.since = Some(f64::MAX);
        }
        ui.set_state(id, clock);
        let recently = ui.state::<Option<f64>>(warm).is_some_and(|t| now - t < 0.35);
        let waited = clock.since.map_or(0.0, |s| (now - s) as f32);
        let open = wanted && clock.since.is_some_and(|s| s <= now) && (recently || waited >= self.delay);
        if open {
            ui.set_state(warm, Some(now));
        } else if wanted && clock.since.is_some_and(|s| s <= now) {
            ui.request_repaint_after(self.delay - waited);
        }
        let (radius, k) = (ui.theme().radius_sm, row_scale(ui));
        Floating::beside(id, a.id, self.side, 0.5)
            .passive()
            .priority(100)
            .radius(radius)
            .styled(|_| Style::column().padding((11.0 * k, 7.0 * k)))
            .show(ui, open, f);
    }
}

impl Response {
    /// Explain the widget when the pointer rests on it.
    pub fn tooltip(self, ui: &mut Ui, text: impl Into<Arc<str>>) -> Response {
        Tooltip::new(&self).text(ui, text);
        self
    }
}

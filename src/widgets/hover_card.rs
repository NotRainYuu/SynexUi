//! A card with more about a widget, for as long as the pointer rests on either of them.

use super::dialog::is_inside;
use super::list::row_scale;
use super::{Floating, ScrollArea, styled};
use crate::id::Id;
use crate::style::{Style, Styled};
use crate::ui::{Placement, Response, Side, Ui};

/// Any content beside a widget the pointer rests on. Unlike in a [`Tooltip`](super::Tooltip) the
/// pointer may move into it, to press a button or follow a link there.
///
/// It also opens when the keyboard gets to the widget, and Tab leads on into the card. A finger
/// opens it by resting on the widget, unless that opens a [`ContextMenu`](super::ContextMenu);
/// then it stays until something else is touched. Escape, a click on the widget and dragging it
/// close it; while the user types in it, it stays.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, following: &mut bool) {
/// let person = Avatar::new("Ada Lovelace").show(ui);
/// HoverCard::new(&person).width(260.0).show(ui, |ui| {
///     ui.subheading("Ada Lovelace");
///     ui.secondary("Wrote the first program.");
///     ui.switch("Follow", following);
/// });
/// # }
/// ```
pub struct HoverCard {
    anchor: Response,
    side: Side,
    align: f32,
    gap: Option<f32>,
    delay: f32,
    linger: f32,
    radius: Option<f32>,
    style: Style,
}
styled!(HoverCard);

#[derive(Clone, Copy, Default)]
struct Hovering {
    open: bool,
    /// When the pointer or the keyboard came to the widget.
    since: Option<f64>,
    /// Something is on the widget or on the card, and when that was so last.
    here: bool,
    last: f64,
    /// Closed on purpose: it does not open again before the pointer has left.
    hushed: bool,
    /// Opened by a finger, which has to be lifted to use the card.
    kept: bool,
    /// The card was in use in the last frame.
    used: bool,
}

/// The card that opened last, and when it was seen last.
fn latest() -> Id {
    Id::new("synex-hover-card")
}

impl HoverCard {
    pub fn new(anchor: &Response) -> Self {
        HoverCard {
            anchor: *anchor,
            side: Side::Bottom,
            align: 0.5,
            gap: None,
            delay: 0.4,
            linger: 0.25,
            radius: None,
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
    /// Seconds the pointer must rest first, 0.4 unless set. On the way from one card to the next
    /// it does not have to.
    pub fn delay(mut self, secs: f32) -> Self {
        self.delay = secs;
        self
    }
    /// Seconds the card stays after the pointer has left, 0.25 unless set. It has to be long enough
    /// for the way from the widget to the card.
    pub fn linger(mut self, secs: f32) -> Self {
        self.linger = secs;
        self
    }
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }

    /// Call it in every frame, right after the widget. Returns `None` while nothing is drawn.
    pub fn show<R>(mut self, ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        super::dressed!(self, ui, show(f));
        let a = self.anchor;
        let id = a.id.with("hover-card");
        let now = ui.time();
        let mut s: Hovering = ui.state(id);
        let finger = ui.finger_on_screen();
        // Also in a menu that was opened from the card, and while a slider in it is held.
        let within = |ui: &Ui, w: Option<Id>| w.is_some_and(|w| w == id || is_inside(ui, w, id));
        // The pointer that clicked a button in it takes the card along when it leaves.
        let keys = (ui.focus_shows() || ui.is_typing()) && within(ui, ui.focused());
        let used = s.open && (keys || within(ui, ui.under_pointer()) || s.used && ui.is_pointer_down());
        s.used = used;
        // For a finger, a menu comes before the card: there is no other way to it.
        let pointed = a.hovered && !(finger && !s.kept && ui.rests_for_menu(a.id));
        let on = a.enabled && (pointed || a.focus_visible);
        if on {
            s.since.get_or_insert(now);
        } else {
            (s.since, s.hushed) = (None, false);
        }
        let here = on || used || s.kept;
        if here || s.here {
            // Also in the frame in which it leaves: until then the window may have slept.
            s.last = now;
        }
        s.here = here;
        if s.open && ui.dismissed(id, Some(a.id)) || a.clicked || a.dragged || a.pressed && !finger {
            let back = s.open && within(ui, ui.focused()) && ui.can_focus(a.id);
            if back {
                ui.focus(a.id);
            }
            (s.open, s.kept, s.hushed) = (false, false, on || back);
        }

        let newest: Option<(Id, f64)> = ui.state(latest());
        let warm = newest.is_some_and(|n| now - n.1 < 0.35);
        let waited = s.since.map_or(0.0, |t| (now - t) as f32);
        if !s.open && on && !s.hushed {
            if warm || waited >= self.delay {
                s.open = true;
                if finger {
                    // Lifting it is no click on the widget.
                    s.kept = true;
                    ui.use_up_press();
                }
            } else if self.delay.is_finite() {
                ui.request_repaint_after(self.delay - waited + 0.001);
            }
        }
        if s.open {
            let left = self.linger.max(0.0) - (now - s.last) as f32;
            // Another card takes its place at once.
            let replaced = !on && !used && newest.is_some_and(|n| n.0 != id && now - n.1 < 0.1);
            let hidden = ui.screen_rect(a.id).is_some_and(|r| r.is_empty()) && !a.rect.is_empty();
            if left < 0.0 || replaced || hidden || !a.enabled {
                (s.open, s.kept) = (false, false);
            } else if !here && left.is_finite() {
                ui.request_repaint_after(left + 0.001);
            }
        }
        if s.open && s.last == now {
            ui.set_state(latest(), Some((id, now)));
        }
        ui.set_state(id, s);

        let k = row_scale(ui);
        let place = Placement::Anchor { to: a.id, side: self.side, align: self.align, gap: self.gap.unwrap_or(10.0 * k), match_width: false };
        let radius = self.radius.unwrap_or(ui.theme().radius_lg);
        // Higher than the window: the content scrolls. Nothing changes for what fits.
        let tight = ui.rect_of(id).is_some_and(|r| r.h > ui.window_size().y - 17.0);
        let style = self.style.scaled(k);
        let mut inner = style.clone();
        Floating::new(id, place).radius(radius).styled(|_| style).show(ui, s.open, |ui| {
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

//! What happened, one thing below the other.

use super::badge::badge_color;
use super::list::row_scale;
use super::{Tone, styled};
use crate::geom::{Rect, Vec2, rect, vec2};
use crate::icons::Icon;
use crate::id::Id;
use crate::style::{Align, Style};
use crate::text::{TextAlign, TextSpec, TextSystem};
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

/// Diameter of a dot, and of the disc behind an icon.
const DOT: f32 = 10.0;
const DISC: f32 = 28.0;

/// What the events have in common. The last one is known only after all of them were added,
/// which is early enough for the layout and for drawing.
#[derive(Clone, Default)]
struct Shared {
    /// For each event how far below its top the line from the one before may come.
    ends: Rc<RefCell<Vec<f32>>>,
    /// Width of the widest dot, and of the widest time before the line.
    rail: Rc<Cell<f32>>,
    times: Rc<Cell<f32>>,
    /// The event at this place has not happened yet.
    pending: Rc<Cell<Option<usize>>>,
    before: bool,
    gap: f32,
}

fn timeline_key() -> Id {
    Id::new("synex-timeline")
}

/// Room for the widest, and beside it.
fn as_wide((widest, beside): &(Rc<Cell<f32>>, f32), _: &mut TextSystem, _: Option<f32>) -> Vec2 {
    vec2(widest.get() + beside, 0.0)
}

/// A list of events along a line, each a [`TimelineEvent`].
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// Timeline::new().show(ui, |ui| {
///     TimelineEvent::new("Order placed").time("09:12").show(ui);
///     TimelineEvent::new("Shipped").time("14:30").icon(icons::PACKAGE).tone(Tone::Accent).show(ui);
///     TimelineEvent::new("Delivered").text("Tomorrow before noon").pending(true).show(ui);
/// });
/// # }
/// ```
pub struct Timeline {
    before: bool,
    gap: Option<f32>,
    style: Style,
}
styled!(Timeline);

impl Default for Timeline {
    fn default() -> Self {
        Timeline::new()
    }
}

impl Timeline {
    pub fn new() -> Self {
        Timeline { before: false, gap: None, style: Style::column() }
    }
    /// Put the times before the line, where they are lined up, instead of at the end.
    pub fn times_first(mut self) -> Self {
        self.before = true;
        self
    }
    /// Space between the events, 22 unless set.
    pub fn spacing(mut self, px: f32) -> Self {
        self.gap = Some(if px.is_finite() { px.max(0.0) } else { 0.0 });
        self
    }

    /// Show the events that `f` adds.
    pub fn show<R>(mut self, ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
        super::dressed!(self, ui, show(f));
        let id = ui.make_id("timeline");
        let around: Option<Shared> = ui.state(timeline_key());
        let gap = self.gap.unwrap_or(22.0 * row_scale(ui));
        ui.set_state(timeline_key(), Some(Shared { before: self.before, gap, ..Default::default() }));
        ui.describe(id, Semantics::new(Role::List, ""));
        let out = ui.add(Node::new(id, self.style), |ui| ui.with_scope(id, f));
        ui.set_state(timeline_key(), around);
        out
    }
}

/// One event of a [`Timeline`]: a dot or an icon, a title, and what belongs to it.
pub struct TimelineEvent<'a> {
    title: Arc<str>,
    text: Option<Arc<str>>,
    time: Option<Arc<str>>,
    icon: Option<Icon>,
    tone: Option<Tone>,
    pending: bool,
    content: Option<Box<dyn FnOnce(&mut Ui) + 'a>>,
}

impl<'a> TimelineEvent<'a> {
    pub fn new(title: impl Into<Arc<str>>) -> Self {
        TimelineEvent { title: title.into(), text: None, time: None, icon: None, tone: None, pending: false, content: None }
    }
    /// A quieter text below the title.
    pub fn text(mut self, s: impl Into<Arc<str>>) -> Self {
        self.text = Some(s.into());
        self
    }
    /// When it happened, in your own words.
    pub fn time(mut self, s: impl Into<Arc<str>>) -> Self {
        self.time = Some(s.into());
        self
    }
    /// An icon on a disc in place of the dot.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// Colour of the dot or the icon.
    pub fn tone(mut self, t: Tone) -> Self {
        self.tone = Some(t);
        self
    }
    /// It has not happened yet: an empty dot at the end of a dotted line.
    pub fn pending(mut self, on: bool) -> Self {
        self.pending = on;
        self
    }
    /// Any widgets below the texts.
    pub fn content(mut self, f: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.content = Some(Box::new(f));
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let id = ui.make_id(("event", &self.title));
        let resp = ui.interact(id, Sense::HOVER);
        let (t, k) = (ui.theme(), row_scale(ui));
        let (dot, disc, beside) = (DOT * k, DISC * k, 14.0 * k);
        let line: Option<Shared> = ui.state(timeline_key());
        let line = line.unwrap_or_default();
        let i = line.ends.borrow().len();
        if self.pending && line.pending.get().is_none() {
            line.pending.set(Some(i));
        }
        let mut about = Semantics::new(Role::ListItem, &*self.title);
        about.value = match (&self.time, &self.text) {
            (Some(a), Some(b)) => Some(format!("{a}, {b}")),
            (a, b) => a.as_ref().or(b.as_ref()).map(|s| s.to_string()),
        };
        ui.describe(id, about);

        let title = TextSpec::new(self.title, t.body_strong.clone()).wrap();
        let first = t.body_strong.size * t.body_strong.line_height;
        let size = if self.icon.is_some() { disc } else { dot };
        line.rail.set(line.rail.get().max(size));
        let time = self.time.map(|s| TextSpec::new(s, t.caption.clone()));
        // The small text stands on the same line as the title.
        let sink = ((first - t.caption.size * t.caption.line_height) * 0.5 + (t.body_strong.size - t.caption.size) * 0.35).max(0.0);
        if let Some(s) = time.as_ref().filter(|_| line.before) {
            line.times.set(line.times.get().max(ui.layout_text(s, None).size.x.ceil()));
        }

        // The colours of text are made for thin lines such as those of an icon. In light mode they
        // are too dark for a patch.
        let (ink, fill) = (self.tone.map(|c| c.color(ui)), self.tone.map(|c| badge_color(ui, c)));
        let color = if self.icon.is_some() { ink } else { fill }.unwrap_or(t.text_secondary);
        let well = if t.is_dark() { ink } else { fill }.map_or(t.fill_hover, |c| c.fade(0.18));
        let track = t.text_tertiary.fade(0.55);
        let (icon, pending) = (self.icon, self.pending);
        // Dots, icons and titles have their middle at the same height.
        let above = if self.icon.is_some() { ((disc - first) * 0.5).max(0.0) } else { 0.0 };
        let middle = above + first * 0.5;
        // Between a dot and the line.
        let free = size * 0.5 + if self.icon.is_some() { 5.0 * k } else { 4.0 * k };
        line.ends.borrow_mut().push(middle - free);
        ui.add(Node::new(id, Style::row().align(Align::Stretch)), |ui| {
            if line.before {
                let (spec, color) = (time.clone(), t.text_secondary);
                let node = Node::new(id.with("time"), Style::row().shrink(0.0)).measure_by((line.times.clone(), beside), as_wide);
                ui.leaf(node.paint(move |p, r| {
                    if let Some(s) = &spec {
                        let l = p.layout_text(&s.clone().align(TextAlign::End), Some(r.w - beside));
                        p.text(&l, vec2(r.x, r.y + above + sink), color);
                    }
                }));
            }
            let shared = line.clone();
            let node = Node::new(id.with("rail"), Style::row().shrink(0.0)).measure_by((line.rail.clone(), beside), as_wide);
            ui.leaf(node.paint(move |p, r| {
                let c = vec2(r.x + shared.rail.get() * 0.5, r.y + middle);
                if let Some(end) = shared.ends.borrow().get(i + 1) {
                    let (from, to) = (c.y + free, r.bottom() + end);
                    if shared.pending.get().is_none_or(|at| at > i + 1) {
                        p.rect(rect(c.x - 0.75 * k, from, 1.5 * k, (to - from).max(0.0)), 0.75 * k, track);
                    } else {
                        let n = ((to - from) / (6.0 * k)).floor().max(1.0);
                        for j in 0..n as usize {
                            p.circle(vec2(c.x, from + (to - from) * (j as f32 + 0.5) / n), 1.0 * k, track);
                        }
                    }
                }
                match icon {
                    Some(icon) => {
                        if pending {
                            p.stroke(Rect::from_center_size(c, Vec2::splat(disc)), disc * 0.5, 1.5 * k, track);
                        } else {
                            p.circle(c, disc * 0.5, well);
                        }
                        p.icon(icon, Rect::from_center_size(c, Vec2::splat(15.0 * k)), color);
                    }
                    None if pending => p.stroke(Rect::from_center_size(c, Vec2::splat(dot)), dot * 0.5, 1.75 * k, color),
                    None => p.circle(c, dot * 0.5, color),
                }
            }));
            ui.add(Node::new(id.with("body"), Style::column().grow(1.0).padding((0.0, above, 0.0, 0.0))), |ui| {
                ui.add(Node::new(id.with("head"), Style::row().gap(12.0 * k).align(Align::Start)), |ui| {
                    ui.text_node(id.with("title"), Style::row().grow(1.0), title, if pending { t.text_secondary } else { t.text });
                    if let Some(s) = time.filter(|_| !line.before) {
                        ui.text_node(id.with("time"), Style::row().shrink(0.0).margin((0.0, sink, 0.0, 0.0)), s, t.text_secondary);
                    }
                });
                if let Some(s) = self.text {
                    let quiet = TextSpec::new(s, t.caption.clone().size(13.0 * k)).wrap();
                    ui.text_node(id.with("text"), Style::row().margin((0.0, 2.0 * k, 0.0, 0.0)), quiet, t.text_secondary);
                }
                if let Some(f) = self.content {
                    ui.add(Node::new(id.with("content"), Style::column().gap(8.0 * k).padding((0.0, 10.0 * k, 0.0, 0.0))), |ui| ui.with_scope(id, f));
                }
                let below = (line.ends.clone(), i, line.gap);
                ui.leaf(Node::new(id.with("below"), Style::row().shrink(0.0)).measure_by(below, |(ends, i, gap), _, _| {
                    vec2(0.0, if i + 1 < ends.borrow().len() { *gap } else { 0.0 })
                }));
            });
        });
        resp
    }
}

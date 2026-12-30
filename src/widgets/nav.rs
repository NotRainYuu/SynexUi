//! Finding your way: breadcrumbs, pagination, steps, page dots and links.

use super::button::{PressMotion, focus_ring, tinted_glass};
use super::list::row_scale;
use super::overlay::Popover;
use super::scroll::ScrollArea;
use super::styled;
use crate::anim::Spring;
use crate::color::Color;
use crate::geom::{Radii, Rect, Vec2, lerp, rect, vec2};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::input::{CursorIcon, Key, Modifiers};
use crate::paint::{GlassState, Painter};
use crate::style::{Align, Len, Style, Styled};
use crate::text::{TextSpec, TextStyle};
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui};
use std::sync::Arc;

// --- Shared by the navigation widgets ----------------------------------------

#[derive(Clone, Copy, Default)]
struct SpanState {
    key: Option<Id>,
    lo: f32,
    hi: f32,
}

/// Both ends of a highlight that belongs to the item `key`, which is at `lo..hi`.
///
/// The highlight sticks to its item without lag while the item moves. When `key`
/// changes it flows over to the new item like a drop: the front runs ahead, the back
/// follows.
pub(crate) fn liquid_span(ui: &mut Ui, id: Id, key: Id, lo: f32, hi: f32) -> (f32, f32) {
    let was: SpanState = ui.state(id);
    let (a, b) = (id.with("lo"), id.with("hi"));
    if was.key.is_some_and(|k| k != key) {
        // Animate the distance to the item, not the position, and keep the momentum.
        for (end, from, to) in [(a, was.lo, lo), (b, was.hi, hi)] {
            let v = ui.velocity(end);
            ui.set_animation(end, from - to);
            ui.impulse(end, v);
        }
    }
    let forward = was.lo + was.hi < lo + hi;
    let (front, back) = (Spring::new(0.25, 0.84), Spring::new(0.40, 0.80));
    let (sa, sb) = if forward { (back, front) } else { (front, back) };
    let x0 = lo + ui.animate(a, 0.0, sa);
    let x1 = (hi + ui.animate(b, 0.0, sb)).max(x0 + (hi - lo) * 0.5);
    ui.set_state(id, SpanState { key: Some(key), lo: x0, hi: x1 });
    (x0, x1)
}

/// How much a drop gets thinner while it is stretched from `rest` to `now`.
pub(crate) fn squash(now: f32, rest: f32) -> f32 {
    let k = now / rest.max(1.0);
    (1.0 - (k - 1.0) * 0.10).clamp(0.78, 1.06)
}

/// Share of `a..b` that is covered by `lo..hi`.
pub(crate) fn coverage(lo: f32, hi: f32, a: f32, b: f32) -> f32 {
    ((hi.min(b) - lo.max(a)) / (b - a).max(1.0)).clamp(0.0, 1.0)
}

/// 0 below `a`, 1 above `b`, smooth in between.
pub(crate) fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The weight used by every navigation label. It stays the same when an item is
/// selected, so nothing shifts.
pub(crate) fn nav_font(ui: &Ui) -> TextStyle {
    ui.theme().body.clone().weight(500)
}

/// One line of text, vertically centred, shortened if it does not fit.
pub(crate) fn paint_line(p: &mut Painter, text: &Arc<str>, font: TextStyle, r: Rect, color: Color) {
    if r.w < 4.0 || text.is_empty() {
        return;
    }
    let l = p.layout_text(&TextSpec::new(text.clone(), font).ellipsis(), Some(r.w + 0.5));
    p.text(&l, vec2(r.x, r.center().y - l.size.y * 0.5), color);
}

pub(crate) fn text_width(ui: &mut Ui, text: &Arc<str>, font: &TextStyle) -> f32 {
    ui.layout_text(&TextSpec::new(text.clone(), font.clone()), None).size.x.ceil()
}

fn badge_font() -> TextStyle {
    TextStyle::new(11.0, 650)
}
pub(crate) const BADGE_HEIGHT: f32 = 18.0;

/// Width of a badge; one without text is a dot.
pub(crate) fn badge_width(ui: &mut Ui, text: &Arc<str>) -> f32 {
    if text.is_empty() { 8.0 } else { (text_width(ui, text, &badge_font()) + 11.0).clamp(BADGE_HEIGHT, 64.0) }
}
/// Draw a badge inside `r`, which is as wide as [`badge_width`] says.
pub(crate) fn paint_badge(p: &mut Painter, r: Rect, text: &Arc<str>, bg: Color, fg: Color) {
    if text.is_empty() {
        p.circle(r.center(), 4.0, bg);
        return;
    }
    let r = Rect::from_center_size(r.center(), vec2(r.w, BADGE_HEIGHT));
    p.rect(r, Radii::PILL, bg);
    p.text_centered(&TextSpec::new(text.clone(), badge_font()), r.inset((3.0, 0.0).into()), fg);
}

/// A plain list of entries inside a popover, for what did not fit elsewhere.
/// `entry` gives icon, label and whether it is ticked. Returns the one picked.
pub(crate) fn overflow_list(ui: &mut Ui, count: usize, entry: impl Fn(usize) -> (Option<Icon>, Arc<str>, bool)) -> Option<usize> {
    let k = row_scale(ui);
    let row = 34.0 * k;
    let t = ui.theme();
    let font = t.body.clone();
    let widest = (0..count.min(100)).map(|i| text_width(ui, &entry(i).1, &font)).fold(0.0, f32::max);
    let (w, h) = ((widest + 76.0 * k).clamp(150.0 * k, 280.0 * k), count as f32 * row);
    let area = ui.make_id("overflow-list");
    let view = h.min(row * 9.0);
    let top = ui.scroll_offset(area).y;
    let mut picked = None;
    ScrollArea::vertical().id(area).size(w, view).grow(0.0).content(|s| s.gap(0.0)).show(ui, |ui| {
        let list = ui.make_id("rows");
        ui.add(Node::new(list, Style::column().height(h)), |ui| {
            let first = (top / row).floor().max(0.0) as usize;
            let last = (((top + view) / row).ceil() as usize + 1).min(count);
            for i in first..last {
                let (icon, label, on) = entry(i);
                let id = list.with(i);
                let r = ui.interact(id, Sense::CLICK);
                ui.describe(id, Semantics::new(Role::MenuItem, &*label));
                if r.clicked {
                    picked = Some(i);
                }
                let hover = ui.animate_bool(id.with("hover"), r.hovered || r.focus_visible, Spring::TIGHT).clamp(0.0, 1.0);
                let (fill, text, quiet, font) = (t.fill_hover, t.text, t.text_secondary, font.clone());
                let radius = (t.radius_lg - 6.0 * k).min(row * 0.5);
                let style = Style::row().size(Len::FULL, row).absolute(Some(0.0), Some(i as f32 * row), None, None);
                ui.leaf(Node::new(id, style).paint(move |p, r| {
                    p.rect(r, radius, fill.fade(hover));
                    if let Some(i) = icon {
                        p.icon(i, rect(r.x + 12.0 * k, r.y, 17.0 * k, r.h), quiet.lerp(text, hover));
                    }
                    let x = if icon.is_some() { 39.0 * k } else { 14.0 * k };
                    paint_line(p, &label, font, rect(r.x + x, r.y, r.w - x - 34.0 * k, r.h), text);
                    if on {
                        p.icon(icons::CHECK, rect(r.right() - 28.0 * k, r.y, 15.0 * k, r.h), text);
                    }
                }));
            }
        });
    });
    picked
}

/// Conversions that let lists of plain strings and `(icon, text)` pairs stand in for
/// items.
macro_rules! item_from {
    ($t:ident) => {
        impl From<&str> for $t {
            fn from(s: &str) -> Self {
                $t::new(s)
            }
        }
        impl From<&&str> for $t {
            fn from(s: &&str) -> Self {
                $t::new(*s)
            }
        }
        impl From<String> for $t {
            fn from(s: String) -> Self {
                $t::new(s)
            }
        }
        impl From<&String> for $t {
            fn from(s: &String) -> Self {
                $t::new(s.as_str())
            }
        }
        impl From<std::sync::Arc<str>> for $t {
            fn from(s: std::sync::Arc<str>) -> Self {
                $t::new(s)
            }
        }
        impl From<&std::sync::Arc<str>> for $t {
            fn from(s: &std::sync::Arc<str>) -> Self {
                $t::new(s.clone())
            }
        }
        impl From<&$t> for $t {
            fn from(s: &$t) -> Self {
                s.clone()
            }
        }
        impl From<($crate::icons::Icon, &str)> for $t {
            fn from((i, s): ($crate::icons::Icon, &str)) -> Self {
                $t::new(s).icon(i)
            }
        }
        impl From<&($crate::icons::Icon, &str)> for $t {
            fn from((i, s): &($crate::icons::Icon, &str)) -> Self {
                $t::new(*s).icon(*i)
            }
        }
    };
}
pub(crate) use item_from;

// --- Breadcrumb --------------------------------------------------------------

/// One level of a [`Breadcrumb`]. Plain strings and `(icon, text)` pairs convert to it.
#[derive(Clone, Debug, PartialEq)]
pub struct BreadcrumbItem {
    label: Arc<str>,
    icon: Option<Icon>,
}
item_from!(BreadcrumbItem);

impl BreadcrumbItem {
    /// A level with this name.
    pub fn new(label: impl Into<Arc<str>>) -> Self {
        BreadcrumbItem { label: label.into(), icon: None }
    }
    /// An icon before the name.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
}

/// The way from the start to the current place. When there is not enough room the
/// middle folds into a `…` button that lists the hidden levels.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, path: &mut Vec<String>) {
/// if let Some(level) = Breadcrumb::new(&*path).show(ui).picked {
///     path.truncate(level + 1);
/// }
/// # }
/// ```
pub struct Breadcrumb {
    items: Vec<BreadcrumbItem>,
    id: Option<Id>,
    style: Style,
}
styled!(Breadcrumb);

/// What happened to a [`Breadcrumb`].
#[derive(Clone, Copy, Debug)]
pub struct BreadcrumbResponse {
    /// The whole path.
    pub response: Response,
    /// The level the user wants to go to.
    pub picked: Option<usize>,
}

/// Room between two levels, with the arrow in the middle.
const CRUMB_GAP: f32 = 30.0;
/// How far the ground of a level reaches beyond its text.
const CRUMB_PAD: f32 = 8.0;
const CRUMB_HEIGHT: f32 = 30.0;
/// Width of the button that stands for hidden levels.
const DOTS_WIDTH: f32 = 18.0;

impl Breadcrumb {
    /// The path from the outermost level to the current one.
    pub fn new<T: Into<BreadcrumbItem>>(items: impl IntoIterator<Item = T>) -> Self {
        Breadcrumb { items: items.into_iter().map(Into::into).collect(), id: None, style: Style::row() }
    }
    /// Use this id instead of one made from the place in the code, for example to keep the
    /// state when the widget moves.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Draw the path and report which level was clicked.
    pub fn show(mut self, ui: &mut Ui) -> BreadcrumbResponse {
        crate::widgets::dressed!(self, ui, show());
        let id = self.id.unwrap_or_else(|| ui.make_id("breadcrumb"));
        let mut response = ui.interact(id, Sense::NONE);
        let n = self.items.len();
        let k = row_scale(ui);
        let (crumb_gap, crumb_height) = (CRUMB_GAP * k, CRUMB_HEIGHT * k);
        let (font, strong) = (ui.theme().body.clone(), ui.theme().body_strong.clone());
        let items = &self.items;
        let width = |ui: &mut Ui, i: usize| {
            let f = if i + 1 == n { &strong } else { &font };
            let icon = if items[i].icon.is_some() { 21.0 * k } else { 0.0 };
            text_width(ui, &items[i].label, f).min(200.0 * k) + icon
        };
        // Everything in one line, as far as a window could show it.
        const FAR: f32 = 4000.0;
        let mut natural = 0.0;
        for i in 0..n {
            natural += width(ui, i) + if i > 0 { crumb_gap } else { 0.0 };
            if natural > FAR {
                break;
            }
        }
        let known = response.rect.w > 0.0;
        let room = if known { response.rect.w } else { natural };
        // Levels `hidden` are replaced by the `…` button.
        let mut hidden = 0..0;
        if n > 1 && natural > room + 0.5 {
            let dots = DOTS_WIDTH * k + crumb_gap;
            let mut left = room - width(ui, n - 1) - dots;
            let head = width(ui, 0) + crumb_gap;
            let keep_first = n > 2 && left >= head;
            if keep_first {
                left -= head;
            }
            let start = keep_first as usize;
            let mut tail = n - 1;
            while tail > start {
                let w = width(ui, tail - 1) + crumb_gap;
                if w > left {
                    break;
                }
                left -= w;
                tail -= 1;
            }
            hidden = start..tail;
        }

        let first_time = !ui.state::<bool>(id);
        ui.set_state(id, true);
        let mut picked = None;
        let style = self.style.width(natural.max(1.0)).max_width(Len::FULL).min_width(0.0).height(crumb_height).min_height(crumb_height);
        // Hide the very first frame, when the available width is not known yet.
        ui.add(Node::new(id, style).opacity(if known { 1.0 } else { 0.0 }), |ui| {
            ui.with_scope(id, |ui| {
                let mut i = 0;
                while i < n {
                    if hidden.contains(&i) {
                        if i > 0 {
                            arrow(ui, id.with("dots-arrow"));
                        }
                        let dots = id.with("dots");
                        if let Some(p) = folded(ui, dots, &items[hidden.clone()]) {
                            picked = Some(hidden.start + p);
                        }
                        i = hidden.end;
                        continue;
                    }
                    let cid = ui.make_id(("crumb", i, &items[i].label));
                    // Levels added later slide in.
                    if first_time {
                        ui.set_animation(cid.with("in"), 1.0);
                    }
                    let v = ui.animate_from(cid.with("in"), 0.0, 1.0, Spring::SNAPPY);
                    if i > 0 {
                        arrow(ui, cid.with("arrow"));
                    }
                    let w = width(ui, i);
                    if crumb(ui, cid, &items[i], w, i + 1 == n, v).clicked {
                        picked = Some(i);
                    }
                    i += 1;
                }
            });
        });
        response.changed = picked.is_some();
        BreadcrumbResponse { response, picked }
    }
}

fn arrow(ui: &mut Ui, id: Id) {
    let (c, k) = (ui.theme().text_tertiary, row_scale(ui));
    let style = Style::row().size(CRUMB_GAP * k, CRUMB_HEIGHT * k).shrink(0.0);
    ui.leaf(Node::new(id, style).glide(Spring::SNAPPY).paint(move |p, r| p.icon(icons::CHEVRON_RIGHT, r.centered_square(12.0 * k), c)));
}

fn crumb(ui: &mut Ui, id: Id, item: &BreadcrumbItem, w: f32, current: bool, v: f32) -> Response {
    let t = ui.theme();
    let k = row_scale(ui);
    let r = ui.interact(id, if current { Sense::HOVER } else { Sense::CLICK });
    let mut s = Semantics::new(Role::Link, &*item.label);
    if current {
        s = s.value(&*ui.tr("current"));
    }
    ui.describe(id, s);
    if r.hovered && !current {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let m = PressMotion::new(ui, &r);
    let hover = if current { 0.0 } else { m.hover };
    let color = if current { t.text } else { t.text_secondary.lerp(t.text, hover) };
    let font = if current { t.body_strong.clone() } else { t.body.clone() };
    let (fill, focus, icon, label) = (t.fill_hover, t.focus, item.icon, item.label.clone());
    let style = Style::row().size(w, (CRUMB_HEIGHT - 2.0) * k).shrink(if current { 1.0 } else { 0.0 }).min_width(0.0);
    let mut n = Node::new(id, style)
        .glide(Spring::SNAPPY)
        .scale(if current { 1.0 } else { m.scale })
        .opacity(v)
        .offset(vec2(-10.0 * k * (1.0 - v), 0.0))
        .paint(move |p, r| {
            p.rect(r.expand2(CRUMB_PAD * k, 0.0), 8.0 * k, fill.fade(hover));
            let mut x = 0.0;
            if let Some(i) = icon {
                p.icon(i, rect(r.x, r.y, 16.0 * k, r.h), color);
                x += 21.0 * k;
            }
            paint_line(p, &label, font, rect(r.x + x, r.y, r.w - x, r.h), color);
        });
    if r.focus_visible {
        n = n.paint_over(move |p, r| focus_ring(p, r.expand2(CRUMB_PAD * k - 3.0, -3.0), (8.0 * k - 3.0).max(0.0), focus));
    }
    ui.leaf(n);
    r
}

/// The `…` button and its list.
fn folded(ui: &mut Ui, id: Id, items: &[BreadcrumbItem]) -> Option<usize> {
    let t = ui.theme();
    let k = row_scale(ui);
    let r = ui.interact(id, Sense::CLICK);
    let mut open: bool = ui.state(id);
    if r.clicked {
        open = !open;
    }
    ui.describe(id, Semantics::new(Role::Button, "…").expanded(open));
    if r.hovered {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let m = PressMotion::new(ui, &r);
    let (fill, focus, c) = (t.fill_hover.fade(m.hover.max(open as u8 as f32)), t.focus, t.text_secondary.lerp(t.text, m.hover));
    let mut n = Node::new(id, Style::row().size(DOTS_WIDTH * k, (CRUMB_HEIGHT - 2.0) * k).shrink(0.0)).scale(m.scale).glide(Spring::SNAPPY).paint(move |p, r| {
        p.rect(r.expand2(CRUMB_PAD * k, 0.0), 8.0 * k, fill);
        p.icon(icons::MORE, r.centered_square(17.0 * k), c);
    });
    if r.focus_visible {
        n = n.paint_over(move |p, r| focus_ring(p, r.expand2(CRUMB_PAD * k - 3.0, -3.0), (8.0 * k - 3.0).max(0.0), focus));
    }
    ui.leaf(n);
    let picked = Popover::new(&r).padding(6.0 * k).show(ui, &mut open, |ui| {
        overflow_list(ui, items.len(), |i| (items[i].icon.or(Some(icons::FOLDER)), items[i].label.clone(), false))
    });
    let picked = picked.flatten();
    ui.set_state(id, open && picked.is_none());
    picked
}

// --- Pagination --------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
enum Slot {
    Page(usize),
    /// Skipped pages before (`false`) or after (`true`) the current one.
    Gap(bool),
}

/// Which pages to list in `m` places. `m` is odd and at least 5.
fn page_slots(page: usize, pages: usize, m: usize) -> Vec<Slot> {
    use Slot::*;
    if pages <= m {
        return (0..pages).map(Page).collect();
    }
    let last = pages - 1;
    if page <= m - 4 {
        return (0..m - 2).map(Page).chain([Gap(true), Page(last)]).collect();
    }
    if page >= pages - (m - 3) {
        return [Page(0), Gap(false)].into_iter().chain((pages - (m - 2)..pages).map(Page)).collect();
    }
    let side = (m - 5) / 2;
    [Page(0), Gap(false)].into_iter().chain((page - side..=page + side).map(Page)).chain([Gap(true), Page(last)]).collect()
}

/// Choose one of many pages. The first page is 0. A glass drop slides to the current
/// one, and long lists are shortened with an ellipsis that jumps ahead.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, page: &mut usize) {
/// if Pagination::new(42).show(ui, page).changed() {
///     // load the page
/// }
/// # }
/// ```
pub struct Pagination {
    pages: usize,
    siblings: usize,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}
styled!(Pagination);

impl Pagination {
    /// For this many pages.
    pub fn new(pages: usize) -> Self {
        Pagination { pages, siblings: 1, enabled: true, id: None, style: Style::row() }
    }
    /// Pages to show on each side of the current one; 1 by default.
    pub fn siblings(mut self, n: usize) -> Self {
        self.siblings = n.min(20);
        self
    }
    /// Use this id instead of one made from the place in the code, for example to keep the
    /// state when the widget moves.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// `false` fades it and makes it ignore the user.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    /// Draw the pages; `page` counts from 0.
    pub fn show(mut self, ui: &mut Ui, page: &mut usize) -> Response {
        crate::widgets::dressed!(self, ui, show(page));
        if !self.enabled {
            return ui.disabled(true, |ui| self.enabled(true).show(ui, page));
        }
        let id = self.id.unwrap_or_else(|| ui.make_id("pagination"));
        let mut resp = ui.interact(id, Sense::NONE);
        let t = ui.theme();
        let k = row_scale(ui);
        let pages = self.pages;
        let now = (*page).min(pages.saturating_sub(1));
        let page_id = |p: usize| id.with(("page", p));
        let mut go = None;

        if pages > 0 && ui.has_focus(page_id(now)) {
            for (key, to) in [
                (Key::Left, now.saturating_sub(1)),
                (Key::Right, (now + 1).min(pages - 1)),
                (Key::Home, 0),
                (Key::End, pages - 1),
            ] {
                if ui.consume_key(Modifiers::NONE, key) {
                    go = Some(to);
                    ui.focus(page_id(to));
                }
            }
        }

        // Every place is as wide as the largest number.
        let font = nav_font(ui);
        let widest: Arc<str> = "8".repeat(pages.max(1).to_string().len()).into();
        let h = t.control_height;
        let cell = (text_width(ui, &widest, &font) + 16.0 * k).max(h);
        // The first page begins after the arrow and a small gap, and so does the other arrow.
        let left = h + 6.0 * k;
        let (gap, arrows) = (4.0 * k, left * 2.0);
        let full = 5 + self.siblings * 2;
        let width = |m: usize| arrows + pages.min(m) as f32 * (cell + gap) - gap;
        let known = resp.rect.w > 0.0;
        let room = if known { resp.rect.w } else { f32::MAX };
        let places = (2..=full / 2).rev().map(|k| k * 2 + 1).find(|m| width(*m) <= room + 0.5);

        let slots = places.map_or(Vec::new(), |m| page_slots(now, pages, m));
        let inner = match places {
            Some(m) => width(m) - arrows,
            None => (room - arrows).max(cell),
        };
        let style = self.style.size(width(full), h).min_height(h).max_width(Len::FULL).min_width(0.0);
        ui.add(Node::new(id, style).opacity(if known { 1.0 } else { 0.0 }), |ui| {
            // Where the current page is drawn, and with it the drop.
            let mut drop = None;
            for (i, s) in slots.iter().enumerate() {
                if *s == Slot::Page(now) {
                    let x = left + i as f32 * (cell + gap);
                    let x = ui.animate(page_id(now).with("x"), x, Spring::SNAPPY);
                    drop = Some(liquid_span(ui, id.with("drop"), page_id(now), x, x + cell));
                }
            }
            if let Some((lo, hi)) = drop {
                let (g, radii) = (tinted_glass(t.glass_control, t.accent), t.control_corners());
                let thin = squash(hi - lo, cell);
                let style = Style::row().size(hi - lo, h).absolute(Some(lo), Some(0.0), None, None);
                let r = move |r: Rect| Rect::from_center_size(r.center(), vec2(r.w, r.h * thin));
                ui.leaf(Node::new(id.with("drop"), style).raised().paint(move |p, b| p.glass(r(b), radii, &g, GlassState::default())));
            }
            for (i, s) in slots.iter().enumerate() {
                let x = left + i as f32 * (cell + gap);
                let picked = match *s {
                    Slot::Page(n) => {
                        let pid = page_id(n);
                        let at = ui.animate(pid.with("x"), x, Spring::SNAPPY);
                        let cover = drop.map_or(0.0, |(lo, hi)| coverage(lo, hi, at, at + cell));
                        page_button(ui, pid, n, n == now, rect(x, 0.0, cell, h), at - x, cover).then_some(n)
                    }
                    Slot::Gap(after) => {
                        let jump = places.unwrap_or(5) - 2;
                        let to = if after { (now + jump).min(pages - 1) } else { now.saturating_sub(jump) };
                        let icon = if after { icons::CHEVRON_RIGHT } else { icons::CHEVRON_LEFT };
                        let label = if after { "Skip forward" } else { "Skip back" };
                        gap_button(ui, id.with(("gap", after)), icon, label, rect(x, 0.0, cell, h)).then_some(to)
                    }
                };
                go = picked.or(go);
            }
            if places.is_none() && pages > 0 {
                // Too narrow for a list.
                let label: Arc<str> = format!("{} / {}", now + 1, pages).into();
                // Long numbers may reach over the empty edges of the arrows.
                let over = ((text_width(ui, &label, &font) - inner) * 0.5).clamp(0.0, 9.0 * k);
                let pid = page_id(now);
                let r = ui.interact(pid, Sense::FOCUS);
                ui.describe(pid, Semantics::new(Role::Button, &*label).toggled(true));
                let (c, focus, on, radii) = (t.text, t.focus, r.focus_visible, t.control_corners());
                let style = Style::row().size(inner, h).absolute(Some(left), Some(0.0), None, None);
                ui.leaf(Node::new(pid, style).paint(move |p, r| {
                    p.text_centered(&TextSpec::new(label, font), r.expand2(over, 0.0), c);
                    if on {
                        focus_ring(p, r, radii, focus);
                    }
                }));
            }
            let ends = [
                (icons::CHEVRON_LEFT, "Previous page", 0.0, now.checked_sub(1)),
                (icons::CHEVRON_RIGHT, "Next page", left + inner + 6.0 * k, (now + 1 < pages).then_some(now + 1)),
            ];
            for (icon, label, x, to) in ends {
                let clicked = ui.disabled(to.is_none(), |ui| gap_button(ui, id.with(label), icon, label, rect(x, 0.0, h, h)));
                if clicked {
                    go = to;
                }
            }
        });
        if let Some(to) = go.filter(|to| *to != *page) {
            *page = to;
            resp.changed = true;
            ui.request_repaint();
        }
        resp
    }
}

fn page_button(ui: &mut Ui, id: Id, page: usize, current: bool, at: Rect, dx: f32, cover: f32) -> bool {
    let t = ui.theme();
    let r = ui.interact(id, if current { Sense::CLICK } else { Sense::TAP });
    ui.describe(id, Semantics::new(Role::Button, (page + 1).to_string()).toggled(current));
    if r.hovered && !current {
        ui.set_cursor(CursorIcon::Pointer);
    }
    if r.clicked {
        ui.focus(id);
    }
    let m = PressMotion::new(ui, &r);
    let v = ui.animate_from(id.with("in"), 0.0, 1.0, Spring::SMOOTH).clamp(0.0, 1.0);
    let color = t.text_secondary.lerp(t.text, m.hover).lerp(t.accent.on_color(), cover);
    let (fill, focus, font, ring) = (t.fill_hover.fade(m.hover * (1.0 - cover)), t.focus, nav_font(ui), r.focus_visible);
    let radii = t.control_corners();
    let style = Style::row().size(at.w, at.h).absolute(Some(at.x), Some(at.y), None, None);
    ui.leaf(Node::new(id, style).raised().offset(vec2(dx, 0.0)).scale(m.scale).opacity(v).paint(move |p, r| {
        p.rect(r, radii, fill);
        p.text_centered(&TextSpec::new((page + 1).to_string(), font), r, color);
        if ring {
            focus_ring(p, r, radii, focus);
        }
    }));
    r.clicked && !current
}

/// An arrow, or the dots that turn into an arrow under the pointer.
fn gap_button(ui: &mut Ui, id: Id, icon: Icon, label: &str, at: Rect) -> bool {
    let t = ui.theme();
    let icon_size = 16.0 * row_scale(ui);
    let dots = label.starts_with("Skip");
    let r = ui.interact(id, Sense::CLICK);
    ui.describe(id, Semantics::new(Role::Button, label));
    if r.hovered {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let m = PressMotion::new(ui, &r);
    let h = if dots { m.hover.max(r.focus_visible as u8 as f32) } else { 1.0 };
    let (fill, c, quiet, focus, ring) = (t.fill_hover.fade(m.hover), t.text_secondary.lerp(t.text, m.hover), t.text_tertiary, t.focus, r.focus_visible);
    let radii = t.control_corners();
    let style = Style::row().size(at.w, at.h).absolute(Some(at.x), Some(at.y), None, None);
    ui.leaf(Node::new(id, style).raised().scale(m.scale).paint(move |p, r| {
        p.rect(r, radii, fill);
        p.icon(icons::MORE, r.centered_square(icon_size), quiet.fade(1.0 - h));
        p.icon(icon, r.centered_square(icon_size), c.fade(h));
        if ring {
            focus_ring(p, r, radii, focus);
        }
    }));
    r.clicked
}

// --- Steps -------------------------------------------------------------------

/// One step of [`Steps`]. Plain strings and `(title, description)` pairs convert to it.
#[derive(Clone, Debug, PartialEq)]
pub struct StepsItem {
    title: Arc<str>,
    description: Option<Arc<str>>,
    icon: Option<Icon>,
    failed: bool,
}

impl StepsItem {
    /// A step with this title.
    pub fn new(title: impl Into<Arc<str>>) -> Self {
        StepsItem { title: title.into(), description: None, icon: None, failed: false }
    }
    /// A second, quieter line.
    pub fn description(mut self, d: impl Into<Arc<str>>) -> Self {
        self.description = Some(d.into());
        self
    }
    /// Shown instead of the number until the step is done.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// Something went wrong in this step.
    pub fn failed(mut self, on: bool) -> Self {
        self.failed = on;
        self
    }
}
item_from!(StepsItem);
impl From<(&str, &str)> for StepsItem {
    fn from((t, d): (&str, &str)) -> Self {
        StepsItem::new(t).description(d)
    }
}
impl From<&(&str, &str)> for StepsItem {
    fn from((t, d): &(&str, &str)) -> Self {
        StepsItem::new(*t).description(*d)
    }
}

/// Progress through a few steps. The value is the current step, counted from 0; the
/// number of steps means everything is done. When it changes the line fills up and
/// check marks are drawn one after another.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, step: &mut usize) {
/// Steps::new([("Cart", "3 items"), ("Address", ""), ("Payment", "")]).show(ui, step);
/// # }
/// ```
pub struct Steps {
    items: Vec<StepsItem>,
    vertical: bool,
    clickable: bool,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}
styled!(Steps);

/// Diameter of a step's disc.
const DISC: f32 = 28.0;

impl Steps {
    /// One step for each item: a title, a `(title, description)` pair or a [`StepsItem`].
    pub fn new<T: Into<StepsItem>>(items: impl IntoIterator<Item = T>) -> Self {
        Steps {
            items: items.into_iter().map(Into::into).collect(),
            vertical: false,
            clickable: false,
            enabled: true,
            id: None,
            style: Style::column(),
        }
    }
    /// One below the other, with room for longer descriptions. Of very long lists
    /// only the part around the current step is shown.
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }
    /// Let the user go back to steps that are done. Not while the row is too narrow for all steps
    /// and only the current one is shown.
    pub fn clickable(mut self) -> Self {
        self.clickable = true;
        self
    }
    /// Use this id instead of one made from the place in the code, for example to keep the
    /// state when the widget moves.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// `false` fades it and makes it ignore the user.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    /// Draw the steps. `current` counts from 0; the number of steps means all are done.
    pub fn show(mut self, ui: &mut Ui, current: &mut usize) -> Response {
        crate::widgets::dressed!(self, ui, show(current));
        if !self.enabled {
            return ui.disabled(true, |ui| self.enabled(true).show(ui, current));
        }
        let id = self.id.unwrap_or_else(|| ui.make_id("steps"));
        let mut resp = ui.interact(id, Sense::NONE);
        let n = self.items.len();
        let now = (*current).min(n);
        let k = row_scale(ui);
        let disc = DISC * k;
        // One value travels along the line; discs light up when it reaches them.
        let v = ui.animate(id.with("progress"), now as f32, Spring::new(0.55, 1.0));
        let mut picked = None;
        if self.vertical {
            let shown = now.saturating_sub(100).min(n)..(now + 100).min(n);
            ui.add(Node::new(id, self.style.clone().gap(0.0)), |ui| {
                for i in shown {
                    let disc = self.disc(ui, id, i, now);
                    if disc.clicked {
                        picked = Some(i);
                    }
                    self.vertical_step(ui, id, i, now, v);
                }
            });
        } else {
            let cell = resp.rect.w / n.max(1) as f32;
            if n > 100 || (resp.rect.w > 0.0 && cell < 52.0 * k) {
                self.compact(ui, id, now, v);
            } else {
                let t = ui.theme();
                let (track, accent) = (t.fill_hover, t.accent);
                let node = Node::new(id, self.style.clone().styled(|s| copy_box(s, Style::row().align(Align::Start)))).paint(move |p, r| {
                    let w = r.w / n.max(1) as f32;
                    for i in 0..n.saturating_sub(1) {
                        let x = r.x + (i as f32 + 0.5) * w + disc * 0.5 + 8.0 * k;
                        let line = rect(x, r.y + disc * 0.5 - 1.5 * k, w - disc - 16.0 * k, 3.0 * k);
                        draw_track(p, line, false, line_fill(v, i), track, accent);
                    }
                });
                ui.add(node, |ui| {
                    for i in 0..n {
                        if self.horizontal_step(ui, id, i, now, v) {
                            picked = Some(i);
                        }
                    }
                });
            }
        }
        if let Some(i) = picked.filter(|i| *i != *current) {
            *current = i;
            resp.changed = true;
            ui.request_repaint();
        }
        resp
    }

    fn state_name(&self, i: usize, now: usize) -> &'static str {
        match i {
            _ if self.items[i].failed => "failed",
            _ if i < now => "done",
            _ if i == now => "current",
            _ => "upcoming",
        }
    }

    /// Input of a step's disc; it is drawn by the caller.
    fn disc(&self, ui: &mut Ui, id: Id, i: usize, now: usize) -> Response {
        let did = id.with(("step", i));
        let sense = if self.clickable && i < now { Sense::CLICK } else { Sense::NONE };
        let r = ui.interact(did, sense);
        ui.describe(did, Semantics::new(Role::ListItem, &*self.items[i].title).value(&*ui.tr(self.state_name(i, now))));
        if r.hovered && sense != Sense::NONE {
            ui.set_cursor(CursorIcon::Pointer);
        }
        r
    }

    /// How to draw a disc centred in the rectangle it is given.
    fn disc_paint(&self, ui: &mut Ui, id: Id, i: usize, now: usize, v: f32) -> impl FnOnce(&mut Painter, Rect) + 'static {
        let t = ui.theme();
        let did = id.with(("step", i));
        let item = &self.items[i];
        let at = i as f32;
        let lit = ui.animate_bool(did.with("lit"), v > at - 0.12 || item.failed, Spring::new(0.40, 0.62));
        let done = ui.animate_bool(did.with("done"), v > at + 0.12 && !item.failed, Spring::new(0.38, 1.0)).clamp(0.0, 1.0);
        let halo = ui.animate_bool(did.with("halo"), i == now && !item.failed, Spring::SNAPPY).clamp(0.0, 1.0);
        let accent = ui.animate_color(did.with("color"), if item.failed { t.danger } else { t.accent }, Spring::SMOOTH);
        let r: Response = ui.interact(did, Sense::NONE);
        let hover = ui.animate_bool(did.with("hover"), r.hovered && self.clickable && i < now, Spring::SMOOTH).clamp(0.0, 1.0);
        let (fill, quiet, on, focus) = (t.fill_hover, t.text_secondary, accent.on_color(), t.focus);
        let (icon, failed, ring) = (item.icon, item.failed, r.focus_visible);
        let s = row_scale(ui);
        let font = TextStyle::new(13.0 * s, 650);
        move |p: &mut Painter, r: Rect| {
            let c = r.center();
            let radius = DISC * s * 0.5;
            p.circle(c, radius + 4.5 * s * halo, accent.fade(0.24 * halo));
            p.circle(c, radius, fill);
            p.circle(c, (radius * lit).min(radius * 1.12), accent.lighten(0.14 * hover));
            let k = lit.clamp(0.0, 1.0);
            let color = quiet.lerp(on, k);
            let box_ = Rect::from_center_size(c, Vec2::splat(DISC * s));
            if failed {
                p.icon(icons::CLOSE, box_.centered_square(15.0 * s), color);
                return;
            }
            // The number shrinks away while the check mark is being drawn.
            let gone = smooth(0.0, 0.45, done);
            if gone < 1.0 {
                p.with_scale(c, 1.0 - 0.4 * gone, |p| match icon {
                    Some(i) => p.icon(i, box_.centered_square(15.0 * s), color.fade(1.0 - gone)),
                    None => p.text_centered(&TextSpec::new((i + 1).to_string(), font), box_, color.fade(1.0 - gone)),
                });
            }
            draw_check(p, c, s, smooth(0.2, 1.0, done), 2.2 * s, on);
            if ring {
                focus_ring(p, box_, Radii::PILL, focus);
            }
        }
    }

    fn horizontal_step(&self, ui: &mut Ui, id: Id, i: usize, now: usize, v: f32) -> bool {
        let t = ui.theme();
        let k = row_scale(ui);
        let r = self.disc(ui, id, i, now);
        let draw = self.disc_paint(ui, id, i, now, v);
        let item = &self.items[i];
        let (title, quiet) = self.colors(ui, id, i, now);
        ui.add(Node::new(id.with(("cell", i)), Style::column().grow(1.0).align(Align::Center).gap(8.0 * k).padding((4.0 * k, 0.0))), |ui| {
            ui.leaf(Node::new(r.id, Style::row().size(DISC * k, DISC * k).shrink(0.0)).paint(draw));
            ui.add(Node::new(id.with(("text", i)), Style::column().width(Len::FULL).gap(1.0 * k)), |ui| {
                let mut spec = TextSpec::new(item.title.clone(), t.body_strong.clone().size(13.0 * k)).wrap().align(crate::text::TextAlign::Center);
                spec.max_lines = Some(2);
                ui.text_node(id.with(("title", i)), Style::row().width(Len::FULL), spec, title);
                if let Some(d) = item.description.as_ref().filter(|d| !d.is_empty()) {
                    let mut spec = TextSpec::new(d.clone(), t.caption.clone()).wrap().align(crate::text::TextAlign::Center);
                    spec.max_lines = Some(2);
                    ui.text_node(id.with(("description", i)), Style::row().width(Len::FULL), spec, quiet);
                }
            });
        });
        r.clicked
    }

    fn vertical_step(&self, ui: &mut Ui, id: Id, i: usize, now: usize, v: f32) {
        let t = ui.theme();
        let k = row_scale(ui);
        let disc = DISC * k;
        let draw = self.disc_paint(ui, id, i, now, v);
        let item = &self.items[i];
        let (title, quiet) = self.colors(ui, id, i, now);
        let last = i + 1 == self.items.len();
        let (track, accent, fill) = (t.fill_hover, t.accent, line_fill(v, i));
        let row = Node::new(id.with(("cell", i)), Style::row().gap(12.0 * k).align(Align::Start)).paint(move |p, r| {
            if !last {
                let line = rect(r.x + disc * 0.5 - 1.5 * k, r.y + disc + 6.0 * k, 3.0 * k, r.h - disc - 12.0 * k);
                draw_track(p, line, true, fill, track, accent);
            }
        });
        ui.add(row, |ui| {
            ui.leaf(Node::new(id.with(("step", i)), Style::row().size(disc, disc).shrink(0.0)).paint(draw));
            let below = if last { 0.0 } else { 20.0 * k };
            let text = Style::column().grow(1.0).gap(2.0 * k).padding((0.0, 4.0 * k, 0.0, below)).min_height(if last { disc } else { disc + 26.0 * k });
            ui.add(Node::new(id.with(("text", i)), text), |ui| {
                ui.text_node(id.with(("title", i)), Style::row(), TextSpec::new(item.title.clone(), t.body_strong.clone()).wrap(), title);
                if let Some(d) = item.description.as_ref().filter(|d| !d.is_empty()) {
                    ui.text_node(id.with(("description", i)), Style::row(), TextSpec::new(d.clone(), t.caption.clone().size(12.5 * k)).wrap(), quiet);
                }
            });
        });
    }

    /// Colours of title and description.
    fn colors(&self, ui: &mut Ui, id: Id, i: usize, now: usize) -> (Color, Color) {
        let t = ui.theme();
        let to = match i {
            _ if self.items[i].failed => t.ink(t.danger),
            _ if i <= now => t.text,
            _ => t.text_secondary,
        };
        (ui.animate_color(id.with(("ink", i)), to, Spring::SMOOTH), t.text_secondary)
    }

    /// For narrow places: the current step, a counter and one bar.
    fn compact(&self, ui: &mut Ui, id: Id, now: usize, v: f32) {
        let t = ui.theme();
        let k = row_scale(ui);
        let n = self.items.len();
        let i = now.min(n.saturating_sub(1));
        let all_done = now >= n;
        let style = self.style.clone().styled(|s| copy_box(s, Style::column().gap(8.0 * k)));
        ui.add(Node::new(id, style), |ui| {
            let Some(item) = self.items.get(i) else { return };
            ui.add(Node::new(id.with("head"), Style::row().gap(8.0 * k)), |ui| {
                let did = id.with(("step", i));
                ui.describe(did, Semantics::new(Role::ListItem, &*item.title).value(&*ui.tr(self.state_name(i, now))));
                let ink = if item.failed { t.ink(t.danger) } else { t.text };
                ui.text_node(did, Style::row().grow(1.0), TextSpec::new(item.title.clone(), t.body_strong.clone()).ellipsis(), ink);
                let count = if all_done { format!("{n} / {n}") } else { format!("{} / {n}", now + 1) };
                ui.text_node(id.with("count"), Style::row().shrink(0.0), TextSpec::new(count, t.caption.clone()), t.text_secondary);
            });
            let (track, accent) = (t.fill_hover, if item.failed { t.danger } else { t.accent });
            let fill = (v / n as f32).clamp(0.0, 1.0);
            ui.leaf(Node::new(id.with("bar"), Style::row().size(Len::FULL, 5.0 * k).shrink(0.0)).paint(move |p, r| draw_track(p, r, false, fill, track, accent)));
        });
    }
}

/// `to` with the outer size, limits and margins of `from`.
fn copy_box(from: Style, mut to: Style) -> Style {
    to.t.size = from.t.size;
    to.t.min_size = from.t.min_size;
    to.t.max_size = from.t.max_size;
    to.t.margin = from.t.margin;
    to.t.padding = from.t.padding;
    to.t.flex_grow = from.t.flex_grow;
    to.t.flex_shrink = from.t.flex_shrink;
    to.t.flex_basis = from.t.flex_basis;
    to.t.align_self = from.t.align_self;
    to
}

/// How much of the line after step `i` is filled.
fn line_fill(v: f32, i: usize) -> f32 {
    (v - i as f32).clamp(0.0, 1.0)
}

/// A thin line with round ends, filled from its start.
fn draw_track(p: &mut Painter, r: Rect, vertical: bool, fill: f32, track: Color, accent: Color) {
    p.rect(r, Radii::PILL, track);
    let long = if vertical { r.h } else { r.w } * fill;
    if long < 0.5 {
        return;
    }
    let thick = r.w.min(r.h);
    let full = if vertical { rect(r.x, r.y, r.w, long.max(thick)) } else { rect(r.x, r.y, long.max(thick), r.h) };
    p.rect(full, Radii::PILL, accent.fade((long / thick).min(1.0)));
}

/// The first `t` (0..=1) of a check mark, for a disc of [`DISC`] times `k`.
pub(crate) fn draw_check(p: &mut Painter, c: Vec2, k: f32, t: f32, width: f32, color: Color) {
    if t <= 0.0 {
        return;
    }
    let [a, b, e] = [vec2(-5.4, 0.5), vec2(-1.7, 4.2), vec2(5.6, -3.9)].map(|q| c + q * k);
    let (l1, l2) = (a.distance(b), b.distance(e));
    let s = t.min(1.0) * (l1 + l2);
    if s <= l1 {
        p.polyline(&[a, a.lerp(b, s / l1)], width, color);
    } else {
        p.polyline(&[a, b, b.lerp(e, (s - l1) / l2)], width, color);
    }
}

// --- Page dots ---------------------------------------------------------------

/// Which page of a few is showing. The current dot stretches over to its neighbour
/// like a drop. Click beside it, drag across it or use the arrow keys.
pub struct PageDots {
    count: usize,
    label: Arc<str>,
    backdrop: bool,
    id: Option<Id>,
    style: Style,
}
styled!(PageDots);

/// Distance from dot to dot, and how many are shown at most.
const DOT_STEP: f32 = 16.0;
const DOTS: usize = 9;

impl PageDots {
    /// One dot for each page; with many pages only the ones around the current show.
    pub fn new(count: usize) -> Self {
        PageDots { count, label: "Page".into(), backdrop: false, id: None, style: Style::row().shrink(0.0) }
    }
    /// What screen readers call it.
    pub fn label(mut self, l: impl Into<Arc<str>>) -> Self {
        self.label = l.into();
        self
    }
    /// Put the dots in a small glass capsule, for use on pictures and the wallpaper.
    pub fn backdrop(mut self) -> Self {
        self.backdrop = true;
        self
    }
    /// Use this id instead of one made from the place in the code, for example to keep the
    /// state when the widget moves.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Draw the dots. Click or drag to go to a page; `page` counts from 0.
    pub fn show(mut self, ui: &mut Ui, page: &mut usize) -> Response {
        crate::widgets::dressed!(self, ui, show(page));
        let id = self.id.unwrap_or_else(|| ui.make_id("page-dots"));
        let n = self.count;
        let mut r = ui.interact(id, if n > 1 { Sense::CLICK | Sense::DRAG_SIDEWAYS } else { Sense::NONE });
        let t = ui.theme();
        let shown = n.min(DOTS);
        let s = row_scale(ui);
        let (step, pad) = (DOT_STEP * s, if self.backdrop { 10.0 } else { 4.0 } * s);
        let now = (*page).min(n.saturating_sub(1));
        ui.describe(id, Semantics::new(Role::Slider, &*self.label).value(format!("{} / {n}", if n == 0 { 0 } else { now + 1 })));

        // With many pages the row moves along and its ends get smaller.
        let mut first: f32 = ui.state(id);
        let slack = if n > shown { 2.0 } else { 0.0 };
        first = first.max(now as f32 - (shown as f32 - 1.0 - slack)).min(now as f32 - slack).min((n - shown) as f32).max(0.0);
        ui.set_state(id, first);
        let off = ui.animate(id.with("first"), first, Spring::SNAPPY);

        let mut go = now;
        if r.hovered && n > 1 {
            ui.set_cursor(CursorIcon::Pointer);
        }
        if let Some(q) = r.pointer
            && (r.clicked || r.dragged)
            && r.rect.w > 0.0
            && n > 0
        {
            let at = (q.x - r.rect.x - pad) / step + off;
            go = (at.floor().max(0.0) as usize).min(n - 1);
        }
        if r.focused {
            for (key, to) in [(Key::Left, now.saturating_sub(1)), (Key::Right, now + 1), (Key::Home, 0), (Key::End, usize::MAX)] {
                if ui.consume_key(Modifiers::NONE, key) {
                    go = to.min(n.saturating_sub(1));
                }
            }
        }
        if go != now {
            *page = go;
            r.changed = true;
        }
        let now = go;

        let x = |i: usize| (i as f32 + 0.5 - off) * step + pad;
        let rest = 8.0 * s;
        let (lo, hi) = liquid_span(ui, id.with("drop"), id.with(now), x(now) - rest * 0.5, x(now) + rest * 0.5);
        let hover = ui.animate_bool(id.with("hover"), r.hovered || r.pressed, Spring::SMOOTH).clamp(0.0, 1.0);
        let (quiet, ink, focus, ring) = (t.text.fade(0.30 + 0.12 * hover), t.text, t.focus, r.focus_visible);
        let mut dots = Vec::with_capacity(shown + 2);
        for i in (off.floor().max(0.0) as usize)..((off + shown as f32).ceil() as usize).min(n) {
            // Distance to the ends of the visible row.
            let edge = (i as f32 - off + 0.5).min(off + shown as f32 - i as f32 - 0.5);
            let more = (i as f32 >= 1.0 && edge == i as f32 - off + 0.5 && off > 0.02) || (off + (shown as f32) < n as f32 - 0.02 && edge != i as f32 - off + 0.5);
            let k = if more { lerp(0.35, 1.0, smooth(0.0, 2.2, edge)) } else { 1.0 };
            dots.push((x(i), k));
        }
        let style = self.style.size(shown as f32 * step + pad * 2.0, 24.0 * s).min_height(24.0 * s);
        let mut node = Node::new(id, style);
        if self.backdrop {
            node = node.glass(t.glass_control, Radii::PILL, GlassState { amount: 1.0, touch: r.pointer.map(|q| (q, 0.3 * hover)) });
        }
        ui.leaf(node.paint(move |p, r| {
            let y = r.center().y;
            for (x, k) in dots {
                p.circle(vec2(r.x + x, y), 3.5 * s * k, quiet);
            }
            if n > 0 {
                let h = rest * squash(hi - lo, rest).max(0.8) + 1.0 * s * hover;
                p.rect(rect(r.x + lo, y - h * 0.5, hi - lo, h), Radii::PILL, ink);
            }
            if ring {
                focus_ring(p, r, Radii::PILL, focus);
            }
        }));
        r
    }
}

// --- Link --------------------------------------------------------------------

/// Text that leads somewhere. An underline grows below it under the pointer and
/// leaves on the other side.
pub struct Link {
    label: Arc<str>,
    icon: Option<Icon>,
    trailing: Option<Icon>,
    font: Option<TextStyle>,
    color: Option<Color>,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}
styled!(Link);

impl Link {
    /// A link with this text.
    pub fn new(label: impl Into<Arc<str>>) -> Self {
        Link { label: label.into(), icon: None, trailing: None, font: None, color: None, enabled: true, id: None, style: Style::row() }
    }
    /// Icon before the text.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// An arrow that says the target is outside of this app.
    pub fn external(mut self) -> Self {
        self.trailing = Some(icons::EXTERNAL);
        self
    }
    /// Another font, to match the text around it.
    pub fn font(mut self, f: TextStyle) -> Self {
        self.font = Some(f);
        self
    }
    /// The accent colour by default.
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
    /// Use this id instead of one made from the place in the code, for example to keep the
    /// state when the widget moves.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// `false` fades it and makes it ignore the user.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    /// Draw the link; `clicked` tells when to follow it.
    pub fn show(mut self, ui: &mut Ui) -> Response {
        crate::widgets::dressed!(self, ui, show());
        if !self.enabled {
            return ui.disabled(true, |ui| self.enabled(true).show(ui));
        }
        let id = self.id.unwrap_or_else(|| ui.make_id(("link", &self.label)));
        let t = ui.theme();
        let r = ui.interact(id, Sense::CLICK);
        ui.describe(id, Semantics::new(Role::Link, &*self.label));
        if r.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }
        let press = ui.animate_bool(id.with("press"), r.pressed, Spring::TIGHT).clamp(0.0, 1.0);
        // The line enters from the left and leaves to the right, also half way.
        let on = r.hovered || r.pressed;
        let (a, b) = (id.with("from"), id.with("to"));
        let mut from = ui.animate(a, if on { 0.0 } else { 1.0 }, Spring::new(0.30, 1.0)).clamp(0.0, 1.0);
        let mut to = ui.animate_from(b, 0.0, if on || from < 0.99 { 1.0 } else { 0.0 }, Spring::new(0.30, 1.0)).clamp(0.0, 1.0);
        if !on && from >= 0.99 {
            ui.set_animation(b, 0.0);
            (from, to) = (0.0, 0.0);
        } else if on && from > 0.0 && to < 0.01 {
            ui.set_animation(a, 0.0);
            from = 0.0;
        }

        let k = row_scale(ui);
        let font = self.font.unwrap_or_else(|| t.body.clone());
        let size = font.size;
        let color = self.color.unwrap_or_else(|| t.ink(t.accent)).fade(1.0 - 0.3 * press);
        let (lead, trail) = (self.icon.map_or(0.0, |_| size + 6.0 * k), self.trailing.map_or(0.0, |_| size + 3.0 * k));
        let spec = TextSpec::new(self.label, font).ellipsis();
        let measured = (spec.clone(), lead + trail);
        let (icon, trailing, focus, ring) = (self.icon, self.trailing, t.focus, r.focus_visible);
        let node = Node::new(id, self.style.min_width(0.0))
            .measure_by(measured, |(spec, icons), ts, max| {
                let l = ts.layout(spec, max.map(|m| (m - icons).max(spec.style.size * 2.0)));
                vec2(l.size.x.ceil() + icons, l.size.y)
            })
            .paint(move |p, r| {
                if let Some(i) = icon {
                    p.icon(i, rect(r.x, r.y, size + 1.0 * k, r.h), color);
                }
                let l = p.layout_text(&spec, Some(r.w - lead - trail + 0.5));
                let (x, y) = (r.x + lead, r.center().y - l.size.y * 0.5);
                p.text(&l, vec2(x, y), color);
                if let Some(i) = trailing {
                    p.icon(i, rect(x + l.size.x + 3.0 * k, r.y, size, r.h), color.fade(0.8));
                }
                if to > from {
                    let base = r.center().y + size * 0.66;
                    p.rect(rect(x + l.size.x * from, base, l.size.x * (to - from), 1.5 * k), Radii::PILL, color);
                }
                if ring {
                    focus_ring(p, r, 5.0, focus);
                }
            });
        ui.leaf(node);
        r
    }
}

impl Ui {
    /// Text that leads somewhere when it is clicked.
    pub fn link(&mut self, label: impl Into<Arc<str>>) -> Response {
        Link::new(label).show(self)
    }
    /// Choose one of `pages` pages; the first is 0.
    pub fn pagination(&mut self, pages: usize, page: &mut usize) -> Response {
        Pagination::new(pages).show(self, page)
    }
    /// Dots that show which of `count` pages is current.
    pub fn page_dots(&mut self, count: usize, page: &mut usize) -> Response {
        PageDots::new(count).show(self, page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &[Slot]) -> String {
        s.iter()
            .map(|s| match s {
                Slot::Page(n) => (n + 1).to_string(),
                Slot::Gap(_) => "…".into(),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn pages_are_shortened_without_changing_the_width() {
        assert_eq!(text(&page_slots(0, 5, 7)), "1 2 3 4 5");
        assert_eq!(text(&page_slots(3, 20, 7)), "1 2 3 4 5 … 20");
        assert_eq!(text(&page_slots(4, 20, 7)), "1 … 4 5 6 … 20");
        assert_eq!(text(&page_slots(15, 20, 7)), "1 … 15 16 17 … 20");
        assert_eq!(text(&page_slots(16, 20, 7)), "1 … 16 17 18 19 20");
        assert_eq!(text(&page_slots(9, 20, 5)), "1 … 10 … 20");
        for m in [5, 7, 9] {
            for pages in [m + 1, 12, 10_000] {
                for page in (0..pages).step_by((pages / 50).max(1)) {
                    let s = page_slots(page, pages, m);
                    assert_eq!(s.len(), m);
                    assert!(s.contains(&Slot::Page(page)) && s.contains(&Slot::Page(0)) && s.contains(&Slot::Page(pages - 1)));
                }
            }
        }
    }
}

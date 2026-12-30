//! What a chart remembers between frames: where every value is drawn right now and
//! where it is heading. Thousands of values share one spring, solved once per frame.

use crate::anim::{Spring, SpringState};
use crate::id::Id;
use crate::ui::{Trim, Ui};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

/// How values travel to new data.
pub(super) const MORPH: Spring = Spring::new(0.5, 0.86);

/// One frame of a spring as a matrix acting on distance and speed.
#[derive(Clone, Copy)]
pub(super) struct Step {
    m: [f64; 4],
    jump: bool,
}

impl Step {
    pub fn new(spring: Spring, dt: f32, jump: bool) -> Self {
        let run = |value, velocity| {
            let mut s = SpringState { value, velocity };
            s.step(0.0, spring, dt);
            (s.value as f64, s.velocity as f64)
        };
        let ((a, c), (b, d)) = (run(1.0, 0.0), run(0.0, 1.0));
        Step { m: [a, b, c, d], jump }
    }
    /// Motion is switched off: everything arrives at once.
    pub fn is_jump(&self) -> bool {
        self.jump
    }
    pub fn of(ui: &Ui, spring: Spring) -> Self {
        Step::new(spring, ui.motion_dt(), ui.reduced_motion())
    }
    /// Move `at` towards `to`. Returns whether it is still on its way; `eps` is a
    /// distance nobody can see.
    pub fn go(&self, at: &mut f64, speed: &mut f64, to: f64, eps: f64) -> bool {
        // Without a size to compare with there is no way to tell when it has arrived.
        let odd = !at.is_finite() || !to.is_finite() || !speed.is_finite() || !(eps > 0.0 && eps.is_finite());
        if self.jump || odd {
            (*at, *speed) = (to, 0.0);
            return false;
        }
        if *at == to && *speed == 0.0 {
            return false;
        }
        // Large numbers have coarse digits; do not wait for steps they cannot take.
        let eps = eps.max(to.abs() * 16.0 * f64::EPSILON);
        // From astronomically far away nobody could follow the way, and it would take
        // forever to arrive.
        let far = eps * 1.0e9;
        let (d, v0) = ((*at - to).clamp(-far, far), speed.clamp(-far * 20.0, far * 20.0));
        let (x, v) = (self.m[0] * d + self.m[1] * v0, self.m[2] * d + self.m[3] * v0);
        if x.abs() < eps && v.abs() < eps * 20.0 {
            (*at, *speed) = (to, 0.0);
            return false;
        }
        (*at, *speed) = (to + x, v);
        true
    }
}

/// A single number on a spring, for state that is kept in a struct.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Glide {
    pub at: f64,
    speed: f64,
}

impl Glide {
    pub fn at(v: f64) -> Self {
        Glide { at: v, speed: 0.0 }
    }
    pub fn go(&mut self, step: &Step, to: f64, eps: f64) -> bool {
        step.go(&mut self.at, &mut self.speed, to, eps)
    }
}

/// One value of a series.
#[derive(Clone, Copy, Debug)]
pub(super) struct Dot {
    key: u64,
    /// Where it belongs.
    x: f64,
    y: f64,
    /// Where it is drawn.
    pub px: f64,
    pub py: f64,
    vx: f64,
    vy: f64,
    /// Left the data at one end and is on its way out of the picture.
    pub ghost: bool,
}

/// Where values that are new come from.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Enter {
    /// Out of the value next to them, so that a line grows at its end.
    Neighbour,
    /// Out of the zero line.
    Zero,
}

/// The values of one series.
#[derive(Clone, Debug, Default)]
pub(super) struct Track {
    /// Shared with the closure that draws them, which is gone before they move again.
    pub dots: Rc<Vec<Dot>>,
    moving: bool,
    /// A number no other state of any track has.
    pub version: u64,
}

impl Trim for Track {
    fn trim(&mut self) {
        *self = Track::default();
    }
}

const GHOSTS: usize = 64;

impl Track {
    /// Whether the data is this already. Ask first if there is a lot of it to collect.
    pub fn holds(&self, mut data: impl Iterator<Item = (u64, f64, f64)>) -> bool {
        let same = |a: f64, b: f64| a == b || (a.is_nan() && b.is_nan());
        self.live().all(|d| data.next().is_some_and(|n| d.key == n.0 && same(d.x, n.1) && same(d.y, n.2))) && data.next().is_none()
    }
    /// Tell the track what the data is now. Cheap when nothing changed.
    pub fn set(&mut self, data: &[(u64, f64, f64)], enter: Enter) {
        if self.holds(data.iter().copied()) {
            return;
        }
        let old = std::mem::take(&mut self.dots);
        self.moving = true;
        self.changed();
        let dots = Rc::make_mut(&mut self.dots);
        let mut at: HashMap<u64, usize> = old.iter().enumerate().map(|(i, d)| (d.key, i)).collect();
        if !data.iter().any(|n| at.contains_key(&n.0)) {
            // Entirely different keys: let values turn into each other in order.
            at = old.iter().enumerate().filter(|(_, d)| !d.ghost).zip(data).map(|((i, _), n)| (n.0, i)).collect();
        }
        let found: Vec<Option<&Dot>> = data.iter().map(|n| at.get(&n.0).and_then(|i| old.get(*i))).collect();
        let first = found.iter().flatten().next().copied();
        let mut before: Option<&Dot> = None;
        for ((key, x, y), f) in data.iter().copied().zip(&found) {
            let from = f.or(if enter == Enter::Neighbour { before.or(first) } else { None });
            before = f.or(before);
            let mut d = Dot { key, x, y, px: x, py: y, vx: 0.0, vy: 0.0, ghost: false };
            match from {
                Some(o) => (d.px, d.py, d.vx, d.vy) = (o.px, o.py, o.vx, o.vy),
                None if !old.is_empty() => d.py = 0.0,
                None => {}
            }
            dots.push(d);
        }
        if enter == Enter::Neighbour {
            self.keep_ghosts(&old, &at, data);
        }
    }

    fn changed(&mut self) {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        self.version = NEXT.fetch_add(1, Ordering::Relaxed);
    }

    /// Values that dropped out at either end glide away together with the rest.
    fn keep_ghosts(&mut self, old: &[Dot], at: &HashMap<u64, usize>, data: &[(u64, f64, f64)]) {
        let hits = |n: &(u64, f64, f64)| at.get(&n.0).filter(|i| old.get(**i).is_some_and(|d| d.key == n.0)).map(|i| (*i, n.1));
        let (Some((i0, x0)), Some((i1, x1))) = (data.iter().find_map(hits), data.iter().rev().find_map(hits)) else { return };
        if i0 > i1 {
            return;
        }
        let ghost = |d: &Dot, shift: f64| Dot { x: d.x + shift, y: d.py, ghost: true, ..*d };
        // Only if nothing took their place.
        if data.first().is_some_and(|n| n.1 == x0) {
            let shift = x0 - old[i0].x;
            let lead = &old[i0.saturating_sub(GHOSTS)..i0];
            Rc::make_mut(&mut self.dots).splice(0..0, lead.iter().map(|d| ghost(d, shift)));
        }
        if data.last().is_some_and(|n| n.1 == x1) {
            let shift = x1 - old[i1].x;
            let tail = &old[i1 + 1..(i1 + 1 + GHOSTS).min(old.len())];
            Rc::make_mut(&mut self.dots).extend(tail.iter().map(|d| ghost(d, shift)));
        }
    }

    /// Advance one frame. `eps` is an invisible distance along x and y.
    pub fn step(&mut self, step: &Step, eps: (f64, f64)) -> bool {
        if !self.moving {
            return false;
        }
        let mut moving = false;
        self.changed();
        let dots = Rc::make_mut(&mut self.dots);
        for d in dots.iter_mut() {
            moving |= step.go(&mut d.px, &mut d.vx, d.x, eps.0);
            moving |= step.go(&mut d.py, &mut d.vy, d.y, eps.1);
        }
        if !moving {
            dots.retain(|d| !d.ghost);
        }
        self.moving = moving;
        moving
    }
    /// The real values, without those on their way out.
    pub fn live(&self) -> impl Iterator<Item = &Dot> + Clone {
        self.dots.iter().filter(|d| !d.ghost)
    }
}

/// Seconds since a chart was first seen with something in it, up to `span`. It waits
/// while the chart is outside of the visible area, so that nobody misses the entrance.
pub(super) fn appear(ui: &mut Ui, id: Id, filled: bool, span: f32) -> f32 {
    if ui.reduced_motion() {
        return span;
    }
    let seen = ui.screen_rect(id).is_some_and(|r| !r.is_empty());
    let started = ui.with_state(id.with("seen"), |s: &mut bool| {
        *s = filled && (*s || seen);
        *s
    });
    let clock = id.with("appear");
    if !started {
        ui.set_animation(clock, 0.0);
        return 0.0;
    }
    ui.tween_from(clock, 0.0, span, span, crate::anim::Easing::Linear)
}

/// Play the entrance of [`appear`] again.
pub(super) fn restart(ui: &mut Ui, id: Id) -> f32 {
    ui.set_animation(id.with("appear"), 0.0);
    ui.request_repaint();
    0.0
}

/// Progress of one part of an entrance that starts `delay` seconds late, with overshoot.
pub(super) fn grow(time: f32, delay: f32, spring: Spring) -> f32 {
    let mut s = SpringState::at(0.0);
    s.step(1.0, spring, time - delay);
    s.value
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(v: &[(u64, f64)]) -> Vec<(u64, f64, f64)> {
        v.iter().enumerate().map(|(i, (k, y))| (*k, i as f64, *y)).collect()
    }
    fn settle(t: &mut Track) {
        let s = Step::new(MORPH, 1.0 / 60.0, false);
        for _ in 0..600 {
            if !t.step(&s, (1e-3, 1e-3)) {
                return;
            }
        }
        panic!("still moving");
    }

    #[test]
    fn values_travel_from_where_they_are() {
        let mut t = Track::default();
        t.set(&data(&[(1, 0.0), (2, 10.0)]), Enter::Zero);
        settle(&mut t);
        t.set(&data(&[(1, 100.0), (2, 10.0)]), Enter::Zero);
        let s = Step::new(MORPH, 1.0 / 60.0, false);
        t.step(&s, (1e-3, 1e-3));
        let mid = t.dots[0].py;
        assert!(mid > 0.0 && mid < 50.0);
        // Interrupted: carries on from there.
        t.set(&data(&[(1, -100.0), (2, 10.0)]), Enter::Zero);
        assert_eq!(t.dots[0].py, mid);
        settle(&mut t);
        assert_eq!(t.dots[0].py, -100.0);
    }

    #[test]
    fn a_sliding_window_keeps_its_values() {
        let mut t = Track::default();
        t.set(&data(&[(1, 1.0), (2, 2.0), (3, 3.0)]), Enter::Neighbour);
        settle(&mut t);
        t.set(&data(&[(2, 2.0), (3, 3.0), (4, 9.0)]), Enter::Neighbour);
        // The one that left still leads, and the new one starts at the end.
        assert!(t.dots[0].ghost && t.dots[0].x == -1.0);
        assert_eq!((t.dots[1].px, t.dots[1].py), (1.0, 2.0));
        assert_eq!((t.dots[3].px, t.dots[3].py), (2.0, 3.0));
        settle(&mut t);
        assert_eq!(t.dots.len(), 3);
        assert_eq!(t.dots[2].py, 9.0);
    }

    #[test]
    fn other_keys_morph_in_order() {
        let mut t = Track::default();
        t.set(&data(&[(1, 1.0), (2, 2.0)]), Enter::Neighbour);
        settle(&mut t);
        t.set(&data(&[(7, 5.0), (8, 6.0), (9, 7.0)]), Enter::Neighbour);
        assert_eq!(t.dots.iter().map(|d| d.py).collect::<Vec<_>>(), [1.0, 2.0, 2.0]);
        settle(&mut t);
        assert_eq!(t.dots.len(), 3);
    }

    #[test]
    fn gaps_and_nonsense_do_not_poison_anything() {
        let mut t = Track::default();
        t.set(&data(&[(1, f64::NAN), (2, f64::INFINITY), (3, 1.0)]), Enter::Neighbour);
        settle(&mut t);
        t.set(&data(&[(1, 4.0), (2, f64::NAN), (3, 1.0)]), Enter::Neighbour);
        settle(&mut t);
        assert_eq!(t.dots[0].py, 4.0);
        assert!(t.dots[1].py.is_nan());
        t.set(&[], Enter::Neighbour);
        settle(&mut t);
        assert!(t.dots.is_empty());
    }

    #[test]
    fn huge_and_tiny_numbers_settle() {
        for k in [1e12, 1e-9] {
            let mut t = Track::default();
            t.set(&data(&[(1, 0.0)]), Enter::Zero);
            t.set(&data(&[(1, k)]), Enter::Zero);
            let s = Step::new(MORPH, 1.0 / 60.0, false);
            let n = (0..600).take_while(|_| t.step(&s, (1e-3, k * 1e-4))).count();
            assert!(n > 10 && n < 120, "{n}");
        }
    }

    #[test]
    fn a_track_knows_its_data() {
        let mut t = Track::default();
        assert!(t.holds([].into_iter()));
        let d = data(&[(1, 1.0), (2, f64::NAN), (3, 3.0)]);
        t.set(&d, Enter::Zero);
        let version = t.version;
        assert!(t.holds(d.iter().copied()));
        assert!(!t.holds(d[..2].iter().copied()) && !t.holds(d.iter().chain(&d).copied()));
        assert!(!t.holds(data(&[(1, 1.0), (2, 2.0), (3, 3.0)]).into_iter()));
        t.set(&d, Enter::Zero);
        assert_eq!(t.version, version);
        t.set(&d[1..], Enter::Neighbour);
        assert!(t.version != version && t.holds(d[1..].iter().copied()), "ghosts do not count");
    }
}

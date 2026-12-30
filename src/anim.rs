//! Motion: springs (the default for everything), eased tweens, and the store
//! that keeps one running animation per id between frames.

use crate::id::{Id, QuickMap};
use std::f32::consts::TAU;

/// A spring described the way designers think about it.
///
/// `response` is roughly how long, in seconds, it takes to reach the target;
/// `damping` is 1.0 for no overshoot and lower for more bounce.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub response: f32,
    pub damping: f32,
}

impl Spring {
    pub const fn new(response: f32, damping: f32) -> Self {
        Spring { response, damping }
    }
    /// Quiet state changes: colours, hover, fades.
    pub const SMOOTH: Spring = Spring::new(0.35, 1.0);
    /// Quick with a hint of life: toggles, thumbs, selections.
    pub const SNAPPY: Spring = Spring::new(0.32, 0.78);
    /// Clearly bouncy: popups, press release.
    pub const BOUNCY: Spring = Spring::new(0.45, 0.6);
    /// Liquid wobble: glass blobs that stretch and settle.
    pub const LIQUID: Spring = Spring::new(0.55, 0.52);
    /// Follows the pointer almost directly.
    pub const TIGHT: Spring = Spring::new(0.15, 0.9);
    /// Slow, for large surfaces such as drawers.
    pub const GENTLE: Spring = Spring::new(0.6, 0.95);
}

/// Position and velocity of a spring. Stepped with the exact solution of the
/// damped oscillator, so it is stable for any frame time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpringState {
    pub value: f32,
    pub velocity: f32,
}

impl SpringState {
    pub fn at(value: f32) -> Self {
        SpringState { value, velocity: 0.0 }
    }

    pub fn step(&mut self, target: f32, spring: Spring, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let w = TAU / spring.response.max(0.01);
        let z = spring.damping.max(0.05);
        let x0 = self.value - target;
        let v0 = self.velocity;
        let (x, v) = if z < 0.9999 {
            let wd = w * (1.0 - z * z).sqrt();
            let e = (-z * w * dt).exp();
            let (s, c) = (wd * dt).sin_cos();
            let b = (v0 + z * w * x0) / wd;
            let x = e * (x0 * c + b * s);
            (x, e * (wd * (b * c - x0 * s)) - z * w * x)
        } else {
            // Critically damped; heavier damping is treated the same.
            let e = (-w * dt).exp();
            let b = v0 + w * x0;
            let x = e * (x0 + b * dt);
            (x, e * b - w * x)
        };
        self.value = target + x;
        self.velocity = v;
    }

    pub fn settled(&self, target: f32, eps: f32) -> bool {
        // Far from zero, as in a very long list, numbers are coarser than `eps`.
        let eps = eps.max(target.abs() * 2.5e-7);
        (self.value - target).abs() < eps && self.velocity.abs() < eps * 20.0
    }
}

/// Easing curves for fixed-duration animations.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Easing {
    Linear,
    InCubic,
    #[default]
    OutCubic,
    InOutCubic,
    OutQuint,
    OutExpo,
    OutBack,
    /// CSS-style cubic bezier.
    Bezier(f32, f32, f32, f32),
}

impl Easing {
    pub fn apply(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Easing::Linear => t,
            Easing::InCubic => t * t * t,
            Easing::OutCubic => 1.0 - (1.0 - t).powi(3),
            Easing::InOutCubic => {
                if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
            }
            Easing::OutQuint => 1.0 - (1.0 - t).powi(5),
            Easing::OutExpo => {
                if t >= 1.0 { 1.0 } else { 1.0 - 2f32.powf(-10.0 * t) }
            }
            Easing::OutBack => {
                const C: f32 = 1.70158;
                1.0 + (C + 1.0) * (t - 1.0).powi(3) + C * (t - 1.0).powi(2)
            }
            Easing::Bezier(x1, y1, x2, y2) => {
                if t <= 0.0 || t >= 1.0 {
                    return t;
                }
                let f = |a: f32, b: f32, s: f32| {
                    let i = 1.0 - s;
                    3.0 * i * i * s * a + 3.0 * i * s * s * b + s * s * s
                };
                // x(s) is monotonic for valid curves, so bisection always lands.
                let (mut lo, mut hi) = (0.0f32, 1.0f32);
                for _ in 0..22 {
                    let mid = (lo + hi) * 0.5;
                    if f(x1, x2, mid) < t { lo = mid } else { hi = mid }
                }
                f(y1, y2, (lo + hi) * 0.5)
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Running {
    Spring(SpringState),
    Tween { from: f32, to: f32, elapsed: f32, value: f32 },
}

#[derive(Clone, Copy, Debug)]
struct Entry {
    running: Running,
    /// Frame this entry last advanced in; a second call in the same frame only reads.
    frame: u64,
}

/// All running animations, keyed by id. Entries nobody asked for lately are dropped.
#[derive(Default)]
pub(crate) struct AnimStore {
    map: QuickMap<Id, Entry>,
    pub frame: u64,
    pub dt: f32,
    /// Jump straight to the target (the user asked for less motion).
    pub reduced: bool,
    /// How fast everything moves, if not as designed.
    pub speed: Option<f32>,
    /// Something is still moving, so another frame is needed.
    pub active: bool,
    /// Something moves that is worth every picture of the screen, and does not merely creep.
    pub quick: bool,
}

/// Below this distance a value counts as arrived (values are pixels or 0..1).
const EPS: f32 = 0.001;
/// This many pixels from its target and this slow, in pixels per second, a value creeps: the
/// last bit of a motion, or the knob of a player on its way through a song.
const CREEP: (f32, f32) = (2.0, 30.0);
/// Pixels that one unit is worth if nobody says so: 0..1 is often the way across a panel.
const PIXELS: f32 = 600.0;

impl AnimStore {
    pub fn begin(&mut self, dt: f32) {
        self.frame += 1;
        self.dt = dt;
        self.active = false;
        self.quick = false;
        if self.frame.is_multiple_of(240) {
            let now = self.frame;
            self.map.retain(|_, e| now - e.frame < 240);
        }
    }

    pub fn spring(&mut self, id: Id, initial: f32, target: f32, spring: Spring) -> f32 {
        self.spring_px(id, initial, target, spring, PIXELS)
    }

    /// For a value of which one unit moves something by `px` pixels.
    pub fn spring_px(&mut self, id: Id, initial: f32, target: f32, spring: Spring, px: f32) -> f32 {
        // NaN would poison the spring for good.
        let target = if target.is_finite() { target } else { 0.0 };
        let (frame, dt) = (self.frame, self.dt * self.speed.unwrap_or(1.0));
        let e = self
            .map
            .entry(id)
            .or_insert(Entry { running: Running::Spring(SpringState::at(initial)), frame });
        let mut s = match e.running {
            Running::Spring(s) => s,
            Running::Tween { value, .. } => SpringState::at(value),
        };
        if !(s.value.is_finite() && s.velocity.is_finite()) {
            s = SpringState::at(target);
        }
        if self.reduced {
            s = SpringState::at(target);
        } else if e.frame != frame {
            s.step(target, spring, dt);
        }
        // Far from zero, as in a long list, numbers have larger gaps than `EPS`, and the
        // spring would creep in front of the target for ever.
        if s.settled(target, EPS.max(target.abs() * 2.0e-6)) {
            s = SpringState::at(target);
        } else {
            self.active = true;
            self.quick |= (s.value - target).abs() * px > CREEP.0 || s.velocity.abs() * px > CREEP.1;
        }
        *e = Entry { running: Running::Spring(s), frame };
        s.value
    }

    pub fn tween(&mut self, id: Id, initial: f32, target: f32, secs: f32, easing: Easing) -> f32 {
        let target = if target.is_finite() { target } else { 0.0 };
        let initial = if initial.is_finite() { initial } else { target };
        let (frame, dt) = (self.frame, self.dt * self.speed.unwrap_or(1.0));
        let e = self.map.entry(id).or_insert(Entry {
            running: Running::Tween { from: initial, to: target, elapsed: 0.0, value: initial },
            frame,
        });
        let (mut from, mut to, mut elapsed, value) = match e.running {
            Running::Tween { from, to, elapsed, value } => (from, to, elapsed, value),
            Running::Spring(s) if s.value.is_finite() => (s.value, target, 0.0, s.value),
            _ => (target, target, 0.0, target),
        };
        if to != target {
            (from, to, elapsed) = (value, target, 0.0);
        }
        if e.frame != frame {
            elapsed += dt;
        }
        let t = if self.reduced || secs <= 0.0 { 1.0 } else { (elapsed / secs).min(1.0) };
        let value = from + (to - from) * easing.apply(t);
        if t < 1.0 && from != to {
            (self.active, self.quick) = (true, true);
        }
        *e = Entry { running: Running::Tween { from, to, elapsed, value }, frame };
        value
    }

    /// Kick a spring without changing its target: jelly wobble on click, for example.
    pub fn impulse(&mut self, id: Id, velocity: f32) {
        if self.reduced {
            return;
        }
        if let Some(Entry { running: Running::Spring(s), .. }) = self.map.get_mut(&id) {
            s.velocity += velocity;
            (self.active, self.quick) = (true, true);
        }
    }

    pub fn velocity(&self, id: Id) -> f32 {
        match self.map.get(&id) {
            Some(Entry { running: Running::Spring(s), .. }) => s.velocity,
            _ => 0.0,
        }
    }

    pub fn set(&mut self, id: Id, value: f32) {
        self.map
            .insert(id, Entry { running: Running::Spring(SpringState::at(value)), frame: self.frame });
    }

    pub fn contains(&self, id: Id) -> bool {
        self.map.contains_key(&id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn springs_arrive_far_from_zero() {
        for target in [20_000.0, 123_456.7, -300_000.0, 4.0e6] {
            for dt in [1.0 / 60.0, 1.0 / 240.0] {
                let mut store = AnimStore::default();
                let arrived = (0..2000).any(|_| {
                    store.begin(dt);
                    store.spring(Id::new("x"), target - 900.0, target, Spring::GENTLE) == target
                });
                assert!(arrived && !store.active, "{target} {dt}");
            }
        }
    }

    #[test]
    fn springs_arrive_at_any_frame_rate() {
        for spring in [Spring::SMOOTH, Spring::SNAPPY, Spring::BOUNCY, Spring::LIQUID, Spring::TIGHT, Spring::GENTLE] {
            for fps in [5.0, 30.0, 60.0, 144.0, 1000.0] {
                let mut s = SpringState::at(0.0);
                for _ in 0..(4.0 * fps) as usize {
                    s.step(1.0, spring, 1.0 / fps);
                    assert!(s.value.is_finite() && s.value < 1.6);
                }
                assert!(s.settled(1.0, EPS), "{spring:?} at {fps} fps: {s:?}");
            }
        }
    }

    #[test]
    fn spring_is_independent_of_step_size() {
        let (mut a, mut b) = (SpringState::at(0.0), SpringState::at(0.0));
        a.step(1.0, Spring::BOUNCY, 0.2);
        for _ in 0..20 {
            b.step(1.0, Spring::BOUNCY, 0.01);
        }
        assert!((a.value - b.value).abs() < 1e-3 && (a.velocity - b.velocity).abs() < 1e-2);
    }

    #[test]
    fn critically_damped_never_overshoots() {
        let mut s = SpringState::at(0.0);
        for _ in 0..500 {
            s.step(1.0, Spring::SMOOTH, 1.0 / 120.0);
            assert!(s.value <= 1.0 + 1e-5);
        }
    }

    #[test]
    fn easing_ends() {
        for e in [
            Easing::Linear,
            Easing::InCubic,
            Easing::OutCubic,
            Easing::InOutCubic,
            Easing::OutQuint,
            Easing::OutExpo,
            Easing::OutBack,
            Easing::Bezier(0.2, 0.8, 0.2, 1.0),
        ] {
            assert!(e.apply(0.0).abs() < 1e-3, "{e:?}");
            assert!((e.apply(1.0) - 1.0).abs() < 1e-3, "{e:?}");
        }
    }

    #[test]
    fn tween_retargets_from_current_value() {
        let mut store = AnimStore::default();
        let id = Id::new("t");
        store.begin(0.0);
        store.tween(id, 0.0, 1.0, 1.0, Easing::Linear);
        store.begin(0.5);
        let mid = store.tween(id, 0.0, 1.0, 1.0, Easing::Linear);
        assert!((mid - 0.5).abs() < 1e-5);
        store.begin(0.0);
        assert!((store.tween(id, 0.0, 0.0, 1.0, Easing::Linear) - 0.5).abs() < 1e-5);
    }

    #[test]
    fn asking_twice_in_a_frame_does_not_advance_twice() {
        let mut store = AnimStore::default();
        let id = Id::new("s");
        store.begin(0.016);
        store.spring(id, 0.0, 1.0, Spring::SNAPPY);
        store.begin(0.016);
        let a = store.spring(id, 0.0, 1.0, Spring::SNAPPY);
        assert_eq!(a, store.spring(id, 0.0, 1.0, Spring::SNAPPY));
    }

    #[test]
    fn reduced_motion_jumps() {
        let mut store = AnimStore { reduced: true, ..Default::default() };
        store.begin(0.016);
        assert_eq!(store.spring(Id::new("r"), 0.0, 1.0, Spring::SNAPPY), 1.0);
        assert!(!store.active);
    }
}

//! The bars of a voice.

use super::{list::row_scale, styled};
use crate::color::Color;
use crate::geom::{Radii, Rect, lerp, vec2};
use crate::id::Id;
use crate::style::{Style, finite};
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui};
use std::f64::consts::TAU;
use std::sync::Arc;

/// From one bar to the next, width of a bar, height of a silent one, and what a loud voice adds.
const STEP: f32 = 5.4;
const WIDTH: f32 = 2.9;
const LOW: f32 = 3.0;
const LOUD: f32 = 21.0;

/// What the bars show, on its way to what they should.
#[derive(Clone, Copy, Default)]
struct Heard {
    level: f32,
    /// 0 talking, 1 thinking.
    thinking: f32,
}

/// Round bars that dance to a voice, tallest in the middle.
///
/// Give it the loudness of the microphone in every frame; it follows at once when it gets
/// louder and calms down slowly. While the app works on what was said, turn on
/// [`thinking`](Waveform::thinking): a light runs through the bars. In silence they are a row of
/// dots that costs nothing.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, level: f32, busy: bool) {
/// Waveform::new(level).thinking(busy).show(ui);
/// # }
/// ```
#[derive(Clone)]
pub struct Waveform {
    level: f32,
    thinking: bool,
    bars: usize,
    /// Otherwise the one of the theme.
    scale: Option<f32>,
    color: Option<Color>,
    label: Arc<str>,
    id: Option<Id>,
    style: Style,
}
styled!(Waveform);

impl Waveform {
    /// `level` is how loud it is, from 0 to 1.
    pub fn new(level: f32) -> Self {
        Waveform {
            level: finite(level).clamp(0.0, 1.0),
            thinking: false,
            bars: 17,
            scale: None,
            color: None,
            label: "Voice".into(),
            id: None,
            style: Style::row().shrink(0.0),
        }
    }
    /// Let a light run through quiet bars instead, whatever the level is.
    pub fn thinking(mut self, on: bool) -> Self {
        self.thinking = on;
        self
    }
    /// How many bars; 17 unless set.
    pub fn bars(mut self, n: usize) -> Self {
        self.bars = n.clamp(1, 200);
        self
    }
    /// Larger or smaller. At 1 it is 24 pixels high; unless set it follows a
    /// [scaled](crate::theme::Theme::scaled) theme.
    pub fn scale(mut self, k: f32) -> Self {
        self.scale = k.is_finite().then(|| k.clamp(0.1, 40.0));
        self
    }
    /// Colour to use instead of the one of text.
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
    /// For screen readers.
    pub fn label(mut self, s: impl Into<Arc<str>>) -> Self {
        self.label = s.into();
        self
    }
    /// A fixed id, for widgets that change their place or share their name.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Draw the bars.
    pub fn show(self, ui: &mut Ui) -> Response {
        let id = self.id.unwrap_or_else(|| ui.make_id("waveform"));
        let resp = ui.interact(id, Sense::HOVER);
        ui.describe(id, Semantics::new(Role::Image, &*self.label));

        // --- Following the voice ---
        let (dt, still) = (ui.dt(), ui.reduced_motion());
        // A microphone is never quite silent.
        let level = if self.level < 0.004 { 0.0 } else { self.level };
        let thinking = if self.thinking { 1.0 } else { 0.0 };
        let heard = ui.with_state(id, |h: &mut Heard| {
            let go = |at: &mut f32, to: f32, rate: f32| {
                *at += (to - *at) * (1.0 - (-rate * dt).exp());
                if still || !at.is_finite() || (*at - to).abs() < 0.004 {
                    *at = to;
                }
            };
            let rate = if level > h.level { 28.0 } else { 9.0 };
            go(&mut h.level, level, rate);
            go(&mut h.thinking, thinking, 16.0);
            *h
        });
        let quiet = heard.level == 0.0 && heard.thinking == 0.0 && level == 0.0 && !self.thinking;
        let seen = ui.visible_rect(id).is_none_or(|r| !r.is_empty());
        if !quiet && !still && seen {
            ui.request_repaint_endless();
        }

        // --- Drawing ---
        let (n, k, time) = (self.bars, self.scale.unwrap_or(row_scale(ui)), ui.time());
        let color = self.color.unwrap_or(ui.theme().text).with_alpha(1.0);
        let strength = self.color.map_or(1.0, |c| c.a);
        // More bars carry the same shape further out.
        let spread = n as f32 / 17.0;
        let bars: Vec<(f32, f32)> = (0..n)
            .map(|b| {
                let i = b as f32 - (n - 1) as f32 * 0.5;
                let envelope = (-(i / (5.0 * spread)).powi(2)).exp();
                let own = 7.0 + 2.5 * (1.7 * i).sin();
                let wobble = if still { 1.0 } else { 0.62 + 0.38 * ((time * own as f64 + 2.1 * i as f64) % TAU).sin() as f32 };
                let talk = LOW + LOUD * heard.level * envelope * wobble;
                // The light starts and ends beyond the last bar.
                let way = n as f32 + 9.0;
                let at = if still { 0.0 } else { (time * 1.5).fract() as f32 * way - way * 0.5 };
                let sweep = (-((i - at) / 2.2).powi(2)).exp();
                (lerp(talk, LOW + 4.0 * sweep, heard.thinking) * k, lerp(0.96, 0.32 + 0.64 * sweep, heard.thinking))
            })
            .collect();
        let style = self.style.width((n as f32 - 1.0) * STEP * k + WIDTH * k).height((LOW + LOUD) * k);
        ui.leaf(Node::new(id, style).paint(move |p, r| {
            let c = r.center();
            for (b, (h, light)) in bars.iter().enumerate() {
                let x = c.x + (b as f32 - (n - 1) as f32 * 0.5) * STEP * k;
                p.rect(Rect::from_center_size(vec2(x, c.y), vec2(WIDTH * k, *h)), Radii::PILL, color.fade(light * strength));
            }
        }));
        resp
    }
}

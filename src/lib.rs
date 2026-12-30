//! # SynexUI
//!
//! A native interface library built around two things: your own wallpaper, and
//! real liquid glass on top of it. Glass surfaces refract, blur and tint whatever
//! lies below them, including other glass, so panels, cards, menus and dialogs
//! read as distinct layers. Everything moves on springs.
//!
//! Start with [`App`], then see [`widgets`].

mod accessibility;
pub mod anim;
mod app;
mod atlas;
pub mod background;
pub mod color;
pub mod desktop;
mod film;
pub mod file_dialog;
pub mod geom;
pub mod icons;
pub mod id;
pub mod image_data;
pub mod input;
pub mod intro;
pub mod paint;
mod markdown;
pub mod material;
mod render;
pub mod style;
mod system;
pub mod testing;
pub mod text;
pub mod theme;
pub mod ui;
pub mod widgets;

pub use app::{App, BackgroundRelease, Error};
pub use render::GpuError;
pub use ui::Ui;

/// The examples in the guides must compile.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
#[doc = include_str!("../README.zh-CN.md")]
#[doc = include_str!("../docs/custom-widgets.md")]
#[doc = include_str!("../doc.md")]
struct Readme;

/// Everything you normally need: `use synex_ui::prelude::*;`
pub mod prelude {
    pub use crate::anim::{Easing, Spring};
    pub use crate::app::{App, BackgroundRelease};
    pub use crate::background::{Background, FrameSource, Playback, Repeat, Scene, Transition};
    pub use crate::color::{Color, Fill};
    pub use crate::desktop::{DesktopLayer, DesktopScreen};
    pub use crate::file_dialog::{DropText, DropZone, DropZoneResponse, FileDialog};
    pub use crate::geom::{Edges, Radii, Rect, Vec2, rect, vec2};
    pub use crate::icons::{self, Icon};
    pub use crate::id::Id;
    pub use crate::image_data::{Fit, Image};
    pub use crate::input::{CursorIcon, Event, Key, Modifiers};
    pub use crate::intro::{Ending, Intro, IntroTiming, Particle, ParticleSeed, Particles};
    pub use crate::material::Material;
    pub use crate::paint::{Blob, GlassState, Painter, Shadow, Transform};
    pub use crate::style::{Align, Justify, Len, Style, Styled};
    pub use crate::text::{FontFamily, Span, TextAlign, TextSpec, TextStyle};
    pub use crate::theme::{Body, Glass, Quality, Scheme, Theme};
    pub use crate::ui::{Node, Placement, Response, Role, Semantics, Sense, Side, Ui, Waker, WindowCommand, WindowState};
    pub use crate::widgets::*;
}

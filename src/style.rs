//! Layout styles: flexbox, grid and stacks, without exposing the layout engine.

use crate::geom::Edges;
use crate::material::Material;
use std::rc::Rc;
use taffy::prelude as t;

/// A length along one axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Len {
    /// Logical pixels. An infinite width or height takes all the room there is.
    Px(f32),
    /// Fraction of the parent, 0..=1.
    Pct(f32),
    /// Decided by content and the parent.
    Auto,
}

impl Len {
    pub const FULL: Len = Len::Pct(1.0);
    fn dim(self) -> t::Dimension {
        match self {
            Len::Px(f32::INFINITY) => t::Dimension::percent(1.0),
            Len::Px(v) if v.is_finite() => t::Dimension::length(v.max(0.0)),
            Len::Pct(v) if v.is_finite() => t::Dimension::percent(v),
            _ => t::Dimension::auto(),
        }
    }
    fn lpa(self) -> t::LengthPercentageAuto {
        match self {
            Len::Px(v) if v.is_finite() => t::LengthPercentageAuto::length(v.max(0.0)),
            Len::Pct(v) if v.is_finite() => t::LengthPercentageAuto::percent(v),
            _ => t::LengthPercentageAuto::auto(),
        }
    }
}
impl From<f32> for Len {
    fn from(v: f32) -> Self {
        Len::Px(v)
    }
}

/// Nothing for the result of 1 / 0 or 0 / 0, which would spread to everything around it.
pub(crate) fn finite(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

/// Placement across the main axis (`align-items`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Align {
    Start,
    Center,
    End,
    #[default]
    Stretch,
    Baseline,
}

/// Placement along the main axis (`justify-content`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

impl Align {
    fn t(self) -> t::AlignItems {
        match self {
            Align::Start => t::AlignItems::START,
            Align::Center => t::AlignItems::CENTER,
            Align::End => t::AlignItems::END,
            Align::Stretch => t::AlignItems::STRETCH,
            Align::Baseline => t::AlignItems::BASELINE,
        }
    }
}
impl Justify {
    fn t(self) -> t::JustifyContent {
        match self {
            Justify::Start => t::JustifyContent::START,
            Justify::Center => t::JustifyContent::CENTER,
            Justify::End => t::JustifyContent::END,
            Justify::SpaceBetween => t::JustifyContent::SPACE_BETWEEN,
            Justify::SpaceAround => t::JustifyContent::SPACE_AROUND,
            Justify::SpaceEvenly => t::JustifyContent::SPACE_EVENLY,
        }
    }
}

/// How a node sizes itself and arranges its children.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub(crate) t: t::Style,
    /// Children share one cell and lie on top of each other.
    pub(crate) stack: bool,
    /// Smallest column of [`Style::grid_fit`], otherwise 0.
    pub(crate) fit: f32,
    /// See [`Style::material`].
    pub(crate) material: Option<Rc<Material>>,
    /// Which lengths nobody has set but the widget itself, see [`Style::designed`].
    pub(crate) own: u8,
}

/// Bits of `Style::own`.
const GAP: u8 = 1;
const PADDING: u8 = 2;
const WIDTH: u8 = 4;
const HEIGHT: u8 = 8;
const MIN_WIDTH: u8 = 16;
const MIN_HEIGHT: u8 = 32;

impl Default for Style {
    fn default() -> Self {
        Style::column()
    }
}

impl Style {
    fn flex(dir: t::FlexDirection) -> Self {
        Style {
            // Relative, so that absolute children are placed inside this box and not inside the window.
            t: t::Style { display: t::Display::Flex, position: t::Position::Relative, flex_direction: dir, ..Default::default() },
            stack: false,
            fit: 0.0,
            material: None,
            own: 0,
        }
    }
    /// Marks gap, padding, width, height and the least size as the ones a widget starts with. They
    /// follow the scale of the theme, see [`Style::scaled`], unless the program sets them.
    pub(crate) fn designed(mut self) -> Self {
        self.own = GAP | PADDING | WIDTH | HEIGHT | MIN_WIDTH | MIN_HEIGHT;
        self
    }
    /// Multiplies what is still as [`Style::designed`] left it, once.
    pub(crate) fn scaled(mut self, k: f32) -> Self {
        let own = std::mem::take(&mut self.own);
        if k == 1.0 {
            return self;
        }
        let px = |v: &mut t::LengthPercentage| *v = t::length(v.into_raw().value() * k);
        if own & GAP != 0 {
            [&mut self.t.gap.width, &mut self.t.gap.height].into_iter().for_each(px);
        }
        if own & PADDING != 0 {
            let p = &mut self.t.padding;
            [&mut p.left, &mut p.right, &mut p.top, &mut p.bottom].into_iter().for_each(px);
        }
        for (bit, v) in [(WIDTH, &mut self.t.size.width), (HEIGHT, &mut self.t.size.height)] {
            if let Some(px) = v.into_option().filter(|_| own & bit != 0) {
                *v = t::Dimension::length(px * k);
            }
        }
        for (bit, v) in [(MIN_WIDTH, &mut self.t.min_size.width), (MIN_HEIGHT, &mut self.t.min_size.height)] {
            if let Some(px) = v.resolve_to_option(f32::NAN, |_, _| f32::NAN).filter(|px| own & bit != 0 && !px.is_nan()) {
                *v = t::length(px * k);
            }
        }
        self
    }
    /// Turns a widget that `was` like this around to `now`. What the program has set stays.
    pub(crate) fn turned(mut self, was: &Style, now: Style) -> Self {
        let own = self.own | !was.own;
        // What runs backwards goes on to do so.
        let backwards = self.t.flex_direction == was.clone().reverse().t.flex_direction;
        macro_rules! turn {
            ($($bit:expr => $($f:ident).+),*) => {
                $(if self.t.$($f).+ == was.t.$($f).+ && ($bit == 0 || own & $bit != 0) {
                    self.t.$($f).+ = now.t.$($f).+;
                })*
            };
        }
        turn!(0 => flex_direction, 0 => flex_wrap, 0 => align_items, WIDTH => size.width, HEIGHT => size.height, GAP => gap);
        if backwards {
            self.t.flex_direction = now.reverse().t.flex_direction;
        }
        self
    }
    /// What a widget is made of, and everything in it: see [`Styled::material`]. For a box that
    /// only arranges things it counts for what is in it.
    pub fn material(mut self, m: impl Into<Material>) -> Self {
        self.material = Some(Rc::new(m.into()));
        self
    }
    /// Children run left to right, centred vertically.
    pub fn row() -> Self {
        Style::flex(t::FlexDirection::Row).align(Align::Center)
    }
    /// Children run top to bottom and fill the width.
    pub fn column() -> Self {
        Style::flex(t::FlexDirection::Column)
    }
    /// Children lie on top of each other, each filling the box.
    pub fn stack() -> Self {
        let mut s = Style::flex(t::FlexDirection::Row);
        s.t.display = t::Display::Grid;
        s.t.grid_template_columns = vec![t::minmax(t::auto(), t::fr(1.0))].into();
        s.t.grid_template_rows = vec![t::minmax(t::auto(), t::fr(1.0))].into();
        s.stack = true;
        s
    }
    /// `columns` equal columns.
    pub fn grid(columns: usize) -> Self {
        let mut s = Style::flex(t::FlexDirection::Row);
        s.t.display = t::Display::Grid;
        s.t.grid_template_columns = vec![t::repeat(
            columns.clamp(1, 1000) as u16,
            vec![t::minmax(t::MinTrackSizingFunction::length(0.0), t::fr(1.0))],
        )]
        .into();
        s
    }
    /// As many equal columns as fit, each at least `min_column` wide. Fewer children than
    /// that share the whole width. A child that spans more columns than there are takes
    /// all of them.
    pub fn grid_fit(min_column: f32) -> Self {
        let mut s = Style::grid(1);
        s.fit = min_column.max(1.0);
        s.fit_columns(min_column.max(1.0));
        s
    }
    fn fit_columns(&mut self, min: f32) {
        let track = t::minmax(t::MinTrackSizingFunction::length(min), t::fr(1.0));
        self.t.grid_template_columns = vec![t::repeat(t::RepetitionCount::AutoFit, vec![track])].into();
    }
    /// Columns of [`Style::grid_fit`] in the width it got: how many, and the smallest width
    /// if there is not even room for one.
    pub(crate) fn fitting(&self, inner: f32, gap: f32) -> (u16, Option<f32>) {
        let n = ((inner + gap) / (self.fit + gap) + 1.0e-3).floor().clamp(1.0, 1000.0);
        (n as u16, (inner < self.fit).then_some(inner.max(1.0)))
    }
    /// Columns with explicit widths: `Px` is fixed, `Pct(n)` takes `n` shares of
    /// the free space, `Auto` follows the content.
    pub fn grid_columns(columns: &[Len]) -> Self {
        let mut s = Style::grid(1);
        s.t.grid_template_columns = columns
            .iter()
            .map(|c| match *c {
                Len::Px(v) => t::length(v),
                Len::Pct(v) => t::minmax(t::MinTrackSizingFunction::length(0.0), t::fr(v)),
                Len::Auto => t::auto(),
            })
            .collect::<Vec<_>>()
            .into();
        s
    }

    pub fn gap(mut self, v: f32) -> Self {
        self.own &= !GAP;
        self.t.gap = t::Size { width: t::length(v), height: t::length(v) };
        self
    }
    pub fn gap_xy(mut self, x: f32, y: f32) -> Self {
        self.own &= !GAP;
        self.t.gap = t::Size { width: t::length(x), height: t::length(y) };
        self
    }
    pub fn padding(mut self, e: impl Into<Edges>) -> Self {
        let e = e.into();
        // The layout engine cannot take a negative one, as from `(width - 300.0) * 0.5`.
        let px = |v: f32| t::length(finite(v).max(0.0));
        self.own &= !PADDING;
        self.t.padding = t::Rect { left: px(e.left), right: px(e.right), top: px(e.top), bottom: px(e.bottom) };
        self
    }
    pub fn margin(mut self, e: impl Into<Edges>) -> Self {
        let e = e.into();
        let px = |v: f32| t::LengthPercentageAuto::length(finite(v));
        self.t.margin = t::Rect { left: px(e.left), right: px(e.right), top: px(e.top), bottom: px(e.bottom) };
        self
    }
    pub fn width(mut self, v: impl Into<Len>) -> Self {
        self.own &= !WIDTH;
        self.t.size.width = v.into().dim();
        self
    }
    pub(crate) fn has_fixed_height(&self) -> bool {
        self.t.size.height.into_option().is_some()
    }
    pub fn height(mut self, v: impl Into<Len>) -> Self {
        self.own &= !HEIGHT;
        self.t.size.height = v.into().dim();
        self
    }
    pub fn size(self, w: impl Into<Len>, h: impl Into<Len>) -> Self {
        self.width(w).height(h)
    }
    pub fn fill(self) -> Self {
        self.width(Len::FULL).height(Len::FULL)
    }
    pub fn min_width(mut self, v: impl Into<Len>) -> Self {
        self.own &= !MIN_WIDTH;
        self.t.min_size.width = v.into().lpa();
        self
    }
    pub fn min_height(mut self, v: impl Into<Len>) -> Self {
        self.own &= !MIN_HEIGHT;
        self.t.min_size.height = v.into().lpa();
        self
    }
    pub fn max_width(mut self, v: impl Into<Len>) -> Self {
        self.t.max_size.width = v.into().lpa();
        self
    }
    pub fn max_height(mut self, v: impl Into<Len>) -> Self {
        self.t.max_size.height = v.into().lpa();
        self
    }
    /// Share of the free space to take. Also lets the node shrink below its
    /// content, which is what "fill the rest" nearly always means.
    pub fn grow(mut self, v: f32) -> Self {
        self.t.flex_grow = v;
        if v > 0.0 {
            // A percentage, so that inside a box that fits its content it means "as big as
            // the content" and not zero.
            self.t.flex_basis = t::Dimension::percent(0.0);
            if self.t.min_size.width.is_auto() {
                self.t.min_size.width = t::length(0.0);
            }
            if self.t.min_size.height.is_auto() {
                self.t.min_size.height = t::length(0.0);
            }
        }
        self
    }
    pub fn shrink(mut self, v: f32) -> Self {
        self.t.flex_shrink = v;
        self
    }
    pub fn align(mut self, a: Align) -> Self {
        self.t.align_items = a.t();
        self
    }
    pub fn justify(mut self, j: Justify) -> Self {
        self.t.justify_content = j.t();
        self
    }
    pub fn align_self(mut self, a: Align) -> Self {
        self.t.align_self = Some(a.t());
        self
    }
    /// Horizontal placement inside a grid or stack cell.
    pub fn justify_self(mut self, a: Align) -> Self {
        self.t.justify_self = Some(a.t());
        self
    }
    pub fn wrap(mut self) -> Self {
        self.t.flex_wrap = t::FlexWrap::Wrap;
        self
    }
    /// Let a grid child cover several columns.
    pub fn col_span(mut self, n: usize) -> Self {
        self.t.grid_column = t::span(n.clamp(1, 1000) as u16);
        self
    }
    pub fn row_span(mut self, n: usize) -> Self {
        self.t.grid_row = t::span(n.clamp(1, 1000) as u16);
        self
    }
    /// Width divided by height.
    pub fn aspect(mut self, ratio: f32) -> Self {
        self.t.aspect_ratio = (ratio.is_finite() && ratio > 0.0).then_some(ratio);
        self
    }
    /// Take the node out of the flow; `None` leaves that side free.
    pub fn absolute(mut self, left: Option<f32>, top: Option<f32>, right: Option<f32>, bottom: Option<f32>) -> Self {
        let f = |v: Option<f32>| v.map_or(t::LengthPercentageAuto::auto(), t::LengthPercentageAuto::length);
        self.t.position = t::Position::Absolute;
        self.t.inset = t::Rect { left: f(left), right: f(right), top: f(top), bottom: f(bottom) };
        self
    }
    /// Content may be larger than the box without stretching it (used by scrolling).
    pub(crate) fn overflow_scroll(mut self, x: bool, y: bool) -> Self {
        let f = |s| if s { taffy::Overflow::Hidden } else { taffy::Overflow::Visible };
        self.t.overflow = taffy::Point { x: f(x), y: f(y) };
        self
    }
    /// Reverse the main axis.
    pub fn reverse(mut self) -> Self {
        use t::FlexDirection::*;
        self.t.flex_direction = match self.t.flex_direction {
            Row => RowReverse,
            RowReverse => Row,
            Column => ColumnReverse,
            ColumnReverse => Column,
        };
        self
    }
    pub(crate) fn is_row(&self) -> bool {
        matches!(self.t.flex_direction, t::FlexDirection::Row | t::FlexDirection::RowReverse)
    }
}

/// Layout modifiers shared by every widget and container, so that
/// `Button::new("OK").width(120.0)` and `Panel::new().width(120.0)` read the same.
pub trait Styled: Sized {
    fn style_mut(&mut self) -> &mut Style;

    fn styled(mut self, f: impl FnOnce(Style) -> Style) -> Self {
        let s = self.style_mut();
        *s = f(std::mem::take(s));
        self
    }
    /// Make this widget, and what is in it, of another material than the rest:
    ///
    /// ```no_run
    /// # use synex_ui::prelude::*;
    /// # fn demo(ui: &mut Ui) {
    /// Button::new("Frosted").material(Material::FROSTED).show(ui);
    /// Button::new("Plain").material(Color::hex(0x2A2E37)).show(ui);
    /// Panel::new().material(Fill::vertical(Color::hex(0x4F46E5), Color::hex(0x9333EA))).show(ui, |ui| {
    ///     ui.label("Text that can be read on it");
    /// });
    /// # }
    /// ```
    fn material(self, m: impl Into<Material>) -> Self {
        self.styled(|s| s.material(m))
    }
    fn gap(self, v: f32) -> Self {
        self.styled(|s| s.gap(v))
    }
    fn padding(self, e: impl Into<Edges>) -> Self {
        self.styled(|s| s.padding(e))
    }
    fn margin(self, e: impl Into<Edges>) -> Self {
        self.styled(|s| s.margin(e))
    }
    fn width(self, v: impl Into<Len>) -> Self {
        self.styled(|s| s.width(v))
    }
    fn height(self, v: impl Into<Len>) -> Self {
        self.styled(|s| s.height(v))
    }
    fn size(self, w: impl Into<Len>, h: impl Into<Len>) -> Self {
        self.styled(|s| s.size(w, h))
    }
    fn fill(self) -> Self {
        self.styled(|s| s.fill())
    }
    fn min_width(self, v: impl Into<Len>) -> Self {
        self.styled(|s| s.min_width(v))
    }
    fn min_height(self, v: impl Into<Len>) -> Self {
        self.styled(|s| s.min_height(v))
    }
    fn max_width(self, v: impl Into<Len>) -> Self {
        self.styled(|s| s.max_width(v))
    }
    fn max_height(self, v: impl Into<Len>) -> Self {
        self.styled(|s| s.max_height(v))
    }
    fn grow(self, v: f32) -> Self {
        self.styled(|s| s.grow(v))
    }
    fn shrink(self, v: f32) -> Self {
        self.styled(|s| s.shrink(v))
    }
    fn align(self, a: Align) -> Self {
        self.styled(|s| s.align(a))
    }
    fn justify(self, j: Justify) -> Self {
        self.styled(|s| s.justify(j))
    }
    fn align_self(self, a: Align) -> Self {
        self.styled(|s| s.align_self(a))
    }
    fn justify_self(self, a: Align) -> Self {
        self.styled(|s| s.justify_self(a))
    }
    fn wrap(self) -> Self {
        self.styled(|s| s.wrap())
    }
    fn col_span(self, n: usize) -> Self {
        self.styled(|s| s.col_span(n))
    }
    fn row_span(self, n: usize) -> Self {
        self.styled(|s| s.row_span(n))
    }
    fn aspect(self, r: f32) -> Self {
        self.styled(|s| s.aspect(r))
    }
    fn absolute(self, left: Option<f32>, top: Option<f32>, right: Option<f32>, bottom: Option<f32>) -> Self {
        self.styled(|s| s.absolute(left, top, right, bottom))
    }
}

impl Styled for Style {
    fn style_mut(&mut self) -> &mut Style {
        self
    }
}

//! Forms: what is asked for on the left, the control for it on the right.

use super::list::{given, row_scale};
use super::styled;
use super::text_field::FieldBase;
use crate::geom::{Vec2, vec2};
use crate::id::Id;
use crate::style::{Align, Justify, Len, Style};
use crate::text::{TextAlign, TextSpec, TextSystem};
use crate::ui::{Node, Role, Semantics, Sense, Ui};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

/// Longer labels and hints get more lines.
const LABEL: f32 = 260.0;
const HINT: f32 = 200.0;

/// What the rows of a form have in common.
#[derive(Clone)]
struct Shared {
    /// Width of all labels. Known once every row was added, which is early enough: the layout
    /// comes after that.
    width: Rc<Cell<f32>>,
    /// The app has set the width.
    fixed: bool,
    stacked: bool,
    align: TextAlign,
    control: Option<f32>,
}

fn form_key() -> Id {
    Id::new("synex-form")
}

/// Lines up the [`FormRow`]s inside: the widest label sets the width for all. Anything else may be
/// between the rows, such as headings and separators.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, name: &mut String, port: &mut String, tls: &mut bool) {
/// Form::new().show(ui, |ui| {
///     FormRow::new("Name").hint("Shown to others").show(ui, |ui| ui.text_field("Ada", name));
///     let bad = port.parse::<u16>().is_err();
///     FormRow::new("Port").error(bad.then_some("Not a port")).show(ui, |ui| ui.text_field("443", port));
///     FormRow::new("Encrypt").show(ui, |ui| ui.switch("", tls));
/// });
/// # }
/// ```
pub struct Form {
    label_width: Option<f32>,
    control_width: Option<f32>,
    stacked: bool,
    align: TextAlign,
    style: Style,
}
styled!(Form);

impl Default for Form {
    fn default() -> Self {
        Form::new()
    }
}

impl Form {
    pub fn new() -> Self {
        Form { label_width: None, control_width: None, stacked: false, align: TextAlign::Start, style: Style::column().gap(16.0).designed() }
    }
    /// Width of the labels in pixels, instead of that of the widest one.
    pub fn label_width(mut self, w: f32) -> Self {
        self.label_width = Some(w);
        self
    }
    /// How much room the controls need, 220 unless set. With less than that, each control goes
    /// below its label.
    pub fn control_width(mut self, w: f32) -> Self {
        self.control_width = given(w);
        self
    }
    /// Always put the controls below their labels.
    pub fn stacked(mut self) -> Self {
        self.stacked = true;
        self
    }
    /// `TextAlign::End` moves the labels up to the controls.
    pub fn label_align(mut self, a: TextAlign) -> Self {
        self.align = a;
        self
    }

    pub fn show<R>(mut self, ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
        super::dressed!(self, ui, show(f));
        let id = ui.make_id("form");
        let given = self.label_width.filter(|w| w.is_finite()).map(|w| w.max(0.0));
        let shared = Shared {
            width: Rc::new(Cell::new(given.unwrap_or(0.0))),
            fixed: given.is_some(),
            stacked: self.stacked,
            align: self.align,
            control: self.control_width,
        };
        let around: Option<Shared> = ui.state(form_key());
        ui.set_state(form_key(), Some(shared));
        let out = ui.add(Node::new(id, self.style.scaled(row_scale(ui))), |ui| ui.with_scope(id, f));
        ui.set_state(form_key(), around);
        out
    }
}

/// A label, perhaps with a hint below it, and the control it belongs to. The control goes below
/// when there is no room for both side by side.
///
/// Fields fill the width of their column, so leave out their own label; the row gives them its
/// name for screen readers. Put buttons into `ui.row(..)` to keep them small. A click on the
/// label goes to the control. See [`Form`] for an example.
pub struct FormRow {
    label: Arc<str>,
    hint: Option<Arc<str>>,
    error: Option<Arc<str>>,
    required: bool,
    style: Style,
}
styled!(FormRow);

impl FormRow {
    pub fn new(label: impl Into<Arc<str>>) -> Self {
        FormRow { label: label.into(), hint: None, error: None, required: false, style: Style::row().wrap().align(Align::Start) }
    }
    /// A few quiet words below the label.
    pub fn hint(mut self, s: impl Into<Arc<str>>) -> Self {
        self.hint = Some(s.into());
        self
    }
    /// What is wrong, below the control. It slides in and out, and a field in the row turns red.
    pub fn error(mut self, s: Option<impl Into<Arc<str>>>) -> Self {
        self.error = s.map(Into::into);
        self
    }
    /// Mark the label with a star.
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    pub fn show<R>(mut self, ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
        super::dressed!(self, ui, show(f));
        let id = ui.make_id(("form-row", &self.label));
        let (cell, control) = (id.with("label"), id.with("control"));
        let (t, k) = (ui.theme(), row_scale(ui));
        let form: Option<Shared> = ui.state(form_key());
        let form = form.unwrap_or(Shared { width: Rc::default(), fixed: false, stacked: false, align: TextAlign::Start, control: None });

        let label = TextSpec::new(self.label.clone(), t.body.clone()).wrap().align(form.align);
        let hint = self.hint.map(|h| TextSpec::new(h, t.caption.clone()).wrap().align(form.align));
        let star = TextSpec::new("*", t.body.clone());
        let star_w = if self.required { ui.layout_text(&star, None).size.x + 3.0 * k } else { 0.0 };
        if !form.fixed {
            let words = ui.layout_text(&label, None).size.x.min(LABEL * k) + star_w;
            let below = hint.as_ref().map_or(0.0, |h| ui.layout_text(h, None).size.x.min(HINT * k));
            // A little more, so that rounding never costs a line.
            form.width.set(form.width.get().max((words.max(below) + 0.5).ceil()));
        }

        let press = ui.interact(cell, Sense::TAP);
        let target = ui.focusable_in(control).first().copied();
        if let Some(c) = target.filter(|_| press.press_started) {
            ui.focus(c);
        }
        if let Some(c) = target.filter(|_| press.clicked) {
            let toggles = ui.semantics().iter().any(|(i, s)| *i == c && s.toggled.is_some() && matches!(s.role, Role::Switch | Role::Checkbox));
            if toggles {
                ui.click(c);
            }
        }

        // On one line with the text in the control.
        let line = t.body.size * t.body.line_height;
        let above = Rc::new(Cell::new(((t.control_height - line) * 0.5).max(0.0)));
        let lines = Lines {
            k,
            width: form.width,
            stacked: form.stacked,
            above: above.clone(),
            star_w,
            end: form.align == TextAlign::End,
            label,
            hint,
        };
        // Alone on its line it takes all of it, beside the control nothing that counts.
        let mut left = Style::row().grow(1.0);
        left.t.flex_basis = Style::default().t.flex_basis;
        if form.stacked {
            left = left.width(Len::FULL);
        }
        let control_width = form.control.unwrap_or(220.0 * k).max(1.0);
        let right = Style::column().justify(Justify::Center).grow(1.0e5).width(control_width).min_height(t.control_height);
        let (text, quiet, red) = (t.text, t.text_secondary, t.ink(t.danger));
        ui.add(Node::new(id, self.style), |ui| {
            let measured = lines.clone();
            let node = Node::new(cell, left).measure_by(measured, Lines::size);
            ui.leaf(node.paint(move |p, r| {
                let at = lines.place(p.text, r.w);
                let w = (r.w - at.after - star_w).max(1.0);
                let l = p.layout_text(&lines.label, Some(w + 0.5));
                p.text(&l, vec2(r.x, r.y + at.above), text);
                if star_w > 0.0 {
                    let end = if lines.end { w } else { l.size.x };
                    let s = p.layout_text(&star, None);
                    p.text(&s, vec2(r.x + end + 3.0 * k, r.y + at.above), red);
                }
                if let Some(h) = &lines.hint {
                    let l = p.layout_text(h, Some((r.w - at.after).max(1.0) + 0.5));
                    p.text(&l, vec2(r.x, r.y + at.above + at.label + 2.0 * k), quiet);
                }
            }));
            ui.add(Node::new(control, right), |ui| {
                let (out, named) = ui.named(&self.label, |ui| ui.in_row(self.error.is_some(), |ui| ui.with_scope(control, f)));
                // Of something with several lines, that is the first one.
                if let Some(h) = ui.first_height(control).filter(|h| (t.control_height..=t.control_height * 1.5).contains(h)) {
                    above.set(((h - line) * 0.5).max(0.0));
                }
                if !named {
                    ui.describe(cell, Semantics::new(Role::Label, &*self.label));
                }
                let about = FieldBase { error: self.error, ..Default::default() };
                about.message(ui, control, None);
                out
            })
        })
    }
}

/// The texts on the left.
#[derive(Clone, PartialEq)]
struct Lines {
    /// The scale of the theme.
    k: f32,
    width: Rc<Cell<f32>>,
    stacked: bool,
    /// Space above the label beside a control. It depends on the control, which comes after it.
    above: Rc<Cell<f32>>,
    star_w: f32,
    end: bool,
    label: TextSpec,
    hint: Option<TextSpec>,
}

struct Placed {
    /// Space above the label, its height, and space between the texts and the control.
    above: f32,
    label: f32,
    after: f32,
    height: f32,
}

impl Lines {
    /// Between the label and the control beside it.
    const GAP: f32 = 24.0;

    fn place(&self, ts: &mut TextSystem, width: f32) -> Placed {
        // Beside the control it is as wide as the others, and it has to be alone otherwise.
        let gap = Self::GAP * self.k;
        let beside = !self.stacked && (width - self.width.get() - gap).abs() < 1.0;
        let (above, after, below) = if beside { (self.above.get(), gap, 0.0) } else { (0.0, 0.0, 6.0 * self.k) };
        let w = (width - after).max(1.0);
        if !beside && self.label.text.is_empty() && self.hint.is_none() {
            return Placed { above, label: 0.0, after, height: 0.0 };
        }
        let label = ts.layout(&self.label, Some((w - self.star_w).max(1.0) + 0.5)).size.y;
        let hint = self.hint.as_ref().map_or(0.0, |h| ts.layout(h, Some(w + 0.5)).size.y + 2.0 * self.k);
        Placed { above, label, after, height: above + label + hint + below }
    }
    fn size(&self, ts: &mut TextSystem, max: Option<f32>) -> Vec2 {
        let w = self.width.get() + Self::GAP * self.k;
        vec2(w, self.place(ts, max.unwrap_or(w)).height)
    }
}

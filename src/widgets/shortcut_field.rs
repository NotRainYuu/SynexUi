//! A field that takes a key combination.

use super::list::row_scale;
use super::text_field::{FieldBase, FieldSkin, field_button, field_methods};
use super::{Kbd, styled};
use crate::anim::Spring;
use crate::geom::{Edges, vec2};
use crate::icons;
use crate::input::{CursorIcon, Event, Key, Modifiers};
use crate::style::Style;
use crate::text::{TextSpec, TextStyle};
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui};

/// Records a shortcut of the app and shows it as key caps.
///
/// A click, Enter or Space starts it, and the next combination that is pressed is the new one.
/// Meanwhile no key gets anywhere else, so the shortcuts of the app do not fire. Escape leaves
/// everything as it was, Backspace takes the shortcut away and Tab goes on to the next widget.
/// Combinations that the system keeps for itself, such as Alt+Tab, never arrive.
///
/// `changed` is set when there is another one, or none any more. The value goes right into
/// [`Ui::shortcut`]. [`shortcut_text`] and [`parse_shortcut`] help to save it.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, search: &mut Option<(Modifiers, Key)>) {
/// if let Some((mods, key)) = *search && ui.shortcut(mods, key) {
///     // open the search
/// }
/// let taken = *search == Some((Modifiers::COMMAND, Key::Char('s')));
/// ShortcutField::new()
///     .label("Search")
///     .require_modifier()
///     .error(taken.then_some("Already used for Save"))
///     .show(ui, search);
/// # }
/// ```
pub struct ShortcutField<'a> {
    base: FieldBase,
    style: Style,
    modifier: bool,
    fixed: bool,
    accept: Option<Box<dyn Fn(Modifiers, Key) -> bool + 'a>>,
}
styled!(ShortcutField<'_>);
field_methods!(ShortcutField<'_>);

impl Default for ShortcutField<'_> {
    fn default() -> Self {
        ShortcutField::new()
    }
}

#[derive(Clone, Copy, Default)]
struct Recording {
    on: bool,
    /// The keyboard has been here; before that it is only on its way.
    focused: bool,
}

impl<'a> ShortcutField<'a> {
    pub fn new() -> Self {
        ShortcutField { base: FieldBase::default(), style: Style::column().min_width(0.0), modifier: false, fixed: false, accept: None }
    }
    /// Only take combinations with Ctrl, Alt or Command, and the F keys. For shortcuts that also
    /// have to work while the user types.
    pub fn require_modifier(mut self) -> Self {
        self.modifier = true;
        self
    }
    /// Decide which combinations may be recorded. The field shakes its head at the others and
    /// goes on waiting.
    pub fn filter(mut self, f: impl Fn(Modifiers, Key) -> bool + 'a) -> Self {
        self.accept = Some(Box::new(f));
        self
    }
    /// There always has to be a shortcut: no button to clear it, and Backspace can be recorded.
    pub fn required(mut self) -> Self {
        self.fixed = true;
        self
    }

    pub fn show(mut self, ui: &mut Ui, value: &mut Option<(Modifiers, Key)>) -> Response {
        super::dressed!(self, ui, show(value));
        let enabled = self.base.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, value))
    }

    fn build(self, ui: &mut Ui, value: &mut Option<(Modifiers, Key)>) -> Response {
        let (t, k) = (ui.theme(), row_scale(ui));
        let base = self.base.clone();
        let id = base.make_id(ui, "shortcut-field");
        let (h, pad, text_size, _) = base.size.metrics(&t);
        let mut resp = ui.interact(id, Sense::CLICK);
        let clear = id.with("clear");
        let old = *value;

        let was: Recording = ui.state(id);
        let mut on = was.on && resp.enabled && ui.window_state().focused && (resp.focused || !was.focused);
        if on {
            for (e, mods) in ui.record_keys(id) {
                let Event::Key { key, repeat: false, .. } = e else { continue };
                match key {
                    Key::Escape if mods == Modifiers::NONE => on = false,
                    Key::Backspace if mods == Modifiers::NONE && !self.fixed => (*value, on) = (None, false),
                    _ if self.takes(mods, key) => (*value, on) = (Some((mods, key)), false),
                    _ => ui.impulse(id.with("shake"), 240.0),
                }
                if !on {
                    break;
                }
            }
        } else if resp.focused && !self.fixed && (ui.consume_key(Modifiers::NONE, Key::Backspace) || ui.consume_key(Modifiers::NONE, Key::Delete)) {
            *value = None;
        }
        if resp.clicked {
            on = !was.on;
        }
        if on && !was.on {
            ui.focus(id);
            ui.record_keys(id);
        }
        ui.set_state(id, Recording { on, focused: on && (was.focused || resp.focused) });
        if resp.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }

        // Not in the skin: a field that is lit up by the keyboard does not record yet.
        let skin = FieldSkin::plain(ui, &resp, on || resp.focus_visible, base.error.is_some(), base.corners(&t, h), base.face);
        let held = ui.modifiers();
        let shown: String = match (on, *value) {
            (true, _) if held != Modifiers::NONE => modifier_names(held).join("+"),
            (false, Some((m, k))) => shortcut_text(m, k),
            _ => String::new(),
        };
        let hint = match on {
            true => ui.tr("Press the keys"),
            false => base.placeholder.clone().unwrap_or_else(|| ui.tr("Record a shortcut")),
        };
        let lit = ui.animate_bool(id.with("recording"), on, Spring::SMOOTH).clamp(0.0, 1.0);
        let full = !on && !self.fixed && value.is_some() && resp.enabled;
        let x = ui.animate_bool(clear.with("there"), full, Spring::SNAPPY).clamp(0.0, 1.0);

        let mut cleared = false;
        base.shell(ui, id, self.style, skin.focus, None, |ui| {
            // Room for a few keys, if there is that much.
            ui.leaf(Node::new(id.with("room"), Style::row()).measure_by(148.0 * k, |room, _, max| vec2(max.map_or(*room, |w| w.min(*room)), 0.0)));
            // The caps are as far from the left as from above.
            let small = h < 31.0 * k;
            let inset = if small { 5.0 * k } else { (h - 25.0 * k) * 0.5 + 1.0 * k };
            let style = Style::row().height(h).min_width(0.0).padding((inset, 0.0, (h.min(44.0 * k) - 26.0 * k) * 0.5, 0.0)).gap(8.0 * k);
            let node = skin.node(ui, id, style);
            ui.add(node, |ui| {
                let caps = !shown.is_empty();
                // The caps of a new shortcut pop up.
                if ui.state::<String>(id.with("shown")) != shown {
                    if caps && !on {
                        ui.set_animation(id.with("pop"), 0.0);
                    }
                    ui.set_state(id.with("shown"), shown.clone());
                }
                let pop = ui.animate_from(id.with("pop"), 1.0, 1.0, Spring::BOUNCY);
                ui.add(Node::new(id.with("content"), Style::row().grow(1.0)).clip(0.0), |ui| {
                    if caps {
                        let caps = Node::new(id.with("caps"), Style::row().padding((1.0 * k, 3.0 * k)).shrink(0.0)).origin(0.0, 0.5);
                        ui.add(caps.scale(0.86 + 0.14 * pop).opacity(0.3 + 0.7 * pop.clamp(0.0, 1.0)), |ui| {
                            let kbd = Kbd::new(&shown).pressed(on);
                            if small { kbd.small() } else { kbd }.show(ui);
                        });
                    } else {
                        let font = TextStyle { size: text_size, ..t.body.clone() };
                        let color = t.text_tertiary.lerp(t.text_secondary, lit);
                        ui.text_node(id.with("hint"), Style::row().margin(Edges::new((pad - 3.0 * k - inset).max(0.0), 0.0, 0.0, 0.0)), TextSpec::new(hint, font).ellipsis(), color);
                    }
                });
                if x > 0.01 {
                    let label = ui.tr("Clear");
                    cleared = field_button(ui, clear, icons::CLOSE, &label, 13.0 * k, x, id).clicked;
                }
            });
        });
        if cleared {
            *value = None;
        }
        let text = match (on, *value) {
            (true, _) => ui.tr("Press the keys").to_string(),
            (_, Some((m, k))) => shortcut_text(m, k),
            _ => String::new(),
        };
        ui.describe(id, Semantics::new(Role::Button, &*base.name()).value(text));
        resp.changed = *value != old;
        resp
    }

    fn takes(&self, mods: Modifiers, key: Key) -> bool {
        let strong = mods.ctrl || mods.alt || mods.logo || matches!(key, Key::F(_));
        (strong || !self.modifier) && self.accept.as_ref().is_none_or(|f| f(mods, key))
    }
}

/// How a shortcut is written, such as `Ctrl+Shift+K`: for menus, tooltips, [`Kbd`] and settings
/// files.
pub fn shortcut_text(mods: Modifiers, key: Key) -> String {
    let mut all = modifier_names(mods);
    let name = match key {
        // Some letters have no single capital.
        Key::Char(c) => if c.to_uppercase().count() == 1 { c.to_uppercase().collect() } else { c.into() },
        Key::F(n) => format!("F{n}"),
        Key::ContextMenu => "Menu".into(),
        // The others are called what they are.
        k => format!("{k:?}"),
    };
    all.push(&name);
    all.join("+")
}

/// Read what [`shortcut_text`] wrote, or a person: `ctrl + shift + k`. `None` if it is not one key
/// with the modifiers before it.
///
/// ```
/// # use synex_ui::prelude::*;
/// assert_eq!(parse_shortcut("Ctrl+K"), Some((Modifiers::CTRL, Key::Char('k'))));
/// ```
pub fn parse_shortcut(text: &str) -> Option<(Modifiers, Key)> {
    let text = text.trim();
    // A plus key is written last, as in `Ctrl++`.
    let (before, last) = match text.strip_suffix('+') {
        Some(rest) => (rest.trim_end(), "+"),
        None => text.rsplit_once('+').map_or(("", text), |(a, b)| (a, b.trim())),
    };
    let mut mods = Modifiers::NONE;
    let before = if last == "+" { before.strip_suffix('+').unwrap_or(before) } else { before };
    for m in before.split('+').map(str::trim).filter(|_| !before.is_empty()) {
        match m.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods.ctrl = true,
            "shift" => mods.shift = true,
            "alt" | "option" => mods.alt = true,
            "win" | "windows" | "super" | "meta" | "cmd" | "command" => mods.logo = true,
            _ => return None,
        }
    }
    let name = last.to_lowercase();
    let mut chars = last.chars().flat_map(char::to_lowercase);
    let key = match (chars.next(), chars.next()) {
        (Some(c), None) if !c.is_control() && !c.is_whitespace() => Key::Char(c),
        _ => match name.as_str() {
            "enter" | "return" => Key::Enter,
            "tab" => Key::Tab,
            "space" => Key::Space,
            "backspace" => Key::Backspace,
            "delete" | "del" => Key::Delete,
            "escape" | "esc" => Key::Escape,
            "left" => Key::Left,
            "right" => Key::Right,
            "up" => Key::Up,
            "down" => Key::Down,
            "home" => Key::Home,
            "end" => Key::End,
            "pageup" => Key::PageUp,
            "pagedown" => Key::PageDown,
            "menu" => Key::ContextMenu,
            n => Key::F(n.strip_prefix('f')?.parse().ok().filter(|n| (1..=24).contains(n))?),
        },
    };
    Some((mods, key))
}

/// In the order in which they are said.
fn modifier_names(m: Modifiers) -> Vec<&'static str> {
    let mac = cfg!(target_os = "macos");
    let all = [
        (m.ctrl, "Ctrl"),
        (m.alt, if mac { "Option" } else { "Alt" }),
        (m.shift, "Shift"),
        (m.logo, if mac { "Cmd" } else { "Win" }),
    ];
    all.into_iter().filter(|a| a.0).map(|a| a.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_are_written_and_read() {
        let all = [Key::Enter, Key::Tab, Key::Space, Key::Backspace, Key::Delete, Key::Escape, Key::Left, Key::Right, Key::Up, Key::Down];
        let more = [Key::Home, Key::End, Key::PageUp, Key::PageDown, Key::ContextMenu, Key::F(1), Key::F(24)];
        let chars = "az09+-,./;'[]\\`=\u{f6}\u{df}".chars().map(Key::Char);
        for key in all.into_iter().chain(more).chain(chars) {
            for n in 0..16u8 {
                let mods = Modifiers { ctrl: n & 1 > 0, shift: n & 2 > 0, alt: n & 4 > 0, logo: n & 8 > 0 };
                let text = shortcut_text(mods, key);
                assert_eq!(parse_shortcut(&text), Some((mods, key)), "{text}");
            }
        }
    }

    #[test]
    fn what_people_write_is_read_too() {
        assert_eq!(parse_shortcut(" ctrl + shift + k "), Some((Modifiers::CTRL.with_shift(), Key::Char('k'))));
        assert_eq!(parse_shortcut("cmd+Del"), Some((Modifiers { logo: true, ..Modifiers::NONE }, Key::Delete)));
        assert_eq!(parse_shortcut("+"), Some((Modifiers::NONE, Key::Char('+'))));
        for bad in ["", "Ctrl", "K+Ctrl", "Hyper+K", "F0", "F25", "Ctrl+Nothing", "++K"] {
            assert_eq!(parse_shortcut(bad), None, "{bad}");
        }
    }
}

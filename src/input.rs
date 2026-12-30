//! Platform-independent input: what the window (or a test) feeds into the UI.

use crate::geom::Vec2;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointerButton {
    Primary,
    Secondary,
    Middle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    /// Windows key or Command.
    pub logo: bool,
}

impl Modifiers {
    pub const NONE: Modifiers = Modifiers { shift: false, ctrl: false, alt: false, logo: false };
    pub const SHIFT: Modifiers = Modifiers { shift: true, ..Modifiers::NONE };
    pub const ALT: Modifiers = Modifiers { alt: true, ..Modifiers::NONE };
    pub const CTRL: Modifiers = Modifiers { ctrl: true, ..Modifiers::NONE };
    /// Ctrl on Windows and Linux, Command on macOS.
    pub const COMMAND: Modifiers = if cfg!(target_os = "macos") {
        Modifiers { logo: true, ..Modifiers::NONE }
    } else {
        Modifiers { ctrl: true, ..Modifiers::NONE }
    };

    /// The platform's main shortcut key is held.
    pub fn command(&self) -> bool {
        if cfg!(target_os = "macos") { self.logo } else { self.ctrl }
    }
    pub fn with_shift(self) -> Self {
        Modifiers { shift: true, ..self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// A printable key without modifiers applied, always lowercase. On keyboards without Latin
    /// letters it is what a US keyboard has in that place, so that shortcuts work there too.
    Char(char),
    Enter,
    Tab,
    Space,
    Backspace,
    Delete,
    Escape,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    /// The key that opens the context menu, next to the right Ctrl key.
    ContextMenu,
    /// F1 to F24.
    F(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TouchPhase {
    Started,
    Moved,
    Ended,
    /// The system took the finger over for a gesture of its own.
    Cancelled,
}

/// One thing that happened. Positions are logical pixels.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    PointerMoved(Vec2),
    PointerLeft,
    PointerButton { button: PointerButton, pressed: bool },
    /// A finger on the screen. It is the pointer and its button in one, and it scrolls what it
    /// is dragged across.
    Touch { phase: TouchPhase, at: Vec2 },
    /// Positive y scrolls towards the start of the content (wheel up).
    Wheel(Vec2),
    Key { key: Key, pressed: bool, repeat: bool },
    Modifiers(Modifiers),
    /// Typed text, already composed by the keyboard layout.
    Text(String),
    /// Text an input method is still composing, with the cursor range in bytes.
    ImePreedit { text: String, cursor: Option<(usize, usize)> },
    ImeCommit(String),
    FileHovered(PathBuf),
    FileHoverLeft,
    FileDropped(PathBuf),
    WindowFocus(bool),
}

/// Pointer shape requested by the widget under the pointer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorIcon {
    #[default]
    Default,
    Pointer,
    Text,
    Grab,
    Grabbing,
    ResizeH,
    ResizeV,
    NotAllowed,
    Crosshair,
    Move,
}

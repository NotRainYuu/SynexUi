//! Ready-made widgets. Each has a builder (`Button::new("Save").prominent().show(ui)`)
//! and most have a shortcut on [`Ui`](crate::Ui) (`ui.button("Save")`).

mod accordion;
mod badge;
mod button;
mod calendar;
mod carousel;
mod chart;
mod color_picker;
mod combo_box;
mod command;
mod containers;
mod dialog;
mod dock;
mod drag_drop;
mod float;
mod form;
mod hover_card;
mod label;
mod list;
mod markdown;
mod menu;
mod nav;
mod overlay;
mod progress;
mod scroll;
mod select;
mod selection;
mod sheet;
mod shortcut_field;
mod sidebar;
mod slider;
mod split;
mod status;
mod table;
mod tabs;
mod text_field;
mod timeline;
mod titlebar;
mod toast;
mod toggle;
mod tour;
mod tray;
mod tree;
mod wallpaper;
mod wave;

pub use accordion::*;
pub use badge::*;
pub use button::*;
pub use calendar::*;
pub use carousel::*;
pub use chart::*;
pub use color_picker::*;
pub use combo_box::*;
pub use command::*;
pub use containers::*;
pub use dialog::*;
pub use dock::*;
pub(crate) use drag_drop::*;
pub use float::*;
pub use form::*;
pub use hover_card::*;
pub use label::*;
pub(crate) use list::row_scale;
pub use list::*;
pub use markdown::*;
pub use menu::*;
pub use nav::*;
pub use overlay::*;
pub use progress::*;
pub use scroll::*;
pub use select::*;
pub use selection::*;
pub use sheet::*;
pub use shortcut_field::*;
pub use sidebar::*;
pub use slider::*;
pub use split::*;
pub use status::*;
pub use table::*;
pub use tabs::*;
pub use text_field::*;
pub use timeline::*;
pub use titlebar::*;
pub use toast::*;
pub use toggle::*;
pub use tour::*;
pub use tray::*;
pub use tree::*;
pub use wallpaper::*;
pub use wave::*;

/// Implement [`Styled`](crate::style::Styled) for builders with a `style` field.
macro_rules! styled {
    ($($t:ty),* $(,)?) => {
        $(impl $crate::style::Styled for $t {
            fn style_mut(&mut self) -> &mut $crate::style::Style {
                &mut self.style
            }
        })*
    };
}
pub(crate) use styled;

/// At the top of `show`: a widget that was given a [material](crate::style::Styled::material)
/// starts over inside of it. `dressed!(self, ui, show(f))` stands for `self.show(ui, f)`.
macro_rules! dressed {
    ($me:ident, $ui:ident, $show:ident($($arg:expr),*)) => {
        $crate::widgets::dressed!($me.style.material, $me, $ui, $show($($arg),*));
    };
    ($m:expr, $me:ident, $ui:ident, $show:ident($($arg:expr),*)) => {
        if let Some(m) = $m.take() {
            return $ui.with_material(*m, |ui| $me.$show(ui, $($arg),*));
        }
    };
}
pub(crate) use dressed;

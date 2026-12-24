//! On a desktop, for trying the app: no picker and no keyboard panel.

use winit::window::Window;

use super::{Insets, Orientation, Pick, Picked, Typed};

/// The pickers the add page offers.
pub const PICKERS: &[Pick] = &[];

pub fn insets(_window: &Window) -> Insets {
    Insets::default()
}

/// Whether the camera's cutout is on the right of a window on its side;
/// `None` without one, or when it is not known.
pub fn camera_on_right(_window: &Window) -> Option<bool> {
    None
}

pub fn set_orientation(_window: &Window, _o: Orientation) {}

/// Opens the system's file picker; [`picked`] has the answer later.
pub fn pick(_window: &Window, _what: Pick) {}

/// What was picked since the last call.
pub fn picked() -> Option<Picked> {
    None
}

/// Asks for a line of text with the system's keyboard; [`typed`] has the
/// answer later. `ok` and `cancel` label the buttons.
pub fn ask_text(_window: &Window, _title: &str, _initial: &str, _ok: &str, _cancel: &str) {}

/// The answer since the last call.
pub fn typed() -> Option<Typed> {
    None
}

pub fn copy_text(_window: &Window, _text: &str) {}

/// The system's first language, as in `zh-Hans-CN` or `en`.
pub fn language() -> String {
    std::env::var("LANG").unwrap_or_default().replace('_', "-")
}

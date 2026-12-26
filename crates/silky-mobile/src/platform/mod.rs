//! What the app asks of the system it runs on: the file picker, the
//! keyboard, the clipboard, the screen's edges and its orientation. Each
//! system has the same functions in its own file; all of them are called
//! on the event loop's thread.

#[cfg(target_os = "android")]
mod android;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod desktop;
#[cfg(target_os = "ios")]
mod ios;

#[cfg(target_os = "android")]
pub use android::*;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub use desktop::*;
#[cfg(target_os = "ios")]
pub use ios::*;

/// Edges of the window to keep text and buttons out of (cutouts, rounded
/// corners, the home indicator), in the window's pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Insets {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

/// Which ways up the app may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    /// The app's own screens: upright on phones, any way on tablets.
    Pages,
    /// A game: on its side, either way round.
    Game,
}

/// What the file picker is to offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(any(target_os = "android", target_os = "ios")), allow(dead_code))]
pub enum Pick {
    /// Folders and files, where one picker takes both.
    Any,
    Folder,
    File,
}

/// Something the user picked.
pub struct Picked {
    /// The name of the folder or file.
    pub name: String,
    pub source: Box<dyn crate::import::Source>,
}

/// The answer to [`ask_text`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(not(any(target_os = "android", target_os = "ios")), allow(dead_code))]
pub enum Typed {
    Text(String),
    Cancelled,
}

//! なないろリンカネーション.
//!
//! See `docs/games/nanairo.md`.

mod animator;
mod calendar;
pub(crate) mod cg;
mod cg_table;
pub mod cgmode;
pub(crate) mod commands;
pub(crate) mod dialog;
mod drag;
pub(crate) mod effects;
mod ending;
pub(crate) mod figures;
pub mod keys;
pub mod menu;
pub mod mode;
pub mod music;
pub mod panel;
pub mod program;
pub(crate) mod records;
pub mod scene;
pub(crate) mod session;
pub(crate) mod stage;
pub mod toolbar;
mod ui;
pub mod video;
pub(crate) mod window;

/// Auto saves the game keeps: each new one goes to the top of a list of
/// twenty and the oldest falls off.
pub const AUTO_SLOTS: u32 = 20;
/// Sprite of the sheet the calendar and the ending overlay draw from.
pub const SHEET_STORE: i32 = 3;
/// Sprite of the backgrounds and pictures, under the standing characters.
pub const BACKGROUND_SPRITE: i32 = 2;

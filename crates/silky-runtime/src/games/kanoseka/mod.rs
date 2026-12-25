//! 缶詰少女ノ終末世界 (Silky's Plus, 2019).
//!
//! Its program is built from nearly the same code as
//! 言の葉舞い散る夏の風鈴's, so it runs on
//! [`apeiria`](crate::games::apeiria); this module holds what is its own.
//!
//! See `docs/games/kanoseka.md`.

pub(crate) mod commands;
pub mod effects;
pub mod looks;
pub mod omake;
mod render;
mod session;
pub mod staff;
pub mod system;
pub mod tables;
pub mod title;
pub mod window;
mod window_session;

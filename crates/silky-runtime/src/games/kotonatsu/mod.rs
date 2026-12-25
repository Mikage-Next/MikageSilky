//! 言の葉舞い散る夏の風鈴 (Silky's Plus DOLCE, 2018).
//!
//! Its program is built from nearly the same code as 景の海のアペイリア's,
//! so it runs on [`apeiria`](crate::games::apeiria); this module holds what
//! is its own.
//!
//! See `docs/games/kotonatsu.md`.

pub(crate) mod commands;
pub mod effects;
pub mod leaves;
pub mod libretto;
pub mod omake;
pub mod sequence;
mod session;
pub mod staff;
pub mod tables;
pub mod title;
pub mod window;

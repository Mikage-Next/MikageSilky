//! バタフライシーカー: what its interface needs beyond the game data.
//!
//! Its engine is that of 景の海のアペイリア (engine-2017) and many of its
//! `Game` commands match Apeiria's; the investigation screens (search
//! view, search select, fill-in-the-blank, case allocation) are its own.
//!
//! See `docs/games/butterflyseeker.md`.

pub mod caseallocation;
pub(crate) mod commands;
pub mod fillblank;
pub mod fillblank_data;
pub mod notebook;
pub mod notebook_data;
pub mod search;

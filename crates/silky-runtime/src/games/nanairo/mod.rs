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

/// The `HEffect` volume a new install has, of 267; no screen of the game
/// sets it.
pub(crate) const HEFFECT_DEFAULT: i32 = 267;

/// The amplitude gain of the `HEffect` channels at volume `v` (0..=267):
/// unlike the music, effect and voice volumes this one is an attenuation
/// of `(v - 267) * 35` in 1/100 dB, not scaled by the master volume, so the
/// default is full volume.
pub(crate) fn heffect_gain(v: i32) -> f32 {
    let att = (v.min(267) - 267) * 35;
    10f32.powf(att as f32 / 2000.0)
}

/// Auto saves the game keeps: each new one goes to the top of a list of
/// twenty and the oldest falls off.
pub const AUTO_SLOTS: u32 = 20;
/// Sprite of the sheet the calendar and the ending overlay draw from.
pub const SHEET_STORE: i32 = 3;
/// Sprite of the backgrounds and pictures, under the standing characters.
pub const BACKGROUND_SPRITE: i32 = 2;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heffect_volume_is_full_by_default() {
        assert_eq!(heffect_gain(HEFFECT_DEFAULT), 1.0);
        // 100 below the top: -3500, -35 dB.
        assert!((heffect_gain(167) - 10f32.powf(-1.75)).abs() < 1e-6);
    }
}

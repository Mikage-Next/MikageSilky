//! The staff roll of 缶詰少女ノ終末世界 (`Game.990`), read from its
//! executable. A panel of its own that runs by the clock for 90 seconds over
//! what the script left on screen (black, or white for the last ending):
//! title cards fade in and out, then the strip of credits rises.
//!
//! The last ending has a strip and cards of its own.

use silky_vm::{Flow, Vm};

use crate::assets::Assets;
use crate::canvas::Canvas;
use crate::games::Call;
use crate::host::{FollowUp, Pause, Runtime, Transition};
use crate::Result;

/// How long the panel runs, in milliseconds.
pub const ROLL_MS: u64 = 90_000;
/// Bit 11 of global 55: a cancel may end the roll early.
const CAN_SKIP: i32 = 0x800;
/// The strip rises from the bottom edge between these times.
const STRIP: (u64, u64) = (11_966, 88_100);
const SCREEN_HEIGHT: i64 = 720;
const LAST_ENDING: i32 = 3;

/// A card: its picture, and when it fades in from and to and out from and to.
type Card = (&'static str, [u64; 4]);

/// The strip, how far it rises and the cards of an ending.
struct Credits {
    strip: &'static str,
    rise: i64,
    cards: &'static [Card],
}

const CREDITS: Credits = Credits {
    strip: "staff.akb",
    rise: 3020,
    cards: &[
        ("staff00.akb", [1_366, 2_366, 5_700, 6_333]),
        ("staff01.akb", [6_700, 7_700, 11_033, 11_933]),
    ],
};

const LAST_CREDITS: Credits = Credits {
    strip: "staff_t.akb",
    rise: 2800,
    cards: &[
        ("staff00_t.akb", [1_366, 2_033, 4_033, 4_666]),
        ("staff01_t.akb", [5_033, 5_700, 7_700, 8_333]),
        ("staff02_t.akb", [8_700, 9_366, 11_366, 12_366]),
    ],
};

/// The roll on screen: which ending's, and how far it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Roll {
    pub ending: i32,
    pub ms: u64,
}

impl Roll {
    fn credits(&self) -> &'static Credits {
        if self.ending == LAST_ENDING {
            &LAST_CREDITS
        } else {
            &CREDITS
        }
    }

    /// The card that shows and its opacity.
    fn card(&self) -> Option<(&'static str, u8)> {
        let t = self.ms as i64;
        self.credits().cards.iter().find_map(|&(name, window)| {
            let [a, b, c, d] = window.map(|v| v as i64);
            let alpha = match t {
                _ if t < a || t > d => return None,
                _ if t < b => (t - a) * 255 / (b - a),
                _ if t <= c => 255,
                // Toward zero, as the original converts it.
                _ => (c - t) * 255 / (d - c) + 255,
            };
            Some((name, alpha.clamp(0, 255) as u8))
        })
    }

    /// Top of the strip, once it is up.
    fn strip_y(&self) -> Option<i32> {
        let (from, to) = STRIP;
        (self.ms >= from).then(|| {
            let t = (self.ms.min(to) - from) as i64;
            (SCREEN_HEIGHT + t * -self.credits().rise / (to - from) as i64) as i32
        })
    }

    pub fn draw(&self, canvas: &mut Canvas, assets: &mut Assets) -> Result<()> {
        if let Some(y) = self.strip_y() {
            canvas.draw(&assets.image(self.credits().strip)?, 0, y, false);
        }
        if let Some((name, alpha)) = self.card().filter(|c| c.1 > 0) {
            // The original shows the soft edges of a card's letters at full
            // strength.
            let img = assets.solid_image(name)?;
            canvas.draw_part(&img, (0, 0, img.width, img.height), 0, 0, false, alpha);
        }
        Ok(())
    }
}

impl Runtime {
    /// `Game.990` with the ending's number (0 to 3): plays the ending's song
    /// and rolls. Answers 0 when the roll ran to its end, 1 when a cancel cut
    /// it short. The song goes on after it.
    pub(crate) fn kanoseka_staff(
        &mut self,
        vm: &mut Vm,
        c: &Call,
    ) -> Option<silky_vm::Result<Flow>> {
        let ending = c.sub.clamp(0, LAST_ENDING);
        self.roll_cut = false;
        self.roll_locked = vm.var_g(55).int() & CAN_SKIP == 0;
        self.scene.text = None;
        self.scene.speaker_name = None;
        self.scene.kano_ending = Some(Roll { ending, ms: 0 });
        let song = if ending == LAST_ENDING {
            "ED_short.wav"
        } else {
            "ED_short-Inst.wav"
        };
        // A missing track only leaves the roll silent.
        let _ = self.play_music(song);
        self.then = Some(FollowUp::EndRoll);
        self.wait_for(Pause::Transition(Transition {
            ms: ROLL_MS as u32,
            rule: None,
            spin: None,
            live: true,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ending: i32, ms: u64) -> Roll {
        Roll { ending, ms }
    }

    #[test]
    fn the_strip_rises() {
        assert_eq!(at(0, 11_965).strip_y(), None);
        assert_eq!(at(0, 11_966).strip_y(), Some(720));
        assert_eq!(at(0, 28_000).strip_y(), Some(84));
        assert_eq!(at(0, 89_000).strip_y(), Some(-2300));
        assert_eq!(at(3, 88_100).strip_y(), Some(-2080));
    }

    #[test]
    fn the_cards_come_and_go() {
        assert_eq!(at(0, 1_000).card(), None);
        assert_eq!(at(0, 1_866).card(), Some(("staff00.akb", 127)));
        assert_eq!(at(0, 6_016).card(), Some(("staff00.akb", 128)));
        assert_eq!(at(0, 6_500).card(), None);
        assert_eq!(at(0, 8_000).card(), Some(("staff01.akb", 255)));
        assert_eq!(at(3, 9_000).card(), Some(("staff02_t.akb", 114)));
        assert_eq!(at(0, 20_000).card(), None);
    }
}

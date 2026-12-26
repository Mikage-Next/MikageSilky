//! The staff roll of 言の葉舞い散る夏の風鈴 (`Game.990`), read from its
//! executable. A panel of its own that runs by the clock for 102 seconds
//! over black: the strip of credits (`staffA` or `staffB`, 1280 x 2860)
//! rises, and title cards fade in and out before and after it. Some cards
//! are left on the screen under the panel when they would go.

use silky_vm::{Flow, Vm};

use crate::assets::Assets;
use crate::canvas::Canvas;
use crate::games::Call;
use crate::host::{FollowUp, Pause, Runtime, Transition};
use crate::Result;

/// How long the panel runs, in milliseconds.
pub const ROLL_MS: u64 = 102_000;
/// Bit 11 of global 55: a cancel may end the roll early.
const CAN_SKIP: i32 = 0x800;
/// The strip rises `STRIP_RISE` pixels from the bottom edge between these
/// times.
const STRIP: (u64, u64) = (10_033, 85_666);
const STRIP_RISE: u64 = 3_560;
const SCREEN_HEIGHT: i64 = 720;
/// The last ending: its card comes after `staff03` and stays.
const LAST_ENDING: i32 = 3;
const CARDS: [&str; 4] = ["staff00.akb", "staff01_00.akb", "staff03.akb", "cg8201.akb"];
/// Fade in from and to, fade out from and to.
type Window = [u64; 4];
const WINDOWS: [Window; 3] = [
    [0, 2_000, 2_333, 2_666],
    [4_033, 6_033, 8_033, 10_000],
    [93_366, 96_666, 99_700, 101_666],
];
const LAST_WINDOWS: [Window; 4] = [
    [0, 2_000, 3_366, 5_333],
    [4_033, 6_033, 8_033, 10_000],
    [87_700, 91_000, 94_033, 96_000],
    [96_033, 98_000, 101_366, 101_666],
];

/// The roll on screen: which ending's, and how far it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Roll {
    pub ending: i32,
    pub ms: u64,
}

impl Roll {
    fn windows(&self) -> &'static [Window] {
        if self.ending == LAST_ENDING {
            &LAST_WINDOWS
        } else {
            &WINDOWS
        }
    }

    /// Whether a cancel still ends the roll: until the last card starts to
    /// come in.
    pub fn may_skip(&self, ms: u64) -> bool {
        self.windows().last().is_some_and(|w| ms < w[0])
    }

    /// The card over the strip and its opacity. The first card (and the
    /// last ending's picture) stays on the screen instead of fading out.
    fn card(&self) -> Option<(usize, u8)> {
        let t = self.ms;
        let windows = self.windows();
        let i = windows.iter().rposition(|w| t >= w[0])?;
        let [a, b, c, d] = windows[i];
        let alpha = if t <= b {
            (t - a) * 255 / (b - a)
        } else if t < c {
            255
        } else if i == 0 || i == 3 {
            0
        } else {
            // Down to nothing at the window's end and no further.
            (d.saturating_sub(t)) * 255 / (d - c)
        };
        Some((i, alpha.min(255) as u8))
    }

    /// The card left on the screen under the strip.
    fn under(&self) -> Option<usize> {
        let w = self.windows();
        // The second card clears the first as it starts to go.
        if self.ms >= w[0][2] && self.ms < w[1][2] {
            Some(0)
        } else {
            w.get(3).filter(|w| self.ms >= w[2]).map(|_| 3)
        }
    }

    /// Top of the strip, once it is up.
    fn strip_y(&self) -> Option<i32> {
        let (from, to) = STRIP;
        (self.ms >= from).then(|| {
            let t = self.ms.min(to) - from;
            (SCREEN_HEIGHT - (t * STRIP_RISE / (to - from)) as i64) as i32
        })
    }

    pub fn draw(&self, canvas: &mut Canvas, assets: &mut Assets) -> Result<()> {
        canvas.fill(0, 0, canvas.width, canvas.height, [0, 0, 0, 255]);
        if let Some(i) = self.under() {
            canvas.draw(&assets.image(CARDS[i])?, 0, 0, false);
        }
        if let Some(y) = self.strip_y() {
            let strip = if self.ending % 2 == 0 {
                "staffB.akb"
            } else {
                "staffA.akb"
            };
            canvas.draw(&assets.image(strip)?, 0, y, false);
        }
        if let Some((i, alpha)) = self.card().filter(|c| c.1 > 0) {
            let img = assets.image(CARDS[i])?;
            canvas.draw_part(&img, (0, 0, img.width, img.height), 0, 0, false, alpha);
        }
        Ok(())
    }
}

impl Runtime {
    /// `Game.990` with the ending's number (0 to 3): plays the ending's
    /// song and rolls. Answers 0 when the roll ran to its end, 1 when a
    /// cancel cut it short.
    pub(crate) fn kotonatsu_staff(
        &mut self,
        vm: &mut Vm,
        c: &Call,
    ) -> Option<silky_vm::Result<Flow>> {
        let ending = c.sub.clamp(0, LAST_ENDING);
        self.roll_cut = false;
        self.roll_locked = vm.var_g(55).int() & CAN_SKIP == 0;
        self.scene.text = None;
        self.scene.speaker_name = None;
        // What the roll leaves on the screen when it is over.
        self.scene.background = (ending == LAST_ENDING).then(|| CARDS[3].to_string());
        self.scene.overlays.clear();
        self.scene.characters.clear();
        self.scene.ending = Some(Roll { ending, ms: 0 });
        let song = if ending == LAST_ENDING {
            "ed_short.wav"
        } else {
            "ed_inst_short.wav"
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
        assert_eq!(at(0, 10_000).strip_y(), None);
        assert_eq!(at(0, 10_033).strip_y(), Some(720));
        assert_eq!(at(0, 85_666).strip_y(), Some(-2840));
        assert_eq!(at(0, 100_000).strip_y(), Some(-2840));
    }

    #[test]
    fn the_cards_come_and_go() {
        assert_eq!(at(0, 1_000).card(), Some((0, 127)));
        assert_eq!(at(0, 2_500).card(), Some((0, 0)));
        assert_eq!(at(0, 2_500).under(), Some(0));
        assert_eq!(at(0, 5_033).card(), Some((1, 127)));
        assert_eq!(at(0, 5_033).under(), Some(0));
        assert_eq!(at(0, 8_033).under(), None);
        assert_eq!(at(0, 101_700).card(), Some((2, 0)));
        assert_eq!(at(0, 101_700).under(), None);
        assert_eq!(at(3, 101_700).under(), Some(3));
        assert_eq!(at(3, 101_700).card(), Some((3, 0)));
    }

    #[test]
    fn a_cancel_works_until_the_last_card() {
        assert!(at(0, 0).may_skip(93_365));
        assert!(!at(0, 0).may_skip(93_366));
        assert!(at(3, 0).may_skip(96_032));
        assert!(!at(3, 0).may_skip(96_033));
    }
}

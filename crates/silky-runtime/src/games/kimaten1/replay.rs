//! The question asked when the player right clicks during a scene replay:
//! "return to the scene list?". A box over the message window with a yes
//! and a no button, and a tick box that stops the question being asked
//! (the next right click then leaves at once). It fades in over 12
//! frames, taking no input meanwhile, and goes at once when closed.
//!
//! The pictures are in `dialog_p.akb`; the three elements' areas are in
//! `dialog.area` (ids 0 yes, 1 no, 256 the tick box).

use std::cell::Cell;
use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::area::Area;

use super::chrome;
use super::map::{fade_alpha, faded, FADE_MS};
use super::screen::{Click, Look};
use crate::assets::Assets;
use crate::render::Canvas;
use crate::Result;

/// Ids of the elements, as in `dialog.area`.
pub const YES: i32 = 0;
pub const NO: i32 = 1;
pub const TICK: i32 = 0x100;
/// The number of this question among the game's dialogs: its
/// `/Config/Dialog/NN/Enable` setting says whether it is asked.
pub const DIALOG: u32 = 7;
/// What the question answers when it is closed with yes or no.
pub const ANSWER_YES: i32 = 0;
pub const ANSWER_NO: i32 = 1;
/// The interface's OK sound (yes, the tick box) and its cancel sound (no,
/// right click, Escape).
const CLICK: &str = "ses_001.wav";
const CANCEL: &str = "ses_002.wav";

/// Where the pieces sit on the screen and in the sheet.
const FRAME: (u32, u32, u32, u32) = (0, 0, 605, 276);
const FRAME_AT: (i32, i32) = (338, 115);
/// The question's line: a strip of the sheet, shown above the buttons. It
/// is the fourth line of the second column (440 wide, from x 605).
const TEXT_SRC: (u32, u32, u32, u32) = (605 + 440, 3 * 40, 440, 40);
const TEXT_AT: (i32, i32) = (421, 235);
const BUTTON_SRC: [(u32, u32); 2] = [(605, 200), (699, 200)];
const BUTTON_AT: [(i32, i32); 2] = [(494, 295), (694, 295)];
const BUTTON_SIZE: (u32, u32) = (94, 51);
const TICK_SRC: (u32, u32) = (858, 200);
const TICK_AT: (i32, i32) = (660, 351);
const TICK_SIZE: (u32, u32) = (20, 21);

#[derive(Debug, Clone)]
pub struct ReplayConfirm {
    areas: Vec<Area>,
    /// Whether the question is asked (the tick box shows ticked when not).
    asked: bool,
    sound: Option<&'static str>,
    /// The clock when the box was first seen.
    since: Cell<Option<u64>>,
}

impl ReplayConfirm {
    pub fn new(areas: Vec<Area>, asked: bool) -> Self {
        Self {
            areas,
            asked,
            sound: None,
            since: Cell::new(None),
        }
    }

    /// Whether the question is still asked next time.
    pub fn asked(&self) -> bool {
        self.asked
    }

    /// Milliseconds since the box was first seen.
    fn age(&self, ms: u64) -> u64 {
        let since = self.since.get().unwrap_or_else(|| {
            self.since.set(Some(ms));
            ms
        });
        ms.saturating_sub(since)
    }

    /// Whether the fade in is still under way; no input is taken then.
    pub fn animating(&self, ms: u64) -> bool {
        self.age(ms) < FADE_MS
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<i32> {
        self.areas
            .iter()
            .find(|a| matches!(a.id, YES | NO | TICK) && a.contains(x, y))
            .map(|a| a.id)
    }

    pub fn click(&mut self, id: i32) -> Click {
        match id {
            YES => {
                self.sound = Some(CLICK);
                Click::Result(ANSWER_YES)
            }
            NO => {
                self.sound = Some(CANCEL);
                Click::Result(ANSWER_NO)
            }
            TICK => {
                self.sound = Some(CLICK);
                self.asked = !self.asked;
                Click::None
            }
            _ => Click::None,
        }
    }

    /// A right click, Escape or Delete: the box goes away with the cancel
    /// sound.
    pub fn cancel(&mut self) -> Click {
        self.sound = Some(CANCEL);
        Click::Close
    }

    pub fn take_sound(&mut self) -> Option<String> {
        self.sound.take().map(str::to_string)
    }

    /// Draws the dim layer and the box over what is up.
    pub fn draw(&self, canvas: &mut Canvas, assets: &mut Assets, look: &Look) -> Result<()> {
        let sheet = assets.image("dialog_p.akb")?;
        let alpha = fade_alpha(self.age(look.ms), false);
        faded(canvas, alpha, |c| {
            self.draw_on(c, &sheet, look);
            Ok(())
        })
    }

    fn draw_on(&self, canvas: &mut Canvas, sheet: &Arc<Image>, look: &Look) {
        let (w, h) = (canvas.width, canvas.height);
        canvas.fill(0, 0, w, h, [0, 0, 0, 127]);
        canvas.draw_part(sheet, FRAME, FRAME_AT.0, FRAME_AT.1, false, 255);
        canvas.draw_part(sheet, TEXT_SRC, TEXT_AT.0, TEXT_AT.1, false, 255);
        for (i, id) in [YES, NO].into_iter().enumerate() {
            let (sx, sy) = BUTTON_SRC[i];
            let row = chrome::state(look, id);
            let part = (sx, sy + 51 * row, BUTTON_SIZE.0, BUTTON_SIZE.1);
            canvas.draw_part(sheet, part, BUTTON_AT[i].0, BUTTON_AT[i].1, false, 255);
        }
        // A box that stops the question shows its fourth row.
        let row = if self.asked {
            chrome::state(look, TICK)
        } else {
            3
        };
        let part = (TICK_SRC.0, TICK_SRC.1 + 21 * row, TICK_SIZE.0, TICK_SIZE.1);
        canvas.draw_part(sheet, part, TICK_AT.0, TICK_AT.1, false, 255);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn areas() -> Vec<Area> {
        let a = |id, left, top, right, bottom| Area {
            id,
            left,
            top,
            right,
            bottom,
        };
        vec![
            a(YES, 494, 295, 588, 346),
            a(NO, 694, 295, 788, 346),
            a(TICK, 660, 351, 816, 371),
        ]
    }

    #[test]
    fn yes_and_no_answer_with_their_sounds() {
        let mut d = ReplayConfirm::new(areas(), true);
        assert_eq!(d.hit(500, 300), Some(YES));
        assert_eq!(d.hit(700, 300), Some(NO));
        assert_eq!(d.hit(10, 10), None);
        assert_eq!(d.click(YES), Click::Result(ANSWER_YES));
        assert_eq!(d.take_sound().as_deref(), Some("ses_001.wav"));
        assert_eq!(d.click(NO), Click::Result(ANSWER_NO));
        assert_eq!(d.take_sound().as_deref(), Some("ses_002.wav"));
        assert_eq!(d.take_sound(), None);
    }

    #[test]
    fn the_tick_box_turns_the_question_off_and_on() {
        let mut d = ReplayConfirm::new(areas(), true);
        assert_eq!(d.hit(700, 360), Some(TICK));
        assert_eq!(d.click(TICK), Click::None);
        assert!(!d.asked());
        d.click(TICK);
        assert!(d.asked());
    }

    #[test]
    fn a_right_click_closes_with_the_cancel_sound() {
        let mut d = ReplayConfirm::new(areas(), true);
        assert_eq!(d.cancel(), Click::Close);
        assert_eq!(d.take_sound().as_deref(), Some("ses_002.wav"));
    }

    #[test]
    fn it_fades_in_over_twelve_frames() {
        let d = ReplayConfirm::new(areas(), true);
        assert!(d.animating(1000));
        assert!(d.animating(1000 + FADE_MS - 1));
        assert!(!d.animating(1000 + FADE_MS));
    }
}

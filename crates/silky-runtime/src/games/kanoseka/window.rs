//! The message window of 缶詰少女ノ終末世界, read from its executable and
//! compared with pictures of the original: a band 225 pixels high across
//! the bottom of the screen, the speaker's name as plain text, a portrait,
//! a row of twelve buttons along the bottom edge that folds away into the
//! last of them, a button that hides the window, and the wait mark.
//!
//! The band is the window colour under the alpha of the sheet's first 225
//! rows, with the faint speckle of the next 225 rows over it.

use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::area::{self, Area};

use crate::assets::Assets;
use crate::canvas::Canvas;
use crate::games::apeiria::keys::Arrow;
use crate::ui::{bar, Button, State, Ui};
use crate::Result;

const SHEET: &str = "message_p.akb";

/// Top of the window on screen (`/Config/MesWnd/Pos`), and how far up it
/// can be dragged.
pub const TOP: i32 = 464;
const HIGHEST_TOP: i32 = 10;
pub const HEIGHT: i32 = 225;
/// The band's alpha and its speckle on `message_p.akb`.
const MASK: (u32, u32) = (0, 0);
const TEXTURE: (u32, u32) = (0, 225);
const BAND_SIZE: (u32, u32) = (1280, 225);

/// The speaker's name starts at the text's left edge, its baseline this
/// far above the first line's.
pub const NAME_LIFT: f32 = 38.0;

/// Time the script waits after 。、・ and a full-width space when the
/// punctuation pause is on.
pub const PAUSE_MS: u64 = 300;

/// Time per character at the speed setting (0 to 1).
pub fn char_ms(speed: f32) -> u64 {
    // The setting is a whole number of per cent.
    let percent = (speed.clamp(0.0, 1.0) * 100.0).round() as u64;
    (100 - percent) * 150 / 100
}

/// Whether the punctuation pause follows this character.
pub fn pauses_after(c: char) -> bool {
    matches!(c, '。' | '、' | '・' | '\u{3000}')
}

/// The first letter of a picture's name, which says who it shows.
fn who(body: &str) -> u8 {
    body.bytes().next().unwrap_or(0).to_ascii_lowercase()
}

/// Top edge of a standing character's canvas at size `s`: `(1 - s) * a -
/// s * b`, whole pixels, with (a, b) by character; -120 for the others.
pub fn top(body: &str, s: f32) -> f32 {
    let (a, b) = match who(body) {
        b'a' => (100.0, 180.0),
        b'b' => (180.0, 180.0),
        b'c' => (230.0, 250.0),
        b'd' | b'e' => (100.0, 250.0),
        _ => return -120.0,
    };
    ((1.0 - s) * a - s * b).trunc()
}

/// The window portrait: place and size of the part cut from the body.
pub const PORTRAIT: (f32, f32, f32) = (-80.0, 380.0, 0.4);

/// The part of the body the portrait shows.
pub fn portrait_window(body: &str) -> (u32, u32, u32, u32) {
    let (l, t) = match who(body) {
        b'a' => (512, 142),
        b'b' => (512, 172),
        b'c' => (512, 212),
        b'd' => (512, 112),
        b'e' => (512, 82),
        _ => (0, 0),
    };
    (l, t, 1024, 1024)
}

/// The band for a window colour and opacity setting: the colour with the
/// sheet's alpha scaled by the opacity, and the speckle over it.
pub fn band(sheet: &Image, rgb: [u8; 3], opacity: f32) -> Image {
    // The setting is the transparency in per cent of 255.
    let clear = ((1.0 - opacity.clamp(0.0, 1.0)) * 255.0 + 0.001) as u32;
    let mask = 255 - clear.min(255);
    let (w, h) = BAND_SIZE;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let pixel = |x: u32, y: u32| -> [u8; 4] {
        if x >= sheet.width || y >= sheet.height {
            return [0; 4];
        }
        let i = ((y * sheet.width + x) * 4) as usize;
        [
            sheet.rgba[i],
            sheet.rgba[i + 1],
            sheet.rgba[i + 2],
            sheet.rgba[i + 3],
        ]
    };
    for y in 0..h {
        for x in 0..w {
            let a = pixel(MASK.0 + x, MASK.1 + y)[3] as u32 * mask / 255;
            let over = pixel(TEXTURE.0 + x, TEXTURE.1 + y);
            let s = over[3] as u32;
            let den = s * 255 + a * (255 - s);
            let d = ((y * w + x) * 4) as usize;
            for k in 0..3 {
                let num = over[k] as u32 * s * 255 + rgb[k] as u32 * a * (255 - s);
                rgba[d + k] = match den {
                    0 => rgb[k],
                    _ => (num / den) as u8,
                };
            }
            rgba[d + 3] = (den / 255) as u8;
        }
    }
    Image {
        width: w,
        height: h,
        rgba,
    }
}

/// Area ids of `mes_o.area` / `mes_c.area`.
const FOLD_ID: i32 = 11;
const CLOSE_ID: i32 = 12;
const WINDOW_ID: i32 = 256;

/// The button of an area id.
fn button(id: i32) -> Option<i32> {
    Some(match id {
        0 => bar::SAVE,
        1 => bar::LOAD,
        2 => bar::QUICK_SAVE,
        3 => bar::QUICK_LOAD,
        4 => bar::LOOP_VOICE,
        5 => bar::NEXT_CHOICE,
        6 => bar::BACKLOG,
        7 => bar::AUTO,
        8 => bar::SKIP,
        9 => bar::SKIP_ALL,
        10 => bar::CONFIG,
        FOLD_ID => bar::RING,
        CLOSE_ID => bar::HIDE,
        _ => return None,
    })
}

/// A button's cell on the sheet: 50 x 60 from (690, 450), a column per
/// button and a row per state; the close button 44 x 44 from (780, 690).
fn cell(id: i32, state: u32) -> (u32, u32, u32, u32) {
    if id == CLOSE_ID {
        (780, 690 + 44 * state, 44, 44)
    } else {
        (690 + 50 * id as u32, 450 + 60 * state, 50, 60)
    }
}

/// The row of buttons folds and unfolds, and comes and goes with the
/// window, over 12 steps of 16 ms; the row is 60 pixels high.
const FOLD_STEPS: u64 = 12;
const STEP_MS: u64 = 16;
const ROW_DROP: i32 = 60;

/// How far down the row is `ms` after it began to fold (`closing`) or to
/// unfold.
fn fold_drop(closing: bool, ms: u64) -> i32 {
    let steps = (ms / STEP_MS).min(FOLD_STEPS) as i32;
    let moved = ROW_DROP * steps / FOLD_STEPS as i32;
    if closing {
        moved
    } else {
        ROW_DROP - moved
    }
}

/// What the window keeps between frames.
#[derive(Debug, Clone, Default)]
pub struct Window {
    /// This game's window is up to be drawn.
    pub on: bool,
    /// How far the window was dragged above its place (0 or less).
    pub shift: i32,
    /// The row is folded away, or on its way there.
    pub folded: bool,
    /// The clock when the row last began to fold or unfold.
    pub moved_at: Option<u64>,
    /// A press on the window that may drag it: the pointer's row, the
    /// shift then, and whether it moved.
    pub drag: Option<(i32, i32, bool)>,
    /// The button just pressed: its tooltip stays away until the pointer
    /// leaves it.
    pub quiet: Option<i32>,
}

impl Window {
    /// Folds or unfolds the row as `folded` says.
    pub fn fold(&mut self, folded: bool, clock: u64) {
        if folded != self.folded {
            self.folded = folded;
            self.moved_at = Some(clock);
        }
    }

    /// Whether the row is still on its way.
    pub fn folding(&self, clock: u64) -> bool {
        self.moved_at
            .is_some_and(|at| clock.saturating_sub(at) <= FOLD_STEPS * STEP_MS)
    }

    /// How far down the buttons that fold are.
    fn drop(&self, clock: u64) -> i32 {
        match self.moved_at {
            Some(at) => fold_drop(self.folded, clock.saturating_sub(at)),
            None if self.folded => ROW_DROP,
            None => 0,
        }
    }

    /// The window's shift for a pointer dragged to row `y`.
    pub fn dragged(press_y: i32, press_shift: i32, y: i32) -> i32 {
        (press_shift + y - press_y).clamp(HIGHEST_TOP - TOP, 0)
    }
}

/// Whether a running skip greys a button: everything but the button of
/// the skip that runs.
pub fn skip_greys(ui: &Ui, id: i32) -> bool {
    let running = ui.window.on && ui.skip && !ui.jumping;
    let own = if ui.skip_all {
        bar::SKIP_ALL
    } else {
        bar::SKIP
    };
    running && id != own && id != bar::HIDE
}

/// The buttons of the window: the click areas with the row open and
/// folded.
pub struct Buttons {
    open: Vec<Area>,
    folded: Vec<Area>,
}

impl Buttons {
    pub fn load(assets: &Assets) -> Result<Self> {
        Ok(Self {
            open: area::parse(&assets.data("mes_o.area")?)?,
            folded: area::parse(&assets.data("mes_c.area")?)?,
        })
    }

    fn areas(&self, ui: &Ui) -> &[Area] {
        if ui.window.folded {
            &self.folded
        } else {
            &self.open
        }
    }

    /// An area where it is on screen: the close button's and the window's
    /// are given from the window's top.
    fn placed(&self, ui: &Ui, a: &Area) -> Area {
        let mut a = *a;
        if matches!(a.id, CLOSE_ID | WINDOW_ID) {
            a.top += TOP + ui.window.shift;
            a.bottom += TOP + ui.window.shift;
        }
        a
    }

    fn shown<'a>(&'a self, ui: &'a Ui) -> impl Iterator<Item = (i32, Area)> + 'a {
        self.areas(ui)
            .iter()
            .filter(|a| button(a.id).is_some())
            .map(move |a| (a.id, self.placed(ui, a)))
    }

    pub fn hit(&self, ui: &Ui, x: i32, y: i32) -> Option<Button> {
        self.shown(ui)
            .find(|(_, a)| a.contains(x, y))
            .and_then(|(id, _)| button(id))
            .map(Button::Bar)
    }

    /// Whether a point is on the window itself, away from its buttons.
    pub fn on_window(&self, ui: &Ui, x: i32, y: i32) -> bool {
        self.hit(ui, x, y).is_none()
            && self
                .areas(ui)
                .iter()
                .any(|a| a.id == WINDOW_ID && self.placed(ui, a).contains(x, y))
    }

    fn state(ui: &Ui, id: i32) -> u32 {
        let Some(bar) = button(id) else { return 0 };
        let b = Button::Bar(bar);
        let active = match bar {
            bar::AUTO => ui.auto,
            bar::SKIP => ui.skip && !ui.skip_all && !ui.jumping,
            bar::SKIP_ALL => ui.skip && ui.skip_all,
            bar::LOOP_VOICE => ui.loop_voice,
            _ => false,
        };
        match ui.state(b, ui.enabled(b), active) {
            State::Normal => 0,
            State::Hover => 1,
            State::Pressed => 2,
            State::Disabled => 3,
        }
    }

    /// The row of buttons, `turned` pixels down while the window comes or
    /// goes.
    fn draw_row(&self, canvas: &mut Canvas, sheet: &Arc<Image>, ui: &Ui, turned: i32) {
        let drop = ui.window.drop(ui.clock);
        for a in &self.open {
            if !(0..=FOLD_ID).contains(&a.id) {
                continue;
            }
            let down = if a.id == FOLD_ID {
                turned
            } else {
                drop.max(turned)
            };
            if down < ROW_DROP {
                let part = cell(a.id, Self::state(ui, a.id));
                canvas.draw_part(sheet, part, a.left, a.top + down, false, 255);
            }
        }
    }

    /// The row while the window fades: it slides down and back up on its
    /// own (`open` 1 in place, 0 gone).
    pub fn draw_turning(
        &self,
        canvas: &mut Canvas,
        assets: &mut Assets,
        ui: &Ui,
        open: f32,
    ) -> Result<()> {
        let sheet = assets.image(SHEET)?;
        let down = ((1.0 - open.clamp(0.0, 1.0)) * ROW_DROP as f32) as i32;
        self.draw_row(canvas, &sheet, ui, down);
        Ok(())
    }

    /// The buttons and the wait mark.
    pub fn draw(&self, canvas: &mut Canvas, assets: &mut Assets, ui: &Ui) -> Result<()> {
        let sheet = assets.image(SHEET)?;
        // A turning row is drawn over the fading window, on its own.
        if ui.ring_turn.is_none() {
            self.draw_row(canvas, &sheet, ui, 0);
        }
        if let Some((id, a)) = self.shown(ui).find(|&(id, _)| id == CLOSE_ID) {
            let part = cell(id, Self::state(ui, id));
            canvas.draw_part(&sheet, part, a.left, a.top, false, 255);
        }
        if ui.waiting {
            let (x, frames) = if ui.voice {
                (WAIT_VOICE_X, WAIT_VOICE_FRAMES)
            } else {
                (WAIT_X, WAIT_FRAMES)
            };
            let frame = (ui.clock / WAIT_FRAME_MS) as u32 % frames;
            let (w, h) = WAIT_CELL;
            let (dx, dy) = WAIT_AT;
            let part = (x, h * frame, w, h);
            canvas.draw_part(&sheet, part, dx, TOP + ui.window.shift + dy, false, 255);
        }
        Ok(())
    }

    /// The button under the pointer and its area, for its tooltip.
    pub fn hovered(&self, ui: &Ui) -> Option<(i32, Area)> {
        self.shown(ui)
            .find_map(|(id, a)| {
                let b = button(id)?;
                (ui.hover == Some(Button::Bar(b))).then_some((b, a))
            })
            // The fold button shows none.
            .filter(|&(b, _)| b != bar::RING && ui.window.quiet != Some(b))
            .filter(|_| ui.ring_turn.is_none())
    }

    /// Where an arrow key puts the pointer, from where it is.
    pub fn arrow(&self, ui: &Ui, key: Arrow) -> (i32, i32) {
        let (x, y) = ui.pointer;
        let at = self
            .shown(ui)
            .find(|(_, a)| a.contains(x, y))
            .map(|(id, _)| id)
            .or_else(|| self.on_window(ui, x, y).then_some(WINDOW_ID));
        match next_id(at, key, ui.window.folded) {
            WINDOW_ID => (WINDOW_POINT.0, TOP + ui.window.shift + WINDOW_POINT.1),
            id => self
                .shown(ui)
                .find(|&(i, _)| i == id)
                .map_or((x, y), |(_, a)| {
                    ((a.left + a.right) / 2, (a.top + a.bottom) / 2)
                }),
        }
    }
}

/// Where the keys put the pointer on the window, from its top.
const WINDOW_POINT: (i32, i32) = (1104, 190);

/// The place an arrow key goes from `at` (nothing, a button or the
/// window).
fn next_id(at: Option<i32>, key: Arrow, folded: bool) -> i32 {
    match (key, at) {
        (Arrow::Up, None) => FOLD_ID,
        (Arrow::Up, Some(WINDOW_ID)) => CLOSE_ID,
        (Arrow::Up, _) => WINDOW_ID,
        (Arrow::Down, Some(CLOSE_ID)) => WINDOW_ID,
        (Arrow::Down, _) => FOLD_ID,
        (Arrow::Left, Some(CLOSE_ID)) => WINDOW_ID,
        (Arrow::Left, Some(FOLD_ID)) if !folded => 10,
        (Arrow::Left, Some(n @ 1..=10)) if !folded => n - 1,
        (Arrow::Left, _) => FOLD_ID,
        (Arrow::Right, None) => FOLD_ID,
        (Arrow::Right, Some(FOLD_ID | CLOSE_ID)) => WINDOW_ID,
        (Arrow::Right, Some(WINDOW_ID)) => CLOSE_ID,
        (Arrow::Right, Some(n)) if !folded => n + 1,
        (Arrow::Right, _) => FOLD_ID,
    }
}

/// The wait mark: 70 x 69 frames down the sheet, the hourglass or the
/// speaker while a voice plays, from the window's left and top.
const WAIT_X: u32 = 1350;
const WAIT_VOICE_X: u32 = 1280;
const WAIT_CELL: (u32, u32) = (70, 69);
const WAIT_FRAMES: u32 = 8;
const WAIT_VOICE_FRAMES: u32 = 4;
const WAIT_AT: (i32, i32) = (1137, 124);
/// A new frame every tenth tick.
const WAIT_FRAME_MS: u64 = 200;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_stand_by_the_first_letter_of_their_name() {
        assert_eq!(top("a01.akb", 0.5), -40.0);
        assert_eq!(top("C02A.akb", 1.0), -250.0);
        assert_eq!(top("x01.akb", 0.5), -120.0);
        assert_eq!(portrait_window("e01.akb"), (512, 82, 1024, 1024));
    }

    #[test]
    fn the_speed_setting_gives_the_time_per_character() {
        assert_eq!(char_ms(0.5), 75);
        assert_eq!(char_ms(0.33), 100);
        assert_eq!(char_ms(1.0), 0);
    }

    #[test]
    fn the_row_folds_in_twelve_steps() {
        assert_eq!(fold_drop(true, 0), 0);
        assert_eq!(fold_drop(true, 16), 5);
        assert_eq!(fold_drop(true, 500), 60);
        assert_eq!(fold_drop(false, 0), 60);
        assert_eq!(fold_drop(false, 192), 0);
    }

    #[test]
    fn the_window_is_dragged_between_its_place_and_the_top() {
        assert_eq!(Window::dragged(600, 0, 500), -100);
        assert_eq!(Window::dragged(600, 0, 700), 0);
        assert_eq!(Window::dragged(600, 0, -900), 10 - 464);
    }

    #[test]
    fn arrows_walk_the_row() {
        assert_eq!(next_id(None, Arrow::Up, false), FOLD_ID);
        assert_eq!(next_id(Some(FOLD_ID), Arrow::Left, false), 10);
        assert_eq!(next_id(Some(3), Arrow::Right, false), 4);
        assert_eq!(next_id(Some(FOLD_ID), Arrow::Left, true), FOLD_ID);
        assert_eq!(next_id(Some(WINDOW_ID), Arrow::Up, false), CLOSE_ID);
    }

    #[test]
    fn the_band_takes_its_alpha_from_the_sheet() {
        let mut rgba = [0, 0, 0, 246].repeat(1280 * 225);
        rgba.resize(1280 * 450 * 4, 0);
        let sheet = Image {
            width: 1280,
            height: 450,
            rgba,
        };
        // Half transparent: 246 * 128 / 255.
        assert_eq!(band(&sheet, [0; 3], 0.5).rgba[3], 123);
    }
}

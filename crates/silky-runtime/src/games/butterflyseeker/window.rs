//! The message window of バタフライシーカー, from the executable.
//!
//! The window is one 1280 x 253 picture built from `message_p.akb` and set
//! at the top given by `/Config/MesWnd/Pos` (467 when not set). The alpha
//! mask in rows 253 to 505 gives the window its opacity and is filled with
//! the window colour; the texture in rows 0 to 252 is blended over that
//! colour by its own alpha. The window's alpha comes from the mask alone.
//! The name a script gives with `Game.11` is kept
//! with the line (and the backlog) and drawn as a row of its own above the
//! speech, in the style of the speech; the portrait shows who speaks too.
//! The twelve buttons of the bar are 55 x 48 cells of the same
//! sheet laid over the click areas of `mes_o.area` (screen pixels; the
//! hide cross at the top right is relative to the window).

use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::area::{self, Area};

use crate::assets::Assets;
use crate::render::Canvas;
use crate::text::TextRenderer;
use crate::ui::{bar, bar_active, bar_button, bar_help, draw_bar_balloon, Button, Ui};
use crate::Result;

/// Sheet of the window and its buttons.
pub const SHEET: &str = "message_p.akb";
/// Top of the window on screen.
pub const TOP: i32 = 467;
/// The alpha mask that takes the window colour, and the texture over it.
pub const BAND: (u32, u32, u32, u32) = (0, 253, 1280, 253);
pub const TEXTURE: (u32, u32, u32, u32) = (0, 0, 1280, 253);

/// Alpha the mask is drawn with at window opacity `opacity` (0..1): the
/// executable subtracts the transparency setting, scaled to 255 and cut
/// to a whole number, from 255.
pub fn mask_alpha(opacity: f32) -> u8 {
    255 - ((1.0 - opacity.clamp(0.0, 1.0)) * 255.0) as u8
}

/// One pixel of the window: `tex` is the texture's pixel, `mask_a` the
/// alpha of the mask's pixel below it. The colour is the fill, with the
/// texture's colour mixed in by the texture's alpha; the alpha is the
/// mask's, scaled by `mask_alpha`. The result is straight alpha.
pub fn window_pixel(fill: [u8; 3], tex: [u8; 4], mask_a: u8, mask_alpha: u8) -> [u8; 4] {
    let a = tex[3] as u32;
    let mut out = [0u8; 4];
    for k in 0..3 {
        let f = fill[k] as u32 * (255 - a) / 255;
        let t = tex[k] as u32 * a / 255;
        out[k] = (f + t) as u8;
    }
    out[3] = (mask_alpha as u32 * mask_a as u32 / 255).min(255) as u8;
    out
}

/// The whole window as one 1280 x 253 picture, from the sheet `parts`
/// (`message_p.akb`), filled with `fill` and at `mask_alpha`.
pub fn window_image(parts: &Image, fill: [u8; 3], mask_alpha: u8) -> Image {
    let w = BAND.2.min(parts.width);
    let h = BAND.3.min(parts.height.saturating_sub(BAND.1));
    let at = |x: u32, y: u32| {
        let i = ((y * parts.width + x) * 4) as usize;
        [
            parts.rgba[i],
            parts.rgba[i + 1],
            parts.rgba[i + 2],
            parts.rgba[i + 3],
        ]
    };
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let tex = at(x, TEXTURE.1 + y);
            let mask = at(x, BAND.1 + y);
            rgba.extend_from_slice(&window_pixel(fill, tex, mask[3], mask_alpha));
        }
    }
    Image {
        width: w,
        height: h,
        rgba,
    }
}

/// The text box on the window layer is (264, 37) to (1020, 197): lines 40
/// apart, so four of them; a character takes a 28 pixel cell (14 for a
/// half-width one) and the glyph sits 12 pixels below the line top, drawn
/// bold white inside a one pixel black edge, so that the first line's
/// pen is at (265, 539).
pub const TEXT_LEFT: f32 = 265.0;
pub const TEXT_BASELINE: f32 = 539.0;
pub const TEXT_CELL: f32 = 28.0;
pub const TEXT_LINE: f32 = 40.0;
pub const TEXT_COLUMNS: u32 = 27;
pub const TEXT_WIDTH: f32 = TEXT_COLUMNS as f32 * TEXT_CELL;
/// Closing marks that may hang past the right edge of a line, two at the
/// most: when the pen has reached the edge, one of these is still set on
/// the line, anything else starts the next line.
pub const HANGING: &str = "）〕］｝〉》」』】。、・？！”’";
pub const HANGING_MAX: usize = 2;

/// The speaker's name is a row of its own: a box (262, 6) to (1018, 166)
/// on the window, the speech box moved up 31 and left 2, with one line of
/// 28 pixels and no gap above it (the speech lines are 40 apart with the
/// 12 pixels of gap above the glyphs), so the pen is at (263, 29 below the
/// window top). The text is the name as the script gives it, in the
/// speech's font, size and colours, and stays until the next line.
pub const NAME_LEFT: f32 = 263.0;
pub const NAME_BASELINE: f32 = TOP as f32 + 29.0;

/// The name row to draw for the speaker the script named: the text and
/// its pen position (left, baseline), or nothing when there is no name.
pub fn name_row(name: Option<&str>) -> Option<(&str, f32, f32)> {
    name.filter(|n| !n.is_empty())
        .map(|n| (n, NAME_LEFT, NAME_BASELINE))
}

/// Window portrait: a 1024 pixel square piece of the body picture
/// (2048 square), left at 512 and top by the picture's first letter, on a
/// layer with its top left at (-144, 360) shown at half size.
pub const PORTRAIT_AT: (f32, f32) = (-144.0, 360.0);
pub const PORTRAIT_SCALE: f32 = 0.5;

/// The piece of a body picture the window portrait shows.
pub fn portrait_window(body: &str) -> (u32, u32, u32, u32) {
    let top = match body.bytes().next().map(|b| b.to_ascii_lowercase()) {
        Some(b'a' | b'b' | b'd' | b'e' | b'g' | b'h' | b'i') => (512, 184),
        Some(b'c') => (512, 274),
        Some(b'f') => (512, 100),
        _ => (0, 0),
    };
    (top.0, top.1, 1024, 1024)
}

/// The click-wait mark: a 70 x 69 layer at (1069, 160 below the window
/// top), four frames down the sheet from (1300, 207), or from (1370, 207)
/// while the auto mode runs; a frame lasts ten steps.
pub const WAIT_AT: (i32, i32) = (1069, TOP + 160);
const WAIT_SIZE: (u32, u32) = (70, 69);
const WAIT_FRAMES: u64 = 4;
const WAIT_FRAME_MS: u64 = 167;
const WAIT_ORIGIN: [(u32, u32); 2] = [(1300, 207), (1370, 207)];

/// Button cells: 55 x 48, four state rows from y = 551 (normal, hover,
/// pressed, disabled). Buttons 0 to 10 sit in a row from x = 720; the
/// notebook button (11) and the window move handle (12) are the last two
/// columns, in that order. The hide cross (13) is a 31 x 32 cell from
/// (1435, 551), rows 32 apart.
const CELL: (u32, u32) = (55, 48);
const ROW: u32 = 48;
const SHEET_TOP: u32 = 551;
const CROSS: (u32, u32) = (1435, SHEET_TOP);
const CROSS_SIZE: (u32, u32) = (31, 32);

/// The sheet column (left edge) of the button with area id `id`.
fn column(id: i32) -> u32 {
    match id {
        0..=10 => 720 + 55 * id as u32,
        11 => 1380,
        _ => 1325,
    }
}

/// Length of the notebook icon's blink (5 steps of 400 ms) in milliseconds.
pub const BLINK_MS: u64 = 2000;
const BLINK_STEP_MS: u64 = 400;

/// The look of the notebook icon `elapsed` milliseconds into the blink of
/// `Game.10.15`: pressed (2) for the first step, then normal (0) and
/// pressed again, five steps in all; `None` after that.
pub fn blink_state(elapsed: u64) -> Option<u32> {
    (elapsed < BLINK_MS).then(|| {
        if elapsed / BLINK_STEP_MS % 2 == 0 {
            2
        } else {
            0
        }
    })
}

/// The buttons of the bar over their click areas.
pub struct Bar {
    /// (bar id, click area on screen).
    buttons: Vec<(i32, Area)>,
}

/// The button with area id `id`: some do other things than elsewhere.
fn button(id: i32) -> i32 {
    match id {
        11 => bar::NOTEBOOK,
        id => bar_button(id),
    }
}

impl Bar {
    pub fn load(assets: &Assets) -> Result<Self> {
        let mut buttons = Vec::new();
        for mut a in area::parse(&assets.data("mes_o.area")?)? {
            match a.id {
                0..=12 => {}
                13 => {
                    a.top += TOP;
                    a.bottom += TOP;
                }
                _ => continue,
            }
            buttons.push((a.id, a));
        }
        Ok(Self { buttons })
    }

    pub fn hit(&self, _ui: &Ui, x: i32, y: i32) -> Option<Button> {
        // The handle that drags the window is not done.
        self.buttons
            .iter()
            .find(|(id, a)| *id != 12 && a.contains(x, y))
            .map(|&(id, _)| Button::Bar(button(id)))
    }

    /// `help` draws the tooltips, where they are on.
    pub fn draw(
        &self,
        canvas: &mut Canvas,
        assets: &mut Assets,
        ui: &Ui,
        help: Option<&TextRenderer>,
    ) -> Result<()> {
        let sheet = assets.image(SHEET)?;
        for &(id, a) in &self.buttons {
            let b = Button::Bar(button(id));
            let active = bar_active(ui, button(id));
            let mut state = ui.state(b, ui.enabled(b), active) as u32;
            if let (11, Some(t)) = (id, ui.bs_blink) {
                if let Some(blink) = blink_state(ui.clock.saturating_sub(t)) {
                    state = blink;
                }
            }
            let part = if id == 13 {
                let (w, h) = CROSS_SIZE;
                (CROSS.0, CROSS.1 + h * state, w, h)
            } else {
                (column(id), SHEET_TOP + ROW * state, CELL.0, CELL.1)
            };
            canvas.draw_part(&sheet, part, a.left, a.top, false, 255);
        }
        if ui.waiting {
            draw_wait(canvas, &sheet, ui);
        }
        let hover = self
            .buttons
            .iter()
            .find(|(id, _)| *id != 12 && ui.hover == Some(Button::Bar(button(*id))));
        if let (Some(tr), Some(&(id, area))) = (help, hover) {
            if let Some(line) = bar_help(button(id)) {
                draw_bar_balloon(canvas, &sheet, line, area, id == 13, tr);
            }
        }
        Ok(())
    }
}

fn draw_wait(canvas: &mut Canvas, sheet: &Arc<Image>, ui: &Ui) {
    let frame = (ui.clock / WAIT_FRAME_MS % WAIT_FRAMES) as u32;
    let (x, y) = WAIT_ORIGIN[usize::from(ui.auto)];
    let (w, h) = WAIT_SIZE;
    canvas.draw_part(
        sheet,
        (x, y + h * frame, w, h),
        WAIT_AT.0,
        WAIT_AT.1,
        false,
        255,
    );
}

/// Breaks a paragraph into lines the way the executable does: a character
/// is set while the pen is short of the right edge of the box; a closing
/// mark may still hang past it, two at the most, and any other character
/// starts the next line. `width` is that of the box, `advance` the width of
/// one character.
pub fn wrap(para: &str, width: f32, advance: impl Fn(char) -> f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    let (mut pen, mut hung) = (0.0, 0);
    for c in para.chars() {
        if pen >= width - 0.01 {
            if hung < HANGING_MAX && HANGING.contains(c) {
                hung += 1;
            } else {
                lines.push(std::mem::take(&mut line));
                pen = 0.0;
                hung = 0;
            }
        }
        line.push(c);
        pen += advance(c);
    }
    lines.push(line);
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(c: char) -> f32 {
        if c.is_ascii() {
            TEXT_CELL / 2.0
        } else {
            TEXT_CELL
        }
    }

    #[test]
    fn a_line_holds_27_cells_and_two_hanging_marks() {
        let text: String = "あ".repeat(27) + "。」" + "い";
        let lines = wrap(&text, TEXT_WIDTH, cell);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].chars().count(), 29);
        assert_eq!(lines[1], "い");
        // A third mark, or any other character, starts the next line.
        let lines = wrap(&("あ".repeat(27) + "。。。"), TEXT_WIDTH, cell);
        assert_eq!(lines[1], "。");
        let lines = wrap(&("あ".repeat(28)), TEXT_WIDTH, cell);
        assert_eq!(lines[1], "あ");
        // Half-width letters take half a cell.
        let lines = wrap(&("a".repeat(54) + "b"), TEXT_WIDTH, cell);
        assert_eq!(lines[0].len(), 54);
    }

    #[test]
    fn the_name_is_a_row_above_the_speech() {
        // A line with a speaker gets its name above the first speech line;
        // a line without one, or with an empty name, gets no row.
        let (text, left, base) = name_row(Some("検死官")).unwrap();
        assert_eq!(text, "検死官");
        assert_eq!((left, base), (263.0, 496.0));
        assert!(base < TEXT_BASELINE - TEXT_LINE);
        assert_eq!(name_row(None), None);
        assert_eq!(name_row(Some("")), None);
    }

    #[test]
    fn the_title_icon_blinks_pressed_first_five_times() {
        assert_eq!(blink_state(0), Some(2));
        assert_eq!(blink_state(399), Some(2));
        assert_eq!(blink_state(400), Some(0));
        assert_eq!(blink_state(1999), Some(2));
        assert_eq!(blink_state(2000), None);
    }

    #[test]
    fn portrait_pieces_by_first_letter() {
        assert_eq!(portrait_window("c01b.akb"), (512, 274, 1024, 1024));
        assert_eq!(portrait_window("D01.akb"), (512, 184, 1024, 1024));
        assert_eq!(portrait_window("f01.akb"), (512, 100, 1024, 1024));
    }

    #[test]
    fn mask_alpha_takes_the_transparency_off_255() {
        assert_eq!(mask_alpha(0.5), 128);
        assert_eq!(mask_alpha(1.0), 255);
        assert_eq!(mask_alpha(0.0), 0);
    }

    #[test]
    fn window_pixels_blend_the_texture_over_the_fill() {
        let black = [0, 0, 0];
        // No texture: the fill, at the mask's alpha.
        assert_eq!(
            window_pixel(black, [200, 100, 50, 0], 255, 128),
            [0, 0, 0, 128]
        );
        // Full texture: its own colour.
        assert_eq!(
            window_pixel(black, [200, 100, 50, 255], 255, 128),
            [200, 100, 50, 128]
        );
        // Half texture over black: 128 * 200 / 255 = 100, 128 * 100 / 255 = 50,
        // 128 * 50 / 255 = 25.
        assert_eq!(
            window_pixel(black, [200, 100, 50, 128], 255, 128),
            [100, 50, 25, 128]
        );
        // Half texture over white: 127 + 0 = 127 in each channel.
        assert_eq!(
            window_pixel([255; 3], [0, 0, 0, 128], 255, 128),
            [127, 127, 127, 128]
        );
        // The texture's alpha never reaches the window's alpha, and an
        // empty mask pixel hides the window.
        assert_eq!(
            window_pixel(black, [200, 100, 50, 255], 0, 128),
            [200, 100, 50, 0]
        );
        assert_eq!(window_pixel(black, [200, 100, 50, 0], 0, 128), [0, 0, 0, 0]);
    }
}

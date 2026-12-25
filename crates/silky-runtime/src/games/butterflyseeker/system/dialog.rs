//! The question box and the save note, which has a field for a memo.

use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::area::Area;

use crate::canvas::Canvas;
use crate::games::apeiria::system::{cell, savenote::width};
use crate::screens::{dialog_ids, question, Dialog};
use crate::text::TextRenderer;
use crate::ui::{Button, Ui};

const SHADE: [u8; 4] = [0, 0, 0, 127];
const BOX: (u32, u32) = (418, 242);
const BOX_AT: (i32, i32) = (427, 247);
/// The questions: two columns from here.
const QUESTION: (u32, u32, u32, u32) = (180, 242, 348, 32);
const QUESTION_X: i32 = 462;
const QUESTION_Y: i32 = 341;
const NOTE_QUESTION_Y: i32 = 301;
const FIELD: (i32, i32, u32, u32) = (472, 342, 300, 30);
const FIELD_COLOUR: [u8; 4] = [0x24, 0x24, 0x24, 0xff];
/// The memo's text: left, top of its line, size, a half-width letter's
/// width and the baseline below the top.
const TEXT_AT: (i32, i32) = (474, 345);
const TEXT_SIZE: f32 = 22.0;
const BYTE_PX: i32 = 12;
const BASELINE: i32 = 19;
const CARET: (u32, u32) = (2, 24);
/// The caret is not drawn after this much.
const CARET_BYTES: usize = 20;
const COMPOSE: [u8; 4] = [0x88, 0xcc, 0xff, 0xff];
/// The states of the buttons are below each other from here.
const STATES: u32 = 242;
const YES_NO: (u32, u32) = (71, 28);
const CHECK: (u32, u32, u32) = (142, 18, 20);
const CLEAR: (u32, u32) = (160, 20);

/// Place of a question among the strips of the sheet.
pub fn question_cell(q: usize) -> Option<u32> {
    Some(match q {
        question::DELETE => 0,
        question::OVERWRITE => 1,
        question::DELETE_ALL => 2,
        question::SCENE_SELECT => 3,
        question::SAVE => 4,
        question::QUIT => 5,
        question::TITLE => 6,
        question::LOAD => 7,
        _ => return None,
    })
}

/// Draws the box of `d` with its buttons at `areas`.
pub(crate) fn draw(
    canvas: &mut Canvas,
    sheet: &Arc<Image>,
    ui: &Ui,
    d: &Dialog,
    areas: &[Area],
    text: Option<&TextRenderer>,
) {
    canvas.fill(0, 0, canvas.width, canvas.height, SHADE);
    let (w, h) = BOX;
    let left = if d.commenting { w } else { 0 };
    cell(canvas, sheet, (left, 0, w, h), BOX_AT.0, BOX_AT.1);
    if let Some(k) = question_cell(d.action.question()) {
        let (x, y, w, h) = QUESTION;
        let src = (x + w * (k % 2), y + h * (k / 2), w, h);
        let top = match d.commenting {
            true => NOTE_QUESTION_Y,
            false => QUESTION_Y,
        };
        cell(canvas, sheet, src, QUESTION_X, top);
    }
    if d.commenting {
        let (x, y, w, h) = FIELD;
        canvas.fill(x, y, w, h, FIELD_COLOUR);
        let (x, y) = TEXT_AT;
        let used = width(&d.comment);
        let end = x + BYTE_PX * used as i32;
        if let Some(tr) = text {
            tr.with_fixed_cells(2.0 * BYTE_PX as f32 / TEXT_SIZE, |tr| {
                let base = (y + BASELINE) as f32;
                tr.draw_plain(canvas, &d.comment, x as f32, base, TEXT_SIZE, [255; 4]);
                if !d.preedit.is_empty() {
                    tr.draw_plain(canvas, &d.preedit, end as f32, base, TEXT_SIZE, COMPOSE);
                }
            });
        }
        if d.caret && d.preedit.is_empty() && used < CARET_BYTES {
            canvas.fill(end, y, CARET.0, CARET.1, [255; 4]);
        }
    }
    for a in areas {
        let st = (ui.state(Button::Dialog(a.id), true, false) as u32).min(2);
        let src = match a.id {
            dialog_ids::YES => (0, STATES + YES_NO.1 * st, YES_NO.0, YES_NO.1),
            dialog_ids::NO => (YES_NO.0, STATES + YES_NO.1 * st, YES_NO.0, YES_NO.1),
            dialog_ids::DONT_ASK => {
                let st = if d.dont_ask { 3 } else { st };
                (CHECK.0, STATES + CHECK.2 * st, CHECK.1, CHECK.2)
            }
            dialog_ids::CLEAR if d.commenting => (CLEAR.0, STATES + CLEAR.1 * st, CLEAR.1, CLEAR.1),
            _ => continue,
        };
        // The clear button is drawn a pixel right of its area.
        let right = i32::from(a.id == dialog_ids::CLEAR);
        cell(canvas, sheet, src, a.left + right, a.top);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_question_of_this_game_has_its_strip() {
        let mut cells: Vec<u32> = crate::games::apeiria::system::config::CONFIRMS
            .iter()
            .filter_map(|&q| question_cell(q))
            .collect();
        cells.sort();
        assert_eq!(cells, (0..8).collect::<Vec<_>>());
    }
}

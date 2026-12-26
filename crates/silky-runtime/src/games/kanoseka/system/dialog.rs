//! The confirmations and the save note (`dialog_p`): the box, the question,
//! YES and NO, "don't ask again", and the note's field and clear button.

use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::area::Area;

use crate::canvas::Canvas;
use crate::games::apeiria::system::cell;
use crate::games::apeiria::system::savenote::width;
use crate::screens::{dialog_ids, question, Dialog};
use crate::text::TextRenderer;
use crate::ui::{Button, Ui};

const SHADE: [u8; 4] = [0, 0, 0, 127];
/// The boxes on the sheet and their place.
const BOX: (u32, u32, u32, u32) = (0, 0, 505, 184);
const NOTE_BOX: (u32, u32, u32, u32) = (0, 184, 505, 264);
const BOX_AT: (i32, i32) = (388, 207);
/// The question strips: left and size on the sheet, and their place.
const QUESTION: (u32, u32, u32) = (505, 460, 40);
const QUESTION_AT: (i32, i32) = (410, 238);
/// YES and NO, then the clear button and the check box: left, top of the
/// first state, and size.
const YES: (u32, u32, u32, u32) = (0, 448, 94, 51);
const NO: (u32, u32, u32, u32) = (94, 448, 94, 51);
const CLEAR: (u32, u32, u32, u32) = (188, 448, 67, 25);
const CHECK: (u32, u32, u32, u32) = (255, 448, 20, 21);
const CHECK_X: i32 = 660;
const CHECK_Y: [i32; 2] = [351, 430];
const FIELD: (i32, i32, u32, u32) = (410, 313, 395, 29);
const FIELD_COLOUR: [u8; 4] = [0x24, 0x24, 0x24, 0xff];
const TEXT_AT: (i32, i32) = (410, 316);
const TEXT_SIZE: f32 = 22.0;
/// Half-width cells are 12 pixels.
const CELL: f32 = 24.0 / 22.0;
const BYTE_PX: i32 = 12;
const BASELINE: i32 = 19;
const CARET: (u32, u32) = (2, 24);
const COMPOSE: [u8; 4] = [0x88, 0xcc, 0xff, 0xff];

/// The strip of a question on the sheet.
pub fn question_row(q: usize) -> Option<u32> {
    Some(match q {
        question::QUIT => 0,
        question::TITLE => 1,
        question::DELETE => 2,
        question::OVERWRITE => 3,
        question::DELETE_ALL => 4,
        question::JUMP => 5,
        question::SCENE_SELECT => 6,
        question::SAVE => 7,
        question::LOAD => 8,
        _ => return None,
    })
}

/// Draws the confirmation box, or the save note when the dialog takes a
/// memo.
pub(crate) fn draw(
    canvas: &mut Canvas,
    sheet: &Arc<Image>,
    ui: &Ui,
    d: &Dialog,
    areas: &[Area],
    text: Option<&TextRenderer>,
) {
    canvas.fill(0, 0, canvas.width, canvas.height, SHADE);
    let note = d.commenting;
    cell(
        canvas,
        sheet,
        if note { NOTE_BOX } else { BOX },
        BOX_AT.0,
        BOX_AT.1,
    );
    if let Some(row) = question_row(d.action.question()) {
        let (x, w, h) = QUESTION;
        cell(
            canvas,
            sheet,
            (x, h * row, w, h),
            QUESTION_AT.0,
            QUESTION_AT.1,
        );
    }
    if note {
        let (fx, fy, fw, fh) = FIELD;
        canvas.fill(fx, fy, fw, fh, FIELD_COLOUR);
        let (x, y) = TEXT_AT;
        let end = x + BYTE_PX * width(&d.comment) as i32;
        if let Some(tr) = text {
            tr.with_fixed_cells(CELL, |tr| {
                let base = (y + BASELINE) as f32;
                tr.draw_plain(canvas, &d.comment, x as f32, base, TEXT_SIZE, [255; 4]);
                if !d.preedit.is_empty() {
                    tr.draw_plain(canvas, &d.preedit, end as f32, base, TEXT_SIZE, COMPOSE);
                }
            });
        }
        if d.caret && d.preedit.is_empty() {
            canvas.fill(end, y, CARET.0, CARET.1, [255; 4]);
        }
    }
    for a in areas {
        let st = (ui.state(Button::Dialog(a.id), true, false) as u32).min(2);
        let (src, x, y) = match a.id {
            dialog_ids::YES => (YES, a.left, a.top),
            dialog_ids::NO => (NO, a.left, a.top),
            dialog_ids::CLEAR if note => (CLEAR, a.left, a.top),
            // The box's art lies a pixel off its hit area.
            dialog_ids::DONT_ASK => (CHECK, CHECK_X, CHECK_Y[usize::from(note)]),
            _ => continue,
        };
        let (sx, sy, w, h) = src;
        let row = match a.id {
            dialog_ids::DONT_ASK if d.dont_ask => 3,
            _ => st,
        };
        cell(canvas, sheet, (sx, sy + h * row, w, h), x, y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_question_has_its_strip() {
        // In the order of the settings page's toggles.
        let order = [
            question::SAVE,
            question::OVERWRITE,
            question::LOAD,
            question::DELETE_ALL,
            question::QUIT,
            question::DELETE,
            question::TITLE,
            question::SCENE_SELECT,
            question::JUMP,
        ];
        let rows: Vec<_> = order.into_iter().filter_map(question_row).collect();
        assert_eq!(rows, [7, 3, 8, 4, 0, 2, 1, 6, 5]);
    }
}

//! The save note: the dialog of a manual save has a field for a memo of up
//! to [`MAX_BYTES`] Shift-JIS bytes. Also the confirmation box of the
//! family, which the note's box replaces.

use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::area::Area;

use super::{cell, Tables};
use crate::canvas::Canvas;
use crate::screens::{dialog_ids, question, Dialog};
use crate::text::TextRenderer;
use crate::ui::{Button, Ui};

/// The longest memo, in bytes of Shift-JIS.
pub const MAX_BYTES: usize = 32;
/// The caret is on and off this long.
pub const BLINK_MS: u64 = 300;

/// Bytes a character takes: one for ASCII and half-width kana, else two.
pub fn units(c: char) -> usize {
    if c.is_ascii() || ('\u{ff61}'..='\u{ff9f}').contains(&c) {
        1
    } else {
        2
    }
}

pub fn width(text: &str) -> usize {
    text.chars().map(units).sum()
}

/// Adds typed or committed text at the end while it fits; Backspace
/// (`\u{8}`) takes off the last character, other control characters are
/// ignored. Returns whether `text` changed.
pub fn type_text(text: &mut String, input: &str) -> bool {
    let mut changed = false;
    for c in input.chars() {
        if c == '\u{8}' {
            changed |= text.pop().is_some();
        } else if !c.is_control() && width(text) + units(c) <= MAX_BYTES {
            text.push(c);
            changed = true;
        }
    }
    changed
}

pub fn caret_on(ms: u64) -> bool {
    (ms / BLINK_MS) % 2 == 0
}

const SHEET: &str = "dialog_p.akb";
const SHADE: [u8; 4] = [0, 0, 0, 127];
const QUESTION: (u32, u32, u32) = (205, 360, 40);
const FIELD: (i32, i32, u32, u32) = (410, 313, 390, 29);
const FIELD_COLOUR: [u8; 4] = [0x24, 0x24, 0x24, 0xff];
const TEXT_AT: (i32, i32) = (416, 315);
const TEXT_SIZE: f32 = 22.0;
/// Half-width cells are 12 pixels.
const CELL: f32 = 24.0 / 22.0;
const BYTE_PX: i32 = 12;
/// Baseline below the top of the text.
const BASELINE: i32 = 19;
const CARET: (u32, u32) = (2, 24);
const COMPOSE: [u8; 4] = [0x88, 0xcc, 0xff, 0xff];
const CLEAR: (u32, u32, u32) = (204, 67, 25);
const YES_NO: (u32, u32) = (94, 51);
const CHECK: (u32, u32, u32) = (188, 17, 19);

/// Strip of the sheet for a question: save, load, title, quit, delete,
/// overwrite, delete all, scene list. None for the others.
pub fn question_row(q: usize) -> Option<u32> {
    Some(match q {
        question::SAVE => 0,
        question::LOAD => 1,
        question::TITLE => 2,
        question::QUIT => 3,
        question::DELETE => 4,
        question::OVERWRITE => 5,
        question::DELETE_ALL => 6,
        question::SCENE_SELECT => 7,
        _ => return None,
    })
}

/// Draws the confirmation box, or the save note when the dialog takes a
/// memo, at the places of `areas`.
pub(crate) fn draw(
    canvas: &mut Canvas,
    sheet: &Arc<Image>,
    ui: &Ui,
    tables: &Tables,
    d: &Dialog,
    areas: &[Area],
    text: Option<&TextRenderer>,
) {
    let g = &tables.dialog;
    canvas.fill(0, 0, canvas.width, canvas.height, SHADE);
    let (bx, at, qat) = match d.commenting {
        true => (g.note_box, g.note_at, g.note_question_at),
        false => (g.confirm_box, g.confirm_at, g.question_at),
    };
    cell(canvas, sheet, bx, at.0, at.1);
    if let Some(row) = question_row(d.action.question()) {
        let (x, w, h) = QUESTION;
        cell(canvas, sheet, (x, h * row, w, h), qat.0, qat.1);
    }
    if d.commenting {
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
        let src = match a.id {
            dialog_ids::YES => (0, YES_NO.1 * st, YES_NO.0, YES_NO.1),
            dialog_ids::NO => (YES_NO.0, YES_NO.1 * st, YES_NO.0, YES_NO.1),
            dialog_ids::DONT_ASK => {
                let row = if d.dont_ask { 3 } else { st };
                (CHECK.0, CHECK.2 * row, CHECK.1, CHECK.2)
            }
            dialog_ids::CLEAR if d.commenting => (0, CLEAR.0 + CLEAR.2 * st, CLEAR.1, CLEAR.2),
            _ => continue,
        };
        cell(canvas, sheet, src, a.left, a.top);
    }
}

pub(crate) const DIALOG_SHEET: &str = SHEET;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_memo_takes_32_bytes() {
        let mut t = String::new();
        assert!(type_text(&mut t, &"あ".repeat(20)));
        assert_eq!(width(&t), 32);
        assert!(!type_text(&mut t, "a"));
        assert!(type_text(&mut t, "\u{8}a\tbc"));
        assert_eq!(width(&t), 32);
        assert!(t.ends_with("あab"));
    }

    #[test]
    fn half_width_kana_takes_one_byte() {
        assert_eq!(width("aｱあ"), 4);
    }
}

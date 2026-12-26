//! The save and load pages: two columns of four saves, the newest quick and
//! auto save above them, jumps at the left and a scroll bar. What the
//! controls do is the family's ([`family`]).

use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::area::Area;

use crate::canvas::Canvas;
use crate::games::apeiria::system::saveload::{
    self as family, entry, ids, max_top, number, stamp, Record, Records, View, MANUAL, QUICK,
};
use crate::games::apeiria::system::{button_row, cell, letters, menu_ids};
use crate::text::TextRenderer;
use crate::ui::{Button, State, Ui};

/// Size of a thumbnail.
pub const THUMB: (u32, u32) = (188, 104);

/// A save: 512 x 125, a row of the sheet per state, a column for a saved,
/// the newest and an empty one.
const ROW: (u32, u32) = (512, 125);
const ROW_SAVED: u32 = 0;
const ROW_NEWEST: u32 = 512;
const ROW_EMPTY: u32 = 1024;
const ROW_THUMB: (i32, i32) = (8, 8);
/// The three big figures; "A" and "Q" are before the 0.
const FIGURE: (u32, u32) = (38, 51);
const FIGURE_AT: (i32, i32) = (382, 6);
const FIGURE_ZERO: (u32, u32) = (840, 567);
const FIGURE_QUICK: u32 = 802;
const FIGURE_AUTO: u32 = 764;
/// The small figures of the date and time.
const SMALL: (u32, u32) = (9, 14);
const SMALL_ZERO: (u32, u32) = (1238, 567);
const SMALL_SLASH: u32 = 1220;
const SMALL_COLON: u32 = 1229;
const DATE_X: i32 = 215;
const TIME_X: i32 = 296;
const STAMP_Y: i32 = 35;
/// The memo's black field.
const MEMO: (i32, i32, u32, u32) = (203, 70, 304, 34);
/// The memo's text: left and baseline in the field, and its size.
const MEMO_AT: (i32, i32) = (3, 26);
const MEMO_SIZE: f32 = 30.0;
/// The quick and auto boxes: columns on the sheet, the rows of a filled
/// and of an empty one, and places on screen.
const BOX: (u32, u32) = (382, 119);
const BOX_AT: [(i32, i32); 2] = [(378, 25), (778, 25)];
const BOX_FILLED: u32 = 375;
const BOX_EMPTY: u32 = 732;
const BOX_THUMB: (i32, i32) = (4, 4);
const BOX_DATE: (i32, i32) = (213, 87);
const BOX_TIME: (i32, i32) = (294, 87);
const JUMP: (u32, u32, u32, u32) = (764, 618, 36, 32);
const ARROW: (u32, u32, u32) = (1220, 584, 32);
/// The scroll thumb: sheet column, width and the pixels per row; its row
/// on the sheet, height and top differ between the two pages.
const TRACK_THUMB: (u32, u32) = (1284, 32);
const THUMB_X: i32 = 1207;
const THUMB_TOP: i32 = 196;
const STEP: i32 = 7;
/// Delete mode and delete all, in the strip.
const STRIP_BUTTON: (u32, u32, u32, u32) = (1039, 375, 55, 48);
const WHITE: [u8; 4] = [255, 255, 255, 255];
const ORANGE: [u8; 4] = [255, 132, 0, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];

/// Row on the sheet and height of the scroll thumb.
fn thumb_part(saving: bool) -> (u32, i32) {
    match saving {
        true => (584, 110),
        false => (694, 40),
    }
}

fn thumb_top(top: usize) -> i32 {
    THUMB_TOP + STEP * top as i32
}

/// How far a pointer that takes the thumb is from its middle; 0 off the
/// thumb, which then comes to the pointer.
pub fn grip(v: View, y: i32) -> i32 {
    let (top, (_, h)) = (thumb_top(v.top), thumb_part(v.saving));
    match (top..top + h).contains(&y) {
        true => y - top - h / 2,
        false => 0,
    }
}

/// The first row for a thumb whose middle is held at `y`.
pub fn top_at(v: View, y: i32) -> usize {
    let (_, h) = thumb_part(v.saving);
    ((y - THUMB_TOP - h / 2).max(0) / STEP).min(max_top(v.grid, v.saving) as i32) as usize
}

fn figures(canvas: &mut Canvas, sheet: &Arc<Image>, text: &str, (x, y): (i32, i32)) {
    let (w, h) = SMALL;
    for (k, c) in text.chars().enumerate() {
        let src = match c.to_digit(10) {
            Some(d) => SMALL_ZERO.0 + w * d,
            None if c == '/' => SMALL_SLASH,
            None => SMALL_COLON,
        };
        let x = x + w as i32 * k as i32;
        cell(canvas, sheet, (src, SMALL_ZERO.1, w, h), x, y);
    }
}

fn draw_thumb(canvas: &mut Canvas, record: &Record, x: i32, y: i32) {
    let Some(t) = &record.thumb else { return };
    if t.width == THUMB.0 {
        canvas.draw(t, x, y, false);
    } else {
        let scale = THUMB.0 as f32 / t.width.max(1) as f32;
        canvas.draw_scaled(t, x as f32, y as f32, scale);
    }
}

pub(crate) struct Draw<'a> {
    pub areas: &'a [Area],
    pub ui: &'a Ui,
    pub view: View,
    pub records: &'a Records,
    /// Top of the buttons of the strip, which move as the page opens.
    pub button_y: i32,
}

/// The page over `system_base`; the two buttons it has in the strip are
/// for [`draw_buttons`].
pub(crate) fn draw(
    canvas: &mut Canvas,
    d: &Draw,
    base: &Arc<Image>,
    cover: &Arc<Image>,
    sheet: &Arc<Image>,
    text: Option<&TextRenderer>,
) {
    canvas.draw(cover, 0, 0, false);
    // Some cells take the cover's place.
    let place = |canvas: &mut Canvas, src: (u32, u32, u32, u32), x: i32, y: i32| {
        cell(canvas, base, (x as u32, y as u32, src.2, src.3), x, y);
        cell(canvas, sheet, src, x, y);
    };
    let v = d.view;
    for a in d.areas {
        let id = a.id;
        if id >= menu_ids::CONFIG {
            continue;
        }
        let on = family::enabled(v, d.records, id);
        let state = match on {
            true => button_row(d.ui, id, true, false).min(2),
            false => 3,
        };
        // Saves keep their art when they take no click.
        let art = if on { state } else { 0 };
        match id {
            0..=ids::LAST_ROW => {
                if let Some(i) = entry(v, id) {
                    row(canvas, d, sheet, text, i, art, (a.left, a.top));
                }
            }
            ids::QUICK_BOX | ids::AUTO_BOX => {
                let k = (id - ids::QUICK_BOX) as usize;
                let (w, h) = BOX;
                let (x, y) = BOX_AT[k];
                let record = d.records.get(family::box_entry(id));
                let first = match record {
                    Some(_) => BOX_FILLED,
                    None => BOX_EMPTY,
                };
                cell(canvas, sheet, (w * k as u32, first + h * art, w, h), x, y);
                if let Some(record) = record {
                    let (date, time) = stamp(record.saved_at);
                    let at = |(dx, dy): (i32, i32)| (x + dx, y + dy);
                    figures(canvas, sheet, &date, at(BOX_DATE));
                    figures(canvas, sheet, &time, at(BOX_TIME));
                    draw_thumb(canvas, record, x + BOX_THUMB.0, y + BOX_THUMB.1);
                }
                if k == 1 && (v.saving || v.delete_mode) {
                    canvas.fill(x, y, w, h, SHADE);
                }
            }
            512..=523 => {
                let k = (id - ids::JUMP) as u32;
                let (sx, sy, w, h) = JUMP;
                place(canvas, (sx + w * k, sy + h * state, w, h), a.left, a.top);
            }
            ids::UP | ids::DOWN => {
                let k = (id - ids::UP) as u32;
                let (sx, sy, size) = ARROW;
                let src = (sx + size * k, sy + size * state, size, size);
                place(canvas, src, a.left, a.top);
            }
            ids::TRACK => {
                let (y, h) = thumb_part(v.saving);
                let (x, w) = TRACK_THUMB;
                let src = (x + w * state.min(2), y, w, h as u32);
                place(canvas, src, THUMB_X, thumb_top(v.top));
            }
            _ => {}
        }
    }
}

/// Laid over a box or save that takes no click.
const SHADE: [u8; 4] = [0, 0, 0, 127];

fn row(
    canvas: &mut Canvas,
    d: &Draw,
    sheet: &Arc<Image>,
    text: Option<&TextRenderer>,
    i: usize,
    art: u32,
    (x, y): (i32, i32),
) {
    let record = d.records.get(i);
    let newest = d.records.newest_manual() == Some(i);
    let column = match record {
        None => ROW_EMPTY,
        Some(_) if newest => ROW_NEWEST,
        Some(_) => ROW_SAVED,
    };
    let (w, h) = ROW;
    cell(canvas, sheet, (column, h * art, w, h), x, y);
    let n = number(i) as u32;
    let digit = |d: u32| FIGURE_ZERO.0 + FIGURE.0 * d;
    let first = match i {
        _ if i < MANUAL => digit(n / 100),
        _ if i < MANUAL + QUICK => FIGURE_QUICK,
        _ => FIGURE_AUTO,
    };
    for (k, src) in [first, digit(n / 10 % 10), digit(n % 10)]
        .into_iter()
        .enumerate()
    {
        let part = (src, FIGURE_ZERO.1, FIGURE.0, FIGURE.1);
        let at = x + FIGURE_AT.0 + FIGURE.0 as i32 * k as i32;
        cell(canvas, sheet, part, at, y + FIGURE_AT.1);
    }
    let Some(record) = record else { return };
    let (date, time) = stamp(record.saved_at);
    figures(canvas, sheet, &date, (x + DATE_X, y + STAMP_Y));
    figures(canvas, sheet, &time, (x + TIME_X, y + STAMP_Y));
    let (mx, my, mw, mh) = MEMO;
    canvas.fill(x + mx, y + my, mw, mh, BLACK);
    if let Some(tr) = text {
        let line = family::memo_text(i, record);
        let at = (x + mx + MEMO_AT.0, y + my + MEMO_AT.1);
        let colour = if newest { ORANGE } else { WHITE };
        let at = (at.0 as f32, at.1 as f32);
        letters(tr, canvas, &line, at, MEMO_SIZE, colour);
    }
    draw_thumb(canvas, record, x + ROW_THUMB.0, y + ROW_THUMB.1);
    if d.view.delete_mode && i >= MANUAL + QUICK {
        canvas.fill(x, y, w, h, SHADE);
    }
}

/// The delete buttons in the strip.
pub(crate) fn draw_buttons(canvas: &mut Canvas, d: &Draw, sheet: &Arc<Image>) {
    for a in d.areas {
        let k = match a.id {
            ids::DELETE_MODE => 0,
            ids::DELETE_ALL => 1,
            _ => continue,
        };
        let on = family::enabled(d.view, d.records, a.id);
        let chosen = k == 0 && d.view.delete_mode;
        let r = match d.ui.state(Button::Screen(a.id), on, chosen) {
            State::Disabled => 3,
            s => s as u32,
        };
        let (x, y, w, h) = STRIP_BUTTON;
        cell(
            canvas,
            sheet,
            (x + w * k, y + h * r, w, h),
            a.left,
            d.button_y,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::apeiria::system::saveload::Grid;

    fn view(saving: bool, top: usize) -> View {
        View {
            grid: Grid {
                rows: 4,
                columns: 2,
            },
            saving,
            delete_mode: false,
            top,
        }
    }

    #[test]
    fn the_thumb_follows_the_pointer() {
        assert_eq!(top_at(view(true, 0), 0), 0);
        assert_eq!(top_at(view(true, 0), 251 + 70), 10);
        assert_eq!(top_at(view(true, 0), 700), 46);
        assert_eq!(top_at(view(false, 0), 216 + 392), 56);
        assert_eq!(thumb_top(46) + 110, 628);
        assert_eq!(thumb_top(56) + 40, 628);
    }

    #[test]
    fn a_thumb_taken_off_its_middle_stays_there() {
        let v = view(true, 10);
        let y = thumb_top(10) + 5;
        assert_eq!(top_at(v, y - grip(v, y)), 10);
        assert_eq!(grip(v, 600), 0);
    }
}

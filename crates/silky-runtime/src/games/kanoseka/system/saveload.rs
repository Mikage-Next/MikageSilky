//! The save and load pages: two columns of four rows over the manual saves
//! (the load page goes on to the quick and auto saves), the newest quick and
//! auto save above them, jumps, a scroll bar and the delete mode. The list
//! scrolls by rows of two.

use std::sync::Arc;

use chrono::{Local, TimeZone};
use silky_format::akb::Image;
use silky_format::area::Area;

use crate::canvas::Canvas;
use crate::games::apeiria::system::saveload::{slot_name, Records, AUTO, MANUAL, QUICK, THUMB};
use crate::games::apeiria::system::{button_row, cell, letters};
use crate::screens::Action;
use crate::text::TextRenderer;
use crate::ui::{Button, State, Ui};

pub const COLUMNS: usize = 2;
/// Cells on screen.
pub const CELLS: usize = 8;

pub mod ids {
    pub const QUICK_BOX: i32 = 256;
    pub const AUTO_BOX: i32 = 257;
    /// Twelve jumps: to each ten of the manual saves, the quick and the
    /// auto saves.
    pub const JUMP: i32 = 512;
    pub const UP: i32 = 768;
    pub const DOWN: i32 = 769;
    pub const TRACK: i32 = 770;
    pub const DELETE_MODE: i32 = 1024;
    pub const DELETE_ALL: i32 = 1025;
}

/// What the page is showing: `top` counts rows of two.
#[derive(Debug, Clone, Copy)]
pub struct View {
    pub saving: bool,
    pub delete_mode: bool,
    pub top: usize,
}

/// The last first-row of a list.
pub fn max_top(saving: bool) -> usize {
    match saving {
        true => 46,
        false => 56,
    }
}

/// Where the list opens: two rows above the newest manual save's.
pub fn first_top(newest: Option<usize>, saving: bool) -> usize {
    newest.map_or(0, |i| (i / COLUMNS).saturating_sub(2).min(max_top(saving)))
}

/// The entry under a row's cell or a box.
pub fn entry(v: View, id: i32) -> Option<usize> {
    match id {
        ids::QUICK_BOX => Some(MANUAL),
        ids::AUTO_BOX => Some(MANUAL + QUICK),
        _ => {
            let k = usize::try_from(id).ok().filter(|&k| k < CELLS)?;
            let i = v.top * COLUMNS + k;
            let len = match v.saving {
                true => MANUAL,
                false => MANUAL + QUICK + AUTO,
            };
            (i < len).then_some(i)
        }
    }
}

/// The first row a jump goes to; the quick and auto jumps are off while
/// saving.
pub fn jump_top(k: usize, saving: bool) -> Option<usize> {
    match k {
        0..=9 => Some((5 * k).min(max_top(saving))),
        10 | 11 if !saving => Some(50 + 5 * (k - 10)),
        _ => None,
    }
}

/// Whether a control does anything.
pub fn enabled(v: View, records: &Records, id: i32) -> bool {
    let filled = |i: usize| records.get(i).is_some();
    let takes = |i: usize| match v.delete_mode {
        // Auto saves cannot be deleted.
        true => i < MANUAL + QUICK && filled(i),
        false => v.saving && i < MANUAL + QUICK || !v.saving && filled(i),
    };
    match id {
        0..=7 | ids::QUICK_BOX | ids::AUTO_BOX => entry(v, id).is_some_and(takes),
        512..=523 => jump_top((id - ids::JUMP) as usize, v.saving).is_some(),
        ids::UP => v.top > 0,
        ids::DOWN => v.top < max_top(v.saving),
        ids::TRACK => true,
        ids::DELETE_MODE => records.any(),
        ids::DELETE_ALL => records.any() && !v.delete_mode,
        _ => false,
    }
}

/// What a click on a control asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Click {
    /// Nothing but the page's own state changes.
    Show,
    /// Save a new quick save, without a question.
    QuickSave,
    /// Load the newest quick or auto save, without a question.
    LoadNow(String),
    Ask(Action),
}

/// A click on an enabled control.
pub fn click(v: &mut View, records: &Records, id: i32) -> Click {
    if !enabled(*v, records, id) {
        return Click::Show;
    }
    match id {
        ids::UP => v.top -= 1,
        ids::DOWN => v.top += 1,
        512..=523 => {
            if let Some(t) = jump_top((id - ids::JUMP) as usize, v.saving) {
                v.top = t;
            }
        }
        ids::DELETE_MODE => v.delete_mode ^= true,
        ids::DELETE_ALL => return Click::Ask(Action::DeleteAll),
        _ => {
            let Some(i) = entry(*v, id) else {
                return Click::Show;
            };
            let slot = slot_name(i);
            let in_box = id == ids::QUICK_BOX || id == ids::AUTO_BOX;
            return match (v.delete_mode, v.saving) {
                (true, _) => Click::Ask(Action::Delete(slot)),
                (false, false) if in_box => Click::LoadNow(slot),
                (false, false) => Click::Ask(Action::Load(slot)),
                (false, true) if id == ids::QUICK_BOX => Click::QuickSave,
                (false, true) if records.get(i).is_some() => Click::Ask(Action::Save(Some(slot))),
                (false, true) => Click::Ask(Action::SaveNew(slot)),
            };
        }
    }
    Click::Show
}

// The thumb of the scroll bar: left, its top at the first row, and on the
// sheet its width, and the top and height of the save and load pages' one.
const THUMB_X: i32 = 1226;
const THUMB_TOP: i32 = 70;
const THUMB_SRC_X: u32 = 1364;
const THUMB_W: u32 = 38;

/// The thumb's source top, height and pixels per row.
fn thumb(saving: bool) -> (u32, u32, i32) {
    match saving {
        true => (381, 92, 10),
        false => (473, 48, 9),
    }
}

/// The pointer's height less the thumb's distance down, for a drag that
/// starts at `y`: the thumb keeps its place under the pointer, or comes to
/// it by its middle.
pub fn grab(y: i32, v: View) -> i32 {
    let (_, h, step) = thumb(v.saving);
    let at = v.top as i32 * step;
    let top = THUMB_TOP + at;
    match (top..top + h as i32).contains(&y) {
        true => y - at,
        false => THUMB_TOP + h as i32 / 2,
    }
}

/// The first row for a dragged pointer at `y`.
pub fn top_at(y: i32, anchor: i32, saving: bool) -> usize {
    let (_, _, step) = thumb(saving);
    let run = max_top(saving) as i32 * step;
    ((y - anchor).clamp(0, run) / step) as usize
}

// Cells of the sheet, and places on screen or in a row's cell.
const ROW_SIZE: (u32, u32) = (512, 127);
const BOX_SIZE: (u32, u32) = (412, 127);
const NEWEST_X: u32 = 512;
const EMPTY_X: u32 = 1024;
const DIM: [u8; 4] = [0, 0, 0, 128];
/// Figures of a number: left of `0`, the letters Q and A, top and size.
const NUMBER: (u32, u32, u32, u32) = (824, 541, 36, 31);
const LETTER_X: [u32; 2] = [1220, 1184];
const NUMBER_X: [i32; 3] = [406, 438, 468];
const NUMBER_Y: i32 = 21;
/// Figures of dates and times: left of `0`, top and size, and how far the
/// next follows.
const SMALL: (u32, u32, u32, u32) = (970, 574, 12, 11);
const SMALL_STEP: i32 = 13;
/// `/` and `:`: source, and how far the next follows.
const SLASH: ((u32, u32, u32, u32), i32) = ((1090, 572, 9, 14), 9);
const COLON: ((u32, u32, u32, u32), i32) = ((1098, 574, 7, 12), 7);
const DATE_AT: (i32, i32) = (214, 36);
const TIME_AT: (i32, i32) = (312, 36);
const MEMO: (i32, i32, u32, u32) = (220, 58, 244, 62);
const MEMO_TEXT: (i32, i32) = (222, 59);
const MEMO_SIZE: f32 = 30.0;
/// Baseline below the top of a memo line.
const MEMO_BASELINE: i32 = 26;
const WHITE: [u8; 4] = [255, 255, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const ORANGE: [u8; 4] = [255, 132, 0, 255];
const THUMB_AT: (i32, i32) = (9, 10);
const BOX_THUMB_AT: (i32, i32) = (13, 10);
const BOX_DATE_X: i32 = 223;
const BOX_TIME_X: i32 = 319;
const BOX_STAMP_Y: i32 = 88;
/// Jump buttons: left of the first on the sheet, top and size.
const JUMPS: (u32, u32, u32, u32) = (824, 381, 45, 40);
const ARROW_SRC_X: [u32; 2] = [1578, 1620];
const ARROW: (u32, u32) = (42, 32);
/// The two buttons of the delete mode: lefts on the sheet, top, size, and
/// where they go from their button's corner.
const DELETE_SRC: ([u32; 2], u32, u32) = ([1238, 1281], 586, 43);
const DELETE_X: [i32; 2] = [893, 953];
const DELETE_DOWN: i32 = 13;

/// Draws digits and separators from `x`.
fn stamp_text(canvas: &mut Canvas, sheet: &Arc<Image>, text: &str, (mut x, y): (i32, i32)) {
    let (zx, zy, w, h) = SMALL;
    for c in text.chars() {
        let (src, step) = match c {
            '/' => SLASH,
            ':' => COLON,
            _ => {
                let d = c.to_digit(10).unwrap_or(0);
                ((zx + w * d, zy, w, h), SMALL_STEP)
            }
        };
        cell(canvas, sheet, src, x, y);
        x += step;
    }
}

/// `yy/mm/dd` and `hh:mm:ss` of a time, local.
fn stamp(secs: u64) -> (String, String) {
    match Local.timestamp_opt(secs as i64, 0).single() {
        Some(t) => (
            t.format("%y/%m/%d").to_string(),
            t.format("%H:%M:%S").to_string(),
        ),
        None => Default::default(),
    }
}

fn draw_thumb(canvas: &mut Canvas, thumb: &Arc<Image>, x: i32, y: i32) {
    if thumb.width == THUMB.0 {
        canvas.draw(thumb, x, y, false);
    } else {
        let k = THUMB.0 as f32 / thumb.width.max(1) as f32;
        canvas.draw_scaled(thumb, x as f32, y as f32, k);
    }
}

/// The figures of a row's number: the glyphs' lefts on the sheet.
fn number(i: usize) -> [u32; 3] {
    let digit = |d: usize| NUMBER.0 + NUMBER.2 * (d % 10) as u32;
    let (first, n) = match i {
        _ if i < MANUAL => (digit((i + 1) / 100), i + 1),
        _ if i < MANUAL + QUICK => (LETTER_X[0], i + 1 - MANUAL),
        _ => (LETTER_X[1], i + 1 - MANUAL - QUICK),
    };
    [first, digit(n / 10), digit(n)]
}

/// The text of a row's memo field: what was typed, or the number of a quick
/// or auto save.
fn memo_text(i: usize, memo: &str) -> String {
    match i {
        _ if i < MANUAL => memo.to_string(),
        _ if i < MANUAL + QUICK => format!("クイックセーブ{:02}番", i + 1 - MANUAL),
        _ => format!("オートセーブ{:02}番", i + 1 - MANUAL - QUICK),
    }
}

pub(crate) struct Draw<'a> {
    pub areas: &'a [Area],
    pub ui: &'a Ui,
    pub view: View,
    pub records: &'a Records,
}

/// The list, the boxes and the scroll bar.
pub(crate) fn draw(canvas: &mut Canvas, d: &Draw, sheet: &Arc<Image>, text: Option<&TextRenderer>) {
    let (v, records) = (d.view, d.records);
    for a in d.areas {
        let id = a.id;
        if id >= super::menu::ids::CONFIG {
            continue;
        }
        let on = enabled(v, records, id);
        let chosen = id == ids::DELETE_MODE && v.delete_mode;
        let state = button_row(d.ui, id, on, chosen);
        // Cells have three states, and none for being off.
        let lit = match d.ui.state(Button::Screen(id), on, false) {
            State::Hover => 1,
            State::Pressed => 2,
            _ => 0,
        };
        let (x, y) = (a.left, a.top);
        match id {
            0..=7 => {
                let Some(i) = entry(v, id) else { continue };
                let record = records.get(i);
                let newest = records.newest_manual() == Some(i);
                let sx = match record {
                    None => EMPTY_X,
                    Some(_) if newest => NEWEST_X,
                    Some(_) => 0,
                };
                let (w, h) = ROW_SIZE;
                cell(canvas, sheet, (sx, h * lit, w, h), x, y);
                if let Some(r) = record {
                    for (k, gx) in number(i).into_iter().enumerate() {
                        let src = (gx, NUMBER.1, NUMBER.2, NUMBER.3);
                        cell(canvas, sheet, src, x + NUMBER_X[k], y + NUMBER_Y);
                    }
                    let (date, time) = stamp(r.saved_at);
                    stamp_text(canvas, sheet, &date, (x + DATE_AT.0, y + DATE_AT.1));
                    stamp_text(canvas, sheet, &time, (x + TIME_AT.0, y + TIME_AT.1));
                    let (mx, my, mw, mh) = MEMO;
                    canvas.fill(x + mx, y + my, mw, mh, BLACK);
                    if let Some(tr) = text {
                        let colour = if newest { ORANGE } else { WHITE };
                        let memo = memo_text(i, &r.memo);
                        let lines = crate::games::apeiria::system::saveload::memo_lines(&memo);
                        for (k, line) in lines.iter().enumerate() {
                            let at = (
                                (x + MEMO_TEXT.0) as f32,
                                (y + MEMO_TEXT.1 + MEMO_BASELINE + 30 * k as i32) as f32,
                            );
                            letters(tr, canvas, line, at, MEMO_SIZE, colour);
                        }
                    }
                    if let Some(t) = &r.thumb {
                        draw_thumb(canvas, t, x + THUMB_AT.0, y + THUMB_AT.1);
                    }
                }
                if v.delete_mode && i >= MANUAL + QUICK {
                    canvas.fill(x, y, ROW_SIZE.0, ROW_SIZE.1, DIM);
                }
            }
            ids::QUICK_BOX | ids::AUTO_BOX => {
                let auto = id == ids::AUTO_BOX;
                let (w, h) = BOX_SIZE;
                let dim = auto && (v.saving || v.delete_mode);
                let src = (w * u32::from(auto), h * (3 + lit), w, h);
                cell(canvas, sheet, src, x, y);
                if let Some(r) = entry(v, id).and_then(|i| records.get(i)) {
                    let (date, time) = stamp(r.saved_at);
                    stamp_text(canvas, sheet, &date, (x + BOX_DATE_X, y + BOX_STAMP_Y));
                    stamp_text(canvas, sheet, &time, (x + BOX_TIME_X, y + BOX_STAMP_Y));
                    if let Some(t) = &r.thumb {
                        draw_thumb(canvas, t, x + BOX_THUMB_AT.0, y + BOX_THUMB_AT.1);
                    }
                }
                if dim {
                    canvas.fill(x, y, w, h, DIM);
                }
            }
            512..=523 => {
                let (sx, sy, w, h) = JUMPS;
                let k = (id - ids::JUMP) as u32;
                cell(canvas, sheet, (sx + w * k, sy + h * state, w, h), x, y);
            }
            ids::UP | ids::DOWN => {
                let (w, h) = ARROW;
                let sx = ARROW_SRC_X[(id - ids::UP) as usize];
                cell(canvas, sheet, (sx, h * state, w, h), x, y);
            }
            ids::TRACK => {
                let (sy, h, step) = thumb(v.saving);
                let sx = THUMB_SRC_X + THUMB_W * lit;
                let top = THUMB_TOP + step * v.top as i32;
                cell(canvas, sheet, (sx, sy, THUMB_W, h), THUMB_X, top);
            }
            _ => {}
        }
    }
}

/// The delete mode's buttons in the bar, whose top is at `y`.
pub(crate) fn draw_delete_buttons(
    canvas: &mut Canvas,
    sheet: &Arc<Image>,
    ui: &Ui,
    v: View,
    records: &Records,
    y: i32,
) {
    let (xs, sy, size) = DELETE_SRC;
    for (k, id) in [ids::DELETE_MODE, ids::DELETE_ALL].into_iter().enumerate() {
        let chosen = k == 0 && v.delete_mode;
        let state = button_row(ui, id, enabled(v, records, id), chosen);
        let src = (xs[k], sy + size * state, size, size);
        cell(canvas, sheet, src, DELETE_X[k], y + DELETE_DOWN);
    }
}

/// The line shown in delete mode while the pointer is on nothing.
pub const DELETE_PROMPT: &str = "削除するデータを選択してください";

/// The help line of a control.
pub fn help(v: View, id: i32) -> Option<String> {
    let verb = if v.delete_mode {
        "削除"
    } else if v.saving {
        "セーブ"
    } else {
        "ロード"
    };
    Some(match id {
        0..=7 => {
            let i = entry(v, id)?;
            let n = match i {
                _ if i < MANUAL => format!("{:02}番の", i + 1),
                _ if i < MANUAL + QUICK => format!("クイックセーブ{:02}番の", i + 1 - MANUAL),
                _ => format!("オートセーブ{:02}番の", i + 1 - MANUAL - QUICK),
            };
            format!("{n}データを{verb}します")
        }
        ids::QUICK_BOX => format!(
            "最新のクイックセーブデータ{}{verb}します",
            if v.saving && !v.delete_mode {
                "に"
            } else {
                "を"
            }
        ),
        ids::AUTO_BOX if v.delete_mode => "オートセーブデータは削除できません".to_string(),
        ids::AUTO_BOX if v.saving => "オートセーブデータにはセーブできません".to_string(),
        ids::AUTO_BOX => "最新のオートセーブデータをロードします".to_string(),
        512..=521 => format!("セーブデータ{}番目に移動します", 10 * (id - ids::JUMP) + 1),
        522 => "クイックセーブのページに移動します".to_string(),
        523 => "オートセーブページに移動します".to_string(),
        ids::UP => "１つ上にスクロールします".to_string(),
        ids::DOWN => "１つ下にスクロールします".to_string(),
        ids::TRACK => "スクロールします".to_string(),
        ids::DELETE_MODE if v.delete_mode => "セーブデータ削除モードを終了します".to_string(),
        ids::DELETE_MODE => "セーブデータ削除モードを始めます".to_string(),
        ids::DELETE_ALL => "全セーブデータを削除します".to_string(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(saving: bool, top: usize) -> View {
        View {
            saving,
            delete_mode: false,
            top,
        }
    }

    #[test]
    fn a_row_of_the_list_is_two_slots() {
        assert_eq!(entry(view(true, 0), 1), Some(1));
        assert_eq!(entry(view(true, 46), 7), Some(99));
        assert_eq!(entry(view(false, 56), 7), Some(119));
        assert_eq!(first_top(Some(11), true), 3);
        assert_eq!(first_top(Some(99), true), 46);
        assert_eq!(first_top(None, false), 0);
        assert_eq!(jump_top(9, true), Some(45));
        assert_eq!(jump_top(10, false), Some(50));
        assert_eq!(jump_top(11, false), Some(55));
        assert_eq!(jump_top(11, true), None);
    }

    #[test]
    fn the_thumb_drags_by_ten_and_nine_pixels() {
        assert_eq!(top_at(70 + 46 * 10, 70, true), 46);
        assert_eq!(top_at(70 + 56 * 9 + 5, 70, false), 56);
        assert_eq!(top_at(0, 70, false), 0);
        // Grabbed 5 pixels down the thumb.
        let v = view(true, 2);
        assert_eq!(top_at(95 + 10, grab(95, v), true), 3);
    }
}

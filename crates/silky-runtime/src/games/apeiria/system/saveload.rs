//! The save and load page: a list of four rows over 100 manual saves, ten
//! quick saves and ten auto saves, the newest quick and auto save in boxes
//! above it, jumps, a scroll bar and the delete mode.

use std::sync::Arc;

use chrono::{Local, TimeZone};
use silky_format::akb::Image;
use silky_format::area::Area;

use super::tables::{Figures, SaveGeometry};
use super::{button_row, cell, letters};
use crate::canvas::Canvas;
use crate::save::Saves;
use crate::screens::Action;
use crate::text::TextRenderer;
use crate::ui::{Button, State, Ui};

/// Manual saves in the list.
pub const MANUAL: usize = 100;
/// Quick saves, then auto saves, after them.
pub const QUICK: usize = 10;
pub const AUTO: usize = 10;
pub const TOTAL: usize = MANUAL + QUICK + AUTO;
/// The rows on screen and the entries in each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grid {
    pub rows: usize,
    pub columns: usize,
}

/// Size of a thumbnail in the list.
pub const THUMB: (u32, u32) = (190, 106);

pub mod ids {
    /// The entries on screen, from 0.
    pub const ROW: i32 = 0;
    pub const LAST_ROW: i32 = 255;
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

/// The slot of list entry `i`.
pub fn slot_name(i: usize) -> String {
    if i < MANUAL {
        format!("save{:03}", i + 1)
    } else if i < MANUAL + QUICK {
        Saves::quick_slot((i - MANUAL + 1) as u32)
    } else {
        format!("auto{:02}", i + 1 - MANUAL - QUICK)
    }
}

/// The list entry's number within its kind, from 1.
pub(crate) fn number(i: usize) -> usize {
    match i {
        _ if i < MANUAL => i + 1,
        _ if i < MANUAL + QUICK => i + 1 - MANUAL,
        _ => i + 1 - MANUAL - QUICK,
    }
}

/// What an entry holds.
pub struct Record {
    pub saved_at: u64,
    pub memo: String,
    pub thumb: Option<Arc<Image>>,
}

/// The entries as read from the saves.
pub struct Records {
    list: Vec<Option<Record>>,
    /// The newest manual save: its row is marked.
    newest_manual: Option<usize>,
}

impl Default for Records {
    fn default() -> Self {
        Self {
            list: (0..TOTAL).map(|_| None).collect(),
            newest_manual: None,
        }
    }
}

impl Records {
    pub fn read(saves: &Saves) -> Self {
        let mut r = Self::default();
        // Newest first.
        for slot in saves.list() {
            let Some(i) = (0..TOTAL).find(|&i| slot_name(i) == slot) else {
                continue;
            };
            let Ok(file) = saves.read(&slot) else {
                continue;
            };
            if r.newest_manual.is_none() && i < MANUAL {
                r.newest_manual = Some(i);
            }
            r.list[i] = Some(Record {
                saved_at: file.saved_at,
                memo: file.comment,
                thumb: saves.thumb(&slot).map(Arc::new),
            });
        }
        r
    }

    pub fn get(&self, i: usize) -> Option<&Record> {
        self.list.get(i)?.as_ref()
    }

    pub fn any(&self) -> bool {
        self.list.iter().any(Option::is_some)
    }

    /// The list opens at the newest manual save.
    pub fn newest_manual(&self) -> Option<usize> {
        self.newest_manual
    }
}

/// The last first-row of a list: the save page lists the manual saves only.
pub fn max_top(g: Grid, saving: bool) -> usize {
    (if saving { MANUAL } else { TOTAL }) / g.columns - g.rows
}

/// The first row the list opens with, the newest manual save in view.
pub fn open_top(g: Grid, saving: bool, newest: Option<usize>) -> usize {
    let row = newest.unwrap_or(0) / g.columns;
    // The list of two columns has a row or two before it.
    let before = if g.columns > 1 { 2 } else { 0 };
    row.saturating_sub(before).min(max_top(g, saving))
}

/// The first row a jump goes to; the quick and auto jumps are off while
/// saving.
pub fn jump_top(g: Grid, k: usize, saving: bool) -> Option<usize> {
    match k {
        0..=9 => Some((10 * k / g.columns).min(max_top(g, saving))),
        10 | 11 if !saving => Some((MANUAL + 10 * (k - 10)) / g.columns),
        _ => None,
    }
}

/// What the page is showing.
#[derive(Debug, Clone, Copy)]
pub struct View {
    pub grid: Grid,
    pub saving: bool,
    pub delete_mode: bool,
    pub top: usize,
}

/// The entry of the quick or auto box.
pub(crate) fn box_entry(id: i32) -> usize {
    match id {
        ids::QUICK_BOX => MANUAL,
        _ => MANUAL + QUICK,
    }
}

/// The entry under a row or box.
pub fn entry(v: View, id: i32) -> Option<usize> {
    match id {
        ids::QUICK_BOX | ids::AUTO_BOX => Some(box_entry(id)),
        _ => {
            let row = usize::try_from(id - ids::ROW).ok()?;
            (row < v.grid.rows * v.grid.columns).then_some(v.top * v.grid.columns + row)
        }
    }
}

/// Whether a control does anything.
pub fn enabled(v: View, records: &Records, id: i32) -> bool {
    let filled = |i: usize| records.get(i).is_some();
    match id {
        0..=ids::LAST_ROW => match v.delete_mode || !v.saving {
            true => entry(v, id).is_some_and(filled),
            false => entry(v, id).is_some(),
        },
        ids::QUICK_BOX => match v.delete_mode || !v.saving {
            true => filled(MANUAL),
            false => true,
        },
        ids::AUTO_BOX => !v.delete_mode && !v.saving && filled(MANUAL + QUICK),
        512..=523 => jump_top(v.grid, (id - ids::JUMP) as usize, v.saving).is_some(),
        ids::UP => v.top > 0,
        ids::DOWN => v.top < max_top(v.grid, v.saving),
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
            if let Some(t) = jump_top(v.grid, (id - ids::JUMP) as usize, v.saving) {
                v.top = t;
            }
        }
        ids::DELETE_MODE => v.delete_mode ^= true,
        ids::DELETE_ALL => return Click::Ask(Action::DeleteAll),
        ids::QUICK_BOX if v.saving && !v.delete_mode => return Click::QuickSave,
        _ => {
            let Some(i) = entry(*v, id) else {
                return Click::Show;
            };
            let slot = slot_name(i);
            return Click::Ask(if v.delete_mode {
                Action::Delete(slot)
            } else if !v.saving {
                Action::Load(slot)
            } else if records.get(i).is_some() {
                Action::Save(Some(slot))
            } else {
                Action::SaveNew(slot)
            });
        }
    }
    Click::Show
}

// The scroll thumb.
const THUMB_X: i32 = 1217;
/// The track under the thumb.
const TRACK: (u32, u32, u32, u32) = (1612, 217, 55, 524);
const TRACK_AT: (i32, i32) = (1213, 124);
const TRACK_TOP: i32 = 131;
const TRACK_ROOM: usize = 419;

/// The thumb's length and its pixels per row.
fn thumb_size(g: Grid, saving: bool) -> (i32, i32) {
    let max = max_top(g, saving);
    (97 + (TRACK_ROOM % max) as i32, (TRACK_ROOM / max) as i32)
}

/// The first row for a pointer at `y` on the track.
pub fn top_at(g: Grid, y: i32, saving: bool) -> usize {
    let (len, step) = thumb_size(g, saving);
    let at = (y - TRACK_TOP - len / 2).max(0);
    (((at + step / 2) / step.max(1)) as usize).min(max_top(g, saving))
}

// Cells of the sheet and places on screen.
const ROW_SIZE: (u32, u32) = (808, 124);
const BOX_SIZE: (u32, u32) = (402, 124);
/// Row art: empty, saved, newest; three states each.
const ROW_EMPTY: u32 = 0;
const ROW_SAVED: u32 = 3;
const ROW_NEWEST: u32 = 6;
const ROW_THUMB: (i32, i32) = (12, 8);
const BIG_DIGIT: (u32, u32) = (57, 60);
const BIG_Y: u32 = 744;
/// Row-local places of the three figures of a row's number.
const NUMBER_X: [i32; 3] = [635, 684, 731];
const NUMBER_Y: i32 = 53;
const DATE_AT: (i32, i32) = (223, 17);
const TIME_Y: i32 = 14;
const MEMO: (i32, i32, u32, u32) = (238, 53, 240, 60);
const MEMO_SIZE: f32 = 30.0;
/// Baseline below the top of a memo line.
const MEMO_BASELINE: i32 = 26;
const WHITE: [u8; 4] = [255, 255, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const ORANGE: [u8; 4] = [255, 132, 0, 255];
const BOX_THUMB: [(i32, i32); 2] = [(286, 35), (691, 35)];
const BOX_DATE_Y: i32 = 54;
const BOX_TIME_Y: i32 = 53;
/// Laid over the auto box while it takes no click.
const DIM: [u8; 4] = [0, 0, 0, 110];
const ARROW_SRC_X: [u32; 2] = [1612, 1668];
const ARROW_SRC_Y: u32 = 97;
const ARROW: (u32, u32) = (56, 30);
const BUTTON_SRC_X: [u32; 2] = [1420, 1481];
const BUTTON_Y: u32 = 804;
const BUTTON: (u32, u32) = (61, 56);

/// Draws digits and separators from `x`.
fn figures(
    canvas: &mut Canvas,
    sheet: &Arc<Image>,
    f: &Figures,
    text: &str,
    (mut x, y): (i32, i32),
) {
    let (w, h) = f.size;
    for c in text.chars() {
        match c.to_digit(10) {
            Some(d) => {
                cell(canvas, sheet, (f.zero.0 + w * d, f.zero.1, w, h), x, y);
                x += f.advance;
            }
            None => {
                let src = (f.mark.0, f.mark.1, f.mark_width, h);
                cell(canvas, sheet, src, x + f.mark_dx, y);
                x += f.mark_advance;
            }
        }
    }
}

/// `yy/mm/dd` and `hh:mm:ss` of a time, local.
pub(crate) fn stamp(secs: u64) -> (String, String) {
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
        canvas.draw_scaled(
            thumb,
            x as f32,
            y as f32,
            THUMB.0 as f32 / thumb.width.max(1) as f32,
        );
    }
}

/// The text of a row's memo field: what was typed, or the number of a
/// quick or auto save.
pub fn memo_text(i: usize, record: &Record) -> String {
    match i {
        _ if i < MANUAL => record.memo.clone(),
        _ if i < MANUAL + QUICK => format!("クイックセーブ{:02}番", number(i)),
        _ => format!("オートセーブ{:02}番", number(i)),
    }
}

/// The memo's lines: eight full-width characters wide, two at most.
pub fn memo_lines(text: &str) -> Vec<String> {
    let mut lines = vec![String::new()];
    let mut used = 0;
    for c in text.chars() {
        let w = super::savenote::units(c);
        if used + w > 16 {
            if lines.len() == 2 {
                break;
            }
            lines.push(String::new());
            used = 0;
        }
        lines.last_mut().expect("one line").push(c);
        used += w;
    }
    lines.retain(|l| !l.is_empty());
    lines
}

pub(crate) struct Draw<'a> {
    pub geometry: &'a SaveGeometry,
    pub areas: &'a [Area],
    pub ui: &'a Ui,
    pub view: View,
    pub records: &'a Records,
}

pub(crate) fn draw(canvas: &mut Canvas, d: &Draw, sheet: &Arc<Image>, text: Option<&TextRenderer>) {
    let (v, records, g) = (d.view, d.records, d.geometry);
    for a in d.areas {
        let id = a.id;
        if id >= super::menu_ids::CONFIG {
            continue;
        }
        let on = enabled(v, records, id);
        let chosen = id == ids::DELETE_MODE && v.delete_mode;
        let state = button_row(d.ui, id, true, chosen);
        // Rows and boxes keep their art when they take no click.
        let art = match d.ui.state(Button::Screen(id), on, false) {
            State::Disabled => 0,
            s => (s as u32).min(2),
        };
        match id {
            0..=3 => {
                let Some(i) = entry(v, id) else { continue };
                let record = records.get(i);
                let base = match record {
                    None => ROW_EMPTY,
                    Some(_) if records.newest_manual == Some(i) => ROW_NEWEST,
                    Some(_) => ROW_SAVED,
                };
                let (w, h) = ROW_SIZE;
                cell(canvas, sheet, (0, (art + base) * h, w, h), a.left, a.top);
                let (letter, n) = match i {
                    _ if i < MANUAL => (None, number(i)),
                    _ if i < MANUAL + QUICK => (Some(865), number(i)),
                    _ => (Some(808), number(i)),
                };
                let glyph = |x: u32| (x, BIG_Y, BIG_DIGIT.0, BIG_DIGIT.1);
                let digit = |d: usize| glyph(923 + BIG_DIGIT.0 * d as u32);
                let figures_of = [
                    letter.map(glyph).unwrap_or_else(|| digit(n / 100 % 10)),
                    digit(n / 10 % 10),
                    digit(n % 10),
                ];
                for (src, x) in figures_of.into_iter().zip(NUMBER_X) {
                    cell(canvas, sheet, src, a.left + x, a.top + NUMBER_Y);
                }
                let Some(record) = record else { continue };
                if let Some(t) = &record.thumb {
                    draw_thumb(canvas, t, a.left + ROW_THUMB.0, a.top + ROW_THUMB.1);
                }
                let (date, time) = stamp(record.saved_at);
                let at = (a.left + DATE_AT.0, a.top + DATE_AT.1);
                figures(canvas, sheet, &g.date, &date, at);
                let at = (a.left + g.row_time_x, a.top + TIME_Y);
                figures(canvas, sheet, &g.time, &time, at);
                // The memo's field is black, under the text.
                let (mx, my, mw, mh) = MEMO;
                canvas.fill(a.left + mx, a.top + my, mw, mh, BLACK);
                let Some(tr) = text else { continue };
                let colour = match records.newest_manual == Some(i) {
                    true => ORANGE,
                    false => WHITE,
                };
                let lines = memo_lines(&memo_text(i, record));
                let top = a.top + my + mh as i32 - MEMO_SIZE as i32 * lines.len() as i32;
                for (k, line) in lines.iter().enumerate() {
                    let y = top + MEMO_SIZE as i32 * k as i32 + MEMO_BASELINE;
                    let at = ((a.left + mx) as f32, y as f32);
                    letters(tr, canvas, line, at, MEMO_SIZE, colour);
                }
            }
            ids::QUICK_BOX | ids::AUTO_BOX => {
                let k = (id - ids::QUICK_BOX) as usize;
                let record = records.get(box_entry(id));
                let x = match (k, record) {
                    (0, Some(_)) => g.quick_filled_x,
                    (0, None) => 1210,
                    _ => 808,
                };
                let filled = if record.is_some() { 372 } else { 0 };
                let (w, h) = BOX_SIZE;
                cell(canvas, sheet, (x, art * h + filled, w, h), a.left, a.top);
                if let Some(record) = record {
                    if let Some(t) = &record.thumb {
                        draw_thumb(canvas, t, BOX_THUMB[k].0, BOX_THUMB[k].1);
                    }
                    let (date, time) = stamp(record.saved_at);
                    let at = (g.box_date_x[k], BOX_DATE_Y);
                    figures(canvas, sheet, &g.small_date, &date, at);
                    let at = (g.box_time_x[k], BOX_TIME_Y);
                    figures(canvas, sheet, &g.small_time, &time, at);
                }
                if k == 1 && (v.saving || v.delete_mode) {
                    canvas.fill(a.left, a.top, w, h, DIM);
                }
            }
            512..=523 => {
                let k = (id - ids::JUMP) as u32;
                let s = if on { state } else { 3 };
                cell(
                    canvas,
                    sheet,
                    (808 + 51 * k, BUTTON_Y + 46 * s, 51, 46),
                    a.left,
                    a.top,
                );
            }
            ids::UP | ids::DOWN => {
                let k = (id - ids::UP) as usize;
                let s = if on { state } else { 3 };
                let (w, h) = ARROW;
                let src = (ARROW_SRC_X[k], ARROW_SRC_Y + h * s, w, h);
                cell(canvas, sheet, src, a.left, a.top);
            }
            ids::DELETE_MODE | ids::DELETE_ALL => {
                let k = (id - ids::DELETE_MODE) as usize;
                let s = if on { state } else { 3 };
                let (w, h) = BUTTON;
                let src = (BUTTON_SRC_X[k], BUTTON_Y + h * s, w, h);
                cell(canvas, sheet, src, a.left, a.top);
            }
            _ => {}
        }
    }
    cell(canvas, sheet, TRACK, TRACK_AT.0, TRACK_AT.1);
    // The thumb: a cap, a repeated middle line and a foot.
    let s = button_row(d.ui, ids::TRACK, true, false).min(2);
    let x = 1612 + 47 * s;
    let (len, step) = thumb_size(v.grid, v.saving);
    let top = TRACK_TOP + step * v.top.min(max_top(v.grid, v.saving)) as i32;
    cell(canvas, sheet, (x, 0, 47, 48), THUMB_X, top);
    for y in 48..len - 48 {
        cell(canvas, sheet, (x, 48, 47, 1), THUMB_X, top + y);
    }
    cell(canvas, sheet, (x, 49, 47, 48), THUMB_X, top + len - 48);
}

/// The help line of a control.
pub fn help(v: View, id: i32) -> Option<String> {
    let line = match id {
        0..=ids::LAST_ROW => {
            let i = entry(v, id)?;
            let kind = match i {
                _ if i < MANUAL => "",
                _ if i < MANUAL + QUICK => "クイックセーブ",
                _ => "オートセーブ",
            };
            let does = match (v.delete_mode, v.saving) {
                (true, _) => "削除します",
                (false, true) => "セーブします",
                (false, false) => "ロードします",
            };
            return Some(format!("{kind}{:02}番のデータを{does}", number(i)));
        }
        ids::QUICK_BOX => match (v.delete_mode, v.saving) {
            (true, _) => "最新のクイックセーブデータを削除します",
            (false, true) => "最新のクイックセーブデータにセーブします",
            (false, false) => "最新のクイックセーブデータをロードします",
        },
        ids::AUTO_BOX => match (v.delete_mode, v.saving) {
            (true, _) => "オートセーブデータは削除できません",
            (false, true) => "オートセーブデータにはセーブできません",
            (false, false) => "最新のオートセーブデータをロードします",
        },
        512..=521 => {
            let n = (id - ids::JUMP) * 10 + 1;
            return Some(format!("セーブデータ{n}番目に移動します"));
        }
        522 => "クイックセーブのページに移動します",
        523 => "オートセーブページに移動します",
        ids::UP => "１つ上にスクロールします",
        ids::DOWN => "１つ下にスクロールします",
        ids::TRACK => "スクロールします",
        ids::DELETE_MODE if v.delete_mode => "セーブデータ削除モードを終了します",
        ids::DELETE_MODE => "セーブデータ削除モードを始めます",
        ids::DELETE_ALL => "全セーブデータを削除します",
        _ => return None,
    };
    Some(line.to_string())
}

/// The line shown in delete mode while the pointer is on nothing.
pub const DELETE_PROMPT: &str = "削除するデータを選択してください";

#[cfg(test)]
mod tests {
    use super::*;

    fn with(entries: &[usize]) -> Records {
        let mut r = Records::default();
        for &i in entries {
            r.list[i] = Some(Record {
                saved_at: 0,
                memo: String::new(),
                thumb: None,
            });
        }
        r
    }

    const LIST: Grid = Grid {
        rows: 4,
        columns: 1,
    };
    const PAIRS: Grid = Grid {
        rows: 4,
        columns: 2,
    };

    fn view(saving: bool, top: usize) -> View {
        View {
            grid: LIST,
            saving,
            delete_mode: false,
            top,
        }
    }

    #[test]
    fn entries_name_their_slots() {
        assert_eq!(slot_name(0), "save001");
        assert_eq!(slot_name(99), "save100");
        assert_eq!(slot_name(100), "quick");
        assert_eq!(slot_name(109), "quick10");
        assert_eq!(slot_name(110), "auto01");
        assert_eq!(slot_name(119), "auto10");
    }

    #[test]
    fn rows_and_boxes_ask_by_mode() {
        let r = with(&[1, 100, 110]);
        let mut v = view(true, 0);
        assert_eq!(
            click(&mut v, &r, 0),
            Click::Ask(Action::SaveNew("save001".into()))
        );
        assert_eq!(
            click(&mut v, &r, 1),
            Click::Ask(Action::Save(Some("save002".into())))
        );
        assert_eq!(click(&mut v, &r, ids::QUICK_BOX), Click::QuickSave);
        assert_eq!(click(&mut v, &r, ids::AUTO_BOX), Click::Show);
        let mut v = view(false, 0);
        assert_eq!(click(&mut v, &r, 0), Click::Show);
        assert_eq!(
            click(&mut v, &r, ids::AUTO_BOX),
            Click::Ask(Action::Load("auto01".into()))
        );
        click(&mut v, &r, ids::DELETE_MODE);
        assert_eq!(
            click(&mut v, &r, ids::QUICK_BOX),
            Click::Ask(Action::Delete("quick".into()))
        );
        assert!(!enabled(v, &r, ids::AUTO_BOX));
        assert!(!enabled(v, &r, ids::DELETE_ALL));
    }

    #[test]
    fn jumps_and_scrolling_stay_in_the_list() {
        assert_eq!(jump_top(LIST, 9, true), Some(90));
        assert_eq!(jump_top(LIST, 10, true), None);
        assert_eq!(jump_top(LIST, 10, false), Some(100));
        assert_eq!(jump_top(LIST, 11, false), Some(110));
        assert_eq!(max_top(LIST, true), 96);
        assert_eq!(max_top(LIST, false), 116);
        assert_eq!(thumb_size(LIST, true), (132, 4));
        assert_eq!(thumb_size(LIST, false), (168, 3));
        assert_eq!(top_at(LIST, 0, false), 0);
        assert_eq!(top_at(LIST, 800, false), 116);
        assert_eq!(top_at(LIST, 131 + 66 + 4 * 30, true), 30);
    }

    #[test]
    fn two_columns_scroll_by_pairs() {
        assert_eq!(max_top(PAIRS, true), 46);
        assert_eq!(max_top(PAIRS, false), 56);
        assert_eq!(jump_top(PAIRS, 9, true), Some(45));
        assert_eq!(jump_top(PAIRS, 10, false), Some(50));
        assert_eq!(jump_top(PAIRS, 11, false), Some(55));
        assert_eq!(open_top(PAIRS, true, Some(3)), 0);
        assert_eq!(open_top(PAIRS, true, Some(11)), 3);
        assert_eq!(open_top(PAIRS, true, Some(99)), 46);
        assert_eq!(open_top(LIST, true, Some(99)), 96);
        let mut v = view(true, 3);
        v.grid = PAIRS;
        assert_eq!(entry(v, 7), Some(13));
        assert_eq!(entry(v, 8), None);
    }

    #[test]
    fn memos_wrap_at_eight_full_width_characters() {
        assert_eq!(memo_lines("あいうえおかきくけ"), ["あいうえおかきく", "け"]);
        assert_eq!(memo_lines(&"a".repeat(40)).len(), 2);
        assert!(memo_lines("").is_empty());
    }
}

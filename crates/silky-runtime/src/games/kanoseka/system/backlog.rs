//! The backlog: three messages with a voice button, a mark and a JUMP
//! button each, the scroll track and the buttons beside it. It is a page like
//! the others, with the bar along the bottom.

use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::area::Area;

use crate::canvas::Canvas;
use crate::games::apeiria::system::{backlog as family, button_row, cell, LogScreen};
use crate::screens::LogEntry;
use crate::text::TextRenderer;
use crate::ui::Ui;

pub const ROWS: usize = 3;
const PITCH: i32 = 207;

pub mod ids {
    /// Rows `0..3`: the text, and the voice button under the same id.
    pub const ROW: i32 = 0;
    pub const CHECK: i32 = 512;
    pub const JUMP: i32 = 768;
    pub const UP: i32 = 1024;
    pub const DOWN: i32 = 1025;
    pub const TRACK: i32 = 1026;
    pub const PAGE_UP: i32 = 1280;
    pub const PAGE_DOWN: i32 = 1281;
    pub const PLAY_MARKED: i32 = 1536;
}

/// The furthest back the list goes.
pub fn max_back(len: usize) -> usize {
    len.saturating_sub(ROWS)
}

/// The entry of a row, oldest at the top and the newest at the bottom.
pub fn entry(back: usize, len: usize, row: usize) -> Option<usize> {
    family::entry(ROWS, back, len, row)
}

// The thumb: left, its lowest top and how far it runs.
const THUMB_X: i32 = 1095;
const THUMB_LOW: i32 = 535;
const THUMB_RUN: i32 = 466;
const THUMB: (u32, u32, u32) = (162, 28, 88);
/// The pointer's height at the newest message.
const DRAG_LOW: i32 = 583;

fn thumb_top(back: usize, max: usize) -> i32 {
    THUMB_LOW - back as i32 * THUMB_RUN / max.max(1) as i32
}

/// How far back a pointer at `y` on the track is.
pub fn back_at(y: i32, max: usize) -> usize {
    let at = (DRAG_LOW - y).clamp(0, THUMB_RUN) as usize;
    (at * max * 10 / THUMB_RUN as usize + 5) / 10
}

/// Whether a control does anything.
pub fn enabled(back: usize, log: &[LogEntry], id: i32) -> bool {
    let len = log.len();
    let at = |first: i32| {
        let row = (id - first) as usize;
        entry(back, len, row).and_then(|i| log.get(i))
    };
    match id {
        0..=2 => at(ids::ROW).is_some_and(|e| e.voice.is_some()),
        512..=514 => at(ids::CHECK).is_some_and(|e| e.voice.is_some()),
        768..=770 => at(ids::JUMP).is_some(),
        ids::UP | ids::PAGE_UP => back < max_back(len),
        ids::DOWN | ids::PAGE_DOWN => back > 0,
        ids::TRACK => max_back(len) > 0,
        ids::PLAY_MARKED => log.iter().any(|e| e.marked),
        _ => false,
    }
}

/// The text's left, the top of a row's first line, from line to line, and
/// the baseline in a line.
const TEXT_X: f32 = 137.0;
const TEXT_TOP: f32 = 41.0;
const LINE: f32 = 36.0;
const BASELINE: f32 = 22.0;
const SIZE: f32 = 24.0;
const ADVANCE: f32 = 28.0 / 24.0;
const WHITE: [u8; 4] = [255, 255, 255, 255];
/// The message whose voice is heard.
const BLUE: [u8; 4] = [0, 0, 255, 255];

/// Cells of the sheet: left and size; the states are one under another.
const VOICE: (u32, u32) = (996, 102);
const CHECK: (u32, u32) = (362, 32);
const JUMP: (u32, u32, u32) = (286, 76, 38);
const ARROW_X: [u32; 2] = [222, 254];
const ARROW: u32 = 32;
const PAGE_X: [u32; 2] = [0, 81];
const PAGE: (u32, u32) = (81, 57);
const PLAY: (u32, u32) = (394, 102);

pub(crate) struct Draw<'a> {
    pub areas: &'a [Area],
    pub ui: &'a Ui,
    pub screen: &'a LogScreen,
    pub log: &'a [LogEntry],
    /// The voice of [`LogScreen::playing`] is heard.
    pub voice_playing: bool,
    pub marked_playing: bool,
}

pub(crate) fn draw(canvas: &mut Canvas, d: &Draw, sheet: &Arc<Image>, text: Option<&TextRenderer>) {
    let (s, log) = (d.screen, d.log);
    if let Some(tr) = text {
        for row in 0..ROWS {
            let Some(i) = entry(s.back, log.len(), row) else {
                continue;
            };
            let e = &log[i];
            let colour = match d.voice_playing && s.playing == Some(i) {
                true => BLUE,
                false => WHITE,
            };
            let mut base = TEXT_TOP + (PITCH * row as i32) as f32 + BASELINE;
            tr.with_wide_advance(ADVANCE, |tr| {
                if let Some(name) = &e.speaker_name {
                    tr.draw_bold_outlined(canvas, name, TEXT_X, base, SIZE, colour);
                    base += LINE;
                }
                let lines = family::wrap(&e.text, |c| tr.advance(c, SIZE));
                for line in lines.iter().take(4) {
                    tr.draw_bold_outlined(canvas, line, TEXT_X, base, SIZE, colour);
                    base += LINE;
                }
            });
        }
    }
    for a in d.areas {
        let id = a.id;
        if id >= super::menu::ids::CONFIG {
            continue;
        }
        let on = enabled(s.back, log, id);
        let chosen = id == ids::PLAY_MARKED && d.marked_playing;
        let state = button_row(d.ui, id, on, chosen);
        // The hit areas of the rows are 208 apart, a pixel more than the rows.
        let row = if id < ids::UP { id & 0xff } else { 0 };
        let (x, y) = (a.left, a.top - row);
        match id {
            // Each row's text has its area too: the voice button is the
            // smaller one.
            0..=2 if on && a.width() == VOICE.1 => {
                let (sx, size) = VOICE;
                cell(canvas, sheet, (sx, size * state, size, size), x, y);
            }
            512..=514 if on => {
                let marked = entry(s.back, log.len(), (id - ids::CHECK) as usize)
                    .is_some_and(|i| log[i].marked);
                let row = if marked { 3 } else { state };
                let (sx, size) = CHECK;
                cell(canvas, sheet, (sx, size * row, size, size), x, y);
            }
            768..=770 if on => {
                let (sx, w, h) = JUMP;
                cell(canvas, sheet, (sx, h * state, w, h), x, y);
            }
            ids::UP | ids::DOWN => {
                let sx = ARROW_X[(id - ids::UP) as usize];
                cell(canvas, sheet, (sx, ARROW * state, ARROW, ARROW), x, y);
            }
            ids::PAGE_UP | ids::PAGE_DOWN => {
                let sx = PAGE_X[(id - ids::PAGE_UP) as usize];
                let (w, h) = PAGE;
                cell(canvas, sheet, (sx, h * state, w, h), x, y);
            }
            ids::TRACK if on => {
                let (sx, w, h) = THUMB;
                let row = state.min(2);
                let top = thumb_top(s.back, max_back(log.len()));
                cell(canvas, sheet, (sx, h * row, w, h), THUMB_X, top);
            }
            ids::PLAY_MARKED => {
                let (sx, size) = PLAY;
                cell(canvas, sheet, (sx, size * state, size, size), x, y);
            }
            _ => {}
        }
    }
}

/// The help line of a control.
pub fn help(id: i32) -> Option<&'static str> {
    Some(match id {
        0..=2 => "音声を再生します",
        512..=514 => "連続音声再生したい履歴をチェックします",
        768..=770 => "この履歴の箇所からゲームを再開します",
        ids::UP => "１個前の履歴を表示します",
        ids::DOWN => "１個次の履歴を表示します",
        ids::TRACK => "履歴をスクロールします",
        ids::PAGE_UP => "１ページ分前の履歴を表示します",
        ids::PAGE_DOWN => "１ページ分後の履歴を表示します",
        ids::PLAY_MARKED => "チェックを付けた音声を連続再生します",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thumb_runs_466_pixels() {
        assert_eq!(thumb_top(0, 7), 535);
        assert_eq!(thumb_top(7, 7), 69);
        assert_eq!(back_at(583, 7), 0);
        assert_eq!(back_at(117, 7), 7);
        assert_eq!(back_at(700, 7), 0);
    }
}

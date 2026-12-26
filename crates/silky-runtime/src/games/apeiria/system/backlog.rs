//! The backlog: a full screen of three messages, and a window over the
//! game picture with one. Both count back from the newest message.

use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::area::Area;

use super::tables::LogGeometry;
use super::{button_row, cell, LogScreen};
use crate::canvas::Canvas;
use crate::games::butterflyseeker::window::wrap as message_lines;
use crate::screens::LogEntry;
use crate::text::TextRenderer;
use crate::ui::Ui;

/// Messages of the full screen.
pub const ROWS: usize = 3;
/// Rows of the full screen are this far apart.
const PITCH: i32 = 207;

/// Ids of the full screen (`backlog00.area`).
pub mod ids {
    /// Row `0..3`, from the top: its text and its voice button.
    pub const ROW: i32 = 0;
    pub const CHECK: i32 = 512;
    /// To the window backlog at this message.
    pub const TO_WINDOW: i32 = 768;
    pub const UP: i32 = 1024;
    pub const DOWN: i32 = 1025;
    pub const TRACK: i32 = 1026;
    pub const PAGE_UP: i32 = 1280;
    pub const PAGE_DOWN: i32 = 1281;
    pub const PLAY_MARKED: i32 = 1536;
    pub const CLOSE: i32 = 3840;
}

/// Ids of the window (`backlogwnd.area`).
pub mod window_ids {
    pub const VOICE: i32 = 0;
    pub const TO_FULL: i32 = 1;
    pub const LOOP: i32 = 2;
    pub const AUTO_PLAY: i32 = 3;
    pub const CLOSE: i32 = 4;
    pub const UP: i32 = 256;
    pub const DOWN: i32 = 257;
    pub const TRACK: i32 = 258;
    pub const HIDE: i32 = 1024;
}

/// The furthest back a log of `len` messages goes.
pub fn max_back(rows: usize, len: usize) -> usize {
    len.saturating_sub(rows)
}

/// The message shown in row `row` (0 at the top) with the newest of the
/// screen `back` from the newest. A short log leaves the upper rows empty.
pub fn entry(rows: usize, back: usize, len: usize, row: usize) -> Option<usize> {
    (len + row).checked_sub(back + rows).filter(|&i| i < len)
}

/// Moves `d` messages towards the newest (negative: older).
pub fn scroll(screen: &mut LogScreen, d: isize, len: usize) {
    let max = screen.max_back(len) as isize;
    screen.back = (screen.back as isize - d).clamp(0, max) as usize;
}

/// The window's thumb at its lowest; the full screen's is in the tables.
pub const WINDOW_THUMB_LOW: i32 = 521;
const TRACK_ROOM: i32 = 419;

/// Top of the thumb whose lowest place is `low`.
pub fn thumb_top(back: usize, max: usize, low: i32) -> i32 {
    low - (back.min(max) as i32 * TRACK_ROOM) / max.max(1) as i32
}

/// How far back for a pointer at `y` on the track.
pub fn back_at(y: i32, max: usize, low: i32) -> usize {
    let up = (low + THUMB.2 as i32 / 2 - y).clamp(0, TRACK_ROOM);
    (up as f32 * max as f32 / TRACK_ROOM as f32).round() as usize
}

pub(crate) fn voiced(log: &[LogEntry], i: Option<usize>) -> bool {
    i.and_then(|i| log.get(i))
        .is_some_and(|e| e.voice.is_some())
}

/// Whether a control does anything.
pub fn enabled(s: &LogScreen, log: &[LogEntry], id: i32) -> bool {
    let len = log.len();
    let max = s.max_back(len);
    let at = |row: i32| entry(s.rows, s.back, len, row.max(0) as usize);
    if s.window {
        use window_ids::*;
        return match id {
            VOICE => voiced(log, at(0)),
            UP => s.back < max,
            DOWN => s.back > 0,
            TRACK => max > 0,
            TO_FULL | LOOP | AUTO_PLAY | CLOSE | HIDE => true,
            _ => false,
        };
    }
    use ids::*;
    match id {
        0..=255 => at(id - ROW).is_some(),
        512..=767 => voiced(log, at(id - CHECK)),
        768..=1023 => at(id - TO_WINDOW).is_some(),
        UP | PAGE_UP => s.back < max,
        DOWN | PAGE_DOWN => s.back > 0,
        TRACK => max > 0,
        PLAY_MARKED => log.iter().any(|e| e.marked && e.voice.is_some()),
        CLOSE => true,
        _ => false,
    }
}

// Cells of `log_p`.
const CHECK: (u32, u32) = (667, 34);
const CHECK_Y: i32 = 177;
const ARROW_X: [u32; 2] = [162, 218];
const ARROW_Y: u32 = 97;
const ARROW: (u32, u32) = (56, 30);
const TRACK_ART: (u32, u32, u32, u32) = (701, 0, 55, 524);
const TRACK_AT: (i32, i32) = (1100, 98);
const THUMB: (u32, u32, u32) = (162, 47, 97);
const BUTTON: (u32, u32) = (88, 71);
const PAGE_X: [u32; 2] = [303, 391];
const CLOSE_X: u32 = 479;
const PLAY: (u32, u32) = (567, 100);
const NAME_AT: (f32, f32) = (174.0, 31.0);
const TEXT_X: f32 = 168.0;
const WHITE: [u8; 4] = [255, 255, 255, 255];
/// A message while its voice plays.
const BLUE: [u8; 4] = [0, 0, 255, 255];
/// The messages are drawn as the message window draws them.
const SIZE: f32 = 24.0;
const ADVANCE: f32 = 28.0 / 24.0;
const WIDTH: f32 = 30.0 * 28.0;
/// Baseline below the top of a line.
const BASELINE: f32 = 22.0;

// Cells of `log_message_p`.
const BAND: (i32, i32, u32, u32) = (0, 508, 1280, 212);
const W_VOICE: (u32, u32) = (424, 100);
const ICON: (u32, u32) = (424, 40);
const ICON_X: [u32; 4] = [100, 140, 180, 220];
const HIDE_X: u32 = 260;
const W_ARROW_X: [u32; 2] = [300, 346];
const W_ARROW_Y: u32 = 521;
const W_ARROW: (u32, u32) = (46, 30);
const W_TRACK_ART: (u32, u32, u32, u32) = (1432, 0, 45, 524);
const W_TRACK_AT: (i32, i32) = (1224, 97);
const W_THUMB: (u32, u32, u32, u32) = (300, 424, 37, 97);
const W_THUMB_X: i32 = 1228;
/// The speaker's line; the message is under it, whether or not there is one.
const W_TEXT_AT: (f32, f32) = (179.0, 530.0);

/// What both screens are drawn from.
pub(crate) struct Draw<'a> {
    pub geometry: &'a LogGeometry,
    pub areas: &'a [Area],
    pub ui: &'a Ui,
    pub screen: &'a LogScreen,
    pub log: &'a [LogEntry],
    /// The voice of [`LogScreen::playing`] is still heard.
    pub voice_playing: bool,
    pub marked_playing: bool,
    /// The window's loop and auto play switches.
    pub voice_loop: bool,
    pub voice_auto: bool,
}

/// A message's lines, broken as the message window breaks them.
pub(crate) fn wrap(text: &str, advance: impl Fn(char) -> f32) -> Vec<String> {
    let (text, _) = silky_vm::split_ruby(text);
    text.split('\n')
        .flat_map(|para| message_lines(para, WIDTH, &advance))
        .collect()
}

impl Draw<'_> {
    /// A message's text from the top of its cell.
    fn message(&self, canvas: &mut Canvas, tr: &TextRenderer, i: usize, (x, y): (f32, f32)) {
        let e = &self.log[i];
        let colour = match self.voice_playing && self.screen.playing == Some(i) {
            true => BLUE,
            false => WHITE,
        };
        tr.with_wide_advance(ADVANCE, |tr| {
            for (k, line) in wrap(&e.text, |c| tr.advance(c, SIZE))
                .iter()
                .take(4)
                .enumerate()
            {
                let base = y + BASELINE + self.geometry.line * k as f32;
                tr.draw_bold_outlined(canvas, line, x, base, SIZE, colour);
            }
        });
    }

    /// The speaker's name, a line of its own.
    fn name(&self, canvas: &mut Canvas, tr: &TextRenderer, i: usize, (x, y): (f32, f32)) {
        if let Some(name) = &self.log[i].speaker_name {
            tr.draw_bold_outlined(canvas, name, x, y + BASELINE, SIZE, WHITE);
        }
    }
}

/// The full screen, over its background.
pub(crate) fn draw_full(
    canvas: &mut Canvas,
    d: &Draw,
    sheet: &Arc<Image>,
    text: Option<&TextRenderer>,
) {
    let (s, log, g) = (d.screen, d.log, d.geometry);
    if g.track {
        cell(canvas, sheet, TRACK_ART, TRACK_AT.0, TRACK_AT.1);
    }
    for row in 0..ROWS {
        let Some(i) = entry(ROWS, s.back, log.len(), row) else {
            continue;
        };
        let top = PITCH * row as i32;
        let r = row as i32;
        if log[i].voice.is_some() {
            let st = button_row(d.ui, ids::ROW + r, true, false).min(2);
            let (x, y, size) = g.voice;
            cell(canvas, sheet, (0, size * st, size, size), x, y + top);
            let st = match log[i].marked {
                true => 2,
                false => button_row(d.ui, ids::CHECK + r, true, false).min(1),
            };
            let src = (CHECK.0, CHECK.1 * st, CHECK.1, CHECK.1);
            cell(canvas, sheet, src, g.check_x, CHECK_Y + top);
        }
        let st = button_row(d.ui, ids::TO_WINDOW + r, true, false).min(2);
        let (x, y, size, src_x) = g.to_window;
        cell(canvas, sheet, (src_x, size * st, size, size), x, y + top);
        if let Some(tr) = text {
            d.name(canvas, tr, i, (NAME_AT.0, NAME_AT.1 + top as f32));
            d.message(canvas, tr, i, (TEXT_X, g.text_top + top as f32));
        }
    }
    for a in d.areas {
        let id = a.id;
        let state = |chosen| button_row(d.ui, id, enabled(s, log, id), chosen);
        let (x, w, h) = match id {
            ids::UP | ids::DOWN => {
                let k = (id - ids::UP) as usize;
                (ARROW_X[k], ARROW.0, ARROW.1)
            }
            ids::PAGE_UP | ids::PAGE_DOWN => {
                let k = (id - ids::PAGE_UP) as usize;
                (PAGE_X[k], BUTTON.0, BUTTON.1)
            }
            ids::PLAY_MARKED => (PLAY.0, PLAY.1, PLAY.1),
            ids::CLOSE => (CLOSE_X, BUTTON.0, BUTTON.1),
            _ => continue,
        };
        let y0 = match id {
            ids::UP | ids::DOWN => ARROW_Y,
            _ => 0,
        };
        let st = state(id == ids::PLAY_MARKED && d.marked_playing);
        let (left, top) = match id {
            ids::UP | ids::DOWN => (g.arrow_x, g.arrow_y[(id - ids::UP) as usize]),
            _ => (a.left, a.top),
        };
        cell(canvas, sheet, (x, y0 + h * st, w, h), left, top);
    }
    let max = max_back(ROWS, log.len());
    let st = button_row(d.ui, ids::TRACK, true, false).min(2);
    let (x, w, h) = THUMB;
    cell(
        canvas,
        sheet,
        (x + w * st, 0, w, h),
        g.thumb.0,
        thumb_top(s.back, max, g.thumb.1),
    );
}

/// The window's band: the window colour (0 to 1 each) darkened by the sheet's
/// gradient, which is also its mask, at the window's opacity.
fn band(sheet: &Image, colour: [f32; 3], opacity: f32) -> Image {
    let (w, h) = (BAND.2.min(sheet.width), BAND.3.min(sheet.height));
    let opacity = opacity.clamp(0.0, 1.0);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let row = (y * sheet.width * 4) as usize;
        for p in sheet.rgba[row..row + w as usize * 4].chunks_exact(4) {
            let a = f32::from(p[3]) / 255.0;
            for c in 0..3 {
                let own = colour[c].clamp(0.0, 1.0) * 255.0;
                rgba.push((own * (1.0 - a) + f32::from(p[c]) * a) as u8);
            }
            rgba.push((f32::from(p[3]) * opacity) as u8);
        }
    }
    Image {
        width: w,
        height: h,
        rgba,
    }
}

/// The window, over the game picture drawn without its message window.
pub(crate) fn draw_window(
    canvas: &mut Canvas,
    d: &Draw,
    sheet: &Arc<Image>,
    (colour, opacity): ([f32; 3], f32),
    text: Option<&TextRenderer>,
) {
    let (s, log) = (d.screen, d.log);
    if s.hidden {
        return;
    }
    let band = Arc::new(band(sheet, colour, opacity));
    let whole = (0, 0, band.width, band.height);
    canvas.draw_part(&band, whole, BAND.0, BAND.1, false, 255);
    let shown = entry(1, s.back, log.len(), 0);
    if let (Some(i), Some(tr)) = (shown, text) {
        let (x, mut y) = W_TEXT_AT;
        if log[i].speaker_name.is_some() {
            d.name(canvas, tr, i, (x, y));
        }
        y += d.geometry.line;
        d.message(canvas, tr, i, (x, y));
    }
    cell(canvas, sheet, W_TRACK_ART, W_TRACK_AT.0, W_TRACK_AT.1);
    for a in d.areas {
        use window_ids::*;
        let id = a.id;
        let on = enabled(s, log, id);
        let chosen = (id == LOOP && d.voice_loop) || (id == AUTO_PLAY && d.voice_auto);
        let st = button_row(d.ui, id, on, chosen);
        let src = match id {
            VOICE if on => (0, W_VOICE.0 + W_VOICE.1 * st, W_VOICE.1, W_VOICE.1),
            TO_FULL | LOOP | AUTO_PLAY | CLOSE => {
                let x = ICON_X[(id - TO_FULL) as usize];
                (x, ICON.0 + ICON.1 * st.min(2), ICON.1, ICON.1)
            }
            // Its picture is for showing the log again.
            HIDE => (HIDE_X, ICON.0 + ICON.1 * st.min(2), ICON.1, ICON.1),
            UP | DOWN => {
                let k = (id - UP) as usize;
                let (w, h) = W_ARROW;
                (W_ARROW_X[k], W_ARROW_Y + h * st, w, h)
            }
            _ => continue,
        };
        cell(canvas, sheet, src, a.left, a.top);
    }
    let max = max_back(1, log.len());
    let st = button_row(d.ui, window_ids::TRACK, true, false).min(2);
    let (x, y, w, h) = W_THUMB;
    cell(
        canvas,
        sheet,
        (x + w * st, y, w, h),
        W_THUMB_X,
        thumb_top(s.back, max, WINDOW_THUMB_LOW),
    );
}

/// The thumb of the window's track, where its tooltip points.
pub fn window_thumb(s: &LogScreen, entries: usize) -> Area {
    let top = thumb_top(s.back, max_back(1, entries), WINDOW_THUMB_LOW);
    Area {
        left: W_THUMB_X,
        top,
        right: W_THUMB_X + W_THUMB.2 as i32,
        bottom: top + W_THUMB.3 as i32,
        id: window_ids::TRACK,
    }
}

/// The help line of a control.
pub fn help(window: bool, id: i32) -> Option<&'static str> {
    if window {
        use window_ids::*;
        return Some(match id {
            TO_FULL => "通常履歴画面にします",
            LOOP => "音声をループ再生します",
            AUTO_PLAY => "音声を自動再生します",
            CLOSE => "履歴画面を終了します",
            HIDE => "履歴画面を消します",
            VOICE => "音声を再生します",
            UP => "１個前の履歴を表示します",
            DOWN => "１個次の履歴を表示します",
            TRACK => "履歴をスクロールします",
            _ => return None,
        });
    }
    use ids::*;
    Some(match id {
        0..=2 => "音声を再生します",
        512..=514 => "連続音声再生したい履歴をチェックします",
        768..=770 => "簡易履歴画面にします",
        UP => "１個前の履歴を表示します",
        DOWN => "１個次の履歴を表示します",
        TRACK => "履歴をスクロールします",
        PAGE_UP => "１ページ分前の履歴を表示します",
        PAGE_DOWN => "１ページ分後の履歴を表示します",
        PLAY_MARKED => "チェックを付けた音声を連続再生します",
        // The program looks this one up in the settings pages' table.
        CLOSE => "環境設定を開きます",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_message_is_at_the_bottom() {
        assert_eq!(entry(ROWS, 0, 10, 2), Some(9));
        assert_eq!(entry(ROWS, 0, 10, 0), Some(7));
        assert_eq!(entry(ROWS, 7, 10, 0), Some(0));
        assert_eq!(entry(ROWS, 0, 1, 0), None);
        assert_eq!(entry(ROWS, 0, 1, 2), Some(0));
        assert_eq!(entry(1, 3, 10, 0), Some(6));
        assert_eq!(max_back(ROWS, 2), 0);
        assert_eq!(max_back(1, 2), 1);
    }

    #[test]
    fn the_strip_goes_back_a_fixed_way() {
        let mut s = LogScreen::new(false, true, 0);
        scroll(&mut s, -100, 10);
        assert_eq!(s.back, 68);
        assert_eq!(entry(s.rows, 0, 10, 0), Some(6));
        assert_eq!(entry(s.rows, 7, 10, 0), None);
    }

    #[test]
    fn scrolling_up_goes_back() {
        let mut s = LogScreen::new(false, false, 0);
        scroll(&mut s, -1, 10);
        assert_eq!(s.back, 1);
        scroll(&mut s, -20, 10);
        assert_eq!(s.back, 7);
        scroll(&mut s, 3, 10);
        assert_eq!(s.back, 4);
        assert_eq!(thumb_top(0, 7, 521), 521);
        assert_eq!(thumb_top(7, 7, 521), 102);
        assert_eq!(back_at(102, 7, 521), 7);
        assert_eq!(back_at(700, 7, 521), 0);
    }
}

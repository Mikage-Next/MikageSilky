//! The backlogs: a full screen of four messages, and a window over the game
//! picture with one. What the controls do is the family's ([`family`]);
//! both scroll a fixed way back, past the start of a short log.

use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::area::Area;

use crate::canvas::Canvas;
use crate::games::apeiria::system::backlog::{self as family, enabled, entry, ids, window_ids};
use crate::games::apeiria::system::{button_row, cell, menu_ids, LogScreen, STRIP_LOG};
use crate::games::butterflyseeker::window::{wrap, TEXT_CELL, TEXT_LINE, TEXT_WIDTH};
use crate::screens::LogEntry;
use crate::text::TextRenderer;
use crate::ui::Ui;

/// Rows of the full screen are this far apart.
const PITCH: i32 = 163;
const SIZE: f32 = 24.0;
const WHITE: [u8; 4] = [255, 255, 255, 255];
/// A message while its voice plays.
const BLUE: [u8; 4] = [0, 0, 255, 255];

// Cells of `log_p`; the states of most are below each other from here.
const STATES: u32 = 70;
const VOICE: (u32, u32) = (0, 100);
const TO_WINDOW: (u32, u32) = (200, 76);
const PLAY: (u32, u32) = (100, 100);
const PAGE: (u32, u32, u32) = (276, 96, 76);
const ARROW: (u32, u32) = (500, 32);
const CHECK: (u32, u32, u32) = (564, 26, 27);
const THUMB: (u32, u32, u32) = (468, 32, 25);
/// Lefts and baselines of the first row's name and message.
const NAME_AT: (f32, f32) = (124.0, 46.0);
const TEXT_AT: (f32, f32) = (124.0, 88.0);

// Cells of `log_message_p`.
const W_STATES: u32 = 323;
const W_VOICE: (u32, u32) = (261, 100);
const W_ICON: (u32, u32) = (55, 48);
const W_HIDE: (u32, u32, u32) = (1249, 31, 32);
const W_ARROW: (u32, u32) = (165, 32);
const W_THUMB: (u32, u32, u32) = (229, 32, 25);
const W_TRACK: (u32, u32, u32, u32) = (1280, 0, 28, 562);
const W_TRACK_AT: (i32, i32) = (1233, 66);
/// The band: the row of the sheet its opacity starts at, and its place.
const BAND_ROW: u32 = 50;
const BAND: (i32, i32, u32, u32) = (0, 467, 1280, 253);
const W_NAME_AT: (f32, f32) = (206.0, 518.0);
const W_TEXT_AT: (f32, f32) = (206.0, 570.0);

/// The thumb moves this much per message; its lowest top.
const STEP: i32 = 8;
const LOW: i32 = 607;
/// The way of a pointer on the track, from here.
const TRACK_TOP: i32 = 75;

fn thumb_top(back: usize) -> i32 {
    LOW - STEP * back.min(STRIP_LOG) as i32
}

/// How far back for a pointer at `y` on the track.
pub fn back_at(y: i32) -> usize {
    let way = STEP * STRIP_LOG as i32;
    STRIP_LOG - ((y - TRACK_TOP).clamp(0, way) / STEP) as usize
}

/// What both screens are drawn from.
pub(crate) struct Draw<'a> {
    pub areas: &'a [Area],
    pub ui: &'a Ui,
    pub screen: &'a LogScreen,
    pub log: &'a [LogEntry],
    /// The voice of [`LogScreen::playing`] is still heard.
    pub voice_playing: bool,
    /// The window's loop and auto play switches.
    pub voice_loop: bool,
    pub voice_auto: bool,
}

impl Draw<'_> {
    fn speaks(&self, i: Option<usize>) -> bool {
        self.voice_playing && i.is_some() && self.screen.playing == i
    }

    /// A message with its speaker, `name` and `at` the first lines' pens.
    fn message(
        &self,
        canvas: &mut Canvas,
        tr: &TextRenderer,
        i: usize,
        name: (f32, f32),
        at: (f32, f32),
    ) {
        let e = &self.log[i];
        let colour = if self.speaks(Some(i)) { BLUE } else { WHITE };
        tr.with_wide_advance(TEXT_CELL / SIZE, |tr| {
            if let Some(who) = &e.speaker_name {
                tr.draw_bold_outlined(canvas, who, name.0, name.1, SIZE, colour);
            }
            let (text, _) = silky_vm::split_ruby(&e.text);
            let lines = text
                .split('\n')
                .flat_map(|para| wrap(para, TEXT_WIDTH, |c| tr.advance(c, SIZE)));
            for (k, line) in lines.take(4).enumerate() {
                let y = at.1 + TEXT_LINE * k as f32;
                tr.draw_bold_outlined(canvas, &line, at.0, y, SIZE, colour);
            }
        });
    }
}

/// The full screen, over `system_base`.
pub(crate) fn draw_full(
    canvas: &mut Canvas,
    d: &Draw,
    cover: &Arc<Image>,
    sheet: &Arc<Image>,
    text: Option<&TextRenderer>,
) {
    canvas.draw(cover, 0, 0, false);
    let (s, log) = (d.screen, d.log);
    let at = |row: i32| entry(s.rows, s.back, log.len(), row as usize);
    if let Some(tr) = text {
        for row in 0..s.rows as i32 {
            let Some(i) = at(row) else { continue };
            let down = (PITCH * row) as f32;
            let name = (NAME_AT.0, NAME_AT.1 + down);
            d.message(canvas, tr, i, name, (TEXT_AT.0, TEXT_AT.1 + down));
        }
    }
    for a in d.areas {
        let id = a.id;
        let state = button_row(d.ui, id, enabled(s, log, id), false);
        let src = match id {
            // Two areas have the id of a row: its text and its voice button.
            0..=255 => {
                let i = at(id);
                if a.width() != VOICE.1 || !family::voiced(log, i) {
                    continue;
                }
                let st = if d.speaks(i) { 2 } else { state.min(2) };
                (VOICE.0, STATES + VOICE.1 * st, VOICE.1, VOICE.1)
            }
            512..=767 => {
                let Some(e) = at(id - ids::CHECK).and_then(|i| log.get(i)) else {
                    continue;
                };
                if e.voice.is_none() {
                    continue;
                }
                let st = if e.marked { 3 } else { state.min(2) };
                let (x, w, h) = CHECK;
                (x, STATES + h * st, w, h)
            }
            768..=1023 => {
                let (x, size) = TO_WINDOW;
                (x, STATES + size * state.min(2), size, size)
            }
            ids::UP | ids::DOWN => {
                let (x, size) = ARROW;
                let x = x + size * (id - ids::UP) as u32;
                (x, STATES + size * state, size, size)
            }
            ids::PAGE_UP | ids::PAGE_DOWN => {
                let (x, w, h) = PAGE;
                let x = x + w * (id - ids::PAGE_UP) as u32;
                (x, STATES + h * state, w, h)
            }
            ids::PLAY_MARKED => (PLAY.0, STATES + PLAY.1 * state, PLAY.1, PLAY.1),
            ids::TRACK => {
                let (x, w, h) = THUMB;
                let src = (x, STATES + h * state.min(2), w, h);
                cell(canvas, sheet, src, a.left, thumb_top(s.back));
                continue;
            }
            _ => continue,
        };
        cell(canvas, sheet, src, a.left, a.top);
    }
}

/// The window's band: the window's colour through the sheet's mask.
fn band(sheet: &Image, colour: [f32; 3], opacity: f32) -> Image {
    let (w, h) = (
        BAND.2.min(sheet.width),
        BAND.3.min(sheet.height.saturating_sub(BAND_ROW)),
    );
    let c = colour.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
    let opacity = opacity.clamp(0.0, 1.0);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let row = ((y + BAND_ROW) * sheet.width * 4) as usize;
        for p in sheet.rgba[row..row + w as usize * 4].chunks_exact(4) {
            rgba.extend([c[0], c[1], c[2], (f32::from(p[3]) * opacity) as u8]);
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
    let band = Arc::new(band(sheet, colour, opacity));
    canvas.draw(&band, BAND.0, BAND.1, false);
    cell(canvas, sheet, W_TRACK, W_TRACK_AT.0, W_TRACK_AT.1);
    let shown = entry(s.rows, s.back, log.len(), 0);
    if let (Some(i), Some(tr)) = (shown, text) {
        d.message(canvas, tr, i, W_NAME_AT, W_TEXT_AT);
    }
    for a in d.areas {
        use window_ids::*;
        let id = a.id;
        if id >= menu_ids::CONFIG {
            continue;
        }
        let on = enabled(s, log, id);
        let chosen = (id == LOOP && d.voice_loop) || (id == AUTO_PLAY && d.voice_auto);
        let state = button_row(d.ui, id, on, chosen);
        let icon = |k: u32| {
            let (w, h) = W_ICON;
            (w * k, W_STATES + h * state, w, h)
        };
        let src = match id {
            VOICE if on => {
                let st = if d.speaks(shown) { 2 } else { state.min(2) };
                let (x, size) = W_VOICE;
                (x, W_STATES + size * st, size, size)
            }
            TO_FULL => icon(0),
            LOOP => icon(1),
            AUTO_PLAY => icon(2),
            HIDE => {
                let (x, w, h) = W_HIDE;
                (x, W_STATES + h * state, w, h)
            }
            UP | DOWN => {
                let (x, size) = W_ARROW;
                let x = x + size * (id - UP) as u32;
                (x, W_STATES + size * state, size, size)
            }
            TRACK => {
                let (x, w, h) = W_THUMB;
                let src = (x, W_STATES + h * state.min(2), w, h);
                cell(canvas, sheet, src, a.left, thumb_top(s.back));
                continue;
            }
            _ => continue,
        };
        cell(canvas, sheet, src, a.left, a.top);
    }
}

/// The help line of a control.
pub fn help(window: bool, id: i32) -> Option<&'static str> {
    if window {
        return family::help(true, id);
    }
    Some(match id {
        0..=255 => "音声を再生します",
        512..=767 => "連続音声再生したい履歴をチェックします",
        768..=1023 => "簡易履歴画面にします",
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
    fn the_thumb_moves_eight_pixels_a_message() {
        assert_eq!(thumb_top(0), 607);
        assert_eq!(thumb_top(68), 63);
        assert_eq!(back_at(0), 68);
        assert_eq!(back_at(75 + 80), 58);
        assert_eq!(back_at(700), 0);
    }
}

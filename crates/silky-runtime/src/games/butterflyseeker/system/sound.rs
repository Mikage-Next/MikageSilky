//! The sound page: four rows (all sound, BGM, SE, voices), the voice stop
//! box and a bar for each character. The controls are the family's
//! ([`family`]).

use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::area::Area;

use crate::canvas::Canvas;
use crate::games::apeiria::system::sound::{self as family, ids, Channel};
use crate::games::apeiria::system::{button_row, cell, Tables};
use crate::system::Settings;
use crate::ui::Ui;

/// The box of a row: on and off have their own columns.
const TOGGLE_X: [u32; 2] = [545, 495];
const TOGGLE: (u32, u32) = (70, 50);
/// The box of a character, as on the settings page.
const SMALL_TOGGLE: (u32, u32, u32) = (444, 262, 26);
/// Bars: where the empty one is on the sheet and its width. The filled one
/// has the rows `FILL_Y`, brighter while the pointer is on it.
const BAR: (u32, u32) = (0, 302);
const SMALL_BAR: (u32, u32) = (302, 142);
const BAR_Y: u32 = 290;
const FILL_Y: [u32; 2] = [318, 262];
const BAR_H: u32 = 28;
/// The empty ends of a bar's area, and how far down in it the bar is.
const BAR_IN: i32 = 12;
const SMALL_BAR_IN: i32 = 14;
const BAR_DOWN: i32 = 1;
const SMALL_BAR_DOWN: i32 = 3;
const KNOB: (u32, u32, u32, u32) = (0, 346, 25, 33);
const KNOB_HALF: i32 = 12;
/// A row's knob sits higher than its area.
const KNOB_UP: i32 = 2;
/// The value: figures and "%" on the sheet; the lefts of three figures and
/// the "%" from the bar's left, and how far above the bar they are.
const DIGIT: (u32, u32, u32, u32) = (75, 346, 17, 22);
const PER_CENT: (u32, u32, u32, u32) = (245, 346, 24, 22);
const VALUE_X: [i32; 4] = [110, 127, 144, 161];
const VALUE_DOWN: i32 = 35;
const SMALL_VALUE_X: [i32; 4] = [71, 88, 105, 122];
const SMALL_VALUE_UP: i32 = 27;

/// Whether a channel's bar is one of the small ones.
fn small(c: Channel) -> bool {
    matches!(c, Channel::Character(_))
}

fn inset(small: bool) -> i32 {
    if small {
        SMALL_BAR_IN
    } else {
        BAR_IN
    }
}

fn length(small: bool) -> u32 {
    if small {
        SMALL_BAR.1
    } else {
        BAR.1
    }
}

/// The volume for a pointer at `x` on the bar of `c`.
pub fn bar_value(a: &Area, c: Channel, x: i32) -> f32 {
    let small = small(c);
    ((x - a.left - inset(small)) as f32 / length(small) as f32).clamp(0.0, 1.0)
}

fn draw_value(canvas: &mut Canvas, sheet: &Arc<Image>, v: f32, x: [i32; 4], y: i32) {
    let n = family::percent(v);
    let (dx, dy, w, h) = DIGIT;
    let mut digit = |d: u32, x: i32| cell(canvas, sheet, (dx + w * d, dy, w, h), x, y);
    if n >= 100 {
        digit(n / 100, x[0]);
    }
    if n >= 10 {
        digit(n / 10 % 10, x[1]);
    }
    digit(n % 10, x[2]);
    cell(canvas, sheet, PER_CENT, x[3], y);
}

pub(crate) struct Draw<'a> {
    pub areas: &'a [Area],
    pub ui: &'a Ui,
    pub st: &'a Settings,
}

/// The page over `system_base`.
pub(crate) fn draw(canvas: &mut Canvas, d: &Draw, cover: &Arc<Image>, sheet: &Arc<Image>) {
    canvas.draw(cover, 0, 0, false);
    let st = d.st;
    for a in d.areas {
        let id = a.id;
        let row = button_row(d.ui, id, true, false).min(2);
        let big_toggle = |canvas: &mut Canvas, on: bool| {
            let (y, size) = TOGGLE;
            let x = TOGGLE_X[usize::from(on)];
            cell(
                canvas,
                sheet,
                (x, y + size * row, size, size),
                a.left,
                a.top,
            );
        };
        match family::channel(id) {
            Some((c @ Channel::Character(_), false)) => {
                let (x, y, size) = SMALL_TOGGLE;
                let r = if family::enabled(st, c) { 3 } else { row };
                cell(canvas, sheet, (x, y + size * r, size, size), a.left, a.top);
            }
            Some((c, false)) => big_toggle(canvas, family::enabled(st, c)),
            Some((c, true)) => {
                let small = small(c);
                let (src_x, down, up) = match small {
                    true => (SMALL_BAR.0, SMALL_BAR_DOWN, 0),
                    false => (BAR.0, BAR_DOWN, KNOB_UP),
                };
                let (x, y) = (a.left + inset(small), a.top + down);
                let len = length(small);
                cell(canvas, sheet, (src_x, BAR_Y, len, BAR_H), x, y);
                if !family::enabled(st, c) {
                    continue;
                }
                let v = family::volume(st, c).clamp(0.0, 1.0);
                let at = (v * len as f32) as u32;
                let fill = FILL_Y[usize::from(row > 0)];
                cell(canvas, sheet, (src_x, fill, at, BAR_H), x, y);
                let (kx, ky, w, h) = KNOB;
                let knob = (kx + w * row, ky, w, h);
                cell(canvas, sheet, knob, x + at as i32 - KNOB_HALF, a.top - up);
                let (places, y) = match small {
                    true => (SMALL_VALUE_X, y - SMALL_VALUE_UP),
                    false => (VALUE_X, y + VALUE_DOWN),
                };
                draw_value(canvas, sheet, v, places.map(|p| x + p), y);
            }
            None if id == ids::CUT_VOICE => big_toggle(canvas, st.cut_voice),
            None => {}
        }
    }
}

/// The help line of a control.
pub fn help(tables: &Tables, id: i32) -> Option<String> {
    match id {
        ids::CUT_VOICE => Some("音声再生中に左クリックした際の音声停止「ON/OFF」設定".to_string()),
        _ => family::help(tables, id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_run_between_their_ends() {
        let area = |left, width| Area {
            id: 1,
            left,
            top: 0,
            right: left + width,
            bottom: 33,
        };
        let row = area(41, 328);
        assert_eq!(bar_value(&row, Channel::Music, 53), 0.0);
        assert_eq!(bar_value(&row, Channel::Music, 53 + 302), 1.0);
        let one = area(426, 170);
        assert_eq!(bar_value(&one, Channel::Character(0), 440 + 71), 0.5);
        assert_eq!(bar_value(&one, Channel::Character(0), 900), 1.0);
    }
}

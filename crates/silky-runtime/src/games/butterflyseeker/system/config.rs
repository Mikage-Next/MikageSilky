//! The settings page. Its controls are the family's
//! ([`family`]); here are the places and cells of `config_p`.

use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::area::Area;

use crate::canvas::Canvas;
use crate::games::apeiria::system::config::{self as family, ids, Modes, RIGHT_CLICKS};
use crate::games::apeiria::system::{button_row, cell};
use crate::system::Settings;
use crate::ui::Ui;

/// A check box: 26 x 26, a row per state.
const TOGGLE: (u32, u32, u32) = (455, 262, 26);
/// The groove of a speed, one pixel above its area.
const GROOVE: (u32, u32, u32, u32) = (0, 310, 202, 20);
const KNOB: (u32, u32, u32, u32) = (481, 262, 14, 21);
/// The knob's middle, and how far above a speed's area it is drawn.
const KNOB_HALF: i32 = 7;
const SPEED_KNOB_UP: i32 = 2;
const EFFECT_TRACK: (u32, u32, u32, u32) = (0, 262, 256, 16);
const EFFECT_TRACK_AT: (i32, i32) = (941, 194);
const RADIO: (u32, u32, u32, u32) = (431, 262, 24, 26);
/// The three choices lie this far apart (the areas do not quite).
const RADIO_X: i32 = 961;
const RADIO_PITCH: i32 = 95;
const PLATE: (u32, u32, u32, u32) = (495, 70, 244, 38);
/// The sample of the message window: the game picture under the window's
/// colour, an icon and a line that is a picture too.
const SAMPLE: (i32, i32, u32, u32) = (0, 458, 452, 58);
const ICON: (u32, u32, u32, u32) = (0, 330, 56, 51);
const ICON_AT: (i32, i32) = (24, 462);
const LINE: (u32, u32, u32, u32) = (56, 330, 245, 51);
const LINE_AT: (i32, i32) = (80, 462);
/// The line comes in by a character's width.
const LINE_STEP: u32 = 24;
const LINE_STEPS: u64 = 11;
const LINE_HOLD_MS: u64 = 500;

/// How much of the sample line shows `ms` after the page opened.
pub fn sample_width(speed: f32, ms: u64) -> u32 {
    let per = (((1.0 - speed.clamp(0.0, 1.0)) * 150.0) as u64).max(1);
    let step = (ms % (LINE_STEPS * per + LINE_HOLD_MS) / per).min(LINE_STEPS);
    (step as u32 * LINE_STEP).min(LINE.2)
}

/// The slider value for a pointer at `x` on its area.
pub fn slider_value(a: &Area, x: i32) -> f32 {
    ((x - a.left) as f32 / a.width().max(1) as f32).clamp(0.0, 1.0)
}

fn knob_x(a: &Area, v: f32) -> i32 {
    a.left + (v.clamp(0.0, 1.0) * a.width() as f32) as i32 - KNOB_HALF
}

pub(crate) struct Draw<'a> {
    pub areas: &'a [Area],
    pub ui: &'a Ui,
    pub st: &'a Settings,
    pub modes: Modes,
    /// Time since the page opened, for the sample line.
    pub ms: u64,
    /// The game picture without its message window.
    pub scene: &'a Arc<Image>,
}

/// The page over `system_base`.
pub(crate) fn draw(canvas: &mut Canvas, d: &Draw, cover: &Arc<Image>, sheet: &Arc<Image>) {
    canvas.draw(cover, 0, 0, false);
    let st = d.st;
    let (x, y, w, h) = SAMPLE;
    cell(canvas, d.scene, (x as u32, y as u32, w, h), x, y);
    let c = st.window_color.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
    let alpha = (st.window_opacity.clamp(0.0, 1.0) * 255.0) as u8;
    canvas.fill(x, y, w, h, [c[0], c[1], c[2], alpha]);
    cell(canvas, sheet, ICON, ICON_AT.0, ICON_AT.1);
    let shown = match st.typewriter {
        true => sample_width(st.text_speed, d.ms),
        false => LINE.2,
    };
    let line = (LINE.0, LINE.1, shown, LINE.3);
    cell(canvas, sheet, line, LINE_AT.0, LINE_AT.1);
    for a in d.areas {
        let id = a.id;
        let row = |chosen: bool| button_row(d.ui, id, true, chosen);
        if let Some(on) = family::toggle(st, d.modes, id) {
            let (sx, sy, size) = TOGGLE;
            // A box that is on has the fourth row, whatever the pointer
            // does.
            let r = if on { 3 } else { row(false).min(2) };
            // The confirmations are drawn a little closer than they are
            // clicked.
            let up = (id - ids::CONFIRM).max(0) / 2;
            let src = (sx, sy + size * r, size, size);
            cell(canvas, sheet, src, a.left, a.top - up);
        } else if let Some((v, on)) = family::slider(st, d.modes, id) {
            let speed = id < ids::COLOUR;
            if speed {
                cell(canvas, sheet, GROOVE, a.left, a.top - 1);
            }
            if on {
                let (kx, ky, w, h) = KNOB;
                let top = if speed { a.top - SPEED_KNOB_UP } else { a.top };
                let r = row(false).min(2);
                cell(canvas, sheet, (kx, ky + h * r, w, h), knob_x(a, v), top);
            }
        } else if (ids::EFFECT..ids::EFFECT + 3).contains(&id) {
            let k = id - ids::EFFECT;
            if k == 0 {
                let (tx, ty) = EFFECT_TRACK_AT;
                cell(canvas, sheet, EFFECT_TRACK, tx, ty);
            }
            let r = match st.effect_speed as i32 == k {
                true => 2,
                false => row(false).min(2),
            };
            if r > 0 {
                let (rx, ry, w, h) = RADIO;
                let x = RADIO_X + RADIO_PITCH * k;
                cell(canvas, sheet, (rx, ry + h * r, w, h), x, a.top);
            }
        } else if (ids::RIGHT_CLICK..ids::RIGHT_CLICK + 6).contains(&id) {
            let k = (id - ids::RIGHT_CLICK) as u32;
            let r = row(st.right_click == RIGHT_CLICKS[k as usize]);
            let (px, py, w, h) = PLATE;
            let src = (px + (k % 3) * w, py + (r + (k / 3) * 4) * h, w, h);
            cell(canvas, sheet, src, a.left, a.top);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sliders_run_the_whole_area() {
        let a = Area {
            id: 2048,
            left: 220,
            top: 541,
            right: 466,
            bottom: 562,
        };
        assert_eq!(slider_value(&a, 220), 0.0);
        assert_eq!(slider_value(&a, 343), 0.5);
        assert_eq!(slider_value(&a, 600), 1.0);
        assert_eq!(knob_x(&a, 0.0), 213);
        assert_eq!(knob_x(&a, 1.0), 459);
    }

    #[test]
    fn the_sample_line_comes_in_by_characters() {
        assert_eq!(sample_width(0.5, 0), 0);
        assert_eq!(sample_width(0.5, 75 * 3), 72);
        assert_eq!(sample_width(0.5, 75 * 11 + 499), 245);
        assert_eq!(sample_width(0.5, 75 * 11 + 500), 0);
    }
}

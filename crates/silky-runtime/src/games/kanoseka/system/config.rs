//! The settings page: one still picture (`config_cover`) with the controls
//! of `config00.area` over it.

use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::area::Area;

use crate::canvas::Canvas;
use crate::games::apeiria::system::config::{self as family, Modes};
use crate::games::apeiria::system::{button_row, cell, letters};
use crate::screens::question;
use crate::system::Settings;
use crate::text::TextRenderer;
use crate::ui::Ui;

/// Toggle ids beside the sliders, and the other groups' first ids.
pub mod ids {
    /// The wait at punctuation.
    pub const PAUSE: i32 = 256;
    pub const TEXT_SPEED: i32 = 1;
    pub const SKIP_SPEED: i32 = 513;
    pub const AUTO_SPEED: i32 = 769;
    /// Red, green, blue, transparency.
    pub const COLOUR: i32 = 2304;
    pub const EFFECT: i32 = 2560;
    pub const CONFIRM: i32 = 2816;
    pub const RIGHT_CLICK: i32 = 3072;
    /// Left of the two columns' confirmation toggles and right click plates.
    pub const CONFIRM_X: i32 = 927;
    pub const PLATE_X: i32 = 720;
}

/// The columns of the confirmations and of the right click's plates are
/// this far apart.
const COLUMN: i32 = 250;

fn paired(left: i32, k: i32) -> i32 {
    left + COLUMN * (k % 2)
}

/// The question of each confirmation toggle, in their order.
const CONFIRMS: [usize; 9] = [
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

/// The family's id of the same control (its toggles and sliders do the
/// same things).
fn family_id(id: i32) -> Option<i32> {
    use family::ids as f;
    Some(match id {
        0 => f::TYPEWRITER,
        512 => f::SKIP,
        768 => f::AUTO,
        1024 => f::KEEP_AUTO,
        1280 => f::KEEP_SKIP,
        1536 => f::AUTO_SAVE,
        1792 => f::HELP_BALLOON,
        2048 => f::FIXED_WINDOW,
        ids::TEXT_SPEED => f::TEXT_SPEED,
        ids::SKIP_SPEED => f::SKIP_SPEED,
        ids::AUTO_SPEED => f::AUTO_SPEED,
        2304..=2307 => f::COLOUR + id - ids::COLOUR,
        2560..=2562 => f::EFFECT + id - ids::EFFECT,
        3072..=3077 => f::RIGHT_CLICK + id - ids::RIGHT_CLICK,
        _ => return None,
    })
}

fn confirm_of(id: i32) -> Option<usize> {
    let k = usize::try_from(id - ids::CONFIRM).ok()?;
    CONFIRMS.get(k).copied()
}

fn toggle(st: &Settings, m: Modes, id: i32) -> Option<bool> {
    if id == ids::PAUSE {
        return Some(st.punctuation_pause);
    }
    if let Some(q) = confirm_of(id) {
        return Some(st.confirm[q]);
    }
    family::toggle(st, m, family_id(id)?)
}

/// A slider's value, 0 to 1, and whether its toggle lets it move.
pub fn slider(st: &Settings, m: Modes, id: i32) -> Option<(f32, bool)> {
    match id {
        ids::TEXT_SPEED | ids::SKIP_SPEED | ids::AUTO_SPEED | 2304..=2307 => {
            family::slider(st, m, family_id(id)?)
        }
        _ => None,
    }
}

/// How far a knob (19 wide) runs: the speeds' and the colours'.
const SPEED_RUN: i32 = 175;
const COLOUR_RUN: i32 = 227;

fn run(id: i32) -> i32 {
    match id >= ids::COLOUR {
        true => COLOUR_RUN,
        false => SPEED_RUN,
    }
}

/// The value for a pointer at `x` on the slider's area.
pub fn slider_value(a: &Area, x: i32) -> f32 {
    let run = run(a.id);
    (x - a.left).clamp(0, run) as f32 / run as f32
}

pub fn set_slider(st: &mut Settings, m: Modes, id: i32, v: f32) -> bool {
    family_id(id).is_some_and(|f| family::set_slider(st, m, f, v))
}

/// A click on a control that is not a slider. Returns false if `id` is
/// none.
pub fn apply(st: &mut Settings, m: &mut Modes, id: i32) -> bool {
    if id == ids::PAUSE {
        st.punctuation_pause ^= true;
        return true;
    }
    if let Some(q) = confirm_of(id) {
        st.confirm[q] ^= true;
        return true;
    }
    family_id(id).is_some_and(|f| family::apply(st, m, f))
}

/// The reset button. The wait at punctuation is not touched.
pub fn reset(st: &mut Settings, d: &Settings) {
    family::reset(st, d);
}

const TOGGLE: (u32, u32) = (38, 30);
/// The knob on the sheet; its states are one under another.
const KNOB: (u32, u32, u32) = (76, 19, 28);
const TRACK: (u32, u32, u32, u32) = (95, 304, 194, 26);
const RADIO: u32 = 24;
const RADIO_Y: [u32; 3] = [90, 114, 138];
/// Right click plates: three to a column of the sheet.
const PLATE: (u32, u32, u32) = (95, 246, 38);
/// The message window's colour sample: a piece cut out of the page through
/// which what lies under the pages shows, tinted.
pub const SAMPLE_BOX: (i32, i32, u32, u32) = (0, 457, 453, 60);
const SAMPLE_AT: (f32, f32) = (81.0, 496.0);
const SAMPLE_SIZE: f32 = 30.0;

pub(crate) struct Draw<'a> {
    pub areas: &'a [Area],
    pub ui: &'a Ui,
    pub st: &'a Settings,
    pub modes: Modes,
    /// Time since the page came, for the sample text.
    pub ms: u64,
}

/// The controls over the page's art.
pub(crate) fn draw(canvas: &mut Canvas, d: &Draw, sheet: &Arc<Image>, text: Option<&TextRenderer>) {
    let st = d.st;
    for a in d.areas {
        let id = a.id;
        if id >= super::menu::ids::CONFIG {
            continue;
        }
        let state = |on: bool, chosen: bool| button_row(d.ui, id, on, chosen);
        if let Some(on) = toggle(st, d.modes, id) {
            let (w, h) = TOGGLE;
            let src = (w * u32::from(!on), h * state(true, false), w, h);
            // The right column is drawn a pixel left of its areas.
            let x = match confirm_of(id) {
                Some(_) => paired(ids::CONFIRM_X, id - ids::CONFIRM),
                None => a.left,
            };
            cell(canvas, sheet, src, x, a.top);
        } else if let Some((v, on)) = slider(st, d.modes, id) {
            // The colour bars are part of the page's art.
            if id < ids::COLOUR {
                cell(canvas, sheet, TRACK, a.left, a.top + 1);
            }
            if on {
                let (x, w, h) = KNOB;
                let src = (x, h * state(true, false), w, h);
                let at = a.left + (v.clamp(0.0, 1.0) * run(id) as f32) as i32;
                cell(canvas, sheet, src, at, a.top);
            }
        } else if (2560..=2562).contains(&id) {
            let blank = (0, RADIO_Y[0], RADIO, RADIO);
            cell(canvas, sheet, blank, a.left, a.top);
            let chosen = i32::from(st.effect_speed) == id - ids::EFFECT;
            let row = match (chosen, state(true, false)) {
                (true, _) => 2,
                (false, 0) => continue,
                _ => 1,
            };
            cell(
                canvas,
                sheet,
                (0, RADIO_Y[row], RADIO, RADIO),
                a.left,
                a.top,
            );
        } else if (3072..=3077).contains(&id) {
            let k = (id - ids::RIGHT_CLICK) as u32;
            let chosen = st.right_click == family::RIGHT_CLICKS[k as usize];
            let (x, w, h) = PLATE;
            let src = (
                x + w * (k % 3),
                h * (state(true, chosen) + 4 * (k / 3)),
                w,
                h,
            );
            let k = id - ids::RIGHT_CLICK;
            cell(canvas, sheet, src, paired(ids::PLATE_X, k), a.top);
        }
    }
    if let Some(tr) = text {
        let n = match st.typewriter {
            true => family::sample_chars(st.text_speed, d.ms),
            false => family::SAMPLE.chars().count(),
        };
        let line: String = family::SAMPLE.chars().take(n).collect();
        letters(tr, canvas, &line, SAMPLE_AT, SAMPLE_SIZE, [255; 4]);
    }
}

/// The colour sample: what lies under shows through the hole, tinted with
/// the window's colour at its opacity. Drawn before the sample text.
pub(crate) fn draw_sample_box(canvas: &mut Canvas, st: &Settings) {
    let (x, y, w, h) = SAMPLE_BOX;
    let c = st.window_color.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
    let alpha = (st.window_opacity.clamp(0.0, 1.0) * 255.0) as u8;
    canvas.fill(x, y, w, h, [c[0], c[1], c[2], alpha]);
}

/// The help line of a control.
pub fn help(id: i32) -> Option<&'static str> {
    Some(match id {
        0 => "メッセージ表示「一文字ずつ表示／一括又表示」設定",
        ids::PAUSE => "句読点でのメッセージ表示ウェイトの「ON/OFF」設定",
        512 => "既読スキップ「ON/OFF」設定",
        768 => "文章自動再生「ON/OFF」設定",
        1024 => "選択肢後に文章の自動再生継続「ON/OFF」設定",
        1280 => "選択肢後にスキップ継続「ON/OFF」設定",
        1536 => "選択肢でオートセーブ「ON/OFF」設定",
        1792 => "メッセージウィンドウ吹き出しヘルプ表示「ON/OFF」設定",
        2048 => "メッセージウィンドウ移動「ON/OFF」設定",
        ids::TEXT_SPEED => "メッセージ表示速度",
        ids::SKIP_SPEED => "既読スキップ速度設定",
        ids::AUTO_SPEED => "文章自動再生速度設定",
        2304..=2307 => "メッセージウィンドウの「色／透明度」設定",
        2560..=2562 => "画面演出効果の速度を設定します",
        2816..=2824 => "各種確認ダイアログの「表示/非表示」設定",
        3072..=3077 => "メッセージ表示中に右クリックした時の動作設定",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(id: i32, left: i32) -> Area {
        Area {
            id,
            left,
            top: 0,
            right: left + 1,
            bottom: 1,
        }
    }

    #[test]
    fn knobs_run_175_and_227_pixels() {
        assert_eq!(slider_value(&area(1, 303), 478), 1.0);
        assert_eq!(slider_value(&area(1, 303), 300), 0.0);
        assert_eq!(slider_value(&area(2307, 220), 447), 1.0);
    }

    #[test]
    fn nine_confirmations_and_the_pause() {
        let mut st = Settings::default();
        let mut m = Modes::default();
        for k in 0..9 {
            assert!(apply(&mut st, &mut m, ids::CONFIRM + k));
        }
        assert_eq!(st.confirm, [false; 9]);
        let was = st.punctuation_pause;
        assert!(apply(&mut st, &mut m, ids::PAUSE));
        assert_ne!(st.punctuation_pause, was);
        reset(&mut st, &Settings::default());
        assert_ne!(st.punctuation_pause, was);
    }
}

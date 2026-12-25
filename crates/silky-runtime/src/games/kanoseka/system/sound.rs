//! The sound page: four rows (all sound, BGM, SE, voices), the voice stop
//! toggle and a slider on each of six characters' portraits, which are part
//! of the page's art (`sound_cover`).

use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::area::Area;

use crate::canvas::Canvas;
use crate::games::apeiria::system::sound::{self as family, Channel};
use crate::games::apeiria::system::{button_row, cell};
use crate::system::Settings;
use crate::ui::Ui;

/// Toggle and bar of the rows: `ROW * k` and one above, top to bottom all
/// sound, BGM, SE and voices.
const ROWS: [Channel; 4] = [
    Channel::All,
    Channel::Music,
    Channel::Effect,
    Channel::Voice,
];
const ROW: i32 = 256;
/// Character toggles and bars. The portraits go down each column, left to
/// right, in the order of the voices' tables.
pub const CHARACTER: i32 = 1024;
pub const CHARACTER_BAR: i32 = 1280;
pub const CUT_VOICE: i32 = 1792;

/// The channel of a toggle or bar, and whether it is the bar.
pub fn channel(id: i32) -> Option<(Channel, bool)> {
    Some(match id {
        0..=769 if id % ROW < 2 => (ROWS[(id / ROW) as usize], id % ROW == 1),
        1024..=1029 => (Channel::Character((id - CHARACTER) as usize), false),
        1280..=1285 => (Channel::Character((id - CHARACTER_BAR) as usize), true),
        _ => return None,
    })
}

/// A click on a toggle. Returns false if `id` is none.
pub fn apply(st: &mut Settings, id: i32) -> bool {
    if id == CUT_VOICE {
        st.cut_voice ^= true;
        return true;
    }
    match channel(id) {
        Some((Channel::All, false)) => st.master_on ^= true,
        Some((Channel::Music, false)) => st.music_on ^= true,
        Some((Channel::Effect, false)) => st.effects_on ^= true,
        Some((Channel::Voice, false)) => st.voice_on ^= true,
        Some((Channel::Character(i), false)) => st.voice_group_on[i] ^= true,
        _ => return false,
    }
    true
}

/// How far the knobs (25 wide) run on a row and on a portrait.
const RUN: i32 = 253;
const SMALL_RUN: i32 = 134;
/// A knob's middle lies this far right of the bar's left.
const MIDDLE: i32 = 12;

/// The value for a pointer at `x` on a bar's area.
pub fn bar_value(a: &Area, x: i32) -> f32 {
    let run = match a.id >= CHARACTER {
        true => SMALL_RUN,
        false => RUN,
    };
    (x - a.left - MIDDLE).clamp(0, run) as f32 / run as f32
}

/// The rows are 97 apart; the tops of their toggle and bar art, which lie a
/// few pixels off the hit areas.
const PITCH: i32 = 97;
const ROW_TOGGLE_Y: i32 = 208;
const ROW_BAR_Y: i32 = 212;
const TOGGLE: (u32, u32) = (38, 30);
const BIG_TOGGLE: (u32, u32) = (56, 46);
const BIG_TOGGLE_X: [u32; 2] = [76, 132];
const KNOB: (u32, u32, u32) = (606, 25, 36);
const EMPTY: (u32, u32, u32, u32) = (188, 56, 278, 39);
/// Tops of the filled bar on the sheet: plain, and under the pointer.
const FILL_Y: [u32; 2] = [95, 134];
const SMALL_EMPTY: (u32, u32, u32, u32) = (466, 56, 140, 26);
const SMALL_FILL_Y: [u32; 2] = [82, 108];
/// Figures: left of `0` on the sheet, top, and cell size.
const DIGITS: (u32, u32, u32, u32) = (188, 0, 34, 31);
const SMALL_DIGITS: (u32, u32, u32, u32) = (188, 31, 26, 25);
/// Lefts of the hundreds, tens and units of a row, and of its "%".
const DIGIT_X: [i32; 4] = [215, 243, 276, 305];
/// The same from a portrait bar's left.
const SMALL_DIGIT_X: [i32; 4] = [35, 57, 80, 104];
const SMALL_DIGITS_UP: i32 = 27;

/// A value in per cent, to the nearest.
pub fn percent(v: f32) -> u32 {
    (v.clamp(0.0, 1.0) * 100.0).round() as u32
}

/// Draws `value` right aligned, then "%", which follows the digits on the
/// sheet.
fn figures(
    canvas: &mut Canvas,
    sheet: &Arc<Image>,
    (x, y, w, h): (u32, u32, u32, u32),
    at: [i32; 4],
    left: i32,
    top: i32,
    percent_up: i32,
    value: u32,
) {
    let mut rest = value;
    for k in (0..3).rev() {
        cell(
            canvas,
            sheet,
            (x + w * (rest % 10), y, w, h),
            left + at[k],
            top,
        );
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    cell(
        canvas,
        sheet,
        (x + w * 10, y, w, h),
        left + at[3],
        top - percent_up,
    );
}

pub(crate) struct Draw<'a> {
    pub areas: &'a [Area],
    pub ui: &'a Ui,
    pub st: &'a Settings,
}

/// The controls over the page's art.
pub(crate) fn draw(canvas: &mut Canvas, d: &Draw, sheet: &Arc<Image>) {
    let st = d.st;
    for a in d.areas {
        let id = a.id;
        if id >= super::menu::ids::CONFIG {
            continue;
        }
        let state = button_row(d.ui, id, true, false);
        if id == CUT_VOICE {
            let (w, h) = BIG_TOGGLE;
            let x = BIG_TOGGLE_X[usize::from(!st.cut_voice)];
            cell(canvas, sheet, (x, h * state, w, h), a.left, a.top);
            continue;
        }
        let Some((c, bar)) = channel(id) else {
            continue;
        };
        let on = family::enabled(st, c);
        let v = family::volume(st, c).clamp(0.0, 1.0);
        let lit = usize::from(state == 1 || state == 2);
        let (kx, kw, kh) = KNOB;
        let knob = (kx, kh * state.min(2), kw, kh);
        match (c, bar) {
            (Channel::Character(_), false) => {
                let (w, h) = TOGGLE;
                let src = (w * u32::from(!on), h * state, w, h);
                cell(canvas, sheet, src, a.left, a.top);
            }
            (_, false) => {
                let (w, h) = BIG_TOGGLE;
                let x = BIG_TOGGLE_X[usize::from(!on)];
                let top = ROW_TOGGLE_Y + PITCH * (id / ROW);
                cell(canvas, sheet, (x, h * state, w, h), a.left, top);
            }
            (Channel::Character(_), true) => {
                let (x, y) = (a.left, a.top);
                let (ex, _, ew, eh) = SMALL_EMPTY;
                cell(canvas, sheet, SMALL_EMPTY, x + 10, y + 6);
                if !on {
                    continue;
                }
                let kx = x + (v * SMALL_RUN as f32) as i32;
                let w = ((kx - x + 2).max(0) as u32).min(ew);
                cell(canvas, sheet, (ex, SMALL_FILL_Y[lit], w, eh), x + 10, y + 6);
                cell(canvas, sheet, knob, kx, y);
                figures(
                    canvas,
                    sheet,
                    SMALL_DIGITS,
                    SMALL_DIGIT_X,
                    x,
                    y - SMALL_DIGITS_UP,
                    0,
                    percent(v),
                );
            }
            (_, true) => {
                let (x, y) = (a.left, ROW_BAR_Y + PITCH * (id / ROW));
                let (ex, _, ew, eh) = EMPTY;
                cell(canvas, sheet, EMPTY, x, y);
                if !on {
                    continue;
                }
                let at = (v * RUN as f32 + x as f32) as i32;
                let w = ((at - 28).max(0) as u32).min(ew);
                cell(canvas, sheet, (ex, FILL_Y[lit], w, eh), x, y);
                cell(canvas, sheet, knob, at, y + 1);
                figures(canvas, sheet, DIGITS, DIGIT_X, 0, y - 34, 3, percent(v));
            }
        }
    }
}

/// The help line of a control.
pub fn help(voices: &[crate::games::apeiria::system::tables::Voice], id: i32) -> Option<String> {
    if id == CUT_VOICE {
        return Some("音声再生中に左クリックした際の音声停止「ON/OFF」設定".to_string());
    }
    let (c, bar) = channel(id)?;
    let fixed = |toggle: &str, volume: &str| Some(if bar { volume } else { toggle }.to_string());
    match c {
        Channel::All => fixed("全てのサウンドの「ON/OFF」設定", "全てのサウンドの音量調整"),
        Channel::Music => fixed("BGMの「ON/OFF」設定", "BGMの音量調整"),
        // The quotation closes a letter early in the program.
        Channel::Effect => fixed("SEの「ON/OF」F設定", "SEの音量調整"),
        Channel::Voice => fixed("全ての音声の「ON/OFF」設定", "全ての音声音量調整"),
        Channel::Character(i) => {
            let name = voices.get(i)?.name;
            Some(match bar {
                true => format!("「{name}」音量調整"),
                false => format!("「{name}」音声の「ON/OFF」設定"),
            })
        }
        Channel::HEffect => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_name_their_channels() {
        assert_eq!(channel(0), Some((Channel::All, false)));
        assert_eq!(channel(513), Some((Channel::Effect, true)));
        assert_eq!(channel(768), Some((Channel::Voice, false)));
        assert_eq!(channel(1285), Some((Channel::Character(5), true)));
        assert_eq!(channel(2), None);
        assert_eq!(channel(CUT_VOICE), None);
    }

    #[test]
    fn bars_run_253_and_134_pixels() {
        let area = |id, left| Area {
            id,
            left,
            top: 0,
            right: left + 1,
            bottom: 1,
        };
        assert_eq!(bar_value(&area(1, 40), 305), 1.0);
        assert_eq!(bar_value(&area(1, 40), 52), 0.0);
        assert_eq!(bar_value(&area(1280, 543), 689), 1.0);
    }
}

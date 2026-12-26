//! The sound page: five rows for all sound, BGM, voices, SE and the SE of
//! H scenes, the voice stop toggle, and a slider for each character.

use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::area::Area;

use super::config::{on_screen, thumb_top, TRACK_AT};
use super::tables::SoundSheet;
use super::{button_row, cell, scroll_ids, Tables};
use crate::render::Canvas;
use crate::system::Settings;
use crate::ui::Ui;

pub const MAX_SCROLL: i32 = 360;
pub const STEP: i32 = 36;
const COVER_X: i32 = 279;
const VIEW_BOTTOM: i32 = 695;

pub mod ids {
    /// Toggles of the rows: all sound, BGM, voices, SE, H-scene SE at
    /// `ROW + 256 * k`; their bars one above.
    pub const ROW: i32 = 0;
    /// Character toggles `CHARACTER + i` and bars `CHARACTER_BAR + i`.
    pub const CHARACTER: i32 = 1280;
    pub const CHARACTER_BAR: i32 = 1536;
    pub const CUT_VOICE: i32 = 2048;
}

/// What a control is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    All,
    Music,
    Voice,
    Effect,
    HEffect,
    Character(usize),
}

/// The channel of a toggle or bar, and whether it is the bar.
pub fn channel(id: i32) -> Option<(Channel, bool)> {
    use Channel::*;
    Some(match id {
        0..=1025 => {
            let c = [All, Music, Voice, Effect, HEffect][(id / 256) as usize];
            match id % 256 {
                0 => (c, false),
                1 => (c, true),
                _ => return None,
            }
        }
        1280..=1294 => (Character((id - ids::CHARACTER) as usize), false),
        1536..=1550 => (Character((id - ids::CHARACTER_BAR) as usize), true),
        _ => return None,
    })
}

pub fn enabled(st: &Settings, c: Channel) -> bool {
    match c {
        Channel::All => st.master_on,
        Channel::Music => st.music_on,
        Channel::Voice => st.voice_on,
        Channel::Effect => st.effects_on,
        Channel::HEffect => st.heffects_on,
        Channel::Character(i) => st.voice_group_on[i],
    }
}

pub fn volume(st: &Settings, c: Channel) -> f32 {
    match c {
        Channel::All => st.master,
        Channel::Music => st.music,
        Channel::Voice => st.voice,
        Channel::Effect => st.effects,
        Channel::HEffect => st.heffects,
        Channel::Character(i) => st.voice_group[i],
    }
}

/// Sets a bar's volume.
pub fn set_volume(st: &mut Settings, c: Channel, v: f32) {
    let v = v.clamp(0.0, 1.0);
    match c {
        Channel::All => st.master = v,
        Channel::Music => st.music = v,
        Channel::Voice => st.voice = v,
        Channel::Effect => st.effects = v,
        Channel::HEffect => st.heffects = v,
        Channel::Character(i) => st.voice_group[i] = v,
    }
}

/// A click on a toggle. Returns false if `id` is none.
pub fn apply(st: &mut Settings, id: i32) -> bool {
    if id == ids::CUT_VOICE {
        st.cut_voice ^= true;
        return true;
    }
    let Some((c, false)) = channel(id) else {
        return false;
    };
    let on = match c {
        Channel::All => &mut st.master_on,
        Channel::Music => &mut st.music_on,
        Channel::Voice => &mut st.voice_on,
        Channel::Effect => &mut st.effects_on,
        Channel::HEffect => &mut st.heffects_on,
        Channel::Character(i) => &mut st.voice_group_on[i],
    };
    *on ^= true;
    true
}

/// The reset button.
pub fn reset(st: &mut Settings, d: &Settings) {
    st.master_on = d.master_on;
    st.master = d.master;
    st.music_on = d.music_on;
    st.music = d.music;
    st.effects_on = d.effects_on;
    st.effects = d.effects;
    st.heffects_on = d.heffects_on;
    st.heffects = d.heffects;
    st.voice_on = d.voice_on;
    st.voice = d.voice;
    st.voice_group_on = d.voice_group_on;
    st.voice_group = d.voice_group;
    st.cut_voice = d.cut_voice;
}

/// The bar's value for a pointer at `x` on its area: the knob is 23 wide.
pub fn bar_value(a: &Area, x: i32) -> f32 {
    ((x - a.left - 11) as f32 / (a.width() as f32 - 23.0)).clamp(0.0, 1.0)
}

/// The per cent a volume shows.
pub fn percent(v: f32) -> u32 {
    (v.clamp(0.0, 1.0) * 100.0 + 0.001) as u32
}

// Cells of `sound_p`.
const TOGGLE: (u32, u32) = (485, 34);
/// The right column of the character toggles is drawn here (the area file
/// of 言の葉舞い散る夏の風鈴 has it five pixels further left).
const RIGHT_TOGGLE_X: i32 = 1097;
const KNOB_X: u32 = 462;
const KNOB_W: u32 = 23;
const DIGITS: (u32, u32) = (302, 66);
/// Main bar: 462 x 33, empty at row 0 and filled at row 33.
const BAR: (u32, u32) = (462, 33);
/// Character bar: 302 x 33; empty rows 66 and 132, filled 99 and 165 for
/// women and men.
const SMALL_BAR: (u32, u32) = (302, 33);
/// The bar lies this far below its area's top.
const BAR_DOWN: i32 = 3;
/// The main rows' values, below their area's top.
const VALUE_DOWN: i32 = 10;
const TRACK: (u32, u32, u32, u32) = (519, 0, 55, 524);
const THUMB: (u32, u32, u32) = (574, 47, 156);
const THUMB_AT_X: i32 = 1217;
const THUMB_TRAVEL: i32 = 360;
const ARROW_X: [u32; 2] = [574, 630];
const ARROW_Y: u32 = 156;
const ARROW: (u32, u32) = (56, 30);

/// Half the thumb and its travel.
pub const THUMB_DRAG: (i32, i32) = (THUMB.2 as i32 / 2, THUMB_TRAVEL);

/// The three digit places and "%" of a value.
fn draw_value(
    canvas: &mut Canvas,
    sheet: &Arc<Image>,
    art: &SoundSheet,
    v: f32,
    x: [i32; 4],
    y: i32,
) {
    let (w, h) = art.digit;
    let n = percent(v);
    let glyph = |d: u32| (DIGITS.0 + w * d, DIGITS.1, w, h);
    if n >= 100 {
        cell(canvas, sheet, glyph(n / 100), x[0], y);
    }
    if n >= 10 {
        cell(canvas, sheet, glyph(n / 10 % 10), x[1], y);
    }
    cell(canvas, sheet, glyph(n % 10), x[2], y);
    cell(canvas, sheet, glyph(10), x[3], y);
}

pub(crate) struct Draw<'a> {
    pub tables: &'static Tables,
    pub art: &'a SoundSheet,
    pub areas: &'a [Area],
    pub ui: &'a Ui,
    pub st: &'a Settings,
    pub scroll: i32,
}

pub(crate) fn draw(canvas: &mut Canvas, d: &Draw, cover: &Arc<Image>, sheet: &Arc<Image>) {
    let s = d.scroll;
    let height = (cover.height.saturating_sub(s as u32)).min(VIEW_BOTTOM as u32);
    cell(
        canvas,
        cover,
        (0, s as u32, cover.width, height),
        COVER_X,
        0,
    );
    let st = d.st;
    let knob_h = d.art.knob_h;
    for a in d.areas {
        let Some(a) = on_screen(a, s) else { continue };
        let id = a.id;
        let row = |enabled: bool, chosen: bool| button_row(d.ui, id, enabled, chosen);
        let toggle = |canvas: &mut Canvas, x: i32, on: bool| {
            let src = (TOGGLE.0, TOGGLE.1 * row(true, on), TOGGLE.1, TOGGLE.1);
            cell(canvas, sheet, src, x, a.top);
        };
        match channel(id) {
            Some((c, false)) => {
                let right = matches!(c, Channel::Character(i) if i % 2 == 1);
                let x = if right { RIGHT_TOGGLE_X } else { a.left };
                toggle(canvas, x, enabled(st, c));
            }
            Some((Channel::Character(i), true)) => {
                let male = d.tables.voices.get(i).is_some_and(|v| v.male);
                let (w, h) = SMALL_BAR;
                let empty = if male { 132 } else { 66 };
                let y = a.top + BAR_DOWN;
                cell(canvas, sheet, (0, empty, w, h), a.left, y);
                if !enabled(st, Channel::Character(i)) {
                    continue;
                }
                let v = st.voice_group[i].clamp(0.0, 1.0);
                let travel = (w - KNOB_W) as f32;
                let fill = 12 + (v * travel) as u32;
                cell(canvas, sheet, (0, empty + h, fill, h), a.left, y);
                let knob_y = if male { 4 * knob_h } else { 0 };
                let r = row(true, false).min(2);
                let knob = (KNOB_X, knob_y + knob_h * r, KNOB_W, knob_h);
                cell(canvas, sheet, knob, a.left + (v * travel) as i32, a.top);
                let digits = d.art.char_digits.map(|x| a.left + x);
                let y = a.top - d.art.char_digits_up;
                draw_value(canvas, sheet, d.art, v, digits, y);
            }
            Some((c, true)) => {
                let (w, h) = BAR;
                let y = a.top + BAR_DOWN;
                cell(canvas, sheet, (0, 0, w, h), a.left, y);
                if !enabled(st, c) {
                    continue;
                }
                let v = volume(st, c).clamp(0.0, 1.0);
                let travel = (w - KNOB_W) as f32;
                cell(
                    canvas,
                    sheet,
                    (0, h, 12 + (v * travel) as u32, h),
                    a.left,
                    y,
                );
                let r = row(true, false).min(2);
                let knob = (KNOB_X, knob_h * r, KNOB_W, knob_h);
                cell(canvas, sheet, knob, a.left + (v * travel) as i32, a.top);
                let digits = d.art.main_digits;
                draw_value(canvas, sheet, d.art, v, digits, a.top + VALUE_DOWN);
            }
            None if id == ids::CUT_VOICE => toggle(canvas, a.left, st.cut_voice),
            None if id == scroll_ids::UP || id == scroll_ids::DOWN => {
                let k = (id - scroll_ids::UP) as usize;
                let on = if k == 0 { s > 0 } else { s < MAX_SCROLL };
                let (w, h) = ARROW;
                let src = (ARROW_X[k], ARROW_Y + h * row(on, false), w, h);
                cell(canvas, sheet, src, a.left, a.top);
            }
            None => {}
        }
    }
    cell(canvas, sheet, TRACK, TRACK_AT.0, TRACK_AT.1);
    let (tx, tw, th) = THUMB;
    let r = button_row(d.ui, scroll_ids::TRACK, true, false).min(2);
    let top = thumb_top(s, MAX_SCROLL, THUMB_TRAVEL);
    cell(canvas, sheet, (tx + tw * r, 0, tw, th), THUMB_AT_X, top);
}

/// The help line of a control. The voice stop toggle has none: the program
/// tests the wrong group of ids for it.
pub fn help(tables: &Tables, id: i32) -> Option<String> {
    let line = match id {
        0 => "全てのサウンドの「ON/OFF」設定",
        1 => "全てのサウンドの音量調整",
        256 => "BGMの「ON/OFF」設定",
        257 => "BGMの音量調整",
        512 => "全ての音声の「ON/OFF」設定",
        513 => "全ての音声音量調整",
        768 => "SEの「ON/OF」F設定",
        769 => "SEの音量調整",
        1024 => "HシーンのSEの「ON/OF」F設定",
        1025 => "HシーンのSEの音量調整",
        scroll_ids::UP => "設定項目を上方向へスクロールします",
        scroll_ids::DOWN => "設定項目を下方向へスクロールします",
        scroll_ids::TRACK => "設定項目をスクロールします",
        _ => {
            let (Channel::Character(i), bar) = channel(id)? else {
                return None;
            };
            let name = tables.voices.get(i)?.name;
            return Some(match bar {
                false => format!("「{name}」音声の「ON/OFF」設定"),
                true => format!("「{name}」音量調整"),
            });
        }
    };
    Some(line.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(id: i32, left: i32, w: i32) -> Area {
        Area {
            id,
            left,
            top: 58,
            right: left + w,
            bottom: 97,
        }
    }

    #[test]
    fn ids_name_their_channels() {
        assert_eq!(channel(0), Some((Channel::All, false)));
        assert_eq!(channel(513), Some((Channel::Voice, true)));
        assert_eq!(channel(768), Some((Channel::Effect, false)));
        assert_eq!(channel(1025), Some((Channel::HEffect, true)));
        assert_eq!(channel(1290), Some((Channel::Character(10), false)));
        assert_eq!(channel(1538), Some((Channel::Character(2), true)));
        assert_eq!(channel(2048), None);
        assert_eq!(channel(3845), None);
    }

    #[test]
    fn bars_run_439_and_279_pixels() {
        let main = area(1, 537, 462);
        assert_eq!(bar_value(&main, 548), 0.0);
        assert_eq!(bar_value(&main, 548 + 439), 1.0);
        let small = area(1536, 395, 302);
        assert_eq!(bar_value(&small, 406), 0.0);
        assert_eq!(bar_value(&small, 406 + 279), 1.0);
        assert_eq!(percent(0.95), 95);
        assert_eq!(percent(1.0), 100);
    }

    #[test]
    fn toggles_switch_their_channel_only() {
        let mut st = Settings::default();
        assert!(apply(&mut st, 1024));
        assert!(!st.heffects_on && st.effects_on);
        assert!(apply(&mut st, 1281));
        assert!(!st.voice_group_on[1] && st.voice_on);
        assert!(!apply(&mut st, 1));
    }
}

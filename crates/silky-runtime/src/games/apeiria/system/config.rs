//! The settings page: a long picture (`system_cover_p`) that scrolls under
//! the controls of `config00.area`.

use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::area::Area;

use super::tables::ColumnArt;
use super::{button_row, cell, letters, scroll_ids};
use crate::render::Canvas;
use crate::system::{RightClick, Settings};
use crate::text::TextRenderer;
use crate::ui::Ui;

/// The furthest the page scrolls, and the step of the arrows and wheel.
pub const MAX_SCROLL: i32 = 680;
pub const STEP: i32 = 68;
/// The content is cut here, by the strip.
pub const VIEW_BOTTOM: i32 = 695;
/// The picture's left edge.
const COVER_X: i32 = 279;

/// Toggle ids.
pub mod ids {
    pub const TYPEWRITER: i32 = 0;
    pub const SKIP: i32 = 256;
    pub const AUTO: i32 = 512;
    pub const KEEP_AUTO: i32 = 768;
    pub const KEEP_SKIP: i32 = 1024;
    pub const AUTO_SAVE: i32 = 1280;
    pub const HELP_BALLOON: i32 = 1536;
    pub const FIXED_WINDOW: i32 = 1792;
    pub const TEXT_SPEED: i32 = 1;
    pub const SKIP_SPEED: i32 = 257;
    pub const AUTO_SPEED: i32 = 513;
    /// Red, green, blue, transparency.
    pub const COLOUR: i32 = 2048;
    /// Normal, fast, off.
    pub const EFFECT: i32 = 2304;
    /// The eight confirmations.
    pub const CONFIRM: i32 = 2560;
    /// The six choices of the right click.
    pub const RIGHT_CLICK: i32 = 2816;
}

/// What a right click does, in the order of the buttons (and of the value
/// the game keeps, `/Config/System`).
pub const RIGHT_CLICKS: [RightClick; 6] = [
    RightClick::HideWindow,
    RightClick::Auto,
    RightClick::Settings,
    RightClick::Skip,
    RightClick::Load,
    RightClick::Save,
];

/// Question (see [`crate::screens::question`]) of each confirmation
/// toggle, in their order.
pub const CONFIRMS: [usize; 8] = {
    use crate::screens::question::*;
    [
        SAVE,
        OVERWRITE,
        LOAD,
        DELETE_ALL,
        QUIT,
        DELETE,
        TITLE,
        SCENE_SELECT,
    ]
};

/// The skip and auto modes, which the page's toggles switch like the
/// window's buttons.
#[derive(Debug, Clone, Copy, Default)]
pub struct Modes {
    pub skip: bool,
    pub auto: bool,
}

/// Whether toggle `id` is on; `None` for other controls.
pub fn toggle(st: &Settings, m: Modes, id: i32) -> Option<bool> {
    Some(match id {
        ids::TYPEWRITER => st.typewriter,
        ids::SKIP => m.skip,
        ids::AUTO => m.auto,
        ids::KEEP_AUTO => st.keep_auto_after_choices,
        ids::KEEP_SKIP => st.keep_skip_after_choices,
        ids::AUTO_SAVE => st.auto_save_at_choices,
        ids::HELP_BALLOON => st.tooltips,
        ids::FIXED_WINDOW => st.fixed_window,
        _ => return confirm_of(id).map(|q| st.confirm[q]),
    })
}

fn confirm_of(id: i32) -> Option<usize> {
    let k = usize::try_from(id - ids::CONFIRM).ok()?;
    CONFIRMS.get(k).copied()
}

/// The value of slider `id`, 0 to 1, and whether it can be moved: each
/// speed only while its toggle is on.
pub fn slider(st: &Settings, m: Modes, id: i32) -> Option<(f32, bool)> {
    Some(match id {
        ids::TEXT_SPEED => (st.text_speed, st.typewriter),
        ids::SKIP_SPEED => (st.skip_speed, m.skip),
        ids::AUTO_SPEED => (st.auto_speed, m.auto),
        2048..=2050 => (st.window_color[(id - ids::COLOUR) as usize], true),
        // Transparency.
        2051 => (1.0 - st.window_opacity, true),
        _ => return None,
    })
}

/// The slider value for a pointer at `x` on its area: the knob is 16 wide.
pub fn slider_value(a: &Area, x: i32) -> f32 {
    ((x - a.left - 8) as f32 / (a.width() as f32 - 16.0)).clamp(0.0, 1.0)
}

/// Left of the knob for a value.
fn knob_x(a: &Area, v: f32) -> i32 {
    a.left + (v.clamp(0.0, 1.0) * (a.width() as f32 - 16.0)) as i32
}

/// Sets slider `id`. Returns false if it cannot be moved.
pub fn set_slider(st: &mut Settings, m: Modes, id: i32, v: f32) -> bool {
    if !slider(st, m, id).is_some_and(|(_, on)| on) {
        return false;
    }
    match id {
        ids::TEXT_SPEED => st.text_speed = v,
        ids::SKIP_SPEED => st.skip_speed = v,
        ids::AUTO_SPEED => st.auto_speed = v,
        2048..=2050 => st.window_color[(id - ids::COLOUR) as usize] = v,
        _ => st.window_opacity = 1.0 - v,
    }
    true
}

/// A click on a control that is not a slider. Returns false if `id` is
/// none.
pub fn apply(st: &mut Settings, m: &mut Modes, id: i32) -> bool {
    match id {
        ids::TYPEWRITER => st.typewriter ^= true,
        ids::SKIP => {
            m.skip ^= true;
            m.auto = false;
        }
        ids::AUTO => {
            m.auto ^= true;
            m.skip = false;
        }
        ids::KEEP_AUTO => st.keep_auto_after_choices ^= true,
        ids::KEEP_SKIP => st.keep_skip_after_choices ^= true,
        ids::AUTO_SAVE => st.auto_save_at_choices ^= true,
        ids::HELP_BALLOON => st.tooltips ^= true,
        ids::FIXED_WINDOW => st.fixed_window ^= true,
        2304..=2306 => st.effect_speed = (id - ids::EFFECT) as u8,
        2816..=2821 => st.right_click = RIGHT_CLICKS[(id - ids::RIGHT_CLICK) as usize],
        _ => match confirm_of(id) {
            Some(q) => st.confirm[q] ^= true,
            None => return false,
        },
    }
    true
}

/// The reset button: the page's settings as a new install has them.
pub fn reset(st: &mut Settings, d: &Settings) {
    st.typewriter = d.typewriter;
    st.text_speed = d.text_speed;
    st.skip_speed = d.skip_speed;
    st.auto_speed = d.auto_speed;
    st.keep_auto_after_choices = d.keep_auto_after_choices;
    st.keep_skip_after_choices = d.keep_skip_after_choices;
    st.auto_save_at_choices = d.auto_save_at_choices;
    st.tooltips = d.tooltips;
    st.fixed_window = d.fixed_window;
    st.window_color = d.window_color;
    st.window_opacity = d.window_opacity;
    st.effect_speed = d.effect_speed;
    st.right_click = d.right_click;
    st.confirm = d.confirm;
}

// Cells of `system_p`.
const TOGGLE: u32 = 34;
/// The track under the thumb, and where it goes on this page and the
/// sound page.
const TRACK: (u32, u32, u32, u32) = (34, 0, 55, 524);
pub const TRACK_AT: (i32, i32) = (1213, 102);
const THUMB: (u32, u32, u32) = (89, 47, 247);
const THUMB_AT: (i32, i32) = (1217, 106);
const THUMB_TRAVEL: i32 = 270;
const ARROW_X: [u32; 2] = [89, 145];
const ARROW_Y: u32 = 247;
const ARROW: (u32, u32) = (56, 30);
/// The speed sliders' wedge-shaped groove.
const GROOVE: (u32, u32, u32, u32) = (230, 352, 333, 25);
const KNOB: (u32, u32, u32, u32) = (89, 367, 16, 27);
const EFFECT_TRACK: (u32, u32, u32, u32) = (563, 352, 284, 34);
const RADIO: (u32, u32, u32, u32) = (847, 352, 29, 33);
const RADIO_CHOSEN_Y: u32 = 418;
const PLATE: (u32, u32, u32) = (230, 284, 44);
/// The message window's colour sample and the sample text.
const SAMPLE_BOX: (i32, u32, u32) = (453, 571, 71);
const SAMPLE_X: f32 = 598.0;
const SAMPLE_SIZE: f32 = 30.0;
/// The sample's baseline below the top of its 30 pixel line.
const SAMPLE_BASELINE: i32 = 26;
pub const SAMPLE: &str = "メッセージサンプル";
/// The sample stays whole this long before it starts again.
const SAMPLE_HOLD_MS: u64 = 500;

/// Characters of the sample shown `ms` after the page opened, with one
/// step every `(1 - speed) * 150` ms.
pub fn sample_chars(speed: f32, ms: u64) -> usize {
    let per = (((1.0 - speed.clamp(0.0, 1.0)) * 150.0) as u64).max(1);
    let n = SAMPLE.chars().count() as u64;
    (ms % (n * per + SAMPLE_HOLD_MS) / per).min(n) as usize
}

/// The top of the scroll thumb.
pub fn thumb_top(scroll: i32, max: i32, travel: i32) -> i32 {
    THUMB_AT.1 + scroll.clamp(0, max) * travel / max.max(1)
}

/// The scroll for a pointer at `y` on the track (the thumb's middle goes
/// there).
pub fn scroll_at(y: i32, half: i32, max: i32, travel: i32) -> i32 {
    let f = (y - THUMB_AT.1 - half).clamp(0, travel);
    (f as f32 * max as f32 / travel as f32).round() as i32
}

/// Half the thumb of this page and its travel.
pub const THUMB_DRAG: (i32, i32) = (THUMB.2 as i32 / 2, THUMB_TRAVEL);

/// An area as it is on screen with the page scrolled; `None` when it left
/// the view. The scroll bar stays.
pub fn on_screen(a: &Area, scroll: i32) -> Option<Area> {
    if (scroll_ids::UP..=scroll_ids::TRACK).contains(&a.id) || a.id >= 3840 {
        return Some(*a);
    }
    let (top, bottom) = (a.top - scroll, a.bottom - scroll);
    (bottom > 0 && top < VIEW_BOTTOM).then_some(Area { top, bottom, ..*a })
}

pub(crate) struct Draw<'a> {
    pub art: &'a ColumnArt,
    pub areas: &'a [Area],
    pub ui: &'a Ui,
    pub st: &'a Settings,
    pub modes: Modes,
    pub scroll: i32,
    /// Time since the page opened, for the sample text.
    pub ms: u64,
}

pub(crate) fn draw(
    canvas: &mut Canvas,
    d: &Draw,
    cover: &Arc<Image>,
    sheet: &Arc<Image>,
    text: Option<&TextRenderer>,
) {
    let s = d.scroll;
    let height = (cover.height.saturating_sub(s as u32)).min(VIEW_BOTTOM as u32) as i32;
    // The colour sample lies on the page's background: the picture stays
    // away from it.
    let (bx, bw, bh) = SAMPLE_BOX;
    let (hole_top, hole_bottom) = (
        (d.art.sample_box_y - s).clamp(0, height),
        (d.art.sample_box_y - s + bh as i32).clamp(0, height),
    );
    let right = bx + bw as i32;
    let end = COVER_X + cover.width as i32;
    for (left, top, right, bottom) in [
        (COVER_X, 0, end, hole_top),
        (COVER_X, hole_top, bx, hole_bottom),
        (right, hole_top, end, hole_bottom),
        (COVER_X, hole_bottom, end, height),
    ] {
        let part = (
            (left - COVER_X) as u32,
            (s + top) as u32,
            (right - left) as u32,
            (bottom - top) as u32,
        );
        cell(canvas, cover, part, left, top);
    }
    let st = d.st;
    // The colour of the message window.
    let c = st.window_color.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
    let alpha = (st.window_opacity.clamp(0.0, 1.0) * 255.0) as u8;
    canvas.fill(
        bx,
        d.art.sample_box_y - s,
        bw,
        bh,
        [c[0], c[1], c[2], alpha],
    );
    if let Some(tr) = text {
        let n = match st.typewriter {
            true => sample_chars(st.text_speed, d.ms),
            false => SAMPLE.chars().count(),
        };
        let line: String = SAMPLE.chars().take(n).collect();
        let y = (d.art.sample_text_y - s + SAMPLE_BASELINE) as f32;
        letters(tr, canvas, &line, (SAMPLE_X, y), SAMPLE_SIZE, [255; 4]);
    }
    let effect_y = d.art.effect_y - s;
    for a in d.areas {
        let Some(a) = on_screen(a, s) else { continue };
        let id = a.id;
        let row = |enabled: bool, chosen: bool| button_row(d.ui, id, enabled, chosen);
        if let Some(on) = toggle(st, d.modes, id) {
            let r = row(true, on);
            cell(
                canvas,
                sheet,
                (0, r * TOGGLE, TOGGLE, TOGGLE),
                a.left,
                a.top,
            );
        } else if let Some((v, on)) = slider(st, d.modes, id) {
            // The speed grooves come from the sheet, the colour bars are
            // part of the picture.
            let speed = id < ids::COLOUR;
            if speed {
                cell(canvas, sheet, GROOVE, a.left, a.top + 1);
            }
            if on {
                let (kx, ky, w, h) = KNOB;
                let r = row(true, false).min(2);
                cell(canvas, sheet, (kx, ky + h * r, w, h), knob_x(&a, v), a.top);
            }
        } else if (ids::EFFECT..ids::EFFECT + 3).contains(&id) {
            let k = id - ids::EFFECT;
            if k == 0 {
                cell(canvas, sheet, EFFECT_TRACK, a.left, effect_y);
            }
            let (rx, ry, w, h) = RADIO;
            let at = (a.left, effect_y + 1);
            if st.effect_speed as i32 == k {
                cell(canvas, sheet, (rx, RADIO_CHOSEN_Y, w, h), at.0, at.1);
            }
            let r = row(true, false);
            if r > 0 {
                cell(canvas, sheet, (rx, ry + h * r.min(2), w, h), at.0, at.1);
            }
        } else if (ids::RIGHT_CLICK..ids::RIGHT_CLICK + 6).contains(&id) {
            let k = (id - ids::RIGHT_CLICK) as u32;
            let (px, w, h) = PLATE;
            let r = row(true, st.right_click == RIGHT_CLICKS[k as usize]);
            let src = (px + (k % 3) * w, (r + (k / 3) * 4) * h, w, h);
            cell(canvas, sheet, src, a.left, a.top);
        } else if id == scroll_ids::UP || id == scroll_ids::DOWN {
            let k = (id - scroll_ids::UP) as usize;
            let enabled = if k == 0 { s > 0 } else { s < MAX_SCROLL };
            let (w, h) = ARROW;
            let src = (ARROW_X[k], ARROW_Y + h * row(enabled, false), w, h);
            cell(canvas, sheet, src, a.left, a.top);
        }
    }
    cell(canvas, sheet, TRACK, TRACK_AT.0, TRACK_AT.1);
    let (tx, tw, th) = THUMB;
    let r = button_row(d.ui, scroll_ids::TRACK, true, false).min(2);
    let top = thumb_top(s, MAX_SCROLL, THUMB_TRAVEL);
    cell(canvas, sheet, (tx + tw * r, 0, tw, th), THUMB_AT.0, top);
}

/// The help line of a control.
pub fn help(id: i32) -> Option<&'static str> {
    Some(match id {
        ids::TYPEWRITER => "メッセージ表示「一文字ずつ表示／一括又表示」設定",
        ids::TEXT_SPEED => "メッセージ表示速度",
        ids::SKIP => "既読スキップ「ON/OFF」設定",
        ids::SKIP_SPEED => "既読スキップ速度設定",
        ids::AUTO => "文章自動再生「ON/OFF」設定",
        ids::AUTO_SPEED => "文章自動再生速度設定",
        ids::KEEP_AUTO => "選択肢後に文章の自動再生継続「ON/OFF」設定",
        ids::KEEP_SKIP => "選択肢後にスキップ継続「ON/OFF」設定",
        ids::AUTO_SAVE => "選択肢でオートセーブ「ON/OFF」設定",
        ids::HELP_BALLOON => "メッセージウィンドウ吹き出しヘルプ表示「ON/OFF」設定",
        ids::FIXED_WINDOW => "メッセージウィンドウ移動「ON/OFF」設定",
        2048..=2051 => "メッセージウィンドウの「色／透明度」設定",
        2304..=2306 => "画面演出効果の速度を設定します",
        2560..=2567 => "各種確認ダイアログの「表示/非表示」設定",
        2816..=2821 => "メッセージ表示中に右クリックした時の動作設定",
        scroll_ids::UP => "設定項目を上方向へスクロールします",
        scroll_ids::DOWN => "設定項目を下方向へスクロールします",
        scroll_ids::TRACK => "設定項目をスクロールします",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(id: i32, left: i32, top: i32, w: i32, h: i32) -> Area {
        Area {
            id,
            left,
            top,
            right: left + w,
            bottom: top + h,
        }
    }

    #[test]
    fn knobs_run_317_and_334_pixels() {
        let speed = area(1, 615, 61, 333, 27);
        assert_eq!(slider_value(&speed, 623), 0.0);
        assert_eq!(slider_value(&speed, 623 + 317), 1.0);
        assert_eq!(knob_x(&speed, 1.0), 615 + 317);
        let colour = area(2048, 602, 535, 350, 27);
        assert_eq!(knob_x(&colour, 1.0), 602 + 334);
    }

    #[test]
    fn a_speed_moves_only_while_its_toggle_is_on() {
        let mut st = Settings::default();
        let mut m = Modes::default();
        assert!(!set_slider(&mut st, m, ids::AUTO_SPEED, 0.9));
        assert!(apply(&mut st, &mut m, ids::AUTO));
        assert!(m.auto && !m.skip);
        assert!(set_slider(&mut st, m, ids::AUTO_SPEED, 0.9));
        assert_eq!(st.auto_speed, 0.9);
        st.typewriter = false;
        assert!(!set_slider(&mut st, m, ids::TEXT_SPEED, 0.9));
    }

    #[test]
    fn controls_set_their_values() {
        use crate::screens::question;
        let (mut st, mut m) = (Settings::default(), Modes::default());
        assert!(apply(&mut st, &mut m, 2561));
        assert!(!st.confirm[question::OVERWRITE]);
        assert!(apply(&mut st, &mut m, 2817));
        assert_eq!(st.right_click, RightClick::Auto);
        assert!(apply(&mut st, &mut m, 2818));
        assert_eq!(st.right_click, RightClick::Settings);
        assert!(apply(&mut st, &mut m, 2306));
        assert_eq!(st.effect_speed, 2);
        assert!(set_slider(&mut st, m, 2051, 0.25));
        assert_eq!(st.window_opacity, 0.75);
        assert!(!apply(&mut st, &mut m, 3845));
    }

    #[test]
    fn scrolling_moves_the_thumb_and_the_controls() {
        assert_eq!(thumb_top(0, MAX_SCROLL, THUMB_TRAVEL), 106);
        assert_eq!(thumb_top(MAX_SCROLL, MAX_SCROLL, THUMB_TRAVEL), 376);
        assert_eq!(scroll_at(376 + 123, 123, MAX_SCROLL, THUMB_TRAVEL), 680);
        let a = area(2816, 395, 1167, 284, 44);
        assert!(on_screen(&a, 0).is_none());
        assert_eq!(on_screen(&a, 680).unwrap().top, 487);
    }

    #[test]
    fn the_sample_types_at_the_text_speed() {
        assert_eq!(sample_chars(0.5, 0), 0);
        assert_eq!(sample_chars(0.5, 75 * 3), 3);
        assert_eq!(sample_chars(0.5, 75 * 9 + 400), 9);
        assert_eq!(sample_chars(0.5, 75 * 9 + 500), 0);
    }
}

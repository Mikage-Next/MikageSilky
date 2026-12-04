//! きまぐれテンプテーション's message window and button bar.
//!
//! The window is a band of `message_p.akb` (rows 0..220, an alpha mask the
//! engine fills with the window colour; rows 220..440, a diamond texture)
//! whose top is the `/Config/MesWnd/Pos` setting, 505 unless the player
//! drags the window. The text sits in a box from (280, 66) to (1120, 202)
//! below that top, and the speaker name, when the script gives one, is one
//! line above it at (280, 30).
//!
//! The bar is thirteen 44 x 36 buttons along the bottom edge, drawn from
//! the same sheet: button `n` is column `n` from x = 682, state rows from
//! y = 440 (normal, hover, pressed or on, off). `mes_o.area` holds their
//! click areas, in screen pixels, and the hide cross (id 13) relative to
//! the window top. The cross is a 33 x 33 cell from (682, 584).

use std::sync::Arc;

use silky_format::area::{self, Area};

use crate::assets::Assets;
use crate::render::Canvas;
use crate::text::TextRenderer;
use crate::ui::{bar, Button, State, Ui};
use crate::Result;

/// Top of the message window (`/Config/MesWnd/Pos` default).
pub const TOP: i32 = 505;
/// The alpha mask and the texture over it on `message_p.akb`.
pub const BAND: (u32, u32, u32, u32) = (0, 0, 1280, 220);
pub const TEXTURE: (u32, u32, u32, u32) = (0, 220, 1280, 220);

/// Left of the text box, and where the first line's baseline falls below
/// the window top (measured under Wine: kana rows 582..602 at the top).
pub const TEXT_LEFT: f32 = 280.0;
pub const TEXT_BASELINE: f32 = 602.0;
/// Pen advance of a full-width character, the line pitch and the box width.
pub const TEXT_CELL: f32 = 28.0;
pub const TEXT_LINE: f32 = 36.0;
pub const TEXT_WIDTH: f32 = 840.0;

/// The button cells.
const SHEET: (u32, u32) = (682, 440);
const CELL: (u32, u32) = (44, 36);
const CROSS_SHEET: (u32, u32) = (682, 584);
const CROSS_CELL: u32 = 33;
/// The bar ids: the hide cross, and the last button, which folds the
/// other buttons away and back.
const CROSS: i32 = 13;
const FOLD: i32 = 12;
/// The notebook button, which blinks when the notebook is unlocked: five
/// rounds of 400 ms, lit on the first, third and fifth.
const NOTEBOOK: i32 = 11;
const BLINK_ROUND_MS: u64 = 400;
const BLINK_ROUNDS: u64 = 5;
/// The tooltip of each button (by `mes_o.area` id) that shows above it
/// while the pointer is on it, and above the notebook button while it
/// blinks. `\n` breaks a line. The cross has one too.
const HELP: [(i32, &str); 14] = [
    (0, "セーブ画面を開きます"),
    (1, "ロード画面を開きます"),
    (2, "クイックセーブします"),
    (3, "クイックロードします"),
    (4, "音声をループ再生します"),
    (5, "未読文章、選択肢又はシーンの\n始まりまでジャンプします"),
    (6, "履歴を表示します"),
    (7, "文章の自動再生を開始します"),
    (8, "既読文章をスキップします"),
    (9, "既読・未読両方スキップします"),
    (10, "環境設定を開きます"),
    (11, "捜査手帳を開きます"),
    (12, "メニューの開閉をします"),
    (CROSS, "メッセージウィンドウを\n非表示にします"),
];
/// Pieces of the balloon on `message_p.akb`: 30 pixel corners, 18 pixel
/// edges and middle, three rows (top, side, bottom) at these tops, and the
/// point.
const BALLOON_ROWS: [u32; 3] = [680, 710, 740];
const BALLOON_POINT: (u32, u32, u32, u32) = (30, 830, 30, 30);
/// Glyph size of the balloon text, over 18 pixel cells.
const HELP_GLYPH: f32 = 14.0;
const HELP_BASELINE: f32 = 13.0;
/// Folding the bar moves the twelve buttons down off the screen, and
/// unfolding moves them back, in twelve steps of the engine's sprite
/// animation, one every 15 ms, in a straight line. The first pass shows the
/// start, the thirteenth lands on the end. Nothing waits for it: clicks
/// and keys work while the buttons move.
const SLIDE_PASSES: i64 = 12;
const SLIDE_PASS_MS: u64 = 15;
const SCREEN_H: i32 = 720;

/// Click-wait bat: four 84 x 84 frames down the sheet at (1281, 0) (a
/// second set at x = 1365 is used while a voice plays), at (1126, window
/// top + 90). The engine steps it every tenth tick, 200 ms as measured
/// for 景の海のアペイリア, which runs the same animation code.
const WAIT_SHEET: (u32, u32) = (1281, 0);
const WAIT_CELL: u32 = 84;
const WAIT_FRAMES: u64 = 4;
const WAIT_FRAME_MS: u64 = 200;
const WAIT_POS: (i32, i32) = (1126, TOP + 90);

/// What a button of the bar does, by its `mes_o.area` id, as a [`bar`]
/// action: save, load, quick save, quick load, voice loop, jump to the
/// next selection (the executable's scene skip), backlog, auto, skip read
/// text, skip all text, settings, notebook, fold the bar.
pub fn action(id: i32) -> i32 {
    match id {
        0 => bar::SAVE,
        1 => bar::LOAD,
        2 => bar::QUICK_SAVE,
        3 => bar::QUICK_LOAD,
        4 => bar::LOOP_VOICE,
        5 => bar::NEXT_CHOICE,
        6 => bar::BACKLOG,
        7 => bar::AUTO,
        8 => bar::SKIP,
        9 => bar::SKIP_ALL,
        10 => bar::CONFIG,
        11 => bar::K1_NOTEBOOK,
        FOLD => bar::RING,
        _ => bar::HIDE,
    }
}

/// The sound a press on bar button `action` plays (a grey button plays
/// none): quick save and quick load have their own, the cross plays the
/// cancel sound (`/Config/Sound/Cancel`) and the others the OK sound.
pub fn press_sound(action: i32) -> &'static str {
    match action {
        bar::QUICK_SAVE => "ses_003.wav",
        bar::QUICK_LOAD => "ses_004.wav",
        bar::HIDE => "ses_002.wav",
        _ => super::chrome::OK_SOUND,
    }
}

/// What the state of the bar's buttons follows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Facts {
    /// Skipping all text, or the jump to the next unread text or
    /// selection is running (the engine's one skip flag).
    pub skipping: bool,
    /// Skipping read text (`/Config/OneMes`).
    pub read_skip: bool,
    /// The message shown was read before.
    pub read: bool,
    /// A selection of the message window is up (not a message).
    pub choice: bool,
    /// H 69: a scene of the scene list is replayed.
    pub replay: bool,
    /// H 68: the jump is not allowed.
    pub no_jump: bool,
    /// The backlog has lines.
    pub log: bool,
    /// Some save slot holds a save.
    pub saves: bool,
    /// A quick slot holds a save.
    pub quick: bool,
    /// Byte 899: the notebook is unlocked.
    pub notebook: bool,
    pub auto: bool,
    pub loop_voice: bool,
}

/// A button drawn as the pointer says.
pub const CELL_FREE: u8 = 0;
/// A button shown on (its pressed row): the mode it stands for is on.
pub const CELL_ON: u8 = 2;
/// A grey button, which takes no press.
pub const CELL_OFF: u8 = 3;

/// The state of each bar button, by `mes_o.area` id, as the engine works
/// it out. While skipping all text (or jumping) everything is grey but
/// the skip-all button, which shows on; while read text is skipped over
/// read text most buttons are grey too. At a selection the save, load,
/// history and settings buttons stay usable through a skip.
pub fn cells(f: &Facts) -> [u8; 14] {
    let msg = !f.choice;
    let fast = f.read_skip && f.read;
    let busy = (f.skipping || fast) && msg;
    let off = |grey: bool| if grey { CELL_OFF } else { CELL_FREE };
    let on = |grey: bool, lit: bool| match (grey, lit) {
        (true, _) => CELL_OFF,
        (false, true) => CELL_ON,
        (false, false) => CELL_FREE,
    };
    [
        off(busy || f.replay),
        off(busy || !f.saves || f.replay),
        off(busy || f.replay),
        off(busy || !f.quick || f.replay),
        on(f.skipping || (fast && msg), f.loop_voice),
        off(f.skipping || f.choice || f.replay || f.no_jump || fast || !f.read),
        off(busy || !f.log),
        on(f.skipping || fast, f.auto),
        on(f.skipping, f.read_skip),
        if f.skipping { CELL_ON } else { off(fast) },
        off(busy),
        off(f.skipping || (fast && msg) || f.replay || !f.notebook),
        off(f.skipping || f.read_skip),
        CELL_FREE,
    ]
}

/// Whether the button of `action_id` takes a press, by `cells`.
pub fn enabled(cells: &[u8; 14], action_id: i32) -> bool {
    (0..=CROSS)
        .find(|&id| action(id) == action_id)
        .map_or(true, |id| cells[id as usize] != CELL_OFF)
}

pub struct Bar {
    /// (id, click area in screen pixels).
    areas: Vec<(i32, Area)>,
}

impl Bar {
    pub fn load(assets: &Assets) -> Result<Self> {
        let mut areas = Vec::new();
        for mut a in area::parse(&assets.data("mes_o.area")?)? {
            if !(0..=CROSS).contains(&a.id) {
                continue;
            }
            if a.id == CROSS {
                a.top += TOP;
                a.bottom += TOP;
            }
            areas.push((a.id, a));
        }
        Ok(Self { areas })
    }

    /// Buttons that show: with the bar folded, the last button and the
    /// cross.
    fn shown<'a>(&'a self, ui: &'a Ui) -> impl Iterator<Item = &'a (i32, Area)> {
        self.areas
            .iter()
            .filter(move |(id, _)| !ui.ring_closed || *id >= FOLD)
    }

    /// How far button `id` is below its place while the bar slides.
    fn slide_dy(ui: &Ui, id: i32, top: i32) -> Option<i32> {
        let (opening, start) = ui.k1_fold?;
        if id >= FOLD {
            return None;
        }
        slide_offset(opening, ui.clock.saturating_sub(start), SCREEN_H - top)
    }

    /// The tooltip balloon: above the button under the pointer when the
    /// tooltips are on, otherwise above the notebook button during its
    /// blink.
    pub fn draw_help(
        &self,
        canvas: &mut Canvas,
        assets: &mut Assets,
        ui: &Ui,
        text: &TextRenderer,
    ) -> Result<()> {
        let hovered = match ui.hover {
            Some(Button::Bar(action_id)) if ui.tooltips => self
                .shown(ui)
                .map(|(id, _)| *id)
                .find(|id| action(*id) == action_id),
            _ => None,
        };
        let blinking = ui
            .k1_blink
            .is_some_and(|start| ui.clock.saturating_sub(start) < BLINK_ROUND_MS * BLINK_ROUNDS);
        let id = match hovered {
            Some(id) => id,
            None if blinking && !ui.ring_closed => NOTEBOOK,
            None => return Ok(()),
        };
        let Some((_, area)) = self.areas.iter().find(|(i, _)| *i == id) else {
            return Ok(());
        };
        let Some((_, line)) = HELP.iter().find(|(i, _)| *i == id) else {
            return Ok(());
        };
        let sheet = assets.image("message_p.akb")?;
        let lines: Vec<&str> = line.split('\n').collect();
        // The width counts 18 for a full-width character and 15 for a
        // single-byte one (the text itself advances 9).
        let width =
            |l: &str| -> i32 { l.chars().map(|c| if c.is_ascii() { 15 } else { 18 }).sum() };
        let text_w = lines.iter().map(|l| width(l)).max().unwrap_or(0);
        let rows = lines.len() as i32;
        let balloon = balloon(&sheet, text_w, rows);
        let half = (text_w + 60) / 2;
        let x = area.left + area.width() as i32 / 2 - half / 2 - half;
        let y = area.top - 18 * rows - 45;
        canvas.draw_part(
            &balloon,
            (0, 0, balloon.width, balloon.height),
            x,
            y,
            false,
            255,
        );
        let point_x = half - 15 + half / 2;
        let point_y = 18 * rows + 30;
        canvas.draw_part(&sheet, BALLOON_POINT, x + point_x, y + point_y, false, 255);
        for (i, l) in lines.iter().enumerate() {
            let mut gx = x + 30;
            for c in l.chars() {
                let mut buf = [0; 4];
                text.draw_outlined(
                    canvas,
                    c.encode_utf8(&mut buf),
                    gx as f32,
                    (y + 30 + 18 * i as i32) as f32 + HELP_BASELINE,
                    HELP_GLYPH,
                    [255, 255, 255, 255],
                    [0, 0, 0, 255],
                );
                gx += if c.is_ascii() { 9 } else { 18 };
            }
        }
        Ok(())
    }

    pub fn hit(&self, ui: &Ui, x: i32, y: i32) -> Option<Button> {
        self.shown(ui)
            .find(|(_, a)| a.contains(x, y))
            .map(|(id, _)| Button::Bar(action(*id)))
    }

    pub fn draw(&self, canvas: &mut Canvas, assets: &mut Assets, ui: &Ui) -> Result<()> {
        let sheet = assets.image("message_p.akb")?;
        for (id, a) in &self.areas {
            let dy = Self::slide_dy(ui, *id, a.top);
            if dy.is_none() && ui.ring_closed && *id < FOLD {
                continue;
            }
            let dy = dy.unwrap_or(0);
            let b = Button::Bar(action(*id));
            let active = match &ui.k1_bar {
                Some(cells) => cells[*id as usize] == CELL_ON,
                None => match *id {
                    7 => ui.auto,
                    8 => ui.skip && !ui.skip_all,
                    9 => ui.skip && ui.skip_all,
                    4 => ui.loop_voice,
                    _ => false,
                },
            };
            let mut state = ui.state(b, ui.enabled(b), active);
            if *id == NOTEBOOK {
                if let Some(start) = ui.k1_blink {
                    let round = ui.clock.saturating_sub(start) / BLINK_ROUND_MS;
                    if round < BLINK_ROUNDS {
                        state = if round % 2 == 0 {
                            State::Pressed
                        } else {
                            State::Normal
                        };
                    }
                }
            }
            if *id == CROSS {
                // The cross has no off row.
                let row = (state as u32).min(2);
                let part = (
                    CROSS_SHEET.0,
                    CROSS_SHEET.1 + CROSS_CELL * row,
                    CROSS_CELL,
                    CROSS_CELL,
                );
                canvas.draw_part(&sheet, part, a.left, a.top + dy, false, 255);
            } else {
                let part = (
                    SHEET.0 + CELL.0 * *id as u32,
                    SHEET.1 + CELL.1 * state as u32,
                    CELL.0,
                    CELL.1,
                );
                canvas.draw_part(&sheet, part, a.left, a.top + dy, false, 255);
            }
        }
        if ui.waiting {
            let frame = (ui.clock / WAIT_FRAME_MS) % WAIT_FRAMES;
            let (x, y) = WAIT_SHEET;
            let part = (x, y + WAIT_CELL * frame as u32, WAIT_CELL, WAIT_CELL);
            canvas.draw_part(&sheet, part, WAIT_POS.0, WAIT_POS.1, false, 255);
        }
        Ok(())
    }
}

/// Draws the band and its texture at the window position; `rgb` is the
/// window colour and `alpha` its opacity.
pub fn draw_band(
    canvas: &mut Canvas,
    parts: &Arc<silky_format::akb::Image>,
    rgb: [u8; 3],
    alpha: u8,
) {
    canvas.draw_part(parts, BAND, 0, TOP, false, alpha);
    canvas.draw_part(parts, TEXTURE, 0, TOP, false, 255);
    if rgb != [0; 3] {
        let (_, _, w, h) = BAND;
        canvas.fill(0, TOP, w, h, [rgb[0], rgb[1], rgb[2], alpha / 2]);
    }
}

/// The balloon put together from the pieces on `message_p.akb`. The
/// original copies each piece over what is there, so the overlaps replace
/// instead of blending.
fn balloon(
    sheet: &silky_format::akb::Image,
    text_w: i32,
    rows: i32,
) -> Arc<silky_format::akb::Image> {
    let cols = (text_w + 17) / 18;
    let width = (30 + 18 * cols + 30) as u32;
    let height = (30 + 18 * rows + 30) as u32;
    let mut rgba = vec![0u8; (width * height * 4) as usize];
    let mut copy = |(sx, sy, w, h): (u32, u32, u32, u32), dx: i32, dy: i32| {
        for row in 0..h {
            for col in 0..w {
                let (tx, ty) = (dx + col as i32, dy + row as i32);
                if tx < 0 || ty < 0 || tx >= width as i32 || ty >= height as i32 {
                    continue;
                }
                let (px, py) = (sx + col, sy + row);
                if px >= sheet.width || py >= sheet.height {
                    continue;
                }
                let s = ((py * sheet.width + px) * 4) as usize;
                let d = ((ty as u32 * width + tx as u32) * 4) as usize;
                rgba[d..d + 4].copy_from_slice(&sheet.rgba[s..s + 4]);
            }
        }
    };
    let mut row = |kind: usize, h: u32, dy: i32| {
        let top = BALLOON_ROWS[kind];
        copy((0, top, 30, h), 0, dy);
        for i in 0..cols {
            copy((30, top, 18, h), 30 + 18 * i, dy);
        }
        copy((60, top, 30, h), 30 + 18 * cols, dy);
    };
    row(0, 30, 0);
    for r in 0..rows {
        row(1, if r == rows - 1 { 30 } else { 18 }, 30 + 18 * r);
    }
    row(2, 30, 30 + 18 * rows);
    Arc::new(silky_format::akb::Image {
        width,
        height,
        rgba,
    })
}

/// How far down a button is `elapsed` ms into the slide, `way` pixels
/// being the whole distance; None once the slide has ended. Folding runs
/// from the resting place to the screen's edge, unfolding back, with the
/// position cut to whole pixels at each step.
fn slide_offset(opening: bool, elapsed: u64, way: i32) -> Option<i32> {
    let pass = (elapsed / SLIDE_PASS_MS) as i64;
    if pass > SLIDE_PASSES + 1 {
        return None;
    }
    let step = (pass - 1).max(0);
    let way = i64::from(way);
    let down = way * step / SLIDE_PASSES;
    Some(if opening { way - down } else { down } as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balloon_grows_in_18_pixel_steps() {
        let sheet = silky_format::akb::Image {
            width: 800,
            height: 900,
            rgba: vec![255; 800 * 900 * 4],
        };
        // Nine full-width characters: nine middle pieces between the caps.
        let b = balloon(&sheet, 162, 1);
        assert_eq!((b.width, b.height), (30 + 162 + 30, 30 + 18 + 30));
        let b = balloon(&sheet, 163, 2);
        assert_eq!((b.width, b.height), (30 + 180 + 30, 30 + 36 + 30));
    }

    #[test]
    fn every_bar_button_has_a_tooltip() {
        for id in 0..=CROSS {
            assert!(HELP.iter().any(|(i, _)| *i == id));
        }
    }

    #[test]
    fn a_message_greys_by_the_exe_rules() {
        let f = Facts {
            read: true,
            log: true,
            saves: true,
            quick: true,
            notebook: true,
            ..Facts::default()
        };
        assert_eq!(cells(&f), [0; 14]);
        // Unread: no jump. No backlog: no history.
        let c = cells(&Facts {
            read: false,
            log: false,
            ..f
        });
        assert_eq!((c[5], c[6]), (CELL_OFF, CELL_OFF));
        // Skipping all: everything grey but the skip-all button and the
        // cross.
        let c = cells(&Facts {
            skipping: true,
            ..f
        });
        let mut want = [CELL_OFF; 14];
        want[9] = CELL_ON;
        want[13] = CELL_FREE;
        assert_eq!(c, want);
        // Skipping read text over read text: its own button is on.
        let c = cells(&Facts {
            read_skip: true,
            ..f
        });
        assert_eq!(c[8], CELL_ON);
        assert!(c
            .iter()
            .enumerate()
            .all(|(i, &v)| i == 8 || i == 13 || v == CELL_OFF));
        // A replay greys save, load, the quick pair, the jump and the
        // notebook.
        let c = cells(&Facts { replay: true, ..f });
        for i in [0, 1, 2, 3, 5, 11] {
            assert_eq!(c[i], CELL_OFF);
        }
        assert_eq!(c[6], CELL_FREE);
    }

    #[test]
    fn a_selection_keeps_the_screens_through_a_skip() {
        let f = Facts {
            choice: true,
            skipping: true,
            read: true,
            log: true,
            saves: true,
            quick: true,
            notebook: true,
            ..Facts::default()
        };
        let c = cells(&f);
        for i in [0, 1, 2, 3, 6, 10] {
            assert_eq!(c[i], CELL_FREE, "button {i}");
        }
        for i in [4, 5, 7, 8, 11, 12] {
            assert_eq!(c[i], CELL_OFF, "button {i}");
        }
    }

    #[test]
    fn presses_play_the_exe_sounds() {
        assert_eq!(press_sound(action(2)), "ses_003.wav");
        assert_eq!(press_sound(action(3)), "ses_004.wav");
        assert_eq!(press_sound(action(CROSS)), "ses_002.wav");
        assert_eq!(press_sound(action(0)), "ses_001.wav");
    }

    #[test]
    fn the_slide_takes_twelve_steps_of_15_ms() {
        let way = 215;
        // Folding: the first pass shows the start, the thirteenth the end.
        assert_eq!(slide_offset(false, 0, way), Some(0));
        assert_eq!(slide_offset(false, 14, way), Some(0));
        assert_eq!(slide_offset(false, 15, way), Some(0));
        assert_eq!(slide_offset(false, 30, way), Some(way / 12));
        assert_eq!(slide_offset(false, 12 * 15, way), Some(way * 11 / 12));
        assert_eq!(slide_offset(false, 13 * 15 - 1, way), Some(way * 11 / 12));
        assert_eq!(slide_offset(false, 13 * 15, way), Some(way));
        assert_eq!(slide_offset(false, 14 * 15, way), None);
        // Unfolding runs it backwards, cut from the far end.
        assert_eq!(slide_offset(true, 0, way), Some(way));
        assert_eq!(slide_offset(true, 30, way), Some(way - way / 12));
        assert_eq!(slide_offset(true, 13 * 15, way), Some(0));
        assert_eq!(slide_offset(true, 14 * 15, way), None);
    }
}

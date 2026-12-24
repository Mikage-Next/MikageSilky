//! The title menu of バタフライシーカー, from the executable.
//!
//! `title_p.akb` is a sheet of 300 x 49 cells, four state rows (normal,
//! hover, pressed, disabled) one below the other, four columns apart. The
//! main entries sit over the six click areas of `title.area`. The extras
//! page keeps the main entries (all but the extras button greyed, that one
//! becomes the way back) and opens a panel of five over `title2.area`, with
//! a 27 x 245 strip at its left edge from (300, 588).

use silky_format::area::{self, Area};

use crate::assets::Assets;
use crate::ui::{title, SheetTitle, TitleCell};
use crate::Result;

const ROW: u32 = 49;
/// The page change takes 16 frames at 60 Hz.
const FADE_MS: u64 = 267;
/// Bytes that unlock the extras entries.
const UNLOCKS: [(usize, usize); 5] = [
    (title::CG_MODE, 3002),
    (title::SCENE_MODE, 3003),
    (title::MUSIC_MODE, 3004),
    (title::VIEWER, 3005),
    (title::NOTEBOOK, 3006),
];

/// (area id, entry, sheet cell): the main page.
const MAIN: [(i32, usize, (u32, u32)); 6] = [
    (0, title::NEW_GAME, (0, 0)),
    (1, title::CONTINUE, (600, 0)),
    (2, title::LOAD, (300, 0)),
    (3, title::SETTINGS, (900, 0)),
    (4, title::EXTRAS, (900, 4 * ROW)),
    (5, title::QUIT, (600, 4 * ROW)),
];
/// The extras panel; its entries 256 to 260 are the cells of rows 8 to 12.
const EXTRAS: [(i32, usize, (u32, u32)); 5] = [
    (256, title::CG_MODE, (0, 8 * ROW)),
    (257, title::SCENE_MODE, (300, 8 * ROW)),
    (258, title::MUSIC_MODE, (600, 8 * ROW)),
    (259, title::VIEWER, (900, 8 * ROW)),
    (260, title::NOTEBOOK, (0, 12 * ROW)),
];
/// The strip at the left edge of a panel: its place on the sheet, where it
/// goes and its size.
type Strip = ((u32, u32), (i32, i32), (u32, u32));
const STRIP: Strip = ((300, 588), (294, 466), (27, 245));

/// The panel of the fan disc has no ending list. Its entries are numbered
/// from 257, and the menu answers one more than the game's for each.
const FAN_UNLOCKS: [(usize, usize); 4] = [
    (title::CG_MODE, 3002),
    (title::SCENE_MODE, 3003),
    (title::MUSIC_MODE, 3004),
    (title::NOTEBOOK, 3006),
];
const FAN_EXTRAS: [(i32, usize, (u32, u32)); 4] = [
    (257, title::CG_MODE, (0, 8 * ROW)),
    (258, title::SCENE_MODE, (300, 8 * ROW)),
    (259, title::MUSIC_MODE, (600, 8 * ROW)),
    (260, title::NOTEBOOK, (0, 12 * ROW)),
];
const FAN_STRIP: Strip = ((627, 588), (334, 514), (27, 196));

fn fan_result(entry: usize) -> Option<i32> {
    match entry {
        title::CG_MODE | title::SCENE_MODE | title::MUSIC_MODE => {
            title::result(entry).map(|r| r + 1)
        }
        _ => title::result(entry),
    }
}

impl SheetTitle {
    pub(crate) fn load_butterflyseeker(assets: &Assets) -> Result<Self> {
        let fan = assets.game().title == silky_format::game::Title::ChaosNightmare;
        let (panel, (src, dst, size)) = if fan {
            (FAN_EXTRAS.as_slice(), FAN_STRIP)
        } else {
            (EXTRAS.as_slice(), STRIP)
        };
        let main_areas = area::parse(&assets.data("title.area")?)?;
        let extra_areas = area::parse(&assets.data("title2.area")?)?;
        let cell = |entry: Option<usize>, a: Area, src: (u32, u32)| TitleCell {
            entry,
            area: a,
            src,
            dst: (a.left, a.top),
            size: (300, ROW),
            row: ROW,
            idle: 0,
        };
        let mut main = Vec::new();
        let mut extras = Vec::new();
        for &(id, entry, src) in &MAIN {
            let Some(&a) = main_areas.iter().find(|a| a.id == id) else {
                continue;
            };
            main.push(cell(Some(entry), a, src));
            // On the extras page the extras button is the way back, and
            // the rest are greyed.
            if entry == title::EXTRAS {
                let back = extra_areas
                    .iter()
                    .find(|a| a.id == id)
                    .copied()
                    .unwrap_or(a);
                extras.push(cell(Some(title::BACK), back, src));
            } else {
                extras.push(cell(None, a, src));
            }
        }
        for &(id, entry, src) in panel {
            let Some(&a) = extra_areas.iter().find(|a| a.id == id) else {
                continue;
            };
            extras.push(TitleCell::on_area(Some(entry), a, src, ROW));
        }
        extras.push(TitleCell {
            entry: None,
            area: Area {
                id: -1,
                left: dst.0,
                top: dst.1,
                right: dst.0 + size.0 as i32,
                bottom: dst.1 + size.1 as i32,
            },
            src,
            dst,
            size,
            row: 0,
            idle: 0,
        });
        Ok(Self {
            main,
            extras,
            sheet: "title_p.akb",
            localized: false,
            unlocks: if fan { &FAN_UNLOCKS } else { &UNLOCKS },
            result: fan.then_some(fan_result as fn(usize) -> Option<i32>),
            fade_ms: FADE_MS,
        })
    }
}

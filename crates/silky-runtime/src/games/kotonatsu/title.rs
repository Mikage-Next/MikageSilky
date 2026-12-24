//! The title menu of 言の葉舞い散る夏の風鈴 (`Game.110`), read from its
//! executable.
//!
//! `title_p.akb` is a sheet of 395 x 46 cells, four state rows (normal,
//! hover, pressed, grey) one below the other in each block of a column.
//! The menu comes in by the rule picture `73.bin`. A seventh entry,
//! 夏の卒業式, exists once bytes 3010 to 3012 are set; the first title that
//! has it wipes it in on its own and sets byte 3006. おまけ opens and closes
//! a list of the three extras beside the menu, which grays every other main
//! entry. Leaves drift over it all (see [`super::leaves`]).
//!
//! The call's argument is the page to show (1: the list open). It returns 1
//! for a new game, 7 for 夏の卒業式 and 257 to 259 for the CG, scene and
//! music modes; the other entries are the engine's own.

use std::sync::Arc;

use super::leaves::Leaves;
use crate::assets::Assets;
use crate::canvas::Canvas;
use crate::games::apeiria::keys::Arrow;
use crate::ui::{title, Button, SheetTitle, Ui};
use crate::Result;

/// The sheet and the rule picture of the wipes.
const SHEET: &str = "title_p.akb";
const RULE: &str = "73.bin";
pub const OK_SOUND: &str = "ses_001.wav";
pub const CANCEL_SOUND: &str = "ses_002.wav";

const TICK_MS: u64 = 16;
/// A wipe takes 64 ticks, the wipe level rising 8 a tick to 512.
const WIPE_STEPS: u64 = 64;
const WIPE_MS: u64 = WIPE_STEPS * TICK_MS;
const WIPE_LEVEL: f32 = 8.0;
/// The list of extras opens and closes over 16 ticks.
const PAGE_STEPS: u64 = 16;
const PAGE_MS: u64 = PAGE_STEPS * TICK_MS;
/// The list is squeezed to this height when closed, about this line of it.
const CLOSED_SCALE: f32 = 0.1;
const PIVOT_Y: f32 = 78.0;
const LIST_TOP: f32 = 509.0;
/// The next leaf waits up to this long while the menu comes in, and after.
const LEAF_RUSH: u32 = 5;
const LEAF_EVERY: u32 = 1000;

/// Byte variables: the three that make the seventh entry, and the one set
/// once it was shown.
pub const GRADUATION_NEEDS: [usize; 3] = [3010, 3011, 3012];
pub const GRADUATION_SHOWN: usize = 3006;
/// Extras entries and the byte variables that unlock them.
pub const UNLOCKS: [(usize, usize); 3] = [
    (title::CG_MODE, 3002),
    (title::SCENE_MODE, 3003),
    (title::MUSIC_MODE, 3004),
];

const CELL: (u32, u32) = (395, 46);
const GREY: u32 = 3;

/// One button: entry, place and its cells' column and block on the sheet.
struct Cell {
    entry: usize,
    at: (i32, i32),
    column: u32,
    block: u32,
}

const fn cell(entry: usize, at: (i32, i32), column: u32, block: u32) -> Cell {
    Cell {
        entry,
        at,
        column,
        block,
    }
}

impl Cell {
    fn src(&self, state: u32) -> (u32, u32) {
        (self.column * CELL.0, (state + 4 * self.block) * CELL.1)
    }

    fn contains(&self, x: i32, y: i32) -> bool {
        let (l, t) = self.at;
        (l..l + CELL.0 as i32).contains(&x) && (t..t + CELL.1 as i32).contains(&y)
    }

    fn middle(&self) -> (i32, i32) {
        (self.at.0 + CELL.0 as i32 / 2, self.at.1 + CELL.1 as i32 / 2)
    }
}

/// The main entries in the order of their ids, the last the seventh.
const MAIN: [Cell; 7] = [
    cell(title::NEW_GAME, (59, 347), 0, 0),
    cell(title::CONTINUE, (59, 401), 1, 0),
    cell(title::LOAD, (59, 455), 2, 0),
    cell(title::SETTINGS, (59, 509), 3, 0),
    cell(title::EXTRAS, (59, 563), 2, 1),
    cell(title::QUIT, (59, 617), 3, 1),
    cell(title::GRADUATION, (59, 293), 3, 2),
];
const GRADUATION_CELL: usize = 6;
/// The list of extras (area ids 0x100 to 0x102).
const LIST: [Cell; 3] = [
    cell(title::CG_MODE, (454, 509), 0, 2),
    cell(title::SCENE_MODE, (454, 563), 1, 2),
    cell(title::MUSIC_MODE, (454, 617), 2, 2),
];

/// What the call returns for an entry that leaves the menu.
pub fn result(entry: usize) -> Option<i32> {
    Some(match entry {
        title::NEW_GAME => 1,
        title::GRADUATION => 7,
        title::CG_MODE => 257,
        title::SCENE_MODE => 258,
        title::MUSIC_MODE => 259,
        _ => return None,
    })
}

impl SheetTitle {
    /// The menu draws itself (see [`Title`]); this holds what the layout
    /// asks of every sheet menu.
    pub(crate) fn load_kotonatsu() -> Self {
        Self {
            main: Vec::new(),
            extras: Vec::new(),
            sheet: SHEET,
            localized: false,
            unlocks: &UNLOCKS,
            result: Some(result),
            fade_ms: 0,
        }
    }
}

/// The list of extras opening or closing from a time.
#[derive(Debug, Clone, Copy)]
struct Turn {
    open: bool,
    from: u64,
}

/// The title menu while it is up.
#[derive(Debug, Clone)]
pub struct Title {
    opened: u64,
    /// 夏の卒業式 exists, and is still to be wiped in.
    graduation: bool,
    reveal: bool,
    /// The list's last turn.
    turn: Option<Turn>,
    rule: Option<Arc<Vec<u8>>>,
    pub leaves: Leaves,
    /// The page the scene mode was left on to play a scene.
    pub scene_page: usize,
}

impl Title {
    /// The menu comes up at `clock`; `list` opens the extras once it is
    /// in. `var` reads the byte variables.
    pub fn new(clock: u64, list: bool, var: impl Fn(usize) -> u8, assets: &Assets) -> Self {
        let graduation = GRADUATION_NEEDS.iter().all(|&v| var(v) != 0);
        let mut t = Self {
            opened: clock,
            graduation,
            reveal: graduation && var(GRADUATION_SHOWN) == 0,
            turn: None,
            rule: assets.data(RULE).ok().map(Arc::new),
            leaves: Leaves::new(clock),
            scene_page: 0,
        };
        t.turn = list.then(|| Turn {
            open: true,
            from: t.ready_at(),
        });
        t
    }

    /// A menu that came up long before `clock` 10000.
    pub fn settled(list: bool, var: impl Fn(usize) -> u8, assets: &Assets) -> Self {
        Self::new(0, list, var, assets)
    }

    /// When the menu (and the seventh entry) has come in.
    fn ready_at(&self) -> u64 {
        self.opened + WIPE_MS * (1 + u64::from(self.reveal))
    }

    /// Whether the seventh entry has just come in for the first time: the
    /// caller then sets byte 3006.
    pub fn revealed(&mut self, clock: u64) -> bool {
        let done = self.reveal && clock >= self.ready_at();
        if done {
            // Keeps `ready_at` where it was.
            self.opened += WIPE_MS;
            self.reveal = false;
        }
        done
    }

    /// Whether the list of extras is open (or opening).
    pub fn list_open(&self, clock: u64) -> bool {
        self.turn.is_some_and(|t| t.open && clock >= t.from)
    }

    /// Whether the menu is moving: it takes no input then.
    pub fn busy(&self, clock: u64) -> bool {
        clock < self.ready_at() || self.turn.is_some_and(|t| clock < t.from + PAGE_MS)
    }

    /// Opens the list of extras, or closes it.
    pub fn toggle(&mut self, clock: u64) {
        self.turn = Some(Turn {
            open: !self.list_open(clock),
            from: clock,
        });
    }

    /// Ticks the leaves up to `clock`; whether any moved.
    pub fn advance(&mut self, clock: u64) -> bool {
        let every = if clock < self.ready_at() {
            LEAF_RUSH
        } else {
            LEAF_EVERY
        };
        self.leaves.advance(clock, every)
    }

    /// Opacity (0 to 1) of the list, if it shows.
    fn list_shown(&self, clock: u64) -> Option<f32> {
        let t = self.turn.filter(|t| clock >= t.from)?;
        let p = ((clock - t.from) / TICK_MS).min(PAGE_STEPS) as f32 / PAGE_STEPS as f32;
        let shown = if t.open { p } else { 1.0 - p };
        (t.open || p < 1.0).then_some(shown)
    }

    /// Whether the main entries are greyed for the list: from the start of
    /// its opening to the end of its closing.
    fn greyed_for_list(&self, clock: u64) -> bool {
        self.list_shown(clock).is_some()
    }

    /// Whether an entry can be chosen.
    pub fn enabled(&self, ui: &Ui, entry: usize) -> bool {
        let listed = LIST.iter().any(|c| c.entry == entry);
        if !listed && entry != title::EXTRAS && self.greyed_for_list(ui.clock) {
            return false;
        }
        ui.enabled(Button::Title(entry))
    }

    /// The buttons that are there.
    fn cells(&self, clock: u64) -> impl Iterator<Item = &'static Cell> {
        let seventh = self.graduation && clock >= self.ready_at();
        let list = self.list_open(clock);
        let main: &'static [Cell] = &MAIN;
        let extras: &'static [Cell] = &LIST;
        main.iter()
            .take(GRADUATION_CELL + usize::from(seventh))
            .chain(extras.iter().take(if list { 3 } else { 0 }))
    }

    /// Button under the pointer, greyed ones included.
    pub fn hit(&self, ui: &Ui, x: i32, y: i32) -> Option<Button> {
        if self.busy(ui.clock) {
            return None;
        }
        self.cells(ui.clock)
            .find(|c| c.contains(x, y))
            .map(|c| Button::Title(c.entry))
    }

    /// Where an arrow key puts the pointer: the middle of a button.
    pub fn arrow(&self, ui: &Ui, key: Arrow) -> Option<(i32, i32)> {
        if self.busy(ui.clock) {
            return None;
        }
        let at = match ui.hover {
            Some(Button::Title(e)) => Some(e),
            _ => None,
        };
        let to = arrow_to(at, key, self.list_open(ui.clock), self.graduation)?;
        self.cells(ui.clock)
            .find(|c| c.entry == to)
            .map(Cell::middle)
    }

    fn state(&self, ui: &Ui, entry: usize) -> u32 {
        if self.enabled(ui, entry) {
            ui.state(Button::Title(entry), true, false) as u32
        } else {
            GREY
        }
    }

    /// Draws `cells` over `canvas`, wiped in as far as `ms` into a wipe.
    fn draw_cells(
        &self,
        canvas: &mut Canvas,
        assets: &mut Assets,
        ui: &Ui,
        cells: &[Cell],
        ms: u64,
    ) -> Result<()> {
        let sheet = assets.image(SHEET)?;
        let from = (ms < WIPE_MS).then(|| canvas.clone());
        for c in cells {
            let (sx, sy) = c.src(self.state(ui, c.entry));
            let part = (sx, sy, CELL.0, CELL.1);
            canvas.draw_part(&sheet, part, c.at.0, c.at.1, false, 255);
        }
        let Some(from) = from else {
            return Ok(());
        };
        // The wipe caps the sprite's own opacity, pixel by pixel.
        let (w, h) = (canvas.width as usize, canvas.height as usize);
        let mut own = vec![0u8; w * h];
        for c in cells {
            let (sx, sy) = c.src(self.state(ui, c.entry));
            for y in 0..CELL.1 as usize {
                for x in 0..CELL.0 as usize {
                    let s = ((sy as usize + y) * sheet.width as usize + sx as usize + x) * 4 + 3;
                    let d = (c.at.1 as usize + y) * w + c.at.0 as usize + x;
                    if let (Some(&a), Some(o)) = (sheet.rgba.get(s), own.get_mut(d)) {
                        *o = a;
                    }
                }
            }
        }
        let level = (ms / TICK_MS) as f32 * WIPE_LEVEL;
        *canvas = Canvas::blend_capped(
            &from,
            canvas,
            level,
            self.rule.as_deref().map(Vec::as_slice),
            &own,
        );
        Ok(())
    }

    pub fn draw(&self, canvas: &mut Canvas, assets: &mut Assets, ui: &Ui) -> Result<()> {
        let ms = ui.clock.saturating_sub(self.opened);
        let seventh = &MAIN[GRADUATION_CELL..];
        self.draw_cells(canvas, assets, ui, &MAIN[..GRADUATION_CELL], ms)?;
        if self.graduation {
            if !self.reveal {
                // Shown before (or just revealed): part of the menu.
                self.draw_cells(canvas, assets, ui, seventh, ms)?;
            } else if ms >= WIPE_MS {
                self.draw_cells(canvas, assets, ui, seventh, ms - WIPE_MS)?;
            }
        }
        if let Some(shown) = self.list_shown(ui.clock) {
            let sheet = assets.image(SHEET)?;
            let scale = CLOSED_SCALE + (1.0 - CLOSED_SCALE) * shown;
            let alpha = (shown * 255.0) as u8;
            for c in &LIST {
                let (sx, sy) = c.src(self.state(ui, c.entry));
                let squeeze = |y: f32| LIST_TOP + PIVOT_Y + (y - LIST_TOP - PIVOT_Y) * scale;
                let (l, t) = (c.at.0 as f32, squeeze(c.at.1 as f32));
                let b = squeeze((c.at.1 + CELL.1 as i32) as f32);
                canvas.draw_sprite(
                    Some(&sheet),
                    (sx, sy, CELL.0, CELL.1),
                    [[l, t], [l + CELL.0 as f32, t], [l, b]],
                    [255, 255, 255, alpha],
                    false,
                );
            }
        }
        self.leaves.draw(canvas, assets)
    }
}

/// The entry an arrow key goes to from entry `at` (none: the pointer is on
/// no button), with the list open or not.
fn arrow_to(at: Option<usize>, key: Arrow, list: bool, seventh: bool) -> Option<usize> {
    let main = at.and_then(|e| MAIN.iter().position(|c| c.entry == e));
    let sub = at.and_then(|e| LIST.iter().position(|c| c.entry == e));
    let entry = |i: usize| MAIN[i].entry;
    if list {
        return match key {
            Arrow::Up => match (at, sub) {
                (None, _) => Some(LIST[0].entry),
                (_, Some(i)) => Some(LIST[i.saturating_sub(1)].entry),
                _ => None,
            },
            Arrow::Down => match (at, sub) {
                (None, _) => Some(LIST[0].entry),
                (_, Some(i)) => Some(LIST[(i + 1).min(2)].entry),
                _ => None,
            },
            Arrow::Left => Some(title::EXTRAS),
            Arrow::Right => (at.is_none() || at == Some(title::EXTRAS)).then_some(LIST[0].entry),
        };
    }
    match (key, main) {
        (Arrow::Up, None) => Some(entry(0)),
        (Arrow::Up, Some(0 | GRADUATION_CELL)) => seventh.then(|| entry(GRADUATION_CELL)),
        (Arrow::Up, Some(i)) => Some(entry(i - 1)),
        (Arrow::Down, None | Some(GRADUATION_CELL)) => Some(entry(0)),
        (Arrow::Down, Some(i)) => (i < 5).then(|| entry(i + 1)),
        (Arrow::Left | Arrow::Right, None) => Some(entry(0)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(graduation: bool, reveal: bool) -> Title {
        Title {
            opened: 1000,
            graduation,
            reveal,
            turn: None,
            rule: None,
            leaves: Leaves::new(1000),
            scene_page: 0,
        }
    }

    #[test]
    fn cells_of_the_sheet() {
        assert_eq!(MAIN[0].src(1), (0, 46));
        assert_eq!(MAIN[4].src(GREY), (790, 7 * 46));
        assert_eq!(MAIN[GRADUATION_CELL].src(0), (1185, 8 * 46));
        assert_eq!(LIST[2].src(2), (790, 10 * 46));
    }

    #[test]
    fn the_menu_comes_in_then_takes_input() {
        let mut t = menu(true, true);
        assert!(t.busy(1000 + 2047));
        assert!(!t.revealed(1000 + 2047));
        assert!(t.revealed(1000 + 2048));
        assert!(!t.revealed(1000 + 2048));
        assert!(!t.busy(1000 + 2048));
        assert!(!menu(true, false).busy(1000 + 1024));
    }

    #[test]
    fn the_list_opens_and_closes() {
        let mut t = menu(false, false);
        t.toggle(5000);
        assert!(t.list_open(5000) && t.busy(5255) && !t.busy(5256));
        assert_eq!(t.list_shown(5128), Some(0.5));
        t.toggle(6000);
        assert!(!t.list_open(6000) && t.greyed_for_list(6255));
        assert!(!t.greyed_for_list(6256));
    }

    #[test]
    fn arrow_keys() {
        let up = |at, list, seventh| arrow_to(at, Arrow::Up, list, seventh);
        assert_eq!(up(None, false, false), Some(title::NEW_GAME));
        assert_eq!(up(Some(title::NEW_GAME), false, false), None);
        assert_eq!(
            up(Some(title::NEW_GAME), false, true),
            Some(title::GRADUATION)
        );
        assert_eq!(arrow_to(Some(title::QUIT), Arrow::Down, false, true), None);
        assert_eq!(
            arrow_to(Some(title::EXTRAS), Arrow::Right, true, false),
            Some(title::CG_MODE)
        );
        assert_eq!(
            arrow_to(Some(title::SCENE_MODE), Arrow::Left, true, false),
            Some(title::EXTRAS)
        );
    }
}

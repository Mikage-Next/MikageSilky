//! The title menu of 缶詰少女ノ終末世界 (`Game.110`), read from its
//! executable.
//!
//! Every entry is a sprite of its own, cut from `title_p.akb` (four state
//! rows, 58 pixels each: normal, hover, pressed, grey). They stand in one
//! row along the bottom. A row drops in from below and bounces to rest; the
//! main row and the row of extras (おまけ) replace each other, one falling out
//! as the other comes in. The menu takes input at once, over fixed click
//! areas, while the pictures still move.
//!
//! The call's argument is the page to show (1: the extras). It returns 1 for
//! a new game and 257 to 259 for the CG, scene and music modes; the other
//! entries are the engine's own.

use crate::assets::Assets;
use crate::canvas::Canvas;
use crate::games::apeiria::keys::Arrow;
use crate::ui::{title, Button, SheetTitle, Ui};
use crate::Result;

const SHEET: &str = "title_p.akb";
pub const OK_SOUND: &str = "ses_001.wav";
pub const CANCEL_SOUND: &str = "ses_002.wav";

/// Extras entries and the byte variables that unlock them.
pub const UNLOCKS: [(usize, usize); 3] = [
    (title::CG_MODE, 3002),
    (title::SCENE_MODE, 3003),
    (title::MUSIC_MODE, 3004),
];

/// Where a row rests, its height, and the distance between state rows.
const TOP: i32 = 657;
const HEIGHT: u32 = 58;
const PRESSED: u32 = 2;
const GREY: u32 = 3;

/// The drop: one step a tick, falling from `FROM` with speed `KICK` under
/// `GRAVITY`; a bounce keeps half the speed. A row leaves towards `GONE`.
/// Entries start one after another, `STAGGER` apart.
const TICK_MS: u64 = 16;
const FROM: f32 = 720.0;
const KICK: f32 = -16.0;
const GRAVITY: f32 = 0.98;
const BOUNCE: f32 = -0.5;
const GONE: f32 = 800.0;
const STAGGER: u64 = 100;

/// One entry: its place and width on screen, and its column on the sheet.
struct Cell {
    entry: usize,
    x: i32,
    width: u32,
    src: (u32, u32),
}

const fn cell(entry: usize, x: i32, width: u32, sx: u32, sy: u32) -> Cell {
    Cell {
        entry,
        x,
        width,
        src: (sx, sy),
    }
}

impl Cell {
    fn contains(&self, x: i32, y: i32) -> bool {
        (self.x..self.x + self.width as i32).contains(&x) && (TOP..TOP + HEIGHT as i32).contains(&y)
    }

    fn middle(&self) -> (i32, i32) {
        (self.x + self.width as i32 / 2, TOP + HEIGHT as i32 / 2)
    }
}

/// The main row (area ids 0 to 5) and then the extras (0x100 to 0x103).
const CELLS: [Cell; 10] = [
    cell(title::NEW_GAME, 150, 155, 0, 0),
    cell(title::CONTINUE, 314, 189, 155, 0),
    cell(title::LOAD, 508, 130, 344, 0),
    cell(title::SETTINGS, 648, 130, 474, 0),
    cell(title::EXTRAS, 785, 128, 0, 232),
    cell(title::QUIT, 923, 212, 128, 232),
    cell(title::CG_MODE, 525, 159, 340, 232),
    cell(title::SCENE_MODE, 690, 159, 499, 232),
    cell(title::MUSIC_MODE, 855, 159, 658, 232),
    cell(title::BACK, 1019, 130, 817, 232),
];
const MAIN: usize = 6;

/// The cells of the main row or of the extras.
fn row(extras: bool) -> std::ops::Range<usize> {
    if extras {
        MAIN..CELLS.len()
    } else {
        0..MAIN
    }
}

/// What the call returns for an entry that leaves the menu.
pub fn result(entry: usize) -> Option<i32> {
    Some(match entry {
        title::NEW_GAME => 1,
        title::CG_MODE => 257,
        title::SCENE_MODE => 258,
        title::MUSIC_MODE => 259,
        _ => return None,
    })
}

impl SheetTitle {
    /// The menu draws itself (see [`Title`]); this holds what the layout
    /// asks of every sheet menu.
    pub(crate) fn load_kanoseka() -> Self {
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

/// How one entry moves.
#[derive(Debug, Clone, Copy)]
struct Fall {
    speed: f32,
    y: f32,
    to: f32,
    delay: u64,
    moving: bool,
    /// The sprite's top, once it was shown.
    top: Option<i32>,
}

const STILL: Fall = Fall {
    speed: 0.0,
    y: 0.0,
    to: 0.0,
    delay: 0,
    moving: false,
    top: None,
};

impl Fall {
    /// One tick, `since` milliseconds after its row was sent; `rest` is the
    /// wait left for the next time.
    fn step(&mut self, since: u64, rest: u64) {
        if !self.moving || self.delay > since {
            return;
        }
        self.delay = 0;
        self.speed += GRAVITY;
        self.y += self.speed;
        if self.speed > 0.0 && self.y >= self.to {
            self.speed *= BOUNCE;
            self.y = self.to;
            if self.speed as i32 == 0 {
                self.moving = false;
                self.delay = rest;
            }
        }
        self.top = Some(self.y as i32);
    }
}

/// The title menu while it is up.
#[derive(Debug, Clone)]
pub struct Title {
    /// The row of extras is the one that is up.
    extras: bool,
    /// 戻る was clicked: it falls looking pressed.
    back_pressed: bool,
    /// The entry last clicked: it looks pressed until the pointer leaves it,
    /// and under the question it brings up.
    pub clicked: Option<usize>,
    falls: [Fall; 10],
    /// When the rows were last sent, and the last tick.
    sent: u64,
    ticked: u64,
    /// The page the scene mode was left on to play a scene.
    pub scene_page: usize,
}

impl Title {
    /// The menu comes up at `clock` on the main row or the extras.
    pub fn new(clock: u64, extras: bool) -> Self {
        let mut t = Self {
            extras,
            back_pressed: false,
            clicked: None,
            falls: [STILL; 10],
            sent: clock,
            ticked: clock,
            scene_page: 0,
        };
        t.show(extras);
        t
    }

    /// A menu at rest, as long after it came up.
    pub fn settled(extras: bool) -> Self {
        let mut t = Self::new(0, extras);
        t.advance(10_000);
        t
    }

    fn show(&mut self, extras: bool) {
        for (i, k) in row(extras).enumerate() {
            self.falls[k] = Fall {
                speed: KICK,
                y: FROM,
                to: TOP as f32,
                delay: i as u64 * STAGGER,
                moving: true,
                top: Some(FROM as i32),
            };
        }
    }

    /// Lets a row fall out, from wherever it is.
    fn hide(&mut self, extras: bool) {
        for k in row(extras) {
            self.falls[k].moving = true;
            self.falls[k].to = GONE;
        }
    }

    /// Whether the row of extras is up.
    pub fn extras(&self) -> bool {
        self.extras
    }

    /// Changes rows at `clock`. `pressed`: by a click on 戻る.
    pub fn toggle(&mut self, clock: u64, pressed: bool) {
        self.advance(clock);
        self.back_pressed = pressed && self.extras;
        self.show(!self.extras);
        self.hide(self.extras);
        self.extras = !self.extras;
        self.sent = clock;
        self.ticked = clock;
    }

    /// Ticks the sprites up to `clock`; whether any moved.
    pub fn advance(&mut self, clock: u64) -> bool {
        let mut moved = false;
        while self.ticked + TICK_MS <= clock && self.falls.iter().any(|f| f.moving) {
            self.ticked += TICK_MS;
            let since = self.ticked - self.sent;
            for (k, f) in self.falls.iter_mut().enumerate() {
                moved |= f.moving;
                f.step(since, (k % MAIN) as u64 * STAGGER);
            }
        }
        moved
    }

    /// Button under the pointer, greyed ones included.
    pub fn hit(&self, x: i32, y: i32) -> Option<Button> {
        CELLS[row(self.extras)]
            .iter()
            .find(|c| c.contains(x, y))
            .map(|c| Button::Title(c.entry))
    }

    /// Where an arrow key puts the pointer: the middle of a button.
    pub fn arrow(&self, ui: &Ui, key: Arrow) -> Option<(i32, i32)> {
        let cells = &CELLS[row(self.extras)];
        let at = match ui.hover {
            Some(Button::Title(e)) => cells.iter().position(|c| c.entry == e),
            _ => None,
        };
        arrow_to(at, key, cells.len()).map(|i| cells[i].middle())
    }

    /// The state row a button is drawn with.
    fn state(&self, ui: &Ui, i: usize) -> u32 {
        let entry = CELLS[i].entry;
        let b = Button::Title(entry);
        if !ui.enabled(b) {
            GREY
        } else if row(self.extras).contains(&i) {
            ui.state(b, true, self.clicked == Some(entry)) as u32
        } else if entry == title::BACK && self.back_pressed {
            PRESSED
        } else {
            0
        }
    }

    pub fn draw(&self, canvas: &mut Canvas, assets: &mut Assets, ui: &Ui) -> Result<()> {
        let sheet = assets.image(SHEET)?;
        for (i, (c, f)) in CELLS.iter().zip(&self.falls).enumerate() {
            let Some(top) = f.top else {
                continue;
            };
            let (sx, sy) = c.src;
            let part = (sx, sy + HEIGHT * self.state(ui, i), c.width, HEIGHT);
            canvas.draw_part(&sheet, part, c.x, top, false, 255);
        }
        Ok(())
    }
}

/// The entry of a row of `n` an arrow key goes to from entry `at` (none: the
/// pointer is on no button).
fn arrow_to(at: Option<usize>, key: Arrow, n: usize) -> Option<usize> {
    let Some(i) = at else {
        return Some(0);
    };
    match key {
        Arrow::Up | Arrow::Down => None,
        Arrow::Left => Some(i.saturating_sub(1)),
        Arrow::Right => (i + 1 < n).then_some(i + 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tops of cell `k` tick by tick until it stops.
    fn path(t: &mut Title, k: usize) -> Vec<i32> {
        let mut tops = Vec::new();
        while t.falls[k].moving {
            let since = t.ticked + TICK_MS - t.sent;
            let waiting = t.falls[k].delay > since;
            t.advance(t.ticked + TICK_MS);
            if !waiting {
                tops.push(t.falls[k].top.unwrap());
            }
        }
        tops
    }

    #[test]
    fn a_row_drops_in_and_bounces() {
        let mut t = Title::new(0, false);
        assert_eq!(
            path(&mut t, 0),
            [
                704, 690, 677, 665, 654, 644, 635, 627, 620, 613, 608, 604, 601, 598, 597, 597,
                597, 599, 602, 605, 610, 615, 622, 629, 638, 647, 657, 652, 649, 647, 645, 645,
                646, 647, 650, 654, 657, 655, 655, 656, 657
            ]
        );
    }

    #[test]
    fn it_falls_out_from_rest() {
        let mut t = Title::settled(false);
        t.toggle(20_000, false);
        let out = path(&mut t, 0);
        assert_eq!((out.len(), out[11] >= 720, out[10] < 720), (46, true, true));
        assert_eq!(out.last(), Some(&800));
    }

    #[test]
    fn entries_start_one_after_another() {
        let mut t = Title::new(0, true);
        assert!(t.falls[0].top.is_none());
        t.advance(96);
        assert_eq!(t.falls[MAIN + 1].top, Some(720));
        t.advance(112);
        assert_eq!(t.falls[MAIN + 1].top, Some(704));
    }

    #[test]
    fn arrow_keys() {
        assert_eq!(arrow_to(None, Arrow::Up, 6), Some(0));
        assert_eq!(arrow_to(Some(2), Arrow::Down, 6), None);
        assert_eq!(arrow_to(Some(0), Arrow::Left, 6), Some(0));
        assert_eq!(arrow_to(Some(5), Arrow::Right, 6), None);
        assert_eq!(arrow_to(Some(2), Arrow::Right, 4), Some(3));
    }
}

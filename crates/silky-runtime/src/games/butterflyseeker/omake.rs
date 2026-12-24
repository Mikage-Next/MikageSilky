//! The extras of バタフライシーカー: the CG mode, the scene mode, the music
//! mode and the ending list (`Game.30` to `Game.33`).
//!
//! The four modes are tabs of one screen. A press on an open tab changes
//! the mode without going back to the script; the back button and a right
//! click answer -1 and the script returns to the title. The scene mode and
//! the ending list also answer the entry the player picked (the scene 0 to
//! 7, the ending 0 to 8), which the script plays.
//!
//! The CG mode shows its 83 entries (a picture and its variants) twelve to
//! a page on seven pages. A press on an entry opens a grid of its pictures
//! (twelve to a page) over the dimmed page; a press on a picture seen shows
//! it full screen, and every press after that shows the next picture seen,
//! on through the entries after it, until none is left and the grid comes
//! back. Right click and Escape do nothing there; the back button of the
//! grid returns to the pages. The scene mode lists eight scenes four to a
//! page, the music mode 26 tracks eight at a time with a scroll bar and a
//! volume bar, the ending list nine endings.
//!
//! Pictures seen are bits from byte 3300, scenes seen are bytes 3101 to
//! 3108, tracks heard are bytes 3051 to 3076, endings seen are bytes 1010
//! to 1018, and bytes 3002 to 3005 open the tabs of the modes.

use std::cell::Cell;
use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::area::Area;

use crate::assets::Assets;
use crate::games::kimaten1::omake::Music;
use crate::games::kimaten1::{Click, Look};
use crate::render::Canvas;
use crate::Result;

/// First byte of the pictures seen, one bit each.
pub const CG_SEEN: usize = 3300;
/// Bytes set once a picture is added.
pub const CG_ANY: usize = 3002;
pub const CG_UNLOCKED: usize = 3001;
/// First byte of the scenes seen, the tracks heard and the endings seen.
pub const SCENE_FIRST: usize = 3101;
pub const ENDING_FIRST: usize = 1010;
/// Bytes that open the tabs of the four modes.
pub const TAB_BYTES: [usize; MODES] = [3002, 3003, 3004, 3005];
pub const ENDINGS: usize = 9;
/// What the modes answer to leave to the title.
pub const LEAVE: i32 = -1;
pub const MODES: usize = 4;

/// A picture of the CG mode: the bit that marks it seen, the background
/// and the layers over it.
pub type Picture = (usize, &'static str, &'static [&'static str]);

/// What the modes hold, which is all that differs between the game and
/// its fan disc.
#[derive(Debug)]
pub struct Book {
    /// How many of the modes there are, in the order of the tabs.
    pub modes: usize,
    /// The entries of the CG pages: first picture, how many, thumbnails.
    pub entries: &'static [(usize, usize, &'static str)],
    pub pictures: &'static [Picture],
    /// Backgrounds of 640 by 360 that are shown in the middle.
    pub small: &'static [&'static str],
    /// Layers that are shown lower than they are cut: name and pixels.
    pub lowered: &'static [(&'static str, i32)],
    pub cg_pages: usize,
    /// Left edges of the CG mode's page back, page forward and first page
    /// button.
    pub cg_buttons: [i32; 3],
    pub scenes: usize,
    pub scene_look: SceneLook,
    /// The tracks of the music mode in list order, the byte that tells
    /// whether the first was heard, and its place in the picture of the
    /// titles.
    pub tracks: &'static [&'static str],
    pub first_heard: usize,
    pub first_title: usize,
    /// The music the modes start with when none plays.
    pub bgm: &'static str,
}

/// How the scene mode lays out its cells.
#[derive(Debug)]
pub struct SceneLook {
    pub cells: usize,
    pub pages: usize,
    /// The first cell and the steps to the next one right and below.
    pub origin: (i32, i32),
    pub step: (i32, i32),
    /// Size of the picture in a cell; the frame is 3 pixels wider all
    /// around.
    pub picture: (u32, u32),
}

/// The extras of the game itself.
pub static BOOK: Book = Book {
    modes: 4,
    entries: &super::cgdata::ENTRIES,
    pictures: &super::cgdata::PICTURES,
    small: &[
        "ev17_01", "ev17_02", "ev17_03", "ev17_04", "ev24_01", "ev24_02", "ev24_03", "ev24_04",
        "ev46_01", "ev46_02", "ev46_03", "ev46_04", "ev60_01", "ev60_02", "ev60_03", "ev60_04",
        "end_01", "end_02", "bg04s", "bg08s", "bg18s", "bg19s", "ev15_07", "ev70_09",
    ],
    lowered: &[],
    cg_pages: 7,
    cg_buttons: [409, 799, 514],
    scenes: 8,
    scene_look: SceneLook {
        cells: 4,
        pages: 2,
        origin: (290, 177),
        step: (370, 200),
        picture: (324, 180),
    },
    tracks: &[
        "bata_01.wav",
        "bata_02.wav",
        "bata_03.wav",
        "bata_04.wav",
        "bata_05.wav",
        "bata_06.wav",
        "bata_07.wav",
        "bata_08.wav",
        "bata_09.wav",
        "bata_10.wav",
        "bata_11.wav",
        "bata_12.wav",
        "bata_13.wav",
        "bata_14.wav",
        "bata_15.wav",
        "bata_16.wav",
        "bata_17.wav",
        "bata_18.wav",
        "bata_19.wav",
        "bata_20.wav",
        "bata_21.wav",
        "bata_22.wav",
        "bata_23.wav",
        "bata_24.wav",
        "op_short3.wav",
        "ed_short.wav",
    ],
    first_heard: 3051,
    first_title: 0,
    bgm: "bata_01.wav",
};

const BACKGROUNDS: [&str; MODES] = [
    "cgmode_bg.akb",
    "scene_bg.akb",
    "music_bg.akb",
    "ending_bg.akb",
];
const SHEETS: [&str; MODES] = [
    "CGmode_p.akb",
    "SceneMode_p.akb",
    "music_p.akb",
    "ending_p.akb",
];
const AREAS: [&str; MODES] = [
    "CGMODE.AREA",
    "SCMODE.AREA",
    "SOUNDMODE.AREA",
    "ENDMODE.AREA",
];
const CG_CELLS: usize = 12;
const MUSIC_ROWS: usize = 8;
/// The volume bar: where the middle of its knob starts and how far it
/// goes.
const VOLUME_LEFT: i32 = 642;
const VOLUME_SPAN: f32 = 343.0;
const BACK: i32 = 0x300;
const OK_SOUND: &str = "ses_001.wav";
const CANCEL_SOUND: &str = "ses_002.wav";
const PREV: i32 = 0x100;
const NEXT: i32 = 0x101;
const SCROLLBAR: i32 = 0x102;
const VOLUME: i32 = 0x200;
/// The picture shown full screen.
const PICTURE: i32 = 0x900;

/// What the screen starts from: the bytes of the script.
#[derive(Debug, Clone, Default)]
pub struct Saved {
    pub seen: Vec<u8>,
    pub scenes: Vec<u8>,
    pub tracks: Vec<u8>,
    pub endings: [u8; ENDINGS],
    pub tabs: [u8; MODES],
    pub volume: f32,
}

/// What the CG mode shows over its pages: the grid of the pictures of an
/// entry (and the page of it) or one picture full screen (an index of
/// the book's pictures, which belongs to `entry`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Viewer {
    Grid { entry: usize, page: usize },
    Full { entry: usize, shown: usize },
}

/// Pictures to a page of the grid.
const GRID_CELLS: usize = 12;
/// Second id of the grid's page buttons are `PREV` and `NEXT`; a press on
/// this stands for a player who clicks on until the grid is back.
const CLICK_ON: i32 = 0x901;
#[derive(Debug, Clone)]
pub struct Omake {
    book: &'static Book,
    mode: usize,
    areas: Vec<Vec<Area>>,
    saved: Saved,
    page: usize,
    scene_page: usize,
    viewer: Option<Viewer>,
    /// The music was stopped by the player, so the next mode starts the
    /// first theme again.
    silent: bool,
    /// Headless run: the grid and the full screen picture were shown.
    toured: [bool; 2],
    scroll: usize,
    volume: f32,
    playing: Option<usize>,
    music: Option<Music>,
    new_volume: Option<f32>,
    sound: Option<&'static str>,
    hover_since: Cell<(Option<i32>, u64)>,
}

/// Whether picture `i` (an index of the book's pictures) is seen in `bits`.
fn is_seen(book: &Book, bits: &[u8], i: usize) -> bool {
    let bit = book.pictures[i].0;
    bits.get(bit / 8).is_some_and(|b| b & (1 << (bit % 8)) != 0)
}

/// Pictures seen.
fn seen_count(book: &Book, bits: &[u8]) -> usize {
    (0..book.pictures.len())
        .filter(|&i| is_seen(book, bits, i))
        .count()
}

/// The completion in percent as the modes show it: 0 with nothing seen,
/// 100 with all, else at least 1.
pub fn percent(seen: usize, total: usize) -> u32 {
    if seen == 0 || total == 0 {
        0
    } else if seen >= total {
        100
    } else {
        ((seen as f32 / total as f32 * 100.0) as u32).max(1)
    }
}

/// The bytes to set when the picture on screen is shown: the background
/// and the layers over it in slot order must be the ones of a picture,
/// compared without case and extension. A background that is not one of
/// the table still opens the CG mode's tab.
pub fn register<'a>(
    book: &Book,
    bytes: &[u8],
    background: &str,
    layers: impl Iterator<Item = &'a str>,
) -> Vec<(usize, u8)> {
    let norm = |s: &str| {
        let s = s.to_ascii_lowercase();
        s.strip_suffix(".akb").map(str::to_string).unwrap_or(s)
    };
    if background.is_empty() {
        return Vec::new();
    }
    let bg = norm(background);
    let layers: Vec<String> = layers.map(norm).collect();
    let Some(&(bit, ..)) = book.pictures.iter().find(|(_, b, l)| {
        *b == bg && l.len() == layers.len() && l.iter().zip(&layers).all(|(a, b)| a == b)
    }) else {
        return vec![(CG_ANY, 1)];
    };
    let at = CG_SEEN + bit / 8;
    let byte = bytes.get(at).copied().unwrap_or(0) | 1 << (bit % 8);
    vec![(at, byte), (CG_UNLOCKED, 1), (CG_ANY, 1)]
}

/// The first picture of entry `e` that is seen, as an index of the pictures.
fn first_seen(book: &Book, bits: &[u8], e: usize) -> Option<usize> {
    let (first, count, _) = book.entries[e];
    (first..first + count).find(|&i| is_seen(book, bits, i))
}

fn seen_in(book: &Book, bits: &[u8], e: usize) -> usize {
    let (first, count, _) = book.entries[e];
    (first..first + count)
        .filter(|&i| is_seen(book, bits, i))
        .count()
}

impl Omake {
    pub fn open(book: &'static Book, mode: usize, areas: Vec<Vec<Area>>, saved: Saved) -> Self {
        let volume = saved.volume;
        Self {
            book,
            mode: mode.min(book.modes - 1),
            areas,
            saved,
            page: 0,
            scene_page: 0,
            viewer: None,
            silent: false,
            toured: [false; 2],
            scroll: 0,
            volume,
            playing: None,
            music: None,
            new_volume: None,
            sound: None,
            hover_since: Cell::new((None, 0)),
        }
    }

    /// The names of the area files of a book's modes, in their order.
    pub fn area_files(book: &Book) -> &'static [&'static str] {
        &AREAS[..book.modes]
    }

    /// The mode on show (0 CG, 1 scene, 2 music, 3 ending list).
    pub fn mode(&self) -> usize {
        self.mode
    }

    fn scroll_max(&self) -> usize {
        self.book.tracks.len() - MUSIC_ROWS
    }

    fn tab_open(&self, k: usize) -> bool {
        k != self.mode && self.saved.tabs[k] != 0
    }

    fn cell_entry(&self, cell: i32) -> Option<usize> {
        let e = self.page * CG_CELLS + usize::try_from(cell).ok()?;
        (cell < CG_CELLS as i32 && e < self.book.entries.len()).then_some(e)
    }

    fn cell_scene(&self, cell: i32) -> Option<usize> {
        let s = self.scene_page * self.book.scene_look.cells + usize::try_from(cell).ok()?;
        (cell < self.book.scene_look.cells as i32 && s < self.book.scenes).then_some(s)
    }

    /// The element under (x, y).
    pub fn hit(&self, x: i32, y: i32) -> Option<i32> {
        match self.viewer {
            Some(Viewer::Full { .. }) => return Some(PICTURE),
            Some(Viewer::Grid { entry, page }) => return self.grid_hit(entry, page, x, y),
            None => {}
        }
        self.areas[self.mode]
            .iter()
            .find(|a| a.contains(x, y))
            .map(|a| a.id)
    }

    /// Pictures of an entry on a page of the grid.
    fn grid_count(&self, entry: usize, page: usize) -> usize {
        self.book.entries[entry]
            .1
            .saturating_sub(page * GRID_CELLS)
            .min(GRID_CELLS)
    }

    fn grid_pages(&self, entry: usize) -> usize {
        self.book.entries[entry].1.div_ceil(GRID_CELLS)
    }

    /// Where the grid starts: the cells are centred as a block.
    fn grid_origin(n: usize) -> (i32, i32) {
        let width = n.min(4) as i32 * 240;
        let height = if n < 5 {
            140
        } else {
            n.div_ceil(4) as i32 * 140
        };
        ((1280 - width) / 2 + 4, (690 - height) / 2 + 16)
    }

    /// The buttons of the grid: page back, page forward (both only when
    /// there is more than one page) and back to the pages.
    fn grid_hit(&self, entry: usize, page: usize, x: i32, y: i32) -> Option<i32> {
        let inside = |l: i32, t: i32, w: i32, h: i32| x >= l && x < l + w && y >= t && y < t + h;
        if inside(1165, 658, 48, 48) {
            return Some(BACK);
        }
        if self.grid_pages(entry) > 1 {
            if inside(442, 600, 88, 68) {
                return Some(PREV);
            }
            if inside(753, 600, 88, 68) {
                return Some(NEXT);
            }
        }
        let n = self.grid_count(entry, page);
        let (x0, y0) = Self::grid_origin(n);
        (0..n)
            .find(|&i| {
                inside(
                    x0 + 240 * (i % 4) as i32,
                    y0 + 140 * (i / 4) as i32,
                    232,
                    132,
                )
            })
            .map(|i| i as i32)
    }

    pub fn enabled(&self, id: i32) -> bool {
        match self.viewer {
            Some(Viewer::Full { .. }) => return true,
            Some(Viewer::Grid { entry, page }) => {
                return match id {
                    0..=11 => {
                        (id as usize) < self.grid_count(entry, page)
                            && is_seen(
                                self.book,
                                &self.saved.seen,
                                self.book.entries[entry].0 + page * GRID_CELLS + id as usize,
                            )
                    }
                    PREV => page > 0,
                    NEXT => page + 1 < self.grid_pages(entry),
                    _ => true,
                };
            }
            None => {}
        }
        match (self.mode, id) {
            (_, 0xa00..=0xa03) => self.tab_open((id & 0xff) as usize),
            (0, 0..=11) => self
                .cell_entry(id)
                .is_some_and(|e| first_seen(self.book, &self.saved.seen, e).is_some()),
            (0, PREV) => self.page > 0,
            (0, NEXT) => self.page + 1 < self.book.cg_pages,
            (0, 0x200..=0x206) => true,
            (1, 0..=3) => self
                .cell_scene(id)
                .is_some_and(|s| self.saved.scenes[s] != 0),
            (1, PREV) => self.scene_page > 0,
            (1, NEXT) => self.scene_page + 1 < self.book.scene_look.pages,
            (1, 0x200..=0x201) => true,
            (2, 0..=7) => self
                .saved
                .tracks
                .get(self.scroll + id as usize)
                .is_some_and(|&t| t == 1),
            (2, PREV) => self.scroll > 0,
            (2, NEXT) => self.scroll < self.scroll_max(),
            (3, 0..=8) => self.saved.endings[id as usize] != 0,
            _ => true,
        }
    }

    pub fn click(&mut self, id: i32) -> Click {
        match self.viewer {
            Some(Viewer::Full { .. }) => {
                if id == CLICK_ON {
                    while matches!(self.viewer, Some(Viewer::Full { .. })) {
                        self.next_picture();
                    }
                } else {
                    self.next_picture();
                }
                return Click::None;
            }
            Some(Viewer::Grid { entry, page }) => {
                let works = self.enabled(id);
                match id {
                    0..=11 if works => {
                        self.sound = Some(OK_SOUND);
                        self.toured[1] = true;
                        self.viewer = Some(Viewer::Full {
                            entry,
                            shown: self.book.entries[entry].0 + page * GRID_CELLS + id as usize,
                        });
                    }
                    PREV | NEXT if works => {
                        self.sound = Some(OK_SOUND);
                        let page = if id == PREV { page - 1 } else { page + 1 };
                        self.viewer = Some(Viewer::Grid { entry, page });
                    }
                    BACK => {
                        self.sound = Some(OK_SOUND);
                        self.viewer = None;
                        self.page = entry / CG_CELLS;
                    }
                    _ => {}
                }
                return Click::None;
            }
            None => {}
        }
        match id {
            0xa00..=0xa03 => {
                let k = (id & 0xff) as usize;
                if self.tab_open(k) {
                    self.sound = Some(OK_SOUND);
                    self.mode = k;
                    self.hover_since.set((None, 0));
                    // The mode loop of the executable starts the first
                    // theme whenever no sound plays as a mode begins.
                    if std::mem::take(&mut self.silent) {
                        self.music = Some(Music::Play(self.book.bgm.to_string()));
                    }
                }
                return Click::None;
            }
            BACK => {
                self.sound = Some(OK_SOUND);
                return Click::Result(LEAVE);
            }
            _ => {}
        }
        let works = self.enabled(id);
        if works && !(self.mode == 2 && matches!(id, SCROLLBAR | VOLUME)) {
            self.sound = Some(OK_SOUND);
        }
        match self.mode {
            0 => match id {
                0..=11 => {
                    if let Some(entry) = self.cell_entry(id).filter(|_| works) {
                        self.toured[0] = true;
                        self.viewer = Some(Viewer::Grid { entry, page: 0 });
                    }
                }
                PREV if self.page > 0 => self.page -= 1,
                NEXT if self.page + 1 < self.book.cg_pages => self.page += 1,
                0x200..=0x206 => {
                    if self.page == (id & 0xff) as usize {
                        self.sound = None;
                    }
                    self.page = (id & 0xff) as usize;
                }
                _ => {}
            },
            1 => match id {
                0..=3 => {
                    if let Some(s) = self.cell_scene(id).filter(|_| works) {
                        return Click::Result(s as i32);
                    }
                }
                PREV if self.scene_page > 0 => self.scene_page -= 1,
                NEXT if self.scene_page + 1 < self.book.scene_look.pages => self.scene_page += 1,
                0x200..=0x201 => {
                    if self.scene_page == (id & 0xff) as usize {
                        self.sound = None;
                    }
                    self.scene_page = (id & 0xff) as usize;
                }
                _ => {}
            },
            2 => self.click_music(id),
            _ => {
                if (0..9).contains(&id) && works {
                    return Click::Result(id);
                }
            }
        }
        Click::None
    }

    /// The next picture that is seen, in this entry or the ones after it;
    /// the grid comes back (for the entry and the page of the picture that
    /// was shown last) when there is none.
    fn next_picture(&mut self) {
        let Some(Viewer::Full { entry, shown }) = self.viewer else {
            return;
        };
        let next = (shown + 1..self.book.pictures.len())
            .find(|&i| is_seen(self.book, &self.saved.seen, i));
        self.viewer = Some(match next {
            Some(i) => Viewer::Full {
                entry: self
                    .book
                    .entries
                    .iter()
                    .rposition(|e| e.0 <= i)
                    .unwrap_or(entry),
                shown: i,
            },
            None => Viewer::Grid {
                entry,
                page: (shown - self.book.entries[entry].0) / GRID_CELLS,
            },
        });
    }

    fn click_music(&mut self, id: i32) {
        match id {
            0..=7 => {
                let track = self.scroll + id as usize;
                if self.saved.tracks.get(track) != Some(&1) {
                    return;
                }
                if self.playing == Some(track) {
                    self.playing = None;
                    self.silent = true;
                    self.music = Some(Music::Stop);
                } else {
                    self.playing = Some(track);
                    self.silent = false;
                    self.music = Some(Music::Play(self.book.tracks[track].to_string()));
                }
            }
            PREV if self.scroll > 0 => self.scroll -= 1,
            NEXT if self.scroll < self.scroll_max() => self.scroll += 1,
            _ => {}
        }
    }

    /// A press at (x, y) on the scroll bar or the volume bar, which the
    /// original follows while the button is held.
    pub fn press_at(&mut self, id: i32, x: i32, y: i32) {
        if self.mode != 2 {
            return;
        }
        match id {
            SCROLLBAR => {
                let t = (y as f32 - 210.0 - 20.0) * self.scroll_max() as f32 / 294.0;
                self.scroll = (t.round().max(0.0) as usize).min(self.scroll_max());
            }
            VOLUME => {
                let px = (x - VOLUME_LEFT) as f32;
                self.volume = (px / VOLUME_SPAN).clamp(0.0, 1.0);
                self.new_volume = Some(self.volume);
            }
            _ => {}
        }
    }

    /// Right click or Escape: back one step, and out of the modes.
    pub fn cancel(&mut self) -> Click {
        // The picture views do not answer a right click or Escape.
        if self.viewer.is_some() {
            return Click::None;
        }
        if self.mode == 2 && self.playing.is_some() {
            self.playing = None;
            self.silent = true;
            self.music = Some(Music::Stop);
            return Click::None;
        }
        self.sound = Some(CANCEL_SOUND);
        Click::Result(LEAVE)
    }

    pub fn take_sound(&mut self) -> Option<String> {
        self.sound.take().map(str::to_string)
    }

    /// Clears the playing row once the picked track has ended; true when
    /// the screen changed.
    pub fn track_ended(&mut self) -> bool {
        self.playing.take().is_some()
    }

    /// Whether a picked track is meant to be playing.
    pub fn track_playing(&self) -> bool {
        self.playing.is_some()
    }

    pub fn take_bytes(&mut self) -> Vec<(usize, u8)> {
        Vec::new()
    }

    pub fn take_music(&mut self) -> Option<Music> {
        self.music.take()
    }

    pub fn take_volume(&mut self) -> Option<f32> {
        self.new_volume.take()
    }

    /// Headless run: the first thing to press. Every mode is shown once
    /// before the screen is left (see [`Omake::tour`]).
    pub fn auto_pick(&self) -> Option<i32> {
        match self.viewer {
            // One picture is shown full screen; the player then clicks on
            // to the end, which brings the grid back.
            Some(Viewer::Full { .. }) => return Some(CLICK_ON),
            Some(Viewer::Grid { .. }) if self.toured[1] => return Some(BACK),
            Some(Viewer::Grid { .. }) => {
                return Some(
                    (0..GRID_CELLS as i32)
                        .find(|&i| self.enabled(i))
                        .unwrap_or(BACK),
                );
            }
            None => {}
        }
        // The first entry with a picture seen is opened once.
        if self.mode == 0 && !self.toured[0] {
            if let Some(cell) = (0..CG_CELLS as i32).find(|&i| self.enabled(i)) {
                return Some(cell);
            }
        }
        match self.tour() {
            Some(k) => Some(0xa00 + k as i32),
            None => Some(BACK),
        }
    }

    /// The view over the CG pages: 0 none, 1 the grid, 2 a picture.
    pub fn view(&self) -> u8 {
        match self.viewer {
            None => 0,
            Some(Viewer::Grid { .. }) => 1,
            Some(Viewer::Full { .. }) => 2,
        }
    }

    /// The next tab a headless run presses to show the modes it has not
    /// shown yet, in order; `None` once all have been shown.
    fn tour(&self) -> Option<usize> {
        let next = self.mode + 1;
        (next < self.book.modes && self.saved.tabs[next] != 0).then_some(next)
    }

    // ---- drawing ----

    pub fn draw(&self, canvas: &mut Canvas, assets: &mut Assets, look: &Look) -> Result<()> {
        if let Some(Viewer::Full { shown, .. }) = self.viewer {
            canvas.fill(0, 0, 1280, 720, [0, 0, 0, 255]);
            let (_, bg, layers) = self.book.pictures[shown];
            if let Ok(img) = assets.image(&format!("{bg}.akb")) {
                let (x, y) = if self.book.small.contains(&bg) {
                    (320, 180)
                } else {
                    (0, 0)
                };
                canvas.draw(&img, x, y, false);
            }
            for name in layers {
                if let Ok(img) = assets.image(&format!("{name}.akb")) {
                    let y = self.book.lowered.iter().find(|l| l.0 == *name);
                    canvas.draw(&img, 0, y.map_or(0, |l| l.1), true);
                }
            }
            return Ok(());
        }
        if let Some(Viewer::Grid { entry, page }) = self.viewer {
            // The pages stay under the grid, dimmed and out of reach.
            let mut under = self.clone();
            under.viewer = None;
            let still = Look {
                hover: None,
                pressed: None,
                ..*look
            };
            under.draw(canvas, assets, &still)?;
            canvas.fill(0, 0, 1280, 720, [0, 0, 0, 0xcb]);
            let sheet = assets.image(SHEETS[0])?;
            return self.draw_grid(canvas, assets, &sheet, look, entry, page);
        }
        let sheet = assets.image(SHEETS[self.mode])?;
        let bg = assets.image(BACKGROUNDS[self.mode])?;
        canvas.fill(0, 0, 1280, 720, [0, 0, 0, 255]);
        canvas.draw(&bg, 0, 0, false);
        match self.mode {
            0 => self.draw_cg(canvas, assets, &sheet, look)?,
            1 => self.draw_scene(canvas, assets, &sheet, look)?,
            2 => self.draw_music(canvas, assets, &sheet, look)?,
            _ => self.draw_endings(canvas, assets, &sheet, look)?,
        }
        self.draw_common(canvas, &sheet, look);
        Ok(())
    }

    fn state(&self, look: &Look, id: i32) -> u32 {
        if !self.enabled(id) {
            3
        } else if look.pressed == Some(id) {
            2
        } else if look.hover == Some(id) {
            1
        } else {
            0
        }
    }

    /// Tabs and the back button.
    fn draw_common(&self, canvas: &mut Canvas, sheet: &Arc<Image>, look: &Look) {
        for k in 0..self.book.modes {
            let st = if k == self.mode {
                2
            } else if self.tab_open(k) {
                self.state(look, 0xa00 + k as i32).min(2)
            } else {
                3
            };
            canvas.draw_part(
                sheet,
                (59 * k as u32, st * 140, 59, 140),
                0,
                57 + 140 * k as i32,
                false,
                255,
            );
        }
        let st = self.state(look, BACK).min(2);
        let src = match self.mode {
            2 => (336, st * 48, 48, 48),
            3 => (236, 52 + st * 48, 48, 48),
            _ => (468, st * 48, 48, 48),
        };
        canvas.draw_part(sheet, src, 1165, 658, false, 255);
    }

    /// The completion in percent with the big digits of the sheet.
    fn draw_percent(&self, canvas: &mut Canvas, sheet: &Arc<Image>, value: u32) {
        let (x, y) = (698, 82);
        let digits: Vec<u32> = value
            .to_string()
            .bytes()
            .map(|b| (b - b'0') as u32)
            .collect();
        let width = 38 * digits.len() as i32;
        // Digits stand right-aligned against the percent sign.
        let left = x + 114 - width;
        for (i, d) in digits.iter().enumerate() {
            canvas.draw_part(
                sheet,
                (720 + 38 * d, 58, 38, 47),
                left + 38 * i as i32,
                y,
                false,
                255,
            );
        }
        canvas.draw_part(sheet, (1100, 58, 38, 47), x + 119, y + 1, false, 255);
    }

    /// A page button, a prev/next button pair is drawn by the caller.
    fn page_buttons(
        &self,
        canvas: &mut Canvas,
        sheet: &Arc<Image>,
        look: &Look,
        current: usize,
        count: usize,
        first_x: i32,
    ) {
        for k in 0..count {
            let st = if k == current {
                2
            } else {
                self.state(look, 0x200 + k as i32).min(2)
            };
            canvas.draw_part(
                sheet,
                (516, st * 48, 28, 48),
                first_x + 40 * k as i32,
                614,
                false,
                255,
            );
        }
    }

    /// The grid of the pictures of an entry, over the dimmed pages.
    fn draw_grid(
        &self,
        canvas: &mut Canvas,
        assets: &mut Assets,
        sheet: &Arc<Image>,
        look: &Look,
        entry: usize,
        page: usize,
    ) -> Result<()> {
        let (first, _, file) = self.book.entries[entry];
        let n = self.grid_count(entry, page);
        let (x0, y0) = Self::grid_origin(n);
        let tiles = assets.image(&format!("{file}.akb")).ok();
        for i in 0..n {
            let id = i as i32;
            let (cx, cy) = (x0 + 240 * (i % 4) as i32, y0 + 140 * (i / 4) as i32);
            let v = page * GRID_CELLS + i;
            if !is_seen(self.book, &self.saved.seen, first + v) {
                canvas.draw_part(sheet, (236, 396, 232, 132), cx, cy, false, 255);
                continue;
            }
            canvas.draw_part(sheet, (236, 0, 232, 132), cx, cy, false, 255);
            if let Some(img) = &tiles {
                canvas.draw_part(
                    img,
                    ((v % 4) as u32 * 228, (v / 4) as u32 * 128, 228, 128),
                    cx + 2,
                    cy + 2,
                    false,
                    255,
                );
            }
            if look.pressed == Some(id) {
                canvas.draw_part(sheet, (236, 264, 232, 132), cx, cy, false, 255);
            } else if look.hover == Some(id) {
                canvas.draw_part(sheet, (236, 132, 232, 132), cx, cy, false, 255);
            }
        }
        let pages = self.grid_pages(entry);
        if pages > 1 {
            canvas.draw_part(
                sheet,
                (544, self.state(look, PREV) * 68, 88, 68),
                442,
                600,
                false,
                255,
            );
            canvas.draw_part(
                sheet,
                (632, self.state(look, NEXT) * 68, 88, 68),
                753,
                600,
                false,
                255,
            );
            // "page / pages".
            let big = |canvas: &mut Canvas, d: usize, x: i32| {
                canvas.draw_part(sheet, (720 + 26 * d as u32, 0, 26, 32), x, 622, false, 255);
            };
            let now = page + 1;
            if now > 9 {
                big(canvas, now / 10, 582);
            }
            big(canvas, now % 10, 608);
            canvas.draw_part(sheet, (720, 32, 19, 26), 634, 628, false, 255);
            if pages > 9 {
                big(canvas, pages / 10, 653);
            }
            big(canvas, pages % 10, 679);
        }
        let st = self.state(look, BACK).min(2);
        canvas.draw_part(sheet, (468, st * 48, 48, 48), 1165, 658, false, 255);
        Ok(())
    }

    fn draw_cg(
        &self,
        canvas: &mut Canvas,
        assets: &mut Assets,
        sheet: &Arc<Image>,
        look: &Look,
    ) -> Result<()> {
        let seen = &self.saved.seen;
        self.draw_percent(
            canvas,
            sheet,
            percent(seen_count(self.book, seen), self.book.pictures.len()),
        );
        let thumbs = assets
            .image(&format!("cgmode_thm{:02}.akb", self.page))
            .ok();
        let small = |canvas: &mut Canvas, src: (u32, u32, u32, u32), at: (i32, i32)| {
            canvas.draw_part(sheet, src, at.0, at.1, false, 255);
        };
        for cell in 0..CG_CELLS {
            let Some(e) = self.cell_entry(cell as i32) else {
                continue;
            };
            let (cx, cy) = (172 + 240 * (cell % 4) as i32, 162 + 140 * (cell / 4) as i32);
            let id = cell as i32;
            let Some(t) = first_seen(self.book, seen, e) else {
                canvas.draw_part(sheet, (236, 396, 232, 132), cx, cy, false, 255);
                continue;
            };
            let (first, count, file) = self.book.entries[e];
            let v = t - first;
            // The page's thumbnail sheet shows the first picture; the
            // entry's own file holds a tile per picture.
            let tile = if v == 0 {
                thumbs.clone().map(|img| (img, cell))
            } else {
                assets
                    .image(&format!("{file}.akb"))
                    .ok()
                    .map(|img| (img, v))
            };
            if let Some((img, n)) = tile {
                canvas.draw_part(
                    &img,
                    ((n % 4) as u32 * 228, (n / 4) as u32 * 128, 228, 128),
                    cx + 2,
                    cy + 2,
                    false,
                    255,
                );
            }
            if count != 1 {
                let n = seen_in(self.book, seen, e) as u32;
                let total = format!("/{count}");
                let mut x = cx + 226 - 19 * total.len() as i32;
                for ch in total.bytes() {
                    let src = if ch == b'/' {
                        (720, 32, 19, 26)
                    } else {
                        (739 + 19 * (ch - b'0') as u32, 32, 19, 26)
                    };
                    small(canvas, src, (x, cy + 100));
                    x += 19;
                }
                let digits = n.to_string();
                let mut x = cx + 226 - 19 * total.len() as i32 - 26 * digits.len() as i32;
                for ch in digits.bytes() {
                    small(
                        canvas,
                        (720 + 26 * (ch - b'0') as u32, 0, 26, 32),
                        (x, cy + 94),
                    );
                    x += 26;
                }
            }
            if look.pressed == Some(id) {
                canvas.draw_part(sheet, (236, 264, 232, 132), cx, cy, false, 255);
            } else if look.hover == Some(id) {
                canvas.draw_part(sheet, (236, 132, 232, 132), cx, cy, false, 255);
            }
        }
        canvas.draw_part(
            sheet,
            (544, self.state(look, PREV) * 68, 88, 68),
            self.book.cg_buttons[0],
            600,
            false,
            255,
        );
        canvas.draw_part(
            sheet,
            (632, self.state(look, NEXT) * 68, 88, 68),
            self.book.cg_buttons[1],
            600,
            false,
            255,
        );
        self.page_buttons(
            canvas,
            sheet,
            look,
            self.page,
            self.book.cg_pages,
            self.book.cg_buttons[2],
        );
        Ok(())
    }

    fn draw_scene(
        &self,
        canvas: &mut Canvas,
        assets: &mut Assets,
        sheet: &Arc<Image>,
        look: &Look,
    ) -> Result<()> {
        let n = self.saved.scenes.iter().filter(|&&b| b != 0).count();
        self.draw_percent(canvas, sheet, percent(n, self.book.scenes));
        let book = self.book;
        let at = &book.scene_look;
        let (w, h) = at.picture;
        let frame = (w + 6, h + 6);
        let thumbs = assets.image("scene_thumb.akb").ok();
        let (was, since) = self.hover_since.get();
        let over = look
            .hover
            .filter(|&h| (0..self.book.scene_look.cells as i32).contains(&h));
        let since = if was != over {
            self.hover_since.set((over, look.ms));
            look.ms
        } else {
            since
        };
        for cell in 0..self.book.scene_look.cells {
            let Some(s) = self.cell_scene(cell as i32) else {
                continue;
            };
            let (cx, cy) = (
                at.origin.0 + at.step.0 * (cell % 2) as i32,
                at.origin.1 + at.step.1 * (cell / 2) as i32,
            );
            let id = cell as i32;
            if self.saved.scenes[s] == 0 {
                canvas.draw_part(
                    sheet,
                    (1138, 3 * frame.1, frame.0, frame.1),
                    cx,
                    cy,
                    false,
                    255,
                );
                continue;
            }
            if let Some(img) = &thumbs {
                canvas.draw_part(
                    img,
                    ((s % 2) as u32 * w, (s / 2) as u32 * h, w, h),
                    cx + 3,
                    cy + 3,
                    false,
                    255,
                );
            }
            // The scene under the pointer plays its own thumbnail: the
            // frames of its strip, one after the other.
            if over == Some(id) {
                if let Ok(moving) = assets.image(&format!("scene_thumb{:02}.akb", s)) {
                    let frames = (moving.width / w).max(1);
                    let dt = look.ms.saturating_sub(since) + 500;
                    let cur = ((dt / 2000) % frames as u64) as u32;
                    let inside = dt % 2000;
                    canvas.draw_part(&moving, (cur * w, 0, w, h), cx + 3, cy + 3, false, 255);
                    if inside >= 1000 {
                        let next = (cur + 1) % frames;
                        let a = ((inside - 1000) * 255 / 1000) as u8;
                        canvas.draw_part(&moving, (next * w, 0, w, h), cx + 3, cy + 3, false, a);
                    }
                }
            }
            let row = if look.pressed == Some(id) {
                2 * frame.1
            } else if over == Some(id) {
                frame.1
            } else {
                0
            };
            canvas.draw_part(sheet, (1138, row, frame.0, frame.1), cx, cy, false, 255);
        }
        if at.pages < 2 {
            return Ok(());
        }
        canvas.draw_part(
            sheet,
            (544, self.state(look, PREV) * 68, 88, 68),
            509,
            600,
            false,
            255,
        );
        canvas.draw_part(
            sheet,
            (632, self.state(look, NEXT) * 68, 88, 68),
            689,
            600,
            false,
            255,
        );
        self.page_buttons(
            canvas,
            sheet,
            look,
            self.scene_page,
            self.book.scene_look.pages,
            609,
        );
        Ok(())
    }

    fn draw_music(
        &self,
        canvas: &mut Canvas,
        assets: &mut Assets,
        sheet: &Arc<Image>,
        look: &Look,
    ) -> Result<()> {
        let list = assets.image("music_list.akb")?;
        for row in 0..MUSIC_ROWS {
            let track = self.scroll + row;
            let title = track + self.book.first_title;
            let state = if self.saved.tracks[track] != 1 {
                3
            } else if self.playing == Some(track) {
                2
            } else if look.hover == Some(row as i32) {
                1
            } else {
                0
            };
            canvas.draw_part(
                &list,
                (
                    (title % 3) as u32 * 580,
                    ((title / 3) as u32 * 4 + state) * 45,
                    580,
                    45,
                ),
                300 - 20 * (row as i32 & 1),
                174 + 50 * row as i32,
                false,
                255,
            );
        }
        canvas.draw_part(
            sheet,
            (256, self.state(look, PREV) * 40, 40, 40),
            975,
            170,
            false,
            255,
        );
        canvas.draw_part(
            sheet,
            (296, self.state(look, NEXT) * 40, 40, 40),
            975,
            544,
            false,
            255,
        );
        let st = if look.pressed == Some(SCROLLBAR) {
            2
        } else if look.hover == Some(SCROLLBAR) {
            1
        } else {
            0
        };
        canvas.draw_part(
            sheet,
            (236, st * 40, 20, 40),
            985,
            210 + (self.scroll as i32 * 294) / self.scroll_max() as i32,
            false,
            255,
        );
        let filled = (self.volume * VOLUME_SPAN + 0.5).max(0.0) as i32;
        let st = self.state(look, VOLUME).min(2);
        canvas.draw_part(sheet, (384, 0, 344, 27), 632, 629, false, 255);
        canvas.draw_part(sheet, (384, 27, filled as u32, 27), 632, 629, false, 255);
        canvas.draw_part(sheet, (236, st * 40, 20, 40), 623 + filled, 623, false, 255);
        Ok(())
    }

    fn draw_endings(
        &self,
        canvas: &mut Canvas,
        assets: &mut Assets,
        sheet: &Arc<Image>,
        look: &Look,
    ) -> Result<()> {
        let list = assets.image("endlist.akb")?;
        for n in 0..ENDINGS {
            let id = n as i32;
            let state = if self.saved.endings[n] == 0 {
                3
            } else if look.pressed == Some(id) {
                2
            } else if look.hover == Some(id) {
                1
            } else {
                0
            };
            let x = if n % 2 == 0 { 704 } else { 134 };
            let y = 123 + 100 * ((n as i32 + 1) / 2);
            canvas.draw_part(
                &list,
                (
                    (n % 3) as u32 * 506,
                    ((n / 3) as u32 * 4 + state) * 94,
                    506,
                    94,
                ),
                x,
                y,
                false,
                255,
            );
        }
        // "seen/9" at the top right.
        let seen = self.saved.endings.iter().filter(|&&e| e != 0).count() as u32;
        canvas.draw_part(
            sheet,
            (261 + 38 * seen.min(9), 0, 38, 52),
            1079,
            54,
            false,
            255,
        );
        canvas.draw_part(sheet, (236, 0, 25, 52), 1118, 49, false, 255);
        canvas.draw_part(sheet, (261 + 38 * 9, 0, 38, 52), 1144, 54, false, 255);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::butterflyseeker::cgdata::{ENTRIES, PICTURES};

    const BGM: &str = BOOK.bgm;

    #[test]
    fn tables_agree() {
        // Entries cover the pictures once, in order.
        let mut next = 0;
        for (first, count, _) in ENTRIES {
            assert_eq!(first, next);
            next += count;
        }
        assert_eq!(next, PICTURES.len());
        assert!(ENTRIES.len() <= CG_CELLS * BOOK.cg_pages);
        assert!(PICTURES.windows(2).all(|w| w[0].0 < w[1].0));
    }

    #[test]
    fn percent_rounds_like_the_original() {
        assert_eq!(percent(0, 675), 0);
        assert_eq!(percent(1, 675), 1);
        assert_eq!(percent(337, 675), 49);
        assert_eq!(percent(674, 675), 99);
        assert_eq!(percent(675, 675), 100);
    }

    #[test]
    fn registers_a_picture_with_its_layers() {
        let mut bytes = vec![0u8; 4000];
        // Picture 1: a background alone; picture 5: one layer over one.
        let set = register(&BOOK, &bytes, "EV01_02.AKB", std::iter::empty());
        assert_eq!(set[0], (CG_SEEN, 2));
        for (i, v) in set {
            bytes[i] = v;
        }
        assert_eq!(bytes[CG_ANY], 1);
        assert!(is_seen(&BOOK, &bytes[CG_SEEN..], 1));
        assert!(!is_seen(&BOOK, &bytes[CG_SEEN..], 0));
        let set = register(&BOOK, &bytes, "ev01_03", ["ev01_03_h01.akb"].into_iter());
        assert_eq!(set[0], (CG_SEEN, 2 | 1 << 5));
        // A background the table lacks only opens the tab.
        assert_eq!(
            register(&BOOK, &bytes, "bg01", std::iter::empty()),
            vec![(CG_ANY, 1)]
        );
        assert!(register(&BOOK, &bytes, "", std::iter::empty()).is_empty());
    }

    #[test]
    fn entries_show_their_first_seen_picture() {
        let mut bits = vec![0u8; 90];
        assert_eq!(first_seen(&BOOK, &bits, 0), None);
        bits[0] |= 1 << 4;
        bits[0] |= 1 << 2;
        assert_eq!(first_seen(&BOOK, &bits, 0), Some(2));
        assert_eq!(seen_in(&BOOK, &bits, 0), 2);
    }

    fn screen(mode: usize) -> Omake {
        let mut saved = Saved::default();
        saved.tracks = vec![1; BOOK.tracks.len()];
        saved.scenes = vec![0; BOOK.scenes];
        saved.tabs = [1; MODES];
        saved.scenes[1] = 1;
        saved.scenes[5] = 1;
        saved.endings[2] = 1;
        saved.seen = vec![0b101; 90];
        Omake::open(&BOOK, mode, vec![Vec::new(); MODES], saved)
    }

    #[test]
    fn tabs_switch_the_mode_without_leaving() {
        let mut o = screen(0);
        assert!(matches!(o.click(0xa02), Click::None));
        assert_eq!(o.mode(), 2);
        // The tab of the mode on show does nothing.
        assert!(!o.enabled(0xa02));
        assert!(o.enabled(0xa03));
    }

    #[test]
    fn scene_and_ending_answer_the_pick() {
        let mut o = screen(1);
        assert!(matches!(o.click(0), Click::None));
        assert!(matches!(o.click(1), Click::Result(1)));
        o.click(NEXT);
        // Scene 5 is cell 1 of page 2.
        assert!(matches!(o.click(1), Click::Result(5)));
        let mut o = screen(3);
        assert!(matches!(o.click(1), Click::None));
        assert!(matches!(o.click(2), Click::Result(2)));
    }

    #[test]
    fn an_entry_opens_a_grid_and_a_picture_goes_on_to_the_next_seen_one() {
        let mut o = screen(0);
        // Bits 0, 2, 8 and 10 of the first entry (12 pictures) are seen,
        // and so are the same bits of the entries after it.
        assert!(matches!(o.click(0), Click::None));
        assert_eq!(o.viewer, Some(Viewer::Grid { entry: 0, page: 0 }));
        // Only the pictures seen can be picked.
        assert!(o.enabled(0) && !o.enabled(1) && o.enabled(2));
        o.click(1);
        assert_eq!(o.viewer, Some(Viewer::Grid { entry: 0, page: 0 }));
        o.click(2);
        assert_eq!(o.viewer, Some(Viewer::Full { entry: 0, shown: 2 }));
        o.click(PICTURE);
        assert_eq!(o.viewer, Some(Viewer::Full { entry: 0, shown: 8 }));
        o.click(PICTURE);
        o.click(PICTURE);
        // The next seen picture is in the next entry.
        assert_eq!(
            o.viewer,
            Some(Viewer::Full {
                entry: 1,
                shown: 16
            })
        );
        // Right click does nothing in the views.
        assert!(matches!(o.cancel(), Click::None));
        assert!(matches!(o.viewer, Some(Viewer::Full { .. })));
        // Clicking on to the end brings the grid of the last picture back.
        o.click(CLICK_ON);
        let Some(Viewer::Grid { entry, .. }) = o.viewer else {
            panic!("{:?}", o.viewer);
        };
        assert_eq!(entry, ENTRIES.len() - 1);
        o.click(BACK);
        assert!(o.viewer.is_none());
        assert_eq!(o.page, (ENTRIES.len() - 1) / CG_CELLS);
    }

    #[test]
    fn the_grid_is_centred_and_pages_when_it_has_many_pictures() {
        // Eight pictures in two rows, one picture in the middle.
        assert_eq!(Omake::grid_origin(8), (164, 221));
        assert_eq!(Omake::grid_origin(1), (524, 291));
        let mut o = screen(0);
        // Entry 36 (the first of page 3) has 23 pictures: two pages.
        o.page = 3;
        o.click(0);
        assert_eq!(o.viewer, Some(Viewer::Grid { entry: 36, page: 0 }));
        assert_eq!(o.grid_pages(36), 2);
        assert!(!o.enabled(PREV) && o.enabled(NEXT));
        o.click(NEXT);
        assert_eq!(o.viewer, Some(Viewer::Grid { entry: 36, page: 1 }));
        assert_eq!(o.grid_count(36, 1), 11);
        assert!(o.enabled(PREV) && !o.enabled(NEXT));
        // Hits: a cell and the back button.
        let (x0, y0) = Omake::grid_origin(11);
        assert_eq!(o.hit(x0 + 5, y0 + 5), Some(0));
        assert_eq!(o.hit(1170, 660), Some(BACK));
    }

    #[test]
    fn music_rows_and_scroll() {
        let mut o = screen(2);
        o.click(0);
        assert_eq!(o.take_sound().as_deref(), Some("ses_001.wav"));
        assert!(matches!(o.take_music(), Some(Music::Play(f)) if f == "bata_01.wav"));
        // The bars make no sound.
        o.click(VOLUME);
        o.click(SCROLLBAR);
        assert!(o.take_sound().is_none());
        for _ in 0..30 {
            o.click(NEXT);
        }
        assert_eq!(o.scroll, o.scroll_max());
        assert!(!o.enabled(NEXT));
        o.click(7);
        assert!(matches!(o.take_music(), Some(Music::Play(f)) if f == "ed_short.wav"));
    }

    #[test]
    fn right_click_stops_a_track_before_it_leaves() {
        let mut o = screen(2);
        o.click(0);
        o.take_sound();
        // The host takes the music after each press.
        assert!(matches!(o.take_music(), Some(Music::Play(_))));
        assert!(matches!(o.cancel(), Click::None));
        assert!(matches!(o.take_music(), Some(Music::Stop)));
        assert!(o.take_sound().is_none());
        assert!(matches!(o.cancel(), Click::Result(LEAVE)));
        assert_eq!(o.take_sound().as_deref(), Some("ses_002.wav"));
    }

    #[test]
    fn a_mode_begun_in_silence_starts_the_first_theme() {
        let mut o = screen(2);
        o.click(0);
        o.click(0);
        o.take_music();
        // The track was stopped by pressing it again: the next mode
        // starts bata_01.
        o.click(0xa00);
        assert!(matches!(o.take_music(), Some(Music::Play(f)) if f == BGM));
        // With a track still playing, nothing is started.
        let mut o = screen(2);
        o.click(1);
        o.take_music();
        o.click(0xa00);
        assert!(o.take_music().is_none());
    }

    #[test]
    fn the_headless_tour_visits_every_open_mode() {
        let mut o = screen(0);
        let mut seen = vec![(o.mode(), o.view())];
        while let Some(id) = o.auto_pick().filter(|&id| id != BACK || o.view() != 0) {
            o.click(id);
            seen.push((o.mode(), o.view()));
        }
        // The CG pages, a grid, one picture, the grid again, then the
        // other modes.
        let modes: Vec<_> = seen.iter().map(|s| s.0).collect();
        assert!(modes.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!(modes.last(), Some(&3));
        let views: Vec<_> = seen.iter().map(|s| s.1).collect();
        assert!(views.contains(&1) && views.contains(&2));
        assert_eq!(o.view(), 0);
        assert_eq!(o.auto_pick(), Some(BACK));
    }
}

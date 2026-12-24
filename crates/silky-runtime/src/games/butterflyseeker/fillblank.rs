//! The fill-in-the-blank puzzle of バタフライシーカー (`Game.21`): a
//! sentence with blanks and clouds that hold the keywords. The player
//! drags keywords into the blanks. The answer goes back to the script as 1
//! (right), 0 (wrong) or 2 (skip). The content comes from the game's
//! table, kept in [`super::fillblank_data`]. See
//! `docs/games/butterflyseeker.md`.

use std::sync::Arc;

use silky_format::akb::Image;

use crate::assets::Assets;
use crate::canvas::Canvas;
use crate::text::TextRenderer;

pub use super::fillblank_data::PUZZLES;
use crate::games::chaosnightmare::puzzles::PUZZLES as FAN_PUZZLES;

/// Sheet with the holes, the bar and the buttons.
pub const SHEET: &str = "reasona_p.akb";
/// Sheet with the clouds.
pub const CLOUDS: &str = "cloud_p.akb";
/// Sheet with the six system buttons.
pub const SYSTEM_SHEET: &str = "system_button.akb";
/// Effect channel of the screen's sounds.
pub const SOUND_CHANNEL: i32 = 4;
pub const SOUND_RIGHT: &str = "ses_007.wav";
pub const SOUND_WRONG: &str = "ses_008.wav";

/// Largest blank count the screen holds.
const SLOTS: usize = 6;
/// Byte variables the screen reads and writes.
const PROGRESS: usize = 10;
const KEY_PLACED: usize = 0x28;
const TRIED: usize = 0x1e;
const SOLVED: usize = 0x3c;
const HIDDEN: usize = 0x46;
const HIDDEN_COUNT: usize = 10;

/// Rectangle (x, y, w, h).
pub(super) type Rect = (i32, i32, i32, i32);

pub(super) const OK_RECT: Rect = (1110, 647, 150, 62);
pub(super) const OK_SRC: (u32, u32) = (558, 624);
pub(super) const SOLVE_RECT: Rect = (942, 679, 72, 30);
pub(super) const SOLVE_SRC: (u32, u32) = (708, 624);
pub(super) const SKIP_RECT: Rect = (1026, 679, 72, 30);
pub(super) const SKIP_SRC: (u32, u32) = (780, 624);
pub(super) const SYSTEM_Y: i32 = 661;
pub(super) const SYSTEM_SIZE: (u32, u32) = (55, 48);
pub(super) const SYSTEM_COUNT: usize = 6;
/// The frame round the system buttons: source (in the sheet with the
/// holes) and size, drawn at x 0.
pub(super) const FRAME_SRC: (u32, u32) = (1113, 567);
pub(super) const FRAME_SIZE: (u32, u32) = (400, 48);
/// The "Information" label: source in the system button sheet, size and
/// place.
pub(super) const LABEL_SRC: (u32, u32) = (0, 192);
pub(super) const LABEL_SIZE: (u32, u32) = (512, 24);
pub(super) const LABEL_POS: (i32, i32) = (424, 687);

/// Text box of the sentence.
const TEXT_LEFT: i32 = 300;
const TEXT_RIGHT: i32 = 980;
const TEXT_TOP: i32 = 100;
const TEXT_AREA: i32 = 540;
const HOLE_W: i32 = 102;
const LETTER_W: i32 = 42;
const LETTER_H: i32 = 26;
const LETTER_ADVANCE: i32 = 52;
const CAP_W: i32 = 34;
const CAP_H: i32 = 57;
const HOLE_SRC_Y: u32 = 693;
/// The bar over the screen: caps 71 wide, a column in between, 100 high.
const BAR_H: u32 = 100;
const BAR_CAP: u32 = 71;
const PROMPT_SIZE: f32 = 32.0;
/// How much smaller the glyphs are than the size asked for.
const GLYPH_LESS: f32 = 4.0;
const RED: [u8; 4] = [255, 0, 0, 255];
const YELLOW: [u8; 4] = [255, 255, 0, 255];
/// The small brackets of a phrase that stands in its blank.
const PHRASE_CAP: (i32, i32) = (16, 26);
const PHRASE_SRC: (u32, u32, u32) = (103, 129, 819);
/// The room on both sides of such a phrase.
const PHRASE_MARGIN: i32 = 17;
/// Milliseconds between the two looks of the brackets that blink.
const BLINK_MS: u64 = 400;
const CLOUD_TEXT_SIZE: f32 = 20.0;
/// Sizes of the three cloud classes: (source x, width, height, text top,
/// characters per line, held scale).
const CLASSES: [(u32, i32, i32, i32, usize, f32); 3] = [
    (0, 225, 203, 91, 6, 0.5),
    (225, 366, 268, 114, 12, 0.3),
    (591, 527, 339, 139, 18, 0.2),
];
/// Margin between a cloud and its hit rectangle.
const CLOUD_MARGIN: i32 = 40;
/// The white flash of a right drop: in over 12 frames, out over 24; the
/// finished sentence then stays for 2 s.
const FLASH_IN_MS: u64 = 200;
const FLASH_MS: u64 = 600;
const HOLD_MS: u64 = 2000;
/// Places for the clouds. Each keyword of a blank takes one of the
/// places left, picked at random, and uses it up.
const PLACES: [(i32, i32); 20] = [
    (18, 86),
    (13, 150),
    (9, 339),
    (192, 454),
    (434, 428),
    (729, 401),
    (1040, 428),
    (1057, 530),
    (975, 238),
    (1041, 12),
    (26, 60),
    (600, 72),
    (84, 252),
    (694, 233),
    (0, 431),
    (581, 431),
    (121, 60),
    (707, 112),
    (67, 229),
    (662, 363),
];
pub(super) const TIP_POS: (i32, i32) = (501, 687);
pub(super) const TIP_SIZE: f32 = 16.0;

/// One puzzle of the table.
#[derive(Debug)]
pub struct Puzzle {
    /// The sentence: `*` a blank, a digit or a capital letter that blank
    /// by number, `#text#` a blank that starts out holding the text, `\`
    /// a line break.
    pub template: &'static str,
    /// Glyph size, width of a full-width cell, and line height.
    pub text: (u32, u32, u32),
    /// Blanks the screen walks.
    pub count: usize,
    pub blanks: &'static [Blank],
}

/// What one blank offers: the prompt and the keywords (text, right).
#[derive(Debug)]
pub struct Blank {
    pub prompt: &'static str,
    pub keywords: &'static [(&'static str, bool)],
}

/// How the screen works, by the first argument of `Game.21.0`; the last
/// two are screens of the fan disc, set up by 21.3 and 21.6.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    /// 0 and 3: one blank after the other, each keyword drop is judged at
    /// once.
    #[default]
    Sequential,
    /// 1: all blanks, then 確定 judges them against the key in bytes 0 to 5.
    Confirm,
    /// 2: the conditions sit in the sentence; the one dragged out is
    /// judged against the bytes 10+n.
    Remove,
    /// As [`Mode::Confirm`], with the blanks filled from the start: a
    /// keyword can go onto a filled blank, whose old one goes back to the
    /// clouds, and a wrong answer clears nothing.
    Swap,
    /// The keywords stand in the sentence. A click on one gives the
    /// script its number.
    Find,
}

impl Mode {
    pub fn from_arg(a: i32) -> Self {
        match a {
            1 => Mode::Confirm,
            2 => Mode::Remove,
            _ => Mode::Sequential,
        }
    }

    /// 確定 judges all blanks at once.
    pub fn confirms(self) -> bool {
        matches!(self, Mode::Confirm | Mode::Swap)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoleStyle {
    Star,
    Letter(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Char(char),
    Break,
    Hole {
        blank: usize,
        style: HoleStyle,
        initial: Option<String>,
    },
}

/// Splits a sentence into characters, breaks and blanks.
pub fn parse_template(t: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut stars = 0;
    let mut it = t.chars();
    while let Some(c) = it.next() {
        match c {
            '*' => {
                out.push(Piece::Hole {
                    blank: stars,
                    style: HoleStyle::Star,
                    initial: None,
                });
                stars += 1;
            }
            '#' => {
                let text: String = it.by_ref().take_while(|&c| c != '#').collect();
                out.push(Piece::Hole {
                    blank: stars,
                    style: HoleStyle::Star,
                    initial: Some(text),
                });
                stars += 1;
            }
            '0'..='9' => out.push(Piece::Hole {
                blank: c as usize - '0' as usize,
                style: HoleStyle::Star,
                initial: None,
            }),
            'A'..='F' => out.push(Piece::Hole {
                blank: c as usize - 'A' as usize,
                style: HoleStyle::Letter(c as usize - 'A' as usize),
                initial: None,
            }),
            '\\' => out.push(Piece::Break),
            c => out.push(Piece::Char(c)),
        }
    }
    out
}

/// Advance of a character at `size`: full width, half for ASCII.
fn advance(c: char, size: i32) -> i32 {
    if c.is_ascii() {
        size / 2
    } else {
        size
    }
}

/// Draws text one character per cell of `size`, bold with a black edge as
/// all of the engine's text: the glyphs are four pixels smaller than the
/// size asked for.
pub(super) fn draw_cells(
    canvas: &mut Canvas,
    t: &TextRenderer,
    text: &str,
    x: f32,
    base: f32,
    size: f32,
    color: [u8; 4],
) {
    let glyph = size - GLYPH_LESS;
    draw_cells_spaced(canvas, t, text, x, base, glyph, size, color);
}

/// Like `draw_cells`, with the glyph size itself and a cell width of its
/// own (`cell`; half of it for ASCII). `base` is where glyphs of the full
/// size would stand; the smaller ones stand 3 pixels higher, 1 to the right.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_cells_spaced(
    canvas: &mut Canvas,
    t: &TextRenderer,
    text: &str,
    x: f32,
    base: f32,
    glyph: f32,
    cell: f32,
    color: [u8; 4],
) {
    let edge = [0, 0, 0, color[3]];
    t.with_fixed_cells(cell / glyph, |t| {
        t.draw_bold_edged(canvas, text, x + 1.0, base - 3.0, glyph, color, edge)
    });
}

/// Number of lines the game counts to centre the sentence: a pass over the
/// raw template where every character but the digits 0 to 6 and a, r, d
/// moves on by its cell (half for ASCII), a blank included, and a line
/// breaks at the right edge or at `\`.
fn measured_lines(template: &str, cell: i32, line_h: i32) -> i32 {
    let max = TEXT_RIGHT - TEXT_LEFT;
    let (mut x, mut y) = (0, 0);
    for c in template.chars() {
        if TEXT_AREA < y + line_h {
            break;
        }
        match c {
            '\\' => {
                if x != 0 {
                    x = 0;
                    y += line_h;
                }
            }
            '0'..='6' | 'a' | 'r' | 'd' => {}
            c => x += advance(c, cell),
        }
        if x >= max {
            x = 0;
            y += line_h;
            if y + line_h >= TEXT_AREA {
                break;
            }
        }
    }
    y / line_h + 1
}

/// One thing the sentence is made of, placed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// A run of text: left, baseline, text.
    Text(i32, i32, String),
    Hole(HoleRect),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoleRect {
    pub blank: usize,
    pub style: HoleStyle,
    pub rect: Rect,
    /// Top of the line's glyph cell the blank sits on.
    pub cell_top: i32,
    /// The keyword text in it (or the text it starts out with), if any.
    pub content: Option<String>,
    /// A keyword of the player's is in it.
    pub filled: bool,
}

/// What a click or release did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Byte variables to write: (index, value).
    pub writes: Vec<(usize, u8)>,
    pub sound: Option<&'static str>,
    /// Set when the screen ends: 1 right, 0 wrong, 2 skip.
    pub result: Option<i32>,
    /// A right drop: the screen flashes white.
    pub flash: bool,
}

impl Outcome {
    fn merge(&mut self, other: Outcome) {
        self.writes.extend(other.writes);
        self.sound = other.sound.or(self.sound);
        self.result = other.result;
        self.flash |= other.flash;
    }
}

/// What lies under the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Cloud(usize),
    Hole(usize),
    Placed(usize),
    Ok,
    Solve,
    Skip,
    System(usize),
}

/// A keyword held by the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Drag {
    pub keyword: usize,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct FillBlank {
    pub puzzle: usize,
    /// The puzzle is one of the fan disc's.
    pub fan: bool,
    /// The first argument of `Game.21.0`.
    pub arg: i32,
    pub mode: Mode,
    /// Byte variables as the screen sees them (0 to 0x7f).
    pub bytes: Vec<u8>,
    /// The keyword in each blank.
    pub fills: [Option<usize>; SLOTS],
    /// The blank being filled (and the count of filled blanks in the
    /// other modes).
    pub current: usize,
    /// The puzzle was solved before: the clouds stay away.
    pub solved: bool,
    /// Whether skip works: the script set the skip flag byte (see
    /// [`super::SKIP_FLAG_AT`]) before the screen opened.
    pub skip_enabled: bool,
    pub shown: bool,
    /// Milliseconds since a right drop began its white flash.
    #[serde(skip)]
    pub flash: Option<u64>,
    /// Milliseconds the screen has been up, for the brackets that blink.
    #[serde(skip)]
    pub clock: u64,
    /// The last right drop solved the puzzle: the finished sentence stays
    /// for 2 s after the flash, then this answer goes to the script.
    #[serde(skip)]
    pub ending: Option<i32>,
    #[serde(skip)]
    pub drag: Option<Drag>,
    #[serde(skip)]
    pub hover: Option<Target>,
    /// The keywords the pointer was on, whose brackets are gone.
    #[serde(skip)]
    pub touched: [bool; SLOTS],
}

/// The puzzles of the first game or of the fan disc.
fn table(fan: bool) -> &'static [Puzzle] {
    if fan {
        &FAN_PUZZLES
    } else {
        &PUZZLES
    }
}

impl FillBlank {
    /// Sets the screen up from the call's arguments and the byte
    /// variables. `None` for a puzzle the table does not hold.
    pub fn open(
        puzzle: usize,
        fan: bool,
        mode: Mode,
        arg: i32,
        bytes: impl Fn(usize) -> u8,
    ) -> Option<Self> {
        let data = table(fan).get(puzzle)?;
        let bytes: Vec<u8> = (0..0x80).map(&bytes).collect();
        let count = data.count.min(SLOTS);
        let mut fills = [None; SLOTS];
        for (i, f) in fills.iter_mut().enumerate() {
            let at = if mode == Mode::Remove {
                i
            } else {
                PROGRESS + i
            };
            *f = (bytes[at] as usize).checked_sub(1);
        }
        let list = |blank: usize| {
            let b = if mode == Mode::Sequential { blank } else { 0 };
            data.blanks.get(b).map_or(0, |b| b.keywords.len())
        };
        for (i, f) in fills.iter_mut().enumerate() {
            if f.is_some_and(|k| k >= list(i)) {
                *f = None;
            }
        }
        let filled = fills[..count].iter().filter(|f| f.is_some()).count();
        let current = match mode {
            Mode::Remove => 0,
            Mode::Confirm | Mode::Swap => filled,
            Mode::Find => 0,
            Mode::Sequential if filled == count => filled.saturating_sub(1),
            Mode::Sequential => filled,
        };
        Some(Self {
            puzzle,
            fan,
            arg,
            mode,
            solved: bytes[SOLVED] == 1,
            bytes,
            fills,
            current,
            skip_enabled: false,
            shown: false,
            flash: None,
            clock: 0,
            ending: None,
            drag: None,
            hover: None,
            touched: [false; SLOTS],
        })
    }

    pub fn data(&self) -> &'static Puzzle {
        let table = table(self.fan);
        &table[self.puzzle.min(table.len() - 1)]
    }

    pub fn count(&self) -> usize {
        self.data().count.min(SLOTS)
    }

    fn byte(&self, i: usize) -> u8 {
        self.bytes.get(i).copied().unwrap_or(0)
    }

    fn write(&mut self, out: &mut Outcome, i: usize, v: u8) {
        if i >= self.bytes.len() {
            self.bytes.resize(i + 1, 0);
        }
        self.bytes[i] = v;
        out.writes.push((i, v));
    }

    /// The table block the screen shows: the current blank's, or the
    /// first.
    fn block(&self, blank: usize) -> Option<&'static Blank> {
        let b = if self.mode == Mode::Sequential {
            blank
        } else {
            0
        };
        let blanks = self.data().blanks;
        blanks.get(b).or(blanks.last())
    }

    pub fn prompt(&self) -> &'static str {
        self.block(self.current).map_or("", |b| b.prompt)
    }

    pub fn keywords(&self) -> &'static [(&'static str, bool)] {
        self.block(self.current).map_or(&[], |b| b.keywords)
    }

    fn keyword_text(&self, blank: usize, kw: usize) -> &'static str {
        self.block(blank)
            .and_then(|b| b.keywords.get(kw))
            .map_or("", |k| k.0)
    }

    pub fn all_filled(&self) -> bool {
        self.fills[..self.count()].iter().all(|f| f.is_some())
    }

    /// 確定 works with every blank filled.
    pub fn ok_enabled(&self) -> bool {
        self.mode.confirms() && self.all_filled()
    }

    fn is_placed(&self, kw: usize) -> bool {
        self.mode != Mode::Sequential && self.fills[..self.count()].contains(&Some(kw))
    }

    /// The keywords whose clouds are up, in order.
    pub fn clouds(&self) -> Vec<usize> {
        if self.solved || self.mode == Mode::Find {
            return Vec::new();
        }
        (0..self.keywords().len())
            .filter(|&k| {
                self.drag.is_none_or(|d| d.keyword != k)
                    && !self.is_placed(k)
                    && !(self.mode == Mode::Sequential && self.fills[self.current] == Some(k))
                    && match self.mode {
                        Mode::Sequential => self.byte(HIDDEN + k) != 0 || k >= HIDDEN_COUNT,
                        Mode::Confirm | Mode::Swap => self.byte(TRIED + k) != 1,
                        Mode::Remove | Mode::Find => true,
                    }
            })
            .collect()
    }

    /// Size class of a keyword's cloud by its length.
    fn class_of(&self, kw: usize) -> usize {
        match self.keywords()[kw].0.chars().count() {
            0..=6 => 0,
            7..=23 => 1,
            _ => 2,
        }
    }

    /// Where a cloud sits: (x, y, class).
    fn cloud_place(&self, kw: usize) -> (i32, i32, usize) {
        let class = self.class_of(kw);
        let (x, y) = PLACES[self.place_slot(kw)];
        let (dx, dy) = [(0, 0), (70, 32), (151, 68)][class];
        (x - dx, y - dy, class)
    }

    /// The place of `kw` in [`PLACES`]: the keywords take their places
    /// in turn, each a random one of those left. The executable draws
    /// from a generator seeded by the clock; here the seed is the puzzle
    /// and the blank, so that a screen looks the same each time it is
    /// drawn.
    fn place_slot(&self, kw: usize) -> usize {
        let mut seed = (self.puzzle as u32 + 1).wrapping_mul(0x9e37_79b9)
            ^ (if self.mode == Mode::Sequential {
                self.current as u32
            } else {
                0
            } + 1)
                .wrapping_mul(0x85eb_ca6b);
        let mut left: Vec<usize> = (0..PLACES.len()).collect();
        let mut slot = 0;
        for _ in 0..=kw.min(PLACES.len() - 1) {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            slot = left.remove(seed as usize % left.len());
        }
        slot
    }

    fn cloud_hit_rect(&self, kw: usize) -> Rect {
        let (x, y, class) = self.cloud_place(kw);
        let (_, w, h, ..) = CLASSES[class];
        (
            x + CLOUD_MARGIN,
            y + CLOUD_MARGIN,
            w - 2 * CLOUD_MARGIN,
            h - 2 * CLOUD_MARGIN,
        )
    }

    /// The sentence laid out: text runs and blanks.
    ///
    /// The text table gives the glyph size, the width of a full-width cell
    /// and the line height. Characters are placed left to right and the
    /// line breaks as soon as it has reached the right edge (so a blank may
    /// stick out past it); the block is centred by a line count taken from
    /// a plainer pass over the raw template.
    pub fn layout(&self) -> Vec<Item> {
        let (size, cell, line_h) = {
            let t = self.data().text;
            (t.0 as i32, t.1 as i32, t.2 as i32)
        };
        struct Line {
            parts: Vec<(i32, Piece)>,
        }
        let mut lines = vec![Line { parts: Vec::new() }];
        let max = TEXT_RIGHT - TEXT_LEFT;
        let mut x = 0;
        for piece in parse_template(self.data().template) {
            if piece == Piece::Break {
                if x != 0 {
                    lines.push(Line { parts: Vec::new() });
                    x = 0;
                }
                continue;
            }
            let w = match &piece {
                Piece::Char(c) => advance(*c, cell),
                Piece::Hole {
                    blank,
                    style,
                    initial,
                } => self.hole_advance(*blank, *style, initial.as_deref(), cell),
                Piece::Break => unreachable!(),
            };
            lines.last_mut().expect("a line").parts.push((x, piece));
            x += w;
            if x >= max {
                lines.push(Line { parts: Vec::new() });
                x = 0;
            }
        }
        let count = measured_lines(&self.written(), cell, line_h);
        let mut y = (TEXT_AREA - line_h * count) / 2 + TEXT_TOP;
        let mut items = Vec::new();
        for line in &lines {
            let base = y + size - size / 8;
            let mut run: Option<(i32, String)> = None;
            let flush = |run: &mut Option<(i32, String)>, items: &mut Vec<Item>| {
                if let Some((x, s)) = run.take() {
                    items.push(Item::Text(x, base, s));
                }
            };
            for (dx, piece) in &line.parts {
                let x = TEXT_LEFT + dx;
                match piece {
                    Piece::Char(c) => match &mut run {
                        Some((_, s)) => s.push(*c),
                        None => run = Some((x, c.to_string())),
                    },
                    Piece::Hole {
                        blank,
                        style,
                        initial,
                    } => {
                        flush(&mut run, &mut items);
                        let w = self.hole_width(*blank, *style, initial.as_deref(), cell);
                        let (content, filled) = self.hole_state(*blank, initial.as_deref());
                        // The blank's picture is centred on the glyph cell.
                        let high = match (&content, style) {
                            (None, HoleStyle::Letter(_)) => LETTER_H,
                            (Some(_), _) if !filled && self.mode != Mode::Find => PHRASE_CAP.1,
                            _ => CAP_H,
                        };
                        items.push(Item::Hole(HoleRect {
                            blank: *blank,
                            style: *style,
                            rect: (x, y - (high - size) / 2, w, high),
                            cell_top: y,
                            content,
                            filled,
                        }));
                    }
                    Piece::Break => {}
                }
            }
            flush(&mut run, &mut items);
            y += line_h;
        }
        items
    }

    /// The template with the keywords in their blanks, as the lines are
    /// counted.
    fn written(&self) -> String {
        let mut out = String::new();
        for piece in parse_template(self.data().template) {
            match piece {
                Piece::Char(c) => out.push(c),
                Piece::Break => out.push('\\'),
                Piece::Hole {
                    blank,
                    style,
                    initial,
                } => match (self.hole_state(blank, initial.as_deref()), style) {
                    ((Some(text), true), _) if self.plain() => out.push_str(&text),
                    ((Some(text), true), _) => {
                        if self.mode != Mode::Find || self.found(blank) {
                            out.push_str(&format!(" {text} "));
                        } else {
                            out.push_str(&text);
                        }
                    }
                    ((Some(text), false), _) => out.push_str(&format!("#{text}#")),
                    ((None, _), HoleStyle::Star) => out.push('*'),
                    ((None, _), HoleStyle::Letter(i)) => out.push((b'A' + i as u8) as char),
                },
            }
        }
        out
    }

    /// (text shown, filled by the player) of a blank.
    fn hole_state(&self, blank: usize, initial: Option<&str>) -> (Option<String>, bool) {
        match self.fills.get(blank).copied().flatten() {
            Some(kw) if blank < self.count() => {
                (Some(self.keyword_text(blank, kw).to_string()), true)
            }
            _ => (initial.map(str::to_string), false),
        }
    }

    /// A placed keyword that reads as part of the sentence: any in a
    /// puzzle that judges each drop, and all in a finished sentence.
    fn plain(&self) -> bool {
        self.mode == Mode::Sequential || (self.ending.is_some() && self.mode != Mode::Swap)
    }

    /// 確定 found the keyword in the blank right: it has no brackets.
    fn settled(&self, blank: usize) -> bool {
        self.mode.confirms() && self.byte(KEY_PLACED + blank) == self.byte(blank)
    }

    /// Width of a blank's picture.
    fn hole_width(&self, blank: usize, style: HoleStyle, initial: Option<&str>, cell: i32) -> i32 {
        match self.hole_state(blank, initial).0 {
            // Plain text; a found one has a space on both sides.
            Some(text) if self.mode == Mode::Find => {
                let spaces = if self.found(blank) { cell } else { 0 };
                spaces + text.chars().map(|c| advance(c, cell)).sum::<i32>()
            }
            Some(text) => {
                let spaces = match self.hole_state(blank, initial).1 {
                    false => 2 * PHRASE_MARGIN,
                    true if self.plain() => 0,
                    true => cell,
                };
                spaces + text.chars().map(|c| advance(c, cell)).sum::<i32>()
            }
            None => match style {
                HoleStyle::Star => HOLE_W,
                HoleStyle::Letter(_) => LETTER_W,
            },
        }
    }

    /// How far a blank moves the text on: a letter blank is a little
    /// wider than its picture.
    fn hole_advance(
        &self,
        blank: usize,
        style: HoleStyle,
        initial: Option<&str>,
        cell: i32,
    ) -> i32 {
        match (self.hole_state(blank, initial).0, style) {
            (None, HoleStyle::Letter(_)) => LETTER_ADVANCE,
            _ => self.hole_width(blank, style, initial, cell),
        }
    }

    fn holes(&self) -> Vec<HoleRect> {
        self.layout()
            .into_iter()
            .filter_map(|i| match i {
                Item::Hole(h) => Some(h),
                Item::Text(..) => None,
            })
            .collect()
    }

    /// Hit areas by what lies on top: buttons, clouds, then the sentence.
    pub fn target_at(&self, x: i32, y: i32) -> Option<Target> {
        let inside = |r: Rect| x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3;
        for (t, r) in [
            (Target::Ok, OK_RECT),
            (Target::Solve, SOLVE_RECT),
            (Target::Skip, SKIP_RECT),
        ] {
            if inside(r) {
                return Some(t);
            }
        }
        for i in 0..SYSTEM_COUNT {
            if inside(system_rect(i)) {
                return Some(Target::System(i));
            }
        }
        if self.drag.is_none() {
            if let Some(&k) = self
                .clouds()
                .iter()
                .rev()
                .find(|&&k| inside(self.cloud_hit_rect(k)))
            {
                return Some(Target::Cloud(k));
            }
        }
        for h in self.holes() {
            if inside(h.rect) {
                return Some(if h.filled {
                    Target::Placed(h.blank)
                } else {
                    Target::Hole(h.blank)
                });
            }
        }
        None
    }

    /// Rectangle of the held cloud, centred on the pointer.
    fn drag_rect(&self, d: &Drag) -> Rect {
        let (_, w, h, _, _, scale) = CLASSES[self.class_of(d.keyword)];
        let (w, h) = ((w as f32 * scale) as i32, (h as f32 * scale) as i32);
        (d.x - w / 2, d.y - h / 2, w, h)
    }

    /// The free blank under the held cloud.
    fn hole_under(&self, d: &Drag) -> Option<usize> {
        let a = self.drag_rect(d);
        self.holes().iter().find_map(|h| {
            let b = h.rect;
            let hit = a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3;
            (hit && (!h.filled || self.mode == Mode::Swap)).then_some(h.blank)
        })
    }

    /// Whether the picture changes by itself: brackets that blink.
    pub fn blinks(&self) -> bool {
        self.mode == Mode::Swap
    }

    /// A flash or the held finish takes no input.
    pub fn busy(&self) -> bool {
        self.flash.is_some() || self.ending.is_some()
    }

    /// Steps the flash: white in over 12 frames, out over 24 (the screen
    /// is changed under it), then, when the puzzle is solved, 2 s of the
    /// finished sentence. The answer when that is over.
    pub fn advance(&mut self, ms: u64) -> Option<i32> {
        self.clock += ms;
        let t = self.flash.as_mut()?;
        *t += ms;
        if *t >= FLASH_MS {
            if let Some(result) = self.ending {
                if *t >= FLASH_MS + HOLD_MS {
                    self.flash = None;
                    return self.ending.take().or(Some(result));
                }
            } else {
                self.flash = None;
            }
        }
        None
    }

    /// Opacity (0..=255) of the white flash now.
    pub fn flash_alpha(&self) -> u8 {
        match self.flash {
            Some(t) if t < FLASH_IN_MS => (t * 255 / FLASH_IN_MS) as u8,
            Some(t) if t < FLASH_MS => {
                (255 - (t - FLASH_IN_MS) * 255 / (FLASH_MS - FLASH_IN_MS)) as u8
            }
            _ => 0,
        }
    }

    /// Moves the pointer: whether the look changed.
    pub fn hover_at(&mut self, x: i32, y: i32) -> bool {
        if self.busy() {
            return false;
        }
        if let Some(d) = &mut self.drag {
            (d.x, d.y) = (x, y);
            return true;
        }
        let t = self.target_at(x, y);
        let old = std::mem::replace(&mut self.hover, t);
        if let (true, Some(Target::Placed(b))) = (old != t, old) {
            self.touched[b.min(SLOTS - 1)] = true;
        }
        old != t
    }

    /// Left button down at (`x`, `y`): picks a keyword up or presses a
    /// button.
    pub fn press_at(&mut self, x: i32, y: i32) -> Option<Outcome> {
        if self.drag.is_some() || self.busy() {
            return None;
        }
        match self.target_at(x, y)? {
            Target::Cloud(k) => {
                self.drag = Some(Drag { keyword: k, x, y });
                None
            }
            Target::Placed(blank) if self.mode != Mode::Find && self.arg != 0 => {
                let kw = self.fills[blank].take()?;
                self.current = self.current.saturating_sub(1);
                self.drag = Some(Drag { keyword: kw, x, y });
                None
            }
            t => self.click(t),
        }
    }

    /// Left button up: drops the held keyword.
    pub fn release_at(&mut self, x: i32, y: i32) -> Option<Outcome> {
        if self.busy() {
            self.drag = None;
            return None;
        }
        let mut d = self.drag.take()?;
        (d.x, d.y) = (x, y);
        let hole = self.hole_under(&d);
        self.drop_keyword(d.keyword, hole)
    }

    /// Enter: clicks the area under the pointer.
    pub fn click_hover(&mut self) -> Option<Outcome> {
        if self.busy() {
            return None;
        }
        let t = self.hover?;
        self.click(t)
    }

    /// Clicks a button.
    pub fn click(&mut self, t: Target) -> Option<Outcome> {
        match t {
            Target::Placed(kw) if self.mode == Mode::Find && !self.found(kw) => {
                let mut out = Outcome {
                    sound: Some(SOUND_RIGHT),
                    result: Some(kw as i32),
                    ..Outcome::default()
                };
                self.write(&mut out, KEY_PLACED + kw, kw as u8);
                Some(out)
            }
            // The fan disc's screen answers with the numbers after its
            // four keywords.
            Target::Solve if self.mode == Mode::Find => {
                let mut out = Outcome {
                    sound: Some(SOUND_RIGHT),
                    result: Some(4),
                    ..Outcome::default()
                };
                for i in 0..4 {
                    self.write(&mut out, KEY_PLACED + i, i as u8);
                }
                Some(out)
            }
            Target::Skip if self.skip_enabled && self.mode == Mode::Find => Some(Outcome {
                sound: Some(SOUND_RIGHT),
                result: Some(5),
                ..Outcome::default()
            }),
            Target::Ok if self.ok_enabled() => Some(self.confirm()),
            Target::Solve => Some(Outcome {
                sound: Some(SOUND_RIGHT),
                result: Some(1),
                ..Outcome::default()
            }),
            Target::Skip if self.skip_enabled => Some(Outcome {
                sound: Some(SOUND_RIGHT),
                result: Some(2),
                ..Outcome::default()
            }),
            _ => None,
        }
    }

    /// A keyword let go over a free blank (or over none).
    pub fn drop_keyword(&mut self, kw: usize, hole: Option<usize>) -> Option<Outcome> {
        match (self.mode, hole) {
            (Mode::Sequential, Some(_)) => Some(self.judge_next(kw)),
            (Mode::Confirm | Mode::Swap | Mode::Remove, Some(blank)) if blank < self.count() => {
                let mut out = Outcome::default();
                self.place(blank, kw);
                if self.mode.confirms() {
                    self.write(&mut out, PROGRESS + blank, kw as u8 + 1);
                }
                Some(out)
            }
            (Mode::Remove, None) => Some(self.judge_removed(kw)),
            _ => None,
        }
    }

    fn place(&mut self, blank: usize, kw: usize) {
        if self.fills[blank].replace(kw).is_none() {
            self.current += 1;
        }
    }

    /// [`Mode::Find`]: the keyword was clicked before.
    fn found(&self, kw: usize) -> bool {
        self.byte(KEY_PLACED + kw) as usize == kw
    }

    /// Sequential: the keyword for the current blank.
    fn judge_next(&mut self, kw: usize) -> Outcome {
        let mut out = Outcome::default();
        let right = self.keywords().get(kw).is_some_and(|k| k.1);
        if right {
            let blank = self.current;
            self.write(&mut out, PROGRESS + blank, kw as u8 + 1);
            for i in 0..HIDDEN_COUNT {
                self.write(&mut out, HIDDEN + i, 1);
            }
            self.fills[blank] = Some(kw);
            self.current += 1;
            out.sound = Some(SOUND_RIGHT);
            out.flash = true;
            if self.current == self.count() {
                self.write(&mut out, SOLVED, 1);
                out.result = Some(1);
            }
        } else {
            self.write(&mut out, HIDDEN + kw, 0);
            out.sound = Some(SOUND_WRONG);
            out.result = Some(0);
        }
        out
    }

    /// Confirm: each blank against the key in bytes 0 to 5.
    fn confirm(&mut self) -> Outcome {
        let mut out = Outcome::default();
        let mut all = true;
        for i in 0..self.count() {
            let Some(kw) = self.fills[i] else { continue };
            if kw == self.byte(i) as usize {
                let key = self.byte(i);
                self.write(&mut out, KEY_PLACED + i, key);
            } else {
                all = false;
                if self.mode == Mode::Swap {
                    continue;
                }
                self.fills[i] = None;
                self.write(&mut out, PROGRESS + i, 0);
                let flagged = self.keywords().get(kw).is_some_and(|k| k.1);
                if !flagged {
                    self.write(&mut out, TRIED + kw, 1);
                }
            }
        }
        if all {
            self.write(&mut out, SOLVED, 1);
            out.sound = Some(SOUND_RIGHT);
            out.result = Some(1);
        } else {
            out.sound = Some(SOUND_WRONG);
            out.result = Some(0);
            self.current = 0;
        }
        out
    }

    /// Remove: the condition dragged out of the sentence.
    fn judge_removed(&mut self, kw: usize) -> Outcome {
        let mut out = Outcome::default();
        if self.byte(PROGRESS + kw) == 1 {
            self.write(&mut out, kw, 0);
            self.write(&mut out, SOLVED, 1);
            out.sound = Some(SOUND_RIGHT);
            out.result = Some(1);
        } else {
            out.sound = Some(SOUND_WRONG);
            out.result = Some(0);
        }
        out
    }

    /// A player who knows the answer: drops the right keywords and
    /// presses 確定. A puzzle the keywords cannot answer ends with 解決,
    /// which returns 1 too.
    pub fn answer_known(&mut self) -> Outcome {
        let solve = |s: &mut Self| s.click(Target::Solve).expect("solve always finishes");
        let mut total = Outcome::default();
        match self.mode {
            Mode::Sequential => {
                while total.result.is_none() {
                    let Some(kw) = self.keywords().iter().position(|k| k.1) else {
                        total.merge(solve(self));
                        break;
                    };
                    total.merge(self.judge_next(kw));
                }
            }
            Mode::Swap => {
                for i in 0..self.count() {
                    let key = self.byte(i) as usize;
                    if key < self.keywords().len() {
                        self.fills[i] = Some(key);
                    }
                }
                match self.click(Target::Ok) {
                    Some(o) if o.result == Some(1) => total.merge(o),
                    _ => total.merge(solve(self)),
                }
            }
            Mode::Find => {
                let next = (0..self.count()).find(|&k| !self.found(k));
                match next.and_then(|k| self.click(Target::Placed(k))) {
                    Some(o) => total.merge(o),
                    None => total.merge(solve(self)),
                }
            }
            Mode::Confirm => {
                for i in 0..self.count() {
                    let key = self.byte(i) as usize;
                    if self.fills[i].is_none() && key < self.keywords().len() {
                        self.place(i, key);
                    }
                }
                match self.click(Target::Ok) {
                    Some(o) if o.result == Some(1) => total.merge(o),
                    _ => total.merge(solve(self)),
                }
            }
            Mode::Remove => {
                match (0..self.keywords().len()).find(|&k| self.byte(PROGRESS + k) == 1) {
                    Some(kw) => total.merge(self.judge_removed(kw)),
                    None => total.merge(solve(self)),
                }
            }
        }
        total
    }

    /// Fills the blanks with the answer without judging it, for a picture
    /// of the screen as the player leaves it.
    pub fn show_answer(&mut self) {
        match self.mode {
            Mode::Sequential => {
                for blank in 0..self.count() {
                    let block = self.block(blank);
                    self.fills[blank] = block.and_then(|b| b.keywords.iter().position(|k| k.1));
                }
                self.current = self.count().saturating_sub(1);
            }
            Mode::Find => {}
            Mode::Confirm | Mode::Swap => {
                for i in 0..self.count() {
                    let key = self.byte(i) as usize;
                    self.fills[i] = (key < self.keywords().len()).then_some(key);
                }
                self.current = self.fills.iter().filter(|f| f.is_some()).count();
            }
            Mode::Remove => {
                let out = (0..self.keywords().len()).find(|&k| self.byte(PROGRESS + k) == 1);
                if let Some(at) = self.fills.iter().position(|f| *f == out && out.is_some()) {
                    self.fills[at] = None;
                }
            }
        }
    }

    /// Text for the line at the bottom under the pointer.
    fn tip(&self) -> Option<&'static str> {
        Some(match self.hover? {
            Target::Hole(_) => "ムシクイ箇所までドラッグしてください",
            Target::Placed(_) if self.mode == Mode::Find => "キーワードを選択してください",
            Target::Placed(_) => "キーワードをドラッグすると文章から外す事が出来ます",
            Target::Ok => "解答を確定し、正否を判定します",
            Target::Solve => "この推理を解決します",
            Target::Skip => "今回の推理パートをクリア済みの場合スキップします",
            Target::System(i) => [
                "環境設定を開きます",
                "サウンド設定を開きます",
                "履歴画面を開きます",
                "セーブ画面を開きます",
                "ロード画面を開きます",
                "捜査手帳を開きます",
            ][i],
            Target::Cloud(_) => return None,
        })
    }

    pub fn draw(
        &self,
        canvas: &mut Canvas,
        assets: &mut Assets,
        text: Option<&TextRenderer>,
    ) -> crate::Result<()> {
        if !self.shown {
            return Ok(());
        }
        let sheet = assets.image(SHEET)?;
        canvas.fill(0, 0, 1280, 720, [0, 0, 0, 127]);
        canvas.fill(0, 0, 1280, BAR_H, [0, 0, 0, 127]);
        draw_panel(canvas, assets, &sheet, 255)?;
        // The prompt in its bar.
        let prompt = self.prompt();
        let n = prompt.chars().count() as i32;
        let left = (1138 - n * 32) / 2;
        let cap = BAR_CAP as i32;
        canvas.draw_part(
            &sheet,
            (103, HOLE_SRC_Y, BAR_CAP, BAR_H),
            left,
            0,
            false,
            255,
        );
        for dx in 0..n * 32 {
            canvas.draw_part(
                &sheet,
                (174, HOLE_SRC_Y, 1, BAR_H),
                left + cap + dx,
                0,
                false,
                255,
            );
        }
        canvas.draw_part(
            &sheet,
            (195, HOLE_SRC_Y, BAR_CAP, BAR_H),
            left + cap + n * 32,
            0,
            false,
            255,
        );
        let white = [255, 255, 255, 255];
        if let Some(t) = text {
            draw_cells(
                canvas,
                t,
                prompt,
                (left + cap) as f32,
                62.0,
                PROMPT_SIZE,
                white,
            );
        }
        // The sentence.
        let (size, cell) = (self.data().text.0 as i32, self.data().text.1 as f32);
        let (glyph, ascent) = (size as f32 - GLYPH_LESS, size - size / 8);
        let hover_hole = match (self.hover, self.drag) {
            (_, Some(d)) => self.hole_under(&d),
            (Some(Target::Hole(b)), _) | (Some(Target::Placed(b)), _) => Some(b),
            _ => None,
        };
        for item in self.layout() {
            match item {
                Item::Text(x, y, s) => {
                    if let Some(t) = text {
                        draw_cells_spaced(canvas, t, &s, x as f32, y as f32, glyph, cell, white);
                    }
                }
                Item::Hole(h) => {
                    let look = u32::from(hover_hole == Some(h.blank));
                    // The blanks after the one being asked for are greyed.
                    let waiting = self.mode == Mode::Sequential
                        && h.blank != self.current
                        && look == 0
                        && !h.filled;
                    let (x, y, w, _) = h.rect;
                    match (&h.content, h.style) {
                        (Some(s), _) if self.mode == Mode::Find => {
                            let found = self.found(h.blank);
                            if !found {
                                // Brackets about the keyword: white, red
                                // under the pointer, gone after it.
                                let row = match (look, self.touched[h.blank.min(SLOTS - 1)]) {
                                    (1, _) => Some(1),
                                    (_, false) => Some(0),
                                    _ => None,
                                };
                                if let Some(row) = row {
                                    let sy = HOLE_SRC_Y + CAP_H as u32 * row;
                                    let size = (CAP_W as u32, CAP_H as u32);
                                    let left = (266, sy, size.0, size.1);
                                    canvas.draw_part(&sheet, left, x - 8, y, false, 255);
                                    let right = (334, sy, size.0, size.1);
                                    canvas.draw_part(&sheet, right, x + w - 30, y, false, 255);
                                }
                            }
                            if let Some(t) = text {
                                let (dx, color) = if found {
                                    (cell as i32 / 2, RED)
                                } else {
                                    (0, white)
                                };
                                let base = h.cell_top + ascent;
                                let (x, y) = ((x + dx) as f32, base as f32);
                                draw_cells_spaced(canvas, t, s, x, y, glyph, cell, color);
                            }
                        }
                        (Some(s), _) if !h.filled => {
                            // A phrase to replace, yellow; a keyword held
                            // over it brings small brackets.
                            if look == 1 {
                                let (cw, ch) = PHRASE_CAP;
                                let sy = PHRASE_SRC.2 + ch as u32;
                                for (sx, x) in [(PHRASE_SRC.0, x), (PHRASE_SRC.1, x + w - cw)] {
                                    let src = (sx, sy, cw as u32, ch as u32);
                                    canvas.draw_part(&sheet, src, x, y, false, 255);
                                }
                            }
                            if let Some(t) = text {
                                let x = (x + PHRASE_MARGIN) as f32;
                                let base = (h.cell_top + ascent) as f32;
                                draw_cells_spaced(canvas, t, s, x, base, glyph, cell, YELLOW);
                            }
                        }
                        (Some(s), _) => {
                            let plain = self.plain();
                            if let Some(t) = text {
                                let x = if plain { x } else { x + cell as i32 / 2 };
                                let base = (h.cell_top + ascent) as f32;
                                draw_cells_spaced(canvas, t, s, x as f32, base, glyph, cell, RED);
                            }
                            // Brackets over it until it is known to be
                            // right; the fan disc's blink white and red.
                            if !plain && !self.settled(h.blank) {
                                let row = match self.mode {
                                    Mode::Swap if look == 0 => {
                                        1 + (self.clock / BLINK_MS % 2) as u32
                                    }
                                    Mode::Swap => 2,
                                    _ => look,
                                };
                                let sy = HOLE_SRC_Y + CAP_H as u32 * row;
                                let size = (CAP_W as u32, CAP_H as u32);
                                for (sx, x) in [(266, x), (334, x + w - 36)] {
                                    let src = (sx, sy, size.0, size.1);
                                    canvas.draw_part(&sheet, src, x, y, false, 255);
                                }
                            }
                        }
                        (None, HoleStyle::Star) => {
                            let row = if waiting { 0 } else { look + 1 };
                            let src = (0, HOLE_SRC_Y + CAP_H as u32 * row, 103, CAP_H as u32);
                            canvas.draw_part(&sheet, src, x, y, false, 255);
                        }
                        (None, HoleStyle::Letter(i)) => {
                            let row = if waiting { 0 } else { look + 1 };
                            let src = (368 + 42 * i as u32, HOLE_SRC_Y + 26 * row, 42, 26);
                            canvas.draw_part(&sheet, src, x, y, false, 255);
                        }
                    }
                }
            }
        }
        // The clouds, the held one last.
        let clouds = assets.image(CLOUDS)?;
        for k in self.clouds() {
            let (x, y, class) = self.cloud_place(k);
            let look = u32::from(self.hover == Some(Target::Cloud(k)));
            self.draw_cloud(canvas, &clouds, text, k, (x, y), class, look);
        }
        if let Some(d) = self.drag {
            // The held cloud is the one that was under the pointer (its
            // hover look) at half opacity, drawn small about the pointer,
            // its text scaled with it.
            let class = self.class_of(d.keyword);
            let (sx, w, h, _, _, scale) = CLASSES[class];
            let part = crop_faded(&clouds, (sx, h as u32, w as u32, h as u32), 128);
            let (dw, dh) = (w as f32 * scale, h as f32 * scale);
            canvas.draw_scaled(&part, d.x as f32 - dw / 2.0, d.y as f32 - dh / 2.0, scale);
            if let Some(t) = text {
                let s = self.keywords()[d.keyword].0;
                let size = CLOUD_TEXT_SIZE * scale;
                let per_line = CLASSES[class].4;
                let top = CLASSES[class].3 as f32 * scale;
                let chars: Vec<char> = s.chars().collect();
                for (row, line) in chars.chunks(per_line).enumerate() {
                    let line: String = line.iter().collect();
                    let lw = line
                        .chars()
                        .map(|c| advance(c, CLOUD_TEXT_SIZE as i32))
                        .sum::<i32>() as f32
                        * scale;
                    draw_cells_spaced(
                        canvas,
                        t,
                        &line,
                        d.x as f32 - lw / 2.0,
                        d.y as f32 - dh / 2.0 + top + (row as f32 + 1.0) * size - 1.0,
                        (CLOUD_TEXT_SIZE - GLYPH_LESS) * scale,
                        size,
                        [255, 255, 255, 128],
                    );
                }
            }
        }
        // Buttons: looks 0 normal, 1 hover, 3 disabled (2, pressed, is not
        // kept).
        let look = |t: Target, on: bool| match (on, self.hover == Some(t)) {
            (false, _) => 3,
            (true, true) => 1,
            _ => 0,
        };
        let mut buttons = vec![
            (Target::Solve, SOLVE_RECT, SOLVE_SRC, true),
            (Target::Skip, SKIP_RECT, SKIP_SRC, self.skip_enabled),
        ];
        if self.mode.confirms() {
            buttons.push((Target::Ok, OK_RECT, OK_SRC, self.ok_enabled()));
        }
        for (t, rect, src, on) in buttons {
            let src = (
                src.0,
                src.1 + rect.3 as u32 * look(t, on),
                rect.2 as u32,
                rect.3 as u32,
            );
            canvas.draw_part(&sheet, src, rect.0, rect.1, false, 255);
        }
        let system = assets.image(SYSTEM_SHEET)?;
        for i in 0..SYSTEM_COUNT {
            let l = u32::from(self.hover == Some(Target::System(i)));
            let sx = if i == 5 { 440 } else { 55 * i as u32 };
            let src = (sx, SYSTEM_SIZE.1 * l, SYSTEM_SIZE.0, SYSTEM_SIZE.1);
            let r = system_rect(i);
            canvas.draw_part(&system, src, r.0, r.1, false, 255);
        }
        if let (Some(t), Some(tip)) = (text, self.tip()) {
            draw_cells(
                canvas,
                t,
                tip,
                TIP_POS.0 as f32,
                (TIP_POS.1 + 14) as f32,
                TIP_SIZE,
                white,
            );
        }
        let flash = self.flash_alpha();
        if flash > 0 {
            canvas.fill(0, 0, 1280, 720, [255, 255, 255, flash]);
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_cloud(
        &self,
        canvas: &mut Canvas,
        sheet: &Arc<Image>,
        text: Option<&TextRenderer>,
        kw: usize,
        at: (i32, i32),
        class: usize,
        look: u32,
    ) {
        let (sx, w, h, top, per_line, _) = CLASSES[class];
        canvas.draw_part(
            sheet,
            (sx, h as u32 * look, w as u32, h as u32),
            at.0,
            at.1,
            false,
            255,
        );
        let Some(t) = text else { return };
        let s = self.keywords()[kw].0;
        let chars: Vec<char> = s.chars().collect();
        let size = CLOUD_TEXT_SIZE as i32;
        let left = at.0 + (w - chars.len().min(per_line) as i32 * size) / 2;
        for (row, line) in chars.chunks(per_line).enumerate() {
            let line: String = line.iter().collect();
            let y = at.1 + top + row as i32 * size + size - 3;
            draw_cells(
                canvas,
                t,
                &line,
                left as f32,
                y as f32,
                CLOUD_TEXT_SIZE,
                [255, 255, 255, 255],
            );
        }
    }
}

/// The rounded frame under the six system buttons and the "Information"
/// label with its line, which the tip text is written over.
pub(super) fn draw_panel(
    canvas: &mut Canvas,
    assets: &mut Assets,
    sheet: &Arc<Image>,
    alpha: u8,
) -> crate::Result<()> {
    canvas.draw_part(
        sheet,
        (FRAME_SRC.0, FRAME_SRC.1, FRAME_SIZE.0, FRAME_SIZE.1),
        0,
        SYSTEM_Y,
        false,
        alpha,
    );
    let system = assets.image(SYSTEM_SHEET)?;
    canvas.draw_part(
        &system,
        (LABEL_SRC.0, LABEL_SRC.1, LABEL_SIZE.0, LABEL_SIZE.1),
        LABEL_POS.0,
        LABEL_POS.1,
        false,
        alpha,
    );
    Ok(())
}

pub(super) fn system_rect(i: usize) -> Rect {
    (60 * i as i32 + 22, SYSTEM_Y, 55, 48)
}

/// A part of a sheet as an image of its own, its opacity scaled to
/// `alpha` of 255.
fn crop_faded(img: &Image, part: (u32, u32, u32, u32), alpha: u32) -> Arc<Image> {
    let mut out = (*crop(img, part)).clone();
    for px in out.rgba.chunks_exact_mut(4) {
        px[3] = (px[3] as u32 * alpha / 255) as u8;
    }
    Arc::new(out)
}

/// A part of a sheet as an image of its own.
fn crop(img: &Image, (x, y, w, h): (u32, u32, u32, u32)) -> Arc<Image> {
    let w = w.min(img.width.saturating_sub(x));
    let h = h.min(img.height.saturating_sub(y));
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for row in 0..h {
        let i = (((y + row) * img.width + x) * 4) as usize;
        rgba.extend_from_slice(&img.rgba[i..i + (w * 4) as usize]);
    }
    Arc::new(Image {
        width: w,
        height: h,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(set: &[(usize, u8)]) -> impl Fn(usize) -> u8 + '_ {
        move |i| set.iter().find(|s| s.0 == i).map_or(0, |s| s.1)
    }

    fn open(puzzle: usize, arg: i32, set: &[(usize, u8)]) -> FillBlank {
        let mut f = FillBlank::open(puzzle, false, Mode::from_arg(arg), arg, bytes(set)).unwrap();
        f.shown = true;
        f
    }

    #[test]
    fn clouds_take_different_places_of_the_table() {
        let f = open(0, 0, &[]);
        let n = f.keywords().len().min(PLACES.len());
        let slots: Vec<usize> = (0..n).map(|k| f.place_slot(k)).collect();
        let mut sorted = slots.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), n);
        assert_eq!(slots, (0..n).map(|k| f.place_slot(k)).collect::<Vec<_>>());
    }

    #[test]
    fn a_right_drop_flashes_and_the_last_one_holds_the_sentence() {
        let mut f = open(0, 0, &[]);
        let first = f.keywords().iter().position(|k| k.1).unwrap();
        let out = f.judge_next(first);
        assert!(out.flash && out.result.is_none());
        f.flash = Some(0);
        assert!(f.busy());
        assert_eq!(f.flash_alpha(), 0);
        assert_eq!(f.advance(100), None);
        assert_eq!(f.flash_alpha(), 127);
        assert_eq!(f.advance(500), None);
        assert!(!f.busy());
        // The solved puzzle answers after the flash and 2 s.
        f.flash = Some(0);
        f.ending = Some(1);
        assert_eq!(f.advance(2599), None);
        assert_eq!(f.advance(1), Some(1));
        assert!(!f.busy());
    }

    fn drop_on_hole(f: &mut FillBlank, kw: usize) -> Option<Outcome> {
        let blank = (0..f.count()).find(|&b| f.fills[b].is_none())?;
        f.drop_keyword(kw, Some(blank))
    }

    #[test]
    fn table_holds_21_puzzles() {
        assert_eq!(PUZZLES.len(), 21);
        for p in PUZZLES.iter() {
            let holes = parse_template(p.template)
                .iter()
                .filter(|x| matches!(x, Piece::Hole { .. }))
                .count();
            assert!(holes >= 1 && p.count >= 1 && p.count <= SLOTS);
            assert!(!p.blanks.is_empty());
        }
        assert_eq!(PUZZLES[0].blanks[0].keywords[3], ("悲鳴をあげた", true));
    }

    #[test]
    fn template_marks() {
        let p = parse_template("a*b#xy#C\\1");
        assert_eq!(p.len(), 7);
        assert!(matches!(
            &p[1],
            Piece::Hole {
                blank: 0,
                style: HoleStyle::Star,
                initial: None
            }
        ));
        assert!(matches!(&p[3], Piece::Hole { blank: 1, initial: Some(s), .. } if s == "xy"));
        assert!(matches!(
            &p[4],
            Piece::Hole {
                blank: 2,
                style: HoleStyle::Letter(2),
                ..
            }
        ));
        assert_eq!(p[5], Piece::Break);
        assert!(matches!(&p[6], Piece::Hole { blank: 1, .. }));
    }

    #[test]
    fn sequential_walks_the_blanks() {
        let mut f = open(0, 0, &[(0x46, 1), (0x47, 1), (0x48, 1), (0x49, 1)]);
        assert_eq!((f.mode, f.current, f.count()), (Mode::Sequential, 0, 2));
        let o = drop_on_hole(&mut f, 3).unwrap();
        assert_eq!((o.sound, o.result), (Some(SOUND_RIGHT), None));
        assert!(o.writes.contains(&(10, 4)));
        assert_eq!(f.current, 1);
        // The second blank offers its own keywords.
        assert_eq!(f.keywords()[1].0, "公開された");
        let o = drop_on_hole(&mut f, 1).unwrap();
        assert_eq!(o.result, Some(1));
        assert!(o.writes.contains(&(11, 2)) && o.writes.contains(&(SOLVED, 1)));
    }

    #[test]
    fn a_wrong_keyword_ends_with_zero_and_hides_its_cloud() {
        let mut f = open(0, 0, &[(0x46, 1), (0x47, 1), (0x48, 1), (0x49, 1)]);
        let o = drop_on_hole(&mut f, 0).unwrap();
        assert_eq!((o.sound, o.result), (Some(SOUND_WRONG), Some(0)));
        assert_eq!(o.writes, vec![(0x46, 0)]);
        assert!(!f.clouds().contains(&0));
        assert_eq!(f.current, 0);
    }

    #[test]
    fn progress_comes_back_from_bytes_10_on() {
        let f = open(0, 0, &[(10, 4), (0x46, 1)]);
        assert_eq!((f.fills[0], f.current), (Some(3), 1));
        // A fill past the list is dropped.
        let f = open(0, 0, &[(10, 9)]);
        assert_eq!((f.fills[0], f.current), (None, 0));
    }

    #[test]
    fn confirm_checks_against_the_key() {
        // Puzzle 9: two blanks, the key is keyword 0 and 2.
        let mut f = open(9, 1, &[(0, 0), (1, 2)]);
        assert_eq!(f.mode, Mode::Confirm);
        assert!(!f.ok_enabled());
        f.drop_keyword(0, Some(0));
        f.drop_keyword(1, Some(1));
        assert!(f.ok_enabled());
        let o = f.click(Target::Ok).unwrap();
        assert_eq!(o.result, Some(0));
        // The wrong one is cleared; keyword 1 is flagged wrong in the table.
        assert_eq!(f.fills, [Some(0), None, None, None, None, None]);
        assert!(o.writes.contains(&(PROGRESS + 1, 0)) && o.writes.contains(&(TRIED + 1, 1)));
        assert!(o.writes.contains(&(KEY_PLACED, 0)));
        assert!(!f.clouds().contains(&1));
        drop_on_hole(&mut f, 2);
        let o = f.click(Target::Ok).unwrap();
        assert_eq!((o.result, o.sound), (Some(1), Some(SOUND_RIGHT)));
        assert!(o.writes.contains(&(SOLVED, 1)));
    }

    #[test]
    fn remove_judges_the_dragged_condition() {
        let set = [(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (12, 1)];
        let f = open(8, 2, &set);
        assert_eq!(f.mode, Mode::Remove);
        assert_eq!(f.fills[..5], [Some(0), Some(1), Some(2), Some(3), Some(4)]);
        let mut f2 = f.clone();
        assert_eq!(f2.drop_keyword(0, None).unwrap().result, Some(0));
        let o = f.clone().answer_known();
        assert_eq!(o.result, Some(1));
        assert!(o.writes.contains(&(2, 0)));
    }

    #[test]
    fn solve_always_works_and_skip_is_off() {
        let mut f = open(0, 0, &[]);
        assert_eq!(f.click(Target::Skip), None);
        let o = f.click(Target::Solve).unwrap();
        assert_eq!((o.result, o.writes.len()), (Some(1), 0));
        f.skip_enabled = true;
        assert_eq!(f.click(Target::Skip).unwrap().result, Some(2));
        assert_eq!(f.click(Target::Ok), None);
    }

    #[test]
    fn known_answer_wins_every_puzzle() {
        for (p, arg) in [(0, 0), (5, 0), (16, 3), (20, 0)] {
            let mut f = open(
                p,
                arg,
                &[(0x46, 1), (0x47, 1), (0x48, 1), (0x49, 1), (0x4a, 1)],
            );
            assert_eq!(f.answer_known().result, Some(1), "puzzle {p}");
        }
        // Puzzle 15 with its key: keywords 1 and 6.
        let mut f = open(15, 1, &[(0, 1), (1, 6)]);
        let o = f.answer_known();
        assert_eq!(o.result, Some(1));
        assert_eq!(f.fills[..2], [Some(1), Some(6)]);
        // Without a key, solve.
        let mut f = open(15, 1, &[(0, 99)]);
        assert_eq!(f.answer_known().result, Some(1));
    }

    #[test]
    fn mouse_drags_a_cloud_into_the_blank() {
        let mut f = open(0, 0, &[(0x46, 1), (0x47, 1), (0x48, 1), (0x49, 1)]);
        let r = f.cloud_hit_rect(3);
        let (cx, cy) = (r.0 + 5, r.1 + 5);
        assert_eq!(f.target_at(cx, cy), Some(Target::Cloud(3)));
        assert_eq!(f.press_at(cx, cy), None);
        assert!(f.drag.is_some());
        let hole = f.holes()[0].rect;
        f.hover_at(hole.0 + hole.2 / 2, hole.1 + hole.3 / 2);
        let o = f
            .release_at(hole.0 + hole.2 / 2, hole.1 + hole.3 / 2)
            .unwrap();
        assert_eq!(o.sound, Some(SOUND_RIGHT));
        assert_eq!(f.fills[0], Some(3));
        // Dropped away from the blanks: nothing happens.
        let r = f.cloud_hit_rect(0);
        let _ = f.press_at(r.0 + 5, r.1 + 5);
        assert_eq!(f.release_at(1200, 600), None);
        assert!(f.drag.is_none());
    }

    #[test]
    fn placed_keywords_come_out_in_the_other_modes_only() {
        let mut f = open(8, 2, &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 5)]);
        let h = f.holes()[1].rect;
        let (cx, cy) = (h.0 + h.2 / 2, h.1 + h.3 / 2);
        assert_eq!(f.target_at(cx, cy), Some(Target::Placed(1)));
        assert_eq!(f.press_at(cx, cy), None);
        assert_eq!(f.drag.map(|d| d.keyword), Some(1));
        assert_eq!(f.fills[1], None);
        let mut s = open(0, 0, &[(10, 4), (0x46, 1)]);
        let h = s.holes()[0].rect;
        // A cloud may lie over part of the blank: take a point it leaves free.
        let (px, py) = (h.0..h.0 + h.2)
            .flat_map(|x| (h.1..h.1 + h.3).map(move |y| (x, y)))
            .find(|&(x, y)| s.target_at(x, y) == Some(Target::Placed(0)))
            .expect("a free point");
        assert_eq!(s.press_at(px, py), None);
        assert!(s.drag.is_none() && s.fills[0] == Some(3));
    }

    #[test]
    fn layout_wraps_and_places_blanks() {
        let f = open(0, 0, &[]);
        let items = f.layout();
        let holes: Vec<_> = items
            .iter()
            .filter_map(|i| match i {
                Item::Hole(h) => Some(h),
                _ => None,
            })
            .collect();
        assert_eq!(holes.len(), 2);
        for h in holes {
            assert!(h.rect.0 >= TEXT_LEFT && h.rect.0 < TEXT_RIGHT);
        }
        // Every puzzle's sentence fits the box.
        for p in 0..PUZZLES.len() {
            let f = open(p, 0, &[]);
            for i in f.layout() {
                if let Item::Hole(h) = i {
                    assert!(
                        h.rect.1 >= TEXT_TOP - 10 && h.rect.1 + h.rect.3 <= 720,
                        "puzzle {p}"
                    );
                }
            }
        }
    }
}

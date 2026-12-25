//! The pages of vertical text over the scene (`Game.40`), read from the
//! executable: a script of a play the characters read from, one entry (a
//! speaker and a speech) at a time, the current one in red.
//!
//! The texts are a table inside the game's program: thirteen books of 200
//! entries, each a pointer to the speaker and one to the speech, a book
//! ending with two empty texts. They are read from the program in the game
//! folder when a page is made; without it the page stays empty.

use std::sync::Arc;

use silky_format::akb::Image;
use silky_vm::{Flow, Vm};

use crate::assets::Assets;
use crate::games::apeiria::anim::{Key, Stage};
use crate::games::nanairo::program::Pe;
use crate::games::Call;
use crate::host::Runtime;
use crate::render::{Canvas, Renderer};
use crate::text::Face;
use crate::Result;

use super::effects::{blocking, driven, driver};

/// Owners of the drivers on the stage: the fade and the page turn.
const FADE: u32 = 40;
const TURN: u32 = 41;

const BOOKS: usize = 13;
const BOOK_ENTRIES: usize = 200;

/// The panel: where it is on screen and its picture (white at a low
/// opacity).
const PANEL_AT: (i32, i32) = (100, 50);
const PANEL: &str = "libretto_base.akb";
/// Where a page lies on the panel, and its size.
const PAGE_AT: i32 = 28;
const PAGE: (u32, u32) = (1024, 394);
/// Columns run from right to left: the first one, their pitch.
const FIRST_COLUMN: i32 = 984;
const COLUMN: i32 = 20;
/// Down a column: the first character, the next ones' step, and the place
/// a column that goes on starts at; a column ends before [`PAGE`]'s bottom.
const TOP: i32 = 20;
const STEP: i32 = 18;
const GOES_ON: i32 = TOP + STEP;
/// The sign that starts a new column.
const NEW_COLUMN: char = '\\';
const FADE_FRAMES: i32 = 12;
const TURN_FRAMES: i32 = 32;
/// The highlighted entry and the others.
const RED: [u8; 3] = [255, 0, 0];
const WHITE: [u8; 3] = [255, 255, 255];
/// Glyphs: the size of the font, and how narrow the vertical face sets
/// them (both measured on the original).
const SIZE: usize = 14;
const NARROW: usize = 11;

/// A book: speaker and speech of each entry.
type Book = Vec<(String, String)>;

/// A character on a page, its cell's top left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cell {
    x: i32,
    y: i32,
    c: char,
}

/// The entries laid out on one page.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Page {
    entries: Vec<Vec<Cell>>,
    /// The first entry that did not fit.
    end: usize,
}

/// The pages while they are up.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Libretto {
    book: i32,
    /// First entry of the page.
    first: i32,
    /// The entry of the page read now.
    cursor: i32,
    /// It is shown in red.
    marked: bool,
    shown: bool,
    #[serde(skip)]
    page: Arc<Page>,
    /// The page that slides away while the next one comes.
    #[serde(skip)]
    old: Arc<Page>,
}

/// Sets `text` in columns from (`x`, [`TOP`]); returns the columns used.
fn set(text: &str, x: i32, cells: &mut Vec<Cell>) -> i32 {
    let (mut at, mut y, mut columns) = (x, TOP, 1);
    for c in text.chars() {
        if c == NEW_COLUMN {
            if y != TOP {
                (at, y, columns) = (at - COLUMN, TOP, columns + 1);
            }
        } else {
            cells.push(Cell { x: at, y, c });
            y += STEP;
        }
        if y + STEP >= PAGE.1 as i32 {
            (at, y, columns) = (at - COLUMN, GOES_ON, columns + 1);
        }
    }
    columns
}

/// The page that starts with entry `first`: each entry is the speaker's
/// column (if it has one), the speech, and a blank column.
fn layout(book: &[(String, String)], first: usize) -> Page {
    let mut page = Page {
        end: first,
        ..Page::default()
    };
    let mut x = FIRST_COLUMN;
    while let Some((name, text)) = book.get(page.end) {
        let mut cells = Vec::new();
        let named = i32::from(!name.is_empty());
        if named == 1 {
            set(name, x, &mut cells);
        }
        let columns = named + set(text, x - named * COLUMN, &mut cells);
        if x - columns * COLUMN <= 0 {
            break;
        }
        page.entries.push(cells);
        page.end += 1;
        x -= (columns + 1) * COLUMN;
    }
    page
}

/// Finds the books in a table of pointers: `words` are the program's data,
/// `text` reads the string a pointer points at.
fn find_books(words: &[u32], text: impl Fn(u32) -> Option<String>) -> Vec<Book> {
    let span = BOOK_ENTRIES * 2;
    let book = |b: &[u32]| -> Option<Book> {
        // A book's last slots are unused.
        if b[0] == 0 || b[span - 1] != 0 {
            return None;
        }
        let mut entries = Vec::new();
        for (i, p) in b.chunks_exact(2).enumerate() {
            if p[0] == 0 || p[1] == 0 {
                return None;
            }
            let pair = (text(p[0])?, text(p[1])?);
            if pair.0.is_empty() && pair.1.is_empty() {
                let rest_free = b[2 * i + 2..].iter().all(|&w| w == 0);
                return (i > 0 && rest_free).then_some(entries);
            }
            entries.push(pair);
        }
        None
    };
    for at in 0..words.len().saturating_sub(BOOKS * span - 1) {
        let all: Option<Vec<Book>> = words[at..at + BOOKS * span]
            .chunks_exact(span)
            .map(book)
            .collect();
        if let Some(all) = all {
            return all;
        }
    }
    Vec::new()
}

/// The text at a virtual address of the program (CP932), which may be
/// empty.
pub(super) fn text_at(data: &[u8], pe: &Pe, va: u32) -> Option<String> {
    let at = pe.offset(u32::try_from((va as u64).checked_sub(pe.base)?).ok()?)?;
    let rest = data.get(at..)?;
    let end = rest.iter().take(512).position(|&b| b == 0)?;
    let (s, _, bad) = encoding_rs::SHIFT_JIS.decode(&rest[..end]);
    (!bad).then(|| s.into_owned())
}

/// The books of the program `data`.
fn books(data: &[u8]) -> Vec<Book> {
    let Some(pe) = Pe::parse(data) else {
        return Vec::new();
    };
    // Writable data: the initialised part of the section that holds the
    // table.
    pe.sections
        .iter()
        .filter(|s| s.4 & 0x8000_0000 != 0)
        .find_map(|&(_, _, raw, size, _)| {
            let bytes = data.get(raw as usize..(raw + size) as usize)?;
            let words: Vec<u32> = bytes
                .chunks_exact(4)
                .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
                .collect();
            let found = find_books(&words, |va| text_at(data, &pe, va));
            (!found.is_empty()).then_some(found)
        })
        .unwrap_or_default()
}

impl Runtime {
    fn book(&mut self, n: i32) -> Book {
        if self.kotonatsu_books.is_none() {
            let exe = self.assets.game().file("kotonatsu.exe");
            self.kotonatsu_books = Some(Arc::new(exe.map(|d| books(&d)).unwrap_or_default()));
        }
        self.kotonatsu_books
            .as_ref()
            .and_then(|b| b.get(usize::try_from(n).ok()?))
            .cloned()
            .unwrap_or_default()
    }

    /// Makes the page again after a load.
    pub(super) fn libretto_load(&mut self) {
        let Some((book, first)) = self.scene.koto.libretto.as_ref().map(|l| (l.book, l.first))
        else {
            return;
        };
        let page = Arc::new(layout(&self.book(book), first.max(0) as usize));
        if let Some(l) = &mut self.scene.koto.libretto {
            l.page = page;
        }
    }

    /// `Game.40`: 0 (entry, book) makes the panel with the page from that
    /// entry, 1 drops it, 2 and 3 fade it in and out, 4 (n) goes `n`
    /// entries on (255: only marks the one it is at), 5 (entry of the page)
    /// sets where it is. The scene skip does not stop it.
    pub(crate) fn libretto(&mut self, _vm: &mut Vm, c: &Call) -> Option<silky_vm::Result<Flow>> {
        match (c.sub, c.args.len()) {
            (0, 2) => {
                let (first, book) = (c.int(0), c.int(1));
                self.scene.koto.libretto = Some(Libretto {
                    book,
                    first,
                    ..Libretto::default()
                });
                self.libretto_load();
                self.done()
            }
            (1, 0) => {
                self.scene.koto.libretto = None;
                self.done()
            }
            (sub @ (2 | 3), 0) => {
                let show = sub == 2;
                match &mut self.scene.koto.libretto {
                    Some(l) if l.shown != show => l.shown = show,
                    _ => return self.done(),
                }
                let st = &mut self.scene.effects;
                st.clear(FADE);
                let (a, b) = if show { (0, 255) } else { (255, 0) };
                let d = driver(st, FADE, vec![Key::new(FADE_FRAMES).fade(a, b)]);
                blocking(st, vec![d]);
                self.effect_wait()
            }
            (4, 1) => {
                let n = c.int(0);
                let Some(mut l) = self.scene.koto.libretto.clone() else {
                    return self.done();
                };
                l.marked = true;
                let mut turns = false;
                if n != 255 {
                    l.cursor += n;
                    let count = l.page.entries.len() as i32;
                    if l.cursor >= count {
                        l.cursor = (count - l.cursor).abs();
                        l.first = l.page.end as i32;
                        l.old = l.page.clone();
                        l.page = Arc::new(layout(&self.book(l.book), l.page.end));
                        turns = true;
                    }
                }
                self.scene.koto.libretto = Some(l);
                if !turns {
                    return self.done();
                }
                let st = &mut self.scene.effects;
                st.clear(TURN);
                let to = (PAGE.0 as i32, 0);
                let key = Key::new(TURN_FRAMES).moving((0, 0), to);
                let d = driver(st, TURN, vec![key]);
                blocking(st, vec![d]);
                // Nothing cuts the page turn.
                self.k1_hold = true;
                self.effect_wait()
            }
            (5, 1) => {
                if let Some(l) = &mut self.scene.koto.libretto {
                    l.cursor = c.int(0);
                }
                self.done()
            }
            _ => None,
        }
    }
}

/// How a character is set down a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turned {
    Upright,
    /// A quarter turn to the right: brackets, dashes and leaders.
    Lying,
    /// To the top right of its cell: commas and full stops.
    Corner,
}

fn turned(c: char) -> Turned {
    match c {
        '「' | '」' | '『' | '』' | '（' | '）' | '(' | ')' | '【' | '】' | '《' | '》' | '〈'
        | '〉' | '［' | '］' | '…' | '‥' | 'ー' | '―' | '—' | '～' | '〜' | '－' | '-' | '＝'
        | '=' | '：' => Turned::Lying,
        '、' | '。' | '，' | '．' => Turned::Corner,
        _ => Turned::Upright,
    }
}

/// Coverage of `c` in its cell, [`NARROW`] by [`SIZE`].
fn glyph(fonts: &[Arc<Face>], c: char) -> Vec<u8> {
    let font = fonts
        .iter()
        .find(|f| f.lookup_glyph_index(c) != 0)
        .unwrap_or(&fonts[0]);
    let (m, mask) = font.rasterize(c, SIZE as f32);
    let n = SIZE as i32;
    let mut em = [0u8; SIZE * SIZE];
    let how = turned(c);
    let shift = match how {
        Turned::Corner => (n / 2, -n / 2),
        _ => (0, 0),
    };
    // The baseline sits an eighth above the cell's bottom.
    let top = n - n / 8 - m.height as i32 - m.ymin;
    for row in 0..m.height {
        for col in 0..m.width {
            let (mut x, mut y) = (m.xmin + col as i32, top + row as i32);
            if how == Turned::Lying {
                (x, y) = (n - 1 - y, x);
            }
            let (x, y) = (x + shift.0, y + shift.1);
            if (0..n).contains(&x) && (0..n).contains(&y) {
                em[(y * n + x) as usize] = mask[row * m.width + col];
            }
        }
    }
    let mut out = vec![0u8; NARROW * SIZE];
    for y in 0..SIZE {
        for x in 0..NARROW {
            // The mean of the source columns it covers, in parts of
            // `NARROW`.
            let (from, to) = (x * SIZE, (x + 1) * SIZE);
            let mut sum = 0;
            for sx in from / NARROW..to.div_ceil(NARROW) {
                let part = to.min((sx + 1) * NARROW) - from.max(sx * NARROW);
                sum += em[y * SIZE + sx] as usize * part;
            }
            out[y * NARROW + x] = (sum / SIZE) as u8;
        }
    }
    out
}

/// Lays `colour` at coverage `a` over a pixel.
fn over(px: &mut [u8], colour: [u8; 3], a: u8) {
    let (a, b) = (a as u32, px[3] as u32);
    let out = a + b * (255 - a) / 255;
    if out == 0 {
        return;
    }
    for k in 0..3 {
        let under = px[k] as u32 * b * (255 - a) / 255;
        px[k] = ((colour[k] as u32 * a + under) / out) as u8;
    }
    px[3] = out as u8;
}

/// A page's picture: each glyph over a black edge of up to two pixels, the
/// entry `marked` in red.
fn picture(fonts: &[Arc<Face>], page: &Page, marked: Option<i32>) -> Image {
    let (w, h) = PAGE;
    let mut rgba = vec![0u8; (w * h) as usize * 4];
    for (i, entry) in page.entries.iter().enumerate() {
        let colour = if marked == Some(i as i32) { RED } else { WHITE };
        for cell in entry {
            let mask = glyph(fonts, cell.c);
            let mut put = |dx: i32, dy: i32, colour: [u8; 3]| {
                for row in 0..SIZE as i32 {
                    for col in 0..NARROW as i32 {
                        let (x, y) = (cell.x + dx + col, cell.y + dy + row);
                        let a = mask[row as usize * NARROW + col as usize];
                        if a > 0 && x >= 0 && y >= 0 && x < w as i32 && y < h as i32 {
                            let p = (y as u32 * w + x as u32) as usize * 4;
                            over(&mut rgba[p..p + 4], colour, a);
                        }
                    }
                }
            };
            for dy in 0..3 {
                for dx in 0..3 {
                    if (dx, dy) != (1, 1) {
                        put(dx, dy, [0; 3]);
                    }
                }
            }
            put(1, 1, colour);
        }
    }
    Image {
        width: w,
        height: h,
        rgba,
    }
}

/// Pictures of pages drawn, by book, first entry and marked entry.
pub(crate) type Pictures = Vec<((i32, i32, Option<i32>), Arc<Image>)>;

impl Renderer {
    /// Draws the panel and its page.
    pub(crate) fn draw_libretto(
        &mut self,
        canvas: &mut Canvas,
        l: &Libretto,
        stage: &Stage,
        assets: &mut Assets,
    ) -> Result<()> {
        let alpha = driven(stage, FADE).map_or(if l.shown { 255 } else { 0 }, |s| s.alpha);
        if alpha == 0 {
            return Ok(());
        }
        let panel = assets.image(PANEL)?;
        let part = (0, 0, panel.width, panel.height);
        canvas.draw_part(&panel, part, PANEL_AT.0, PANEL_AT.1, false, alpha);
        let turn = driven(stage, TURN).map(|s| (s.x as i32 - PAGE.0 as i32 / TURN_FRAMES).max(0));
        let Some(text) = self.text.as_ref() else {
            return Ok(());
        };
        let mut pictures = std::mem::take(&mut self.libretto);
        let mut page = |key: (i32, i32, Option<i32>), page: &Page| {
            if let Some((_, img)) = pictures.iter().find(|p| p.0 == key) {
                return img.clone();
            }
            let img = Arc::new(picture(text.faces(), page, key.2));
            pictures.push((key, img.clone()));
            if pictures.len() > 4 {
                pictures.remove(0);
            }
            img
        };
        let marked = (l.marked && turn.is_none()).then_some(l.cursor);
        let new = page((l.book, l.first, marked), &l.page);
        let old = turn.map(|i| (i, page((l.book, -1 - l.first, None), &l.old)));
        let (x, y) = (PANEL_AT.0 + PAGE_AT, PANEL_AT.1 + PAGE_AT);
        match old {
            // The old page leaves to the right, the new one following it.
            Some((i, old)) => {
                let w = PAGE.0 - i as u32;
                canvas.draw_part(&old, (0, 0, w, PAGE.1), x + i, y, false, alpha);
                if i > 0 {
                    canvas.draw_part(&new, (w, 0, i as u32, PAGE.1), x, y, false, alpha);
                }
            }
            None => canvas.draw_part(&new, (0, 0, PAGE.0, PAGE.1), x, y, false, alpha),
        }
        self.libretto = pictures;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, text: &str) -> (String, String) {
        (name.into(), text.into())
    }

    #[test]
    fn a_column_holds_twenty_characters_and_goes_on_lower() {
        let mut cells = Vec::new();
        assert_eq!(set(&"あ".repeat(21), 984, &mut cells), 2);
        assert_eq!((cells[19].x, cells[19].y), (984, 362));
        assert_eq!((cells[20].x, cells[20].y), (964, 38));
        cells.clear();
        assert_eq!(set("\\あ\\い", 984, &mut cells), 2);
        assert_eq!((cells[0].x, cells[1].x, cells[1].y), (984, 964, 20));
    }

    #[test]
    fn a_page_takes_entries_while_their_columns_fit() {
        let book: Vec<_> = (0..30).map(|_| entry("あ", "い")).collect();
        let page = layout(&book, 0);
        // Three columns an entry: two and a blank.
        assert_eq!(page.end, 16);
        assert_eq!(page.entries[1][0].x, 924);
        assert_eq!(layout(&book, 16).end, 30);
    }

    #[test]
    fn books_are_found_by_their_shape() {
        // Pointer 1 is an empty text, the others are not.
        let text = |va: u32| Some(if va == 1 { String::new() } else { "x".into() });
        let mut words = vec![9, 9, 9];
        for _ in 0..BOOKS {
            let mut book = vec![2, 3, 1, 1];
            book.resize(BOOK_ENTRIES * 2, 0);
            words.extend(book);
        }
        let books = find_books(&words, text);
        assert_eq!(books.len(), BOOKS);
        assert_eq!(books[0].len(), 1);
    }
}

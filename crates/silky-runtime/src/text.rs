//! Text drawing with system fonts.
//!
//! The game itself draws with GDI fonts named in its settings (Arial for
//! English, Microsoft YaHei / JhengHei for Chinese). Fonts are not part of
//! the game files, so the frontend passes font files in; glyphs missing
//! from the first font are taken from the next.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use fontdue::{Font, FontSettings};

use crate::canvas::Glyph;
use crate::render::Canvas;
use crate::{Error, Result};

pub use fontdue::{LineMetrics, Metrics, OutlineBounds};

/// A font the system draws with, for fonts whose shapes fontdue cannot
/// read. Metrics and masks mean what fontdue's do.
pub trait SystemFace: Send + Sync {
    /// Whether the font has a glyph for `c`.
    fn has(&self, c: char) -> bool;
    fn metrics(&self, c: char, size: f32) -> Metrics;
    /// The coverage mask of `c`, top row first.
    fn rasterize(&self, c: char, size: f32) -> (Metrics, Vec<u8>);
    fn line_metrics(&self, size: f32) -> Option<LineMetrics>;
    fn win_metrics(&self) -> Option<WinMetrics>;
}

enum Source {
    File(Font),
    System(Box<dyn SystemFace>),
}

/// A font read for drawing. A CJK font file takes a second or more to
/// read and hundreds of megabytes, so renderers can share one.
pub struct Face {
    source: Source,
    /// The Windows line metrics, as a GDI font of a given cell height
    /// uses them.
    win: Option<WinMetrics>,
}

impl Face {
    /// Reads a font file. A `.ttc` gives its first face.
    pub fn read(data: &[u8]) -> Result<Self> {
        let font = Font::from_bytes(data, FontSettings::default())
            .map_err(|e| Error::Font(e.to_string()))?;
        let win = WinMetrics::read(data);
        Ok(Self {
            source: Source::File(font),
            win,
        })
    }

    /// A font the system draws with.
    pub fn system(face: Box<dyn SystemFace>) -> Self {
        let win = face.win_metrics();
        Self {
            source: Source::System(face),
            win,
        }
    }

    /// Whether the font has a glyph for `c`.
    pub fn has(&self, c: char) -> bool {
        match &self.source {
            Source::File(f) => f.lookup_glyph_index(c) != 0,
            Source::System(f) => f.has(c),
        }
    }

    pub fn metrics(&self, c: char, size: f32) -> Metrics {
        match &self.source {
            Source::File(f) => f.metrics(c, size),
            Source::System(f) => f.metrics(c, size),
        }
    }

    /// The coverage mask of `c` at `size` pixels, top row first.
    pub fn rasterize(&self, c: char, size: f32) -> (Metrics, Vec<u8>) {
        match &self.source {
            Source::File(f) => f.rasterize(c, size),
            Source::System(f) => f.rasterize(c, size),
        }
    }

    pub fn horizontal_line_metrics(&self, size: f32) -> Option<LineMetrics> {
        match &self.source {
            Source::File(f) => f.horizontal_line_metrics(size),
            Source::System(f) => f.line_metrics(size),
        }
    }
}

pub struct TextRenderer {
    fonts: Vec<Arc<Face>>,
    /// Pen advance of CJK characters (and the punctuation used with them),
    /// as a multiple of the text size. `None` uses the font's own advance;
    /// set it for Chinese text only. A screen with its own spacing changes
    /// it for a while with [`TextRenderer::with_wide_advance`].
    wide_advance: std::cell::Cell<Option<f32>>,
    /// Other characters take half that advance (the engine's half-width
    /// cells), while a wide advance is set.
    half_cells: std::cell::Cell<bool>,
    /// Rasterized glyphs by font, character and size (bits of the f32).
    glyphs: RefCell<HashMap<(usize, char, u32), Arc<Glyph>>>,
}

/// Glyphs kept before the cache starts over.
const GLYPH_CACHE: usize = 4096;

impl TextRenderer {
    /// Loads fonts from file contents, in fallback order. A `.ttc` uses its
    /// first face.
    pub fn new(files: &[Vec<u8>]) -> Result<Self> {
        let faces = files
            .iter()
            .map(|data| Face::read(data).map(Arc::new))
            .collect::<Result<Vec<_>>>()?;
        Self::with_faces(faces)
    }

    /// Draws with fonts read before, in fallback order.
    pub fn with_faces(fonts: Vec<Arc<Face>>) -> Result<Self> {
        if fonts.is_empty() {
            return Err(Error::Font("no font given".into()));
        }
        Ok(Self {
            fonts,
            wide_advance: Default::default(),
            half_cells: std::cell::Cell::new(false),
            glyphs: Default::default(),
        })
    }

    /// The faces, in fallback order.
    pub fn faces(&self) -> &[Arc<Face>] {
        &self.fonts
    }

    /// The Windows line metrics of the first face, if its tables have
    /// them.
    pub fn win_metrics(&self) -> Option<WinMetrics> {
        self.fonts[0].win
    }

    pub fn set_wide_advance(&mut self, k: Option<f32>) {
        self.wide_advance.set(k);
    }

    pub fn set_half_cells(&mut self, on: bool) {
        self.half_cells.set(on);
    }

    /// Runs `f` with CJK characters `k` times the size apart (if the text
    /// uses a fixed CJK advance at all).
    pub fn with_wide_advance<R>(&self, k: f32, f: impl FnOnce(&Self) -> R) -> R {
        let old = self.wide_advance.get();
        self.wide_advance.set(old.map(|_| k));
        let r = f(self);
        self.wide_advance.set(old);
        r
    }

    /// Runs `f` with every full-width character `k` times the size apart
    /// and half-width ones half that, whatever the renderer's own spacing.
    pub fn with_fixed_cells<R>(&self, k: f32, f: impl FnOnce(&Self) -> R) -> R {
        let (old, half) = (self.wide_advance.get(), self.half_cells.get());
        self.wide_advance.set(Some(k));
        self.half_cells.set(true);
        let r = f(self);
        self.wide_advance.set(old);
        self.half_cells.set(half);
        r
    }

    /// Runs `f` with every character at the font's own advance, whatever
    /// the renderer's own spacing: for text that is not set in cells.
    pub fn with_own_advance<R>(&self, f: impl FnOnce(&Self) -> R) -> R {
        let (old, half) = (self.wide_advance.get(), self.half_cells.get());
        self.wide_advance.set(None);
        self.half_cells.set(false);
        let r = f(self);
        self.wide_advance.set(old);
        self.half_cells.set(half);
        r
    }

    fn font_for(&self, c: char) -> &Face {
        &self.fonts[self.font_index(c)]
    }

    fn font_index(&self, c: char) -> usize {
        self.fonts.iter().position(|f| f.has(c)).unwrap_or(0)
    }

    /// The coverage mask of `c` at `size` pixels, kept for later frames.
    fn glyph(&self, c: char, size: f32) -> Arc<Glyph> {
        let font = self.font_index(c);
        let key = (font, c, size.to_bits());
        if let Some(g) = self.glyphs.borrow().get(&key) {
            return g.clone();
        }
        let (m, mask) = self.fonts[font].rasterize(c, size);
        let g = Arc::new(Glyph {
            xmin: m.xmin,
            ymin: m.ymin,
            width: m.width,
            height: m.height,
            mask,
        });
        let mut cache = self.glyphs.borrow_mut();
        if cache.len() >= GLYPH_CACHE {
            cache.clear();
        }
        cache.insert(key, g.clone());
        g
    }

    pub(crate) fn advance(&self, c: char, size: f32) -> f32 {
        match self.wide_advance.get() {
            Some(k) if takes_cell(c) => size * k,
            Some(k) if self.half_cells.get() => size * k / 2.0,
            _ => self.font_for(c).metrics(c, size).advance_width,
        }
    }

    /// Breaks text into lines no wider than `width`: at spaces for words,
    /// between any two characters for CJK text.
    /// Rubies are left out (see [`silky_vm::split_ruby`]).
    pub fn wrap(&self, text: &str, size: f32, width: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let plain;
        let text = if text.contains(silky_vm::RUBY_START) {
            plain = silky_vm::split_ruby(text).0;
            plain.as_str()
        } else {
            text
        };
        for para in text.split('\n') {
            let mut line = String::new();
            let mut line_w = 0.0;
            for word in split_words(para) {
                let w: f32 = word.chars().map(|c| self.advance(c, size)).sum();
                if line_w + w > width && !line.trim().is_empty() {
                    lines.push(line.trim_end().to_string());
                    line = String::new();
                    line_w = 0.0;
                    if word == " " {
                        continue;
                    }
                }
                line.push_str(word);
                line_w += w;
            }
            lines.push(line.trim_end().to_string());
        }
        lines
    }

    /// Draws one line with its baseline at `y`, in `color` (RGBA) with a
    /// soft dark outline.
    pub fn draw_line(
        &self,
        canvas: &mut Canvas,
        line: &str,
        x: f32,
        y: f32,
        size: f32,
        color: [u8; 4],
    ) {
        self.draw_layers(
            canvas,
            line,
            x,
            y,
            size,
            &[
                (1.0, 1.0, [0, 0, 0, 160]),
                (-1.0, 0.0, [0, 0, 0, 90]),
                (0.0, 0.0, color),
            ],
        );
    }

    /// Draws one line over a solid black shadow two pixels to the lower
    /// right.
    pub fn draw_dropped(
        &self,
        canvas: &mut Canvas,
        line: &str,
        x: f32,
        y: f32,
        size: f32,
        color: [u8; 4],
    ) {
        let black = [0, 0, 0, 255];
        self.draw_layers(
            canvas,
            line,
            x,
            y,
            size,
            &[
                (3.0, 2.0, black),
                (2.0, 2.0, black),
                (1.0, 2.0, black),
                (3.0, 1.0, black),
                (2.0, 1.0, black),
                (1.0, 1.0, black),
                (0.0, 0.0, color),
                (1.0, 0.0, color),
            ],
        );
    }

    /// Draws one line in bold (two pixels wide strokes) with a black edge
    /// all round.
    pub fn draw_bold_outlined(
        &self,
        canvas: &mut Canvas,
        line: &str,
        x: f32,
        y: f32,
        size: f32,
        color: [u8; 4],
    ) {
        self.draw_bold_edged(canvas, line, x, y, size, color, [0, 0, 0, 255]);
    }

    /// [`Self::draw_bold_outlined`] with the edge's own colour (and
    /// opacity, for text that fades).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_bold_edged(
        &self,
        canvas: &mut Canvas,
        line: &str,
        x: f32,
        y: f32,
        size: f32,
        color: [u8; 4],
        black: [u8; 4],
    ) {
        let mut layers: Vec<(f32, f32, [u8; 4])> = Vec::new();
        for dy in -1..=1 {
            for dx in -1..=2 {
                if dy != 0 || !(0..=1).contains(&dx) {
                    layers.push((dx as f32, dy as f32, black));
                }
            }
        }
        layers.push((0.0, 0.0, color));
        layers.push((1.0, 0.0, color));
        self.draw_layers(canvas, line, x, y, size, &layers);
    }

    /// Draws one line with a one-pixel outline all round.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_outlined(
        &self,
        canvas: &mut Canvas,
        line: &str,
        x: f32,
        y: f32,
        size: f32,
        color: [u8; 4],
        outline: [u8; 4],
    ) {
        let mut layers: Vec<(f32, f32, [u8; 4])> = [
            (-1.0, -1.0),
            (0.0, -1.0),
            (1.0, -1.0),
            (-1.0, 0.0),
            (1.0, 0.0),
            (-1.0, 1.0),
            (0.0, 1.0),
            (1.0, 1.0),
        ]
        .iter()
        .map(|&(dx, dy)| (dx, dy, outline))
        .collect();
        layers.push((0.0, 0.0, color));
        self.draw_layers(canvas, line, x, y, size, &layers);
    }

    /// Draws one line without an outline, for text on light screens.
    pub fn draw_plain(
        &self,
        canvas: &mut Canvas,
        line: &str,
        x: f32,
        y: f32,
        size: f32,
        color: [u8; 4],
    ) {
        self.draw_layers(canvas, line, x, y, size, &[(0.0, 0.0, color)]);
    }

    /// Width of a line.
    pub fn width(&self, line: &str, size: f32) -> f32 {
        line.chars().map(|c| self.advance(c, size)).sum()
    }

    pub(crate) fn draw_layers(
        &self,
        canvas: &mut Canvas,
        line: &str,
        x: f32,
        y: f32,
        size: f32,
        layers: &[(f32, f32, [u8; 4])],
    ) {
        // Positions stay in game pixels; on a canvas with an output scale
        // the glyphs are rasterized at output size.
        let s = canvas.scale();
        for &(dx, dy, c) in layers {
            let mut pen = x + dx;
            for ch in line.chars() {
                if s > 1.0 {
                    let g = self.glyph(ch, size * s);
                    let gx = (pen * s).round() as i32 + g.xmin;
                    let gy = ((y + dy) * s).round() as i32 - g.height as i32 - g.ymin;
                    canvas.draw_glyph(&g, gx, gy, true, c);
                } else {
                    let g = self.glyph(ch, size);
                    let gx = pen.round() as i32 + g.xmin;
                    let gy = (y + dy).round() as i32 - g.height as i32 - g.ymin;
                    canvas.draw_glyph(&g, gx, gy, false, c);
                }
                pen += self.advance(ch, size);
            }
        }
    }
}

/// A face's em and its Windows ascent and descent (`usWinAscent` and
/// `usWinDescent` of the OS/2 table), in font units. GDI makes a font
/// asked for by cell height (a positive `lfHeight`) so that these two
/// together fill the cell, which for most fonts puts the em under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WinMetrics {
    pub em: u16,
    pub ascent: u16,
    pub descent: u16,
}

impl WinMetrics {
    /// Reads the `head` and `OS/2` tables of a font file (the first face of
    /// a collection).
    pub fn read(data: &[u8]) -> Option<Self> {
        let u16_at = |o: usize| Some(u16::from_be_bytes(data.get(o..o + 2)?.try_into().ok()?));
        let u32_at = |o: usize| Some(u32::from_be_bytes(data.get(o..o + 4)?.try_into().ok()?));
        let mut dir = 0;
        if data.get(0..4)? == b"ttcf" {
            dir = u32_at(12)? as usize;
        }
        let tables = u16_at(dir + 4)? as usize;
        let find = |tag: &[u8]| {
            (0..tables)
                .map(|i| dir + 12 + 16 * i)
                .find(|&r| data.get(r..r + 4) == Some(tag))
                .and_then(|r| u32_at(r + 8))
                .map(|o| o as usize)
        };
        let head = find(b"head")?;
        let os2 = find(b"OS/2")?;
        let m = Self {
            em: u16_at(head + 18)?,
            ascent: u16_at(os2 + 74)?,
            descent: u16_at(os2 + 76)?,
        };
        (m.em > 0 && m.ascent as u32 + m.descent as u32 > 0).then_some(m)
    }
}

/// CJK characters and full-width forms: a line may break around them.
fn is_wide(c: char) -> bool {
    matches!(
        c as u32,
        0x2e80..=0xd7ff | 0xf900..=0xfaff | 0xfe30..=0xfe4f | 0xff00..=0xff60 | 0xffe0..=0xffe6
    )
}

/// Characters that take a full cell in CJK text: the two-byte ones of the
/// games' code pages, including the quotes, dashes, signs and shapes that
/// Latin fonts draw narrow.
fn takes_cell(c: char) -> bool {
    is_wide(c)
        || matches!(
            c,
            '“' | '”' | '‘' | '’' | '…' | '‥' | '—' | '―' | '×' | '÷' | '±' | '°' | '§' | '¶'
        )
        // Greek and Cyrillic; then the per mille sign and primes up to the
        // musical notes: arrows, signs, frames and shapes.
        || matches!(c as u32, 0x370..=0x4ff | 0x2030..=0x2bff)
}

/// Words with their following space kept as separate items; each CJK
/// character is its own item.
fn split_words(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, c) in text.char_indices() {
        if c == ' ' || is_wide(c) {
            if start < i {
                out.push(&text[start..i]);
            }
            out.push(&text[i..i + c.len_utf8()]);
            start = i + c.len_utf8();
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use fontdue::{LineMetrics, Metrics};

    use super::{split_words, Face, SystemFace, TextRenderer, WinMetrics};
    use crate::render::Canvas;

    /// Draws every character but `lacks` as a solid square.
    struct Square {
        lacks: Option<char>,
        side: usize,
    }

    impl SystemFace for Square {
        fn has(&self, c: char) -> bool {
            Some(c) != self.lacks
        }

        fn metrics(&self, _: char, _: f32) -> Metrics {
            Metrics {
                width: self.side,
                height: self.side,
                advance_width: 10.0,
                ..Default::default()
            }
        }

        fn rasterize(&self, c: char, size: f32) -> (Metrics, Vec<u8>) {
            (self.metrics(c, size), vec![255; self.side * self.side])
        }

        fn line_metrics(&self, _: f32) -> Option<LineMetrics> {
            None
        }

        fn win_metrics(&self) -> Option<WinMetrics> {
            None
        }
    }

    #[test]
    fn system_faces_draw_and_fall_back() {
        let face = |lacks, side| Arc::new(Face::system(Box::new(Square { lacks, side })));
        let tr = TextRenderer::with_faces(vec![face(Some('b'), 2), face(None, 4)]).unwrap();
        let painted = |c: &str| {
            let mut canvas = Canvas::new(20, 20);
            tr.draw_plain(&mut canvas, c, 5.0, 10.0, 8.0, [255; 4]);
            canvas.rgba.chunks_exact(4).filter(|p| p[0] == 255).count()
        };
        assert_eq!(painted("a"), 4);
        assert_eq!(painted("b"), 16);
        assert_eq!(tr.width("ab", 8.0), 20.0);
    }

    #[test]
    fn two_byte_signs_take_a_cell() {
        assert!("―×★♪→─Ωあ。".chars().all(super::takes_cell));
        assert!("a-é–ｱ".chars().all(|c| !super::takes_cell(c)));
    }

    #[test]
    fn words_and_cjk() {
        assert_eq!(split_words("Hi there"), ["Hi", " ", "there"]);
        assert_eq!(split_words("你好a"), ["你", "好", "a"]);
    }
}

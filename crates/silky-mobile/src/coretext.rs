//! The system's fonts on iOS, drawn by Core Text. The shapes of its Chinese
//! font are in a table only the system can read.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use core_foundation::base::CFIndex;
use core_graphics::base::kCGImageAlphaNone;
use core_graphics::color_space::CGColorSpace;
use core_graphics::context::CGContext;
use core_graphics::geometry::{CGPoint, CGRect, CGSize};
use core_text::font::CTFont;
use core_text::font_descriptor::kCTFontOrientationDefault;
use silky_runtime::text::{LineMetrics, Metrics, OutlineBounds, SystemFace, WinMetrics};

/// A system font. Its size is set anew for each call.
///
/// It is `Send` and `Sync` as `CTFont` is: a font cannot be changed after it
/// is made, and Apple documents that several threads may use one at once.
pub struct CoreTextFace {
    font: CTFont,
    /// The glyphs of characters asked for before: every frame asks again.
    glyphs: Mutex<HashMap<char, u16>>,
    /// Their measures by size (bits of the f32), for the same reason.
    metrics: Mutex<HashMap<(char, u32), Metrics>>,
}

/// Measures kept before they start over.
const KEPT: usize = 8192;

impl CoreTextFace {
    pub fn new(font: CTFont) -> Self {
        Self {
            font,
            glyphs: Default::default(),
            metrics: Default::default(),
        }
    }

    /// The glyph of `c`; 0 when the font has none.
    fn glyph(&self, c: char) -> u16 {
        let mut known = self.glyphs.lock().unwrap_or_else(PoisonError::into_inner);
        *known.entry(c).or_insert_with(|| self.find_glyph(c))
    }

    fn find_glyph(&self, c: char) -> u16 {
        let mut units = [0u16; 2];
        let units = c.encode_utf16(&mut units);
        let mut glyphs = [0u16; 2];
        // SAFETY: both arrays hold at least `units.len()` items. A surrogate
        // pair gives its glyph in the first place.
        unsafe {
            self.font.get_glyphs_for_characters(
                units.as_ptr(),
                glyphs.as_mut_ptr(),
                units.len() as CFIndex,
            );
        }
        glyphs[0]
    }

    /// The font at `size` pixels, the glyph of `c` and where it goes.
    fn place(&self, c: char, size: f32) -> (CTFont, u16, Metrics) {
        let font = self.font.clone_with_font_size(size as f64);
        let glyph = self.glyph(c);
        let mut advance = CGSize::new(0.0, 0.0);
        // SAFETY: one glyph and room for one advance.
        unsafe {
            font.get_advances_for_glyphs(kCTFontOrientationDefault, &glyph, &mut advance, 1);
        }
        let rect: CGRect = font.get_bounding_rects_for_glyphs(kCTFontOrientationDefault, &[glyph]);
        let mut m = Metrics {
            advance_width: advance.width as f32,
            ..Default::default()
        };
        let (x, y) = (rect.origin.x, rect.origin.y);
        let (w, h) = (rect.size.width, rect.size.height);
        // A space has no shape.
        if size > 0.0 && w > 0.0 && h > 0.0 {
            // A pixel more on each side, for the soft edges.
            m.xmin = x.floor() as i32 - 1;
            m.ymin = y.floor() as i32 - 1;
            m.width = ((x + w).ceil() - x.floor()) as usize + 2;
            m.height = ((y + h).ceil() - y.floor()) as usize + 2;
            m.bounds = OutlineBounds {
                xmin: x as f32,
                ymin: y as f32,
                width: w as f32,
                height: h as f32,
            };
        }
        (font, glyph, m)
    }

    /// A font table, by its four-letter tag.
    fn table(&self, tag: &[u8; 4]) -> Option<Vec<u8>> {
        let data = self.font.get_font_table(u32::from_be_bytes(*tag))?;
        Some(data.bytes().to_vec())
    }
}

impl SystemFace for CoreTextFace {
    fn has(&self, c: char) -> bool {
        self.glyph(c) != 0
    }

    fn metrics(&self, c: char, size: f32) -> Metrics {
        let key = (c, size.to_bits());
        let mut known = self.metrics.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(m) = known.get(&key) {
            return *m;
        }
        let m = self.place(c, size).2;
        if known.len() >= KEPT {
            known.clear();
        }
        known.insert(key, m);
        m
    }

    fn rasterize(&self, c: char, size: f32) -> (Metrics, Vec<u8>) {
        let (font, glyph, m) = self.place(c, size);
        let (w, h) = (m.width, m.height);
        if w == 0 || h == 0 {
            return (m, Vec::new());
        }
        // Gray without alpha: white drawn on black leaves the coverage.
        let mut context = CGContext::create_bitmap_context(
            None,
            w,
            h,
            8,
            w,
            &CGColorSpace::create_device_gray(),
            kCGImageAlphaNone,
        );
        context.data().fill(0);
        context.set_gray_fill_color(1.0, 1.0);
        context.set_allows_font_smoothing(false);
        context.set_should_smooth_fonts(false);
        context.set_allows_antialiasing(true);
        context.set_should_antialias(true);
        // The context counts y up from its bottom left corner, so this puts
        // the baseline `-ymin` pixels above the bottom.
        let origin = CGPoint::new(-m.xmin as f64, -m.ymin as f64);
        font.draw_glyphs(&[glyph], &[origin], context.clone());
        // In memory the first row is the top one, as in the mask.
        let stride = context.bytes_per_row();
        let mask = context
            .data()
            .chunks(stride)
            .take(h)
            .flat_map(|row| &row[..w])
            .copied()
            .collect();
        (m, mask)
    }

    fn line_metrics(&self, size: f32) -> Option<LineMetrics> {
        let font = self.font.clone_with_font_size(size as f64);
        let ascent = font.ascent() as f32;
        // Core Text counts the descent downwards, fontdue upwards.
        let descent = -font.descent() as f32;
        let line_gap = font.leading() as f32;
        Some(LineMetrics {
            ascent,
            descent,
            line_gap,
            new_line_size: ascent - descent + line_gap,
        })
    }

    fn win_metrics(&self) -> Option<WinMetrics> {
        let (head, os2) = (self.table(b"head")?, self.table(b"OS/2")?);
        let u16_at =
            |t: &[u8], o: usize| Some(u16::from_be_bytes(t.get(o..o + 2)?.try_into().ok()?));
        let m = WinMetrics {
            em: u16_at(&head, 18)?,
            ascent: u16_at(&os2, 74)?,
            descent: u16_at(&os2, 76)?,
        };
        (m.em > 0 && m.ascent as u32 + m.descent as u32 > 0).then_some(m)
    }
}

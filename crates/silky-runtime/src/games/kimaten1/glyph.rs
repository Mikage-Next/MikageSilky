//! きまぐれテンプテーション's edged text: the game's own glyph box.
//!
//! The text routine of the screens takes a cell (a square, half as wide
//! for half-width characters), and draws a white glyph with a black edge
//! in a box two pixels smaller than the cell. The bold font it makes for
//! that is asked for by cell height: the box's height, given as a positive
//! height, which GDI reads as the font's ascent plus descent (its Windows
//! line metrics), not as its em. The glyph is blitted one pixel in from the
//! box's corner with the baseline at the font's ascent, and the edge is the
//! same glyph eight more times one pixel around it. Bold of a font that has
//! no bold face is a smear one pixel to the right.

use crate::render::Canvas;
use crate::text::{TextRenderer, WinMetrics};

/// Pixels the box is smaller than the cell, and the font's cell height
/// with it.
const LESS: f32 = 2.0;

/// The cell height the font is asked for in a cell.
pub fn height(cell: f32) -> f32 {
    cell - LESS
}

/// The em (pixels per em) and the ascent of a font asked for by its cell
/// height `h`. GDI scales the font so that its Windows ascent plus descent
/// fill `h`, at a whole number of pixels per em, and puts the baseline the
/// scaled ascent below the top. A font without those metrics takes `h` as
/// its em and `share` (its ascent over ascent plus descent) for the
/// baseline.
pub fn fit(h: f32, win: Option<WinMetrics>, share: f32) -> (f32, f32) {
    match win {
        Some(m) => {
            let span = m.ascent as f32 + m.descent as f32;
            let em = (h * m.em as f32 / span).round().max(1.0);
            (em, (m.ascent as f32 * em / m.em as f32).round())
        }
        None => (h, (h * share).round()),
    }
}

/// The layers of an edged bold glyph, as offsets from the glyph's own
/// place: the eight edge copies, then the colour, each smeared one pixel.
pub fn layers(color: [u8; 4], edge: [u8; 4]) -> Vec<(f32, f32, [u8; 4])> {
    let mut out = Vec::with_capacity(18);
    for dy in [-1.0, 0.0, 1.0] {
        for dx in [-1.0, 0.0, 1.0] {
            if dx != 0.0 || dy != 0.0 {
                out.push((dx, dy, edge));
                out.push((dx + 1.0, dy, edge));
            }
        }
    }
    out.push((0.0, 0.0, color));
    out.push((1.0, 0.0, color));
    out
}

/// Writes `text` from the top left of its first cell, `cell` pixels to a
/// full-width character, the way the game's screens do.
pub fn draw(
    tr: &TextRenderer,
    canvas: &mut Canvas,
    text: &str,
    cell: f32,
    at: (f32, f32),
    color: [u8; 4],
    edge: [u8; 4],
) {
    let share = match tr.faces()[0].horizontal_line_metrics(1.0) {
        Some(m) if m.ascent - m.descent > 0.0 => m.ascent / (m.ascent - m.descent),
        _ => 0.859,
    };
    let (size, up) = fit(height(cell), tr.win_metrics(), share);
    tr.with_fixed_cells(cell / size, |tr| {
        tr.draw_layers(
            canvas,
            text,
            at.0 + 1.0,
            at.1 + 1.0 + up,
            size,
            &layers(color, edge),
        )
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_font_is_asked_two_pixels_under_the_cell() {
        assert_eq!(height(20.0), 18.0);
        assert_eq!(height(24.0), 22.0);
        assert_eq!(height(16.0), 14.0);
    }

    #[test]
    fn the_cell_height_is_ascent_plus_descent() {
        // MS Gothic's metrics, 220 and 36 in an em of 256: the em fills
        // the height.
        let gothic = WinMetrics {
            em: 256,
            ascent: 220,
            descent: 36,
        };
        assert_eq!(fit(22.0, Some(gothic), 0.0), (22.0, 19.0));
        assert_eq!(fit(14.0, Some(gothic), 0.0), (14.0, 12.0));
        // A font with a deeper Windows descent (1802 and 401 in 2048) gets
        // a smaller em, in whole pixels.
        let deep = WinMetrics {
            em: 2048,
            ascent: 1802,
            descent: 401,
        };
        assert_eq!(fit(22.0, Some(deep), 0.0), (20.0, 18.0));
        assert_eq!(fit(14.0, Some(deep), 0.0), (13.0, 11.0));
        // Without them the height is the em.
        assert_eq!(fit(18.0, None, 0.859), (18.0, 15.0));
    }

    #[test]
    fn win_metrics_are_read_from_the_tables() {
        // A table directory with head and OS/2, and the two tables.
        let mut f = vec![0u8; 12 + 32];
        f[4..6].copy_from_slice(&2u16.to_be_bytes());
        f[12..16].copy_from_slice(b"OS/2");
        f[20..24].copy_from_slice(&100u32.to_be_bytes());
        f[28..32].copy_from_slice(b"head");
        f[36..40].copy_from_slice(&44u32.to_be_bytes());
        f.resize(200, 0);
        f[44 + 18..44 + 20].copy_from_slice(&2048u16.to_be_bytes());
        f[100 + 74..100 + 76].copy_from_slice(&1802u16.to_be_bytes());
        f[100 + 76..100 + 78].copy_from_slice(&401u16.to_be_bytes());
        assert_eq!(
            WinMetrics::read(&f),
            Some(WinMetrics {
                em: 2048,
                ascent: 1802,
                descent: 401
            })
        );
        assert_eq!(WinMetrics::read(&f[..30]), None);
    }

    #[test]
    fn edge_and_colour_are_smeared_and_the_colour_is_last() {
        let l = layers([255; 4], [0, 0, 0, 255]);
        assert_eq!(l.len(), 18);
        assert_eq!(l[16], (0.0, 0.0, [255; 4]));
        assert_eq!(l[17], (1.0, 0.0, [255; 4]));
        assert!(l[..16].iter().all(|&(_, _, c)| c == [0, 0, 0, 255]));
        // The edge reaches a pixel past the glyph on every side.
        let left = l.iter().map(|x| x.0).fold(f32::MAX, f32::min);
        let right = l.iter().map(|x| x.0).fold(f32::MIN, f32::max);
        assert_eq!((left, right), (-1.0, 2.0));
    }
}

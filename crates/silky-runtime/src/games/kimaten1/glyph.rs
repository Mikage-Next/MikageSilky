//! きまぐれテンプテーション's edged text: the game's own glyph box.
//!
//! The text routine of the screens takes a cell (a square, half as wide
//! for half-width characters), and draws a white glyph with a black edge
//! in a box two pixels smaller than the cell. The font it makes for that is
//! as high as the box and half as wide, in bold; the glyph is blitted one
//! pixel in from the box's corner with the baseline at the font's ascent,
//! and the edge is the same glyph eight more times one pixel around it.
//! Bold of a font that has no bold face is a smear one pixel to the right.

use crate::render::Canvas;
use crate::text::TextRenderer;

/// Pixels the box is smaller than the cell, and the font's height with it.
const LESS: f32 = 2.0;

/// The font height (and glyph size) of a cell.
pub fn em(cell: f32) -> f32 {
    cell - LESS
}

/// Pixels of the font above the baseline at `height`: the font's ascent
/// share of its ascent plus descent, rounded, which is how the system fits
/// a font to a cell height.
pub fn ascent(ascent: f32, descent: f32, height: f32) -> f32 {
    let total = ascent + descent.abs();
    if total <= 0.0 {
        return (height * 0.859).round();
    }
    (height * ascent / total).round()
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
    let size = em(cell);
    let up = match tr.faces()[0].horizontal_line_metrics(1.0) {
        Some(m) => ascent(m.ascent, m.descent, size),
        None => ascent(0.0, 0.0, size),
    };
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
    fn the_font_is_two_pixels_under_the_cell() {
        assert_eq!(em(20.0), 18.0);
        assert_eq!(em(24.0), 22.0);
        assert_eq!(em(16.0), 14.0);
    }

    #[test]
    fn ascent_follows_the_share_of_the_height() {
        // A font that is 0.859 above and 0.141 below the line.
        assert_eq!(ascent(0.859, -0.141, 18.0), 15.0);
        assert_eq!(ascent(0.859, -0.141, 22.0), 19.0);
        assert_eq!(ascent(0.859, -0.141, 14.0), 12.0);
        // Without metrics the same share is used.
        assert_eq!(ascent(0.0, 0.0, 18.0), 15.0);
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

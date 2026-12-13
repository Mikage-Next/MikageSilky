//! The ordinary choice screen of バタフライシーカー (`Select.2`, the
//! program's `CNormalSelect`), from the executable.
//!
//! Each option is a bar of 720 x 76 from `message_p.akb` (three state rows
//! from y = 551: normal, hover, pressed), 280 pixels from the left, 84
//! pixels apart, the block centred in the 508 pixels above the message
//! window. The label is drawn in white (gray for an option whose byte
//! 7000 + N is 0, which the scripts set to 1 for all before every
//! selection), centred by the executable's estimate of 26 pixels for a
//! full-width character. The layer fades in over 15 frames and takes no
//! input meanwhile; a click plays the OK sound and answers at once. No
//! hover sound. The screen pages at five options, which no script reaches
//! (the longest ordinary list has four), so paging is not done.

/// Sheet of the bars.
pub const SHEET: &str = "message_p.akb";
/// A bar: width, height, left edge on screen, pitch.
pub const WIDTH: i32 = 720;
pub const HEIGHT: i32 = 76;
pub const LEFT: i32 = (1280 - WIDTH) / 2;
pub const PITCH: i32 = 84;
/// First row of the state rows on the sheet.
pub const ROW: u32 = 551;
/// Options on one page.
pub const PAGE: usize = 4;
/// The label's top below the bar's top, and the glyph's baseline below
/// that (the ascent of the font).
pub const TEXT_DOWN: i32 = 25;
pub const ASCENT: i32 = 23;
/// Text size and the advance the executable assumes for a full-width one.
pub const TEXT_SIZE: f32 = 24.0;
const ASSUMED_CELL: i32 = 26;
/// The click sound (the OK sound, `/Config/Sound/OK`).
pub const SOUND: &str = "ses_001.wav";
/// The fade-in of the layer, in milliseconds (15 frames).
pub const FADE_MS: u64 = 250;

/// Bars shown for `count` options.
pub fn shown(count: usize) -> usize {
    count.min(PAGE)
}

/// Top of bar `i` when `count` options are listed.
pub fn top(count: usize, i: usize) -> i32 {
    let n = shown(count) as i32;
    (720 - 212 - PITCH * n) / 2 + PITCH * i as i32
}

/// The bar under a point.
pub fn hit(count: usize, x: i32, y: i32) -> Option<usize> {
    (0..shown(count)).find(|&i| {
        let t = top(count, i);
        (LEFT..LEFT + WIDTH).contains(&x) && (t..t + HEIGHT).contains(&y)
    })
}

/// Row of the sheet for a look (0 normal, 1 hover, 2 pressed).
pub fn row(state: u32) -> u32 {
    ROW + HEIGHT as u32 * state.min(2)
}

/// Left edge of a label: centred in the bar by the byte length of the
/// text in the game's code page, 26 pixels for each two bytes.
pub fn text_left(label: &str) -> i32 {
    let bytes: i32 = label
        .chars()
        .map(|c| if (c as u32) < 0x100 { 1 } else { 2 })
        .sum();
    LEFT + (WIDTH - bytes / 2 * ASSUMED_CELL) / 2
}

/// Baseline of a label in bar `i`.
pub fn baseline(count: usize, i: usize) -> i32 {
    top(count, i) + TEXT_DOWN + ASCENT
}

/// Opacity (0..=255) of the layer `elapsed` milliseconds after it began.
pub fn fade(elapsed: u64) -> u8 {
    (elapsed.min(FADE_MS) * 255 / FADE_MS) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_are_centred_in_the_508_pixels_above_the_window() {
        assert_eq!(top(2, 0), 170);
        assert_eq!(top(2, 1), 254);
        assert_eq!(top(4, 0), 86);
        assert_eq!(top(4, 3), 338);
    }

    #[test]
    fn hits_are_the_bar_rectangles() {
        assert_eq!(hit(2, 640, 200), Some(0));
        assert_eq!(hit(2, 640, 250), None);
        assert_eq!(hit(2, 640, 254), Some(1));
        assert_eq!(hit(2, 279, 200), None);
        assert_eq!(hit(2, 1000, 200), None);
    }

    #[test]
    fn labels_centre_by_bytes() {
        // Four full-width characters: 8 bytes, 4 x 26 = 104 wide.
        assert_eq!(text_left("断る断る"), LEFT + (WIDTH - 104) / 2);
        assert_eq!(text_left("ab"), LEFT + (WIDTH - 26) / 2);
    }

    #[test]
    fn fade_runs_over_fifteen_frames() {
        assert_eq!(fade(0), 0);
        assert_eq!(fade(125), 127);
        assert_eq!(fade(1000), 255);
    }
}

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
//! hover sound. With more than four options (the fan disc has lists of
//! eight) the screen shows four to a page, with a bar above and one below
//! (▲ and ▼) that turn the page; the first page has no bar above and the
//! last none below, and the places stay.

use crate::games::doukyuusei::select::{last_page, next_shown, page_range, paged, prev_shown};
pub use crate::games::doukyuusei::select::{Hit, NEXT, PREV};

/// Sheet of the bars.
pub const SHEET: &str = "message_p.akb";
/// A bar: width, height, left edge on screen, pitch.
pub const WIDTH: i32 = 720;
pub const HEIGHT: i32 = 76;
pub const LEFT: i32 = (1280 - WIDTH) / 2;
pub const PITCH: i32 = 84;
/// First row of the state rows on the sheet.
pub const ROW: u32 = 551;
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

/// Top of the bar above the options of a list with pages.
const PAGED_TOP: i32 = 8;

/// The bars of a page and their tops, from the top of the screen down.
pub fn bars(count: usize, page: usize) -> Vec<(Hit, i32)> {
    let page = page.min(last_page(count));
    let range = page_range(count, page);
    let first = if paged(count) {
        PAGED_TOP + PITCH
    } else {
        (720 - 212 - PITCH * count as i32) / 2
    };
    let below = first + PITCH * range.len() as i32;
    let mut v: Vec<_> = range
        .enumerate()
        .map(|(row, i)| (Hit::Bar(i), first + PITCH * row as i32))
        .collect();
    if prev_shown(count, page) {
        v.insert(0, (Hit::Prev, PAGED_TOP));
    }
    if next_shown(count, page) {
        v.push((Hit::Next, below));
    }
    v
}

/// The bar under a point.
pub fn hit(count: usize, page: usize, x: i32, y: i32) -> Option<Hit> {
    bars(count, page)
        .into_iter()
        .find(|&(_, t)| (LEFT..LEFT + WIDTH).contains(&x) && (t..t + HEIGHT).contains(&y))
        .map(|(h, _)| h)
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

/// Baseline of the label of a bar at `top`.
pub fn baseline(top: i32) -> i32 {
    top + TEXT_DOWN + ASCENT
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
        let tops = |n| bars(n, 0).iter().map(|b| b.1).collect::<Vec<_>>();
        assert_eq!(tops(2), [170, 254]);
        assert_eq!(tops(4), [86, 170, 254, 338]);
    }

    #[test]
    fn long_lists_have_pages() {
        let first = bars(6, 0);
        assert_eq!(first.len(), 5);
        assert_eq!(first[0], (Hit::Bar(0), 92));
        assert_eq!(first[4], (Hit::Next, 428));
        let last = bars(6, 1);
        assert_eq!(
            last,
            [(Hit::Prev, 8), (Hit::Bar(4), 92), (Hit::Bar(5), 176)]
        );
        assert_eq!(hit(6, 1, 640, 20), Some(Hit::Prev));
        assert_eq!(hit(6, 0, 640, 20), None);
    }

    #[test]
    fn hits_are_the_bar_rectangles() {
        assert_eq!(hit(2, 0, 640, 200), Some(Hit::Bar(0)));
        assert_eq!(hit(2, 0, 640, 250), None);
        assert_eq!(hit(2, 0, 640, 254), Some(Hit::Bar(1)));
        assert_eq!(hit(2, 0, 279, 200), None);
        assert_eq!(hit(2, 0, 1000, 200), None);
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

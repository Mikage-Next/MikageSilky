//! バタフライシーカー: where the standing characters are drawn.
//!
//! The picture is 2048 pixels wide and scales about the middle of its top
//! edge. The engine puts that point at a slot's x on the screen's middle
//! line and lifts the top edge by 1.84 times the size, so a larger
//! character grows downwards rather than up out of the frame.

/// Horizontal shift of a slot from the middle of the screen.
pub fn slot_x(slot: i32) -> f32 {
    match slot {
        0 => 0.0,
        1 => -400.0,
        _ => 400.0,
    }
}

/// Top edge of the picture on the screen for a character of `percent`
/// size. Pictures named `a` to `last` (`i`, and `j` on the fan disc) follow
/// the size; any other name sits at a fixed -120.
pub fn top(body: &str, percent: i32, last: u8) -> f32 {
    match body.as_bytes().first() {
        Some(b'a'..) if body.as_bytes()[0] <= last => (percent as f32 / 100.0 * -184.0).trunc(),
        _ => -120.0,
    }
}

/// (shift of the picture's middle from the screen's middle, top edge).
pub fn place(slot: i32, body: &str, percent: i32, last: u8) -> (f32, f32) {
    (slot_x(slot), top(body, percent, last))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_edge_follows_the_size() {
        assert_eq!(top("a02.akb", 55, b'i'), -101.0);
        assert_eq!(top("a02a.akb", 70, b'i'), -128.0);
        assert_eq!(top("c01b.akb", 80, b'i'), -147.0);
        assert_eq!(top("z01.akb", 70, b'i'), -120.0);
        assert_eq!(top("j01.akb", 70, b'i'), -120.0);
        assert_eq!(top("j01.akb", 70, b'j'), -128.0);
    }

    #[test]
    fn slots_sit_left_and_right() {
        assert_eq!(place(0, "a01.akb", 55, b'i'), (0.0, -101.0));
        assert_eq!(place(1, "b01.akb", 55, b'i').0, -400.0);
        assert_eq!(place(2, "b01.akb", 55, b'i').0, 400.0);
    }
}

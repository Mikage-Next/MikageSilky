//! Where standing characters (`Game.13`) stand in 景の海のアペイリア,
//! read from the executable: the canvas (2048 pixels wide) is scaled
//! about its top centre, which goes to the slot's x; the top edge depends
//! on the character and the size.

/// Shift of the canvas centre from the screen centre by slot.
fn slot_x(slot: i32) -> f32 {
    match slot {
        1 => -400.0,
        2 | 3 => 400.0,
        _ => 0.0,
    }
}

/// Top edge on screen at size `s`: `(1 - s) * a - s * b` with (a, b) by
/// character; -120 for those without an entry.
fn top(body: &str, s: f32) -> f32 {
    let b = body.as_bytes();
    let id = match (b.first(), b.get(1), b.get(2), b.get(3)) {
        (Some(b'c' | b'C'), Some(b'h' | b'H'), Some(&t), Some(&u)) => {
            Some((t.wrapping_sub(b'0'), u.wrapping_sub(b'0')))
        }
        _ => None,
    };
    let (a, k) = match id {
        Some((0, 1)) => (270.0, 550.0),
        Some((0, 2)) => (170.0, 400.0),
        Some((0, 3)) => (250.0, 430.0),
        Some((0, 4)) => (160.0, 380.0),
        Some((0, 5)) | Some((0, 6)) => (120.0, 200.0),
        Some((0, 7)) => (100.0, 100.0),
        Some((0, 9)) => (130.0, 266.0),
        Some((1, 0)) => (160.0, 350.0),
        _ => return -120.0,
    };
    (1.0 - s) * a - s * k
}

/// The picture a character put up with its white one (`chNN_05` to
/// `chNN_07`) comes in: the white one only lies over it as a flash.
/// `None` for any other picture.
pub fn under_flash(body: &str) -> Option<String> {
    let name = body.to_ascii_lowercase();
    let b = name.as_bytes();
    if !b.is_ascii() || b.len() < 7 || !b.starts_with(b"ch") || b[5] != b'0' {
        return None;
    }
    let (who, kind) = match (&b[2..4], b[6]) {
        (b"01", b'5') => ("01", '2'),
        (b"05" | b"06", b'5') => (&name[2..4], '1'),
        (who, b'5') => (std::str::from_utf8(who).ok()?, '3'),
        // The sixth becomes the seventh.
        (b"06", b'6') => ("07", '1'),
        (b"01", b'6') => ("01", '1'),
        (who, b'6') => (std::str::from_utf8(who).ok()?, '2'),
        (who, b'7') => (std::str::from_utf8(who).ok()?, '1'),
        _ => return None,
    };
    Some(format!("ch{who}_0{kind}{}", &name[7..]))
}

/// Shift of the canvas centre from the screen centre and the top edge.
pub fn place(slot: i32, body: &str, s: f32) -> (f32, f32) {
    (slot_x(slot), top(body, s))
}

/// Message window portrait (`Game.10`): a 1024 x 1024 window of the
/// standing picture (left, top by character) at 0.45 of its
/// size with its top left at (-144, 440).
pub const PORTRAIT: (f32, f32, f32) = (-144.0, 440.0, 0.45);

/// The window of the portrait on the canvas.
pub fn portrait_window(body: &str) -> (u32, u32, u32, u32) {
    let b = body.as_bytes();
    let (l, t) = match (b.get(2), b.get(3)) {
        (Some(b'0'), Some(b'1')) => (542, 632),
        (Some(b'0'), Some(b'2')) => (482, 381),
        (Some(b'0'), Some(b'3')) => (542, 452),
        (Some(b'0'), Some(b'4')) => (542, 392),
        (Some(b'0'), Some(b'5')) => (512, 102),
        (Some(b'0'), Some(b'6')) => (512, 71),
        (Some(b'0'), Some(b'7')) => (512, 22),
        (Some(b'0'), Some(b'9')) => (512, 241),
        (Some(b'1'), Some(b'0')) => (512, 392),
        _ => (0, 0),
    };
    (l, t, 1024, 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn white_pictures_have_one_under_them() {
        for (white, under) in [
            ("ch01_05_00.akb", Some("ch01_02_00.akb")),
            ("ch02_05_00.akb", Some("ch02_03_00.akb")),
            ("ch06_05_00.akb", Some("ch06_01_00.akb")),
            ("ch04_06_01.akb", Some("ch04_02_01.akb")),
            ("ch06_06_00.akb", Some("ch07_01_00.akb")),
            ("ch04_02_01.akb", None),
        ] {
            assert_eq!(under_flash(white).as_deref(), under);
        }
    }
}

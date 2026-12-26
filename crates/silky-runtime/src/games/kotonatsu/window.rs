//! Where things are in the message window and among the standing
//! characters, where this game differs from 景の海のアペイリア, read from
//! its executable.

/// The two characters of a picture's name that say who it shows:
/// `t_ko01.akb` is `ko`.
fn who(body: &str) -> (u8, u8) {
    let b = body.as_bytes();
    let at = |i: usize| b.get(i).copied().unwrap_or(0).to_ascii_lowercase();
    (at(2), at(3))
}

/// Top edge of a standing character's canvas at size `s`: `(1 - s) * a -
/// s * b`, whole pixels, with (a, b) by character; -120 for the others.
pub fn top(body: &str, s: f32) -> f32 {
    let (a, b) = match who(body) {
        (b'k', b'o') => (50.0, 100.0),
        (b'k', b'a') => (340.0, 700.0),
        (b'y', _) => (40.0, 170.0),
        (b'a', b'o') => (40.0, 140.0),
        (b'a', b'i') => (60.0, 80.0),
        (b'm', _) => (80.0, 140.0),
        (b'u', _) => (240.0, 360.0),
        (b's', _) => (40.0, 100.0),
        _ => return -120.0,
    };
    ((1.0 - s) * a - s * b).trunc()
}

/// The window portrait: place and size of the part cut from the body.
pub const PORTRAIT: (f32, f32, f32) = (-80.0, 380.0, 0.4);

/// Left edge of the name plate while a portrait is up.
pub const PLATE_ASIDE: i32 = 219;
/// The name plate on `message_p.akb`: width of its left end, and place
/// and width of its right end.
pub const PLATE: (u32, (u32, u32)) = (86, (91, 218));

/// The part of the body the portrait shows.
pub fn portrait_window(body: &str) -> (u32, u32, u32, u32) {
    let (l, t) = match who(body) {
        (b'k', b'o') => (512, 82),
        (b'k', b'a') => (702, 676),
        (b'y', _) => (450, 152),
        (b'a', b'o') => (542, 100),
        (b'a', b'i') => (552, 12),
        (b'm', _) => (542, 22),
        (b'u', _) => (380, 322),
        (b's', _) => (512, 0),
        _ => (0, 0),
    };
    (l, t, 1024, 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_stand_by_the_letters_of_their_name() {
        assert_eq!(top("t_ko01.akb", 0.45), -17.0);
        assert_eq!(top("t_KA01.akb", 1.0), -700.0);
        assert_eq!(top("t_yu01.akb", 0.6), top("t_yx01.akb", 0.6));
        assert_eq!(top("ch01.akb", 0.6), -120.0);
        assert_eq!(portrait_window("t_ai01.akb"), (552, 12, 1024, 1024));
    }
}

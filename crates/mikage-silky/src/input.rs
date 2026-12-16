// SPDX-License-Identifier: GPL-3.0-or-later
//! Input constants of the C interface and the pointer's mapping from
//! drawable pixels to game pixels.

pub const POINTER_MOVE: i32 = 0;
pub const POINTER_LEFT_DOWN: i32 = 1;
pub const POINTER_LEFT_UP: i32 = 2;
pub const POINTER_RIGHT_DOWN: i32 = 3;
pub const POINTER_RIGHT_UP: i32 = 4;

/// Windows virtual-key codes the session reacts to.
pub mod vk {
    pub const BACKSPACE: u32 = 0x08;
    pub const ENTER: u32 = 0x0D;
    pub const SHIFT: u32 = 0x10;
    pub const CONTROL: u32 = 0x11;
    pub const ESCAPE: u32 = 0x1B;
    pub const SPACE: u32 = 0x20;
    pub const LEFT: u32 = 0x25;
    pub const UP: u32 = 0x26;
    pub const RIGHT: u32 = 0x27;
    pub const DOWN: u32 = 0x28;
    pub const DELETE: u32 = 0x2E;
    pub const NUMPAD0: u32 = 0x60;
}

/// Commands: the app's `GameCommand` raw values.
pub mod command {
    pub const AUTO: i32 = 1;
    pub const SKIP: i32 = 2;
    pub const QUICK_SAVE: i32 = 3;
    pub const QUICK_LOAD: i32 = 4;
    pub const BACKLOG: i32 = 5;
    pub const SAVE: i32 = 6;
    pub const LOAD: i32 = 7;
}

/// Control state bits: the app's `GameControlState`.
pub mod control {
    pub const AUTO_ON: u32 = 1 << 0;
    pub const SKIP_ON: u32 = 1 << 1;
    pub const CAN_AUTO: u32 = 1 << 8;
    pub const CAN_SKIP: u32 = 1 << 9;
    pub const CAN_QUICK_SAVE: u32 = 1 << 10;
    pub const CAN_QUICK_LOAD: u32 = 1 << 11;
    pub const CAN_BACKLOG: u32 = 1 << 12;
    pub const CAN_SAVE: u32 = 1 << 13;
    pub const CAN_LOAD: u32 = 1 << 14;
    pub const WANTS_ARROWS: u32 = 1 << 24;
    pub const WANTS_TEXT: u32 = 1 << 25;
}

/// A point this far (in drawable pixels) from the origin is the app's way
/// to cancel a touch (it sends -100000, -100000): the pointer moves there
/// and nothing is clicked.
const FAR: f32 = 20_000.0;

pub fn is_cancel(x: f32, y: f32) -> bool {
    !(x.abs() < FAR && y.abs() < FAR)
}

/// The largest rectangle of the game's aspect ratio centred in a
/// `w` x `h` surface: x, y, width, height.
pub fn letterbox(w: u32, h: u32, game: (u32, u32)) -> (u32, u32, u32, u32) {
    let (gw, gh) = (u64::from(game.0.max(1)), u64::from(game.1.max(1)));
    let (fw, fh) = if u64::from(w) * gh > u64::from(h) * gw {
        ((u64::from(h) * gw / gh) as u32, h)
    } else {
        (w, (u64::from(w) * gh / gw) as u32)
    };
    ((w - fw) / 2, (h - fh) / 2, fw.max(1), fh.max(1))
}

/// A drawable pixel as a game pixel, through the picture's rectangle.
pub fn to_game(x: f32, y: f32, rect: (u32, u32, u32, u32), game: (u32, u32)) -> (i32, i32) {
    let (rx, ry, rw, rh) = rect;
    let gx = (f64::from(x) - f64::from(rx)) * f64::from(game.0) / f64::from(rw.max(1));
    let gy = (f64::from(y) - f64::from(ry)) * f64::from(game.1) / f64::from(rh.max(1));
    (gx.floor() as i32, gy.floor() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letterbox_fits_the_game() {
        assert_eq!(letterbox(1280, 720, (1280, 720)), (0, 0, 1280, 720));
        assert_eq!(letterbox(1000, 720, (1280, 720)), (0, 79, 1000, 562));
        assert_eq!(letterbox(1170, 2532, (1280, 720)), (0, 937, 1170, 658));
    }

    #[test]
    fn pointer_maps_through_the_rectangle() {
        let rect = letterbox(1000, 720, (1280, 720));
        assert_eq!(to_game(0.0, 79.0, rect, (1280, 720)), (0, 0));
        assert_eq!(to_game(500.0, 360.0, rect, (1280, 720)), (640, 360));
    }

    #[test]
    fn the_cancel_point_is_far() {
        assert!(is_cancel(-100_000.0, -100_000.0));
        assert!(!is_cancel(1170.0, 2532.0));
    }
}

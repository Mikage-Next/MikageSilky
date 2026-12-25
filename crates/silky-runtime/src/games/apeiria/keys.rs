//! Arrow keys on the extras of 景の海のアペイリア, read from the
//! executable (the four key handlers of each screen: CG mode, its grid, scene mode
//! and music mode).
//!
//! A key moves the mouse pointer to the middle of another button, so the
//! hover follows it and Enter clicks there. Each handler works on the id
//! of the button under the pointer (none: -1) with the area files' ids:
//! cells from 0, the page arrows 0x100 and 0x101, pages from 0x200, back
//! 0x300 and the mode tabs from 0xa00.

use silky_format::area::Area;

use super::omake::{self, ids, Omake, PageKeys};
use crate::Extras;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrow {
    Up,
    Down,
    Left,
    Right,
}

/// What a key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    /// Put the pointer on this button (the session's ids).
    To(i32),
    /// Music mode: scroll the list one row down.
    ScrollDown,
    /// Music mode: put the pointer on the volume's knob.
    Knob,
    /// A picture over the whole screen: the previous or next one.
    Picture {
        next: bool,
    },
    Stay,
}

fn id(group: i32, k: i32) -> i32 {
    group << 8 | k
}

/// The move from button `at` (original ids, -1 for none). `on` says
/// whether cell `i` holds something that can be opened.
pub fn arrow(kind: Extras, o: &Omake, at: i32, key: Arrow, on: &dyn Fn(i32) -> bool) -> Move {
    if let Some(own) = &o.t.look.own {
        return (own.keys)(kind, o, at, key, on);
    }
    if let Some(v) = &o.view {
        if v.picture.is_some() {
            return match key {
                Arrow::Left => Move::Picture { next: false },
                Arrow::Right => Move::Picture { next: true },
                _ => Move::Stay,
            };
        }
        // With one page of pictures there are no arrows: down from the
        // last row goes to back.
        let one_page = own_one_page(o);
        return grid(at, key, on).map_or(Move::Stay, |to| {
            let to = if one_page && key == Arrow::Down && to == 0x100 {
                0x300
            } else {
                to
            };
            Move::To(from_view(to))
        });
    }
    let own = o.t.look.own_input;
    let to = match kind {
        // 言の葉舞い散る夏の風鈴's CG mode goes up and down its tabs one by
        // one and leaves a row by the first tab, as its scene mode does.
        Extras::Gallery => cg(at, key, on, &o.t.cg.keys, !own).map(|to| match (own, at, key) {
            (true, 0xa00..=0xa02, Arrow::Up) => (at - 1).max(0xa00),
            (true, 0xa00..=0xa01, Arrow::Down) => at + 1,
            _ => to,
        }),
        Extras::Scenes => cg(at, key, on, &o.t.scene.keys, false),
        Extras::Music if own => return own_music(at, key),
        Extras::Music => return music(at, key),
    };
    to.map_or(Move::Stay, Move::To)
}

fn own_one_page(o: &Omake) -> bool {
    o.t.look.own_input && o.view.is_some_and(|v| omake::view_pages(o.t, v.entry) == 1)
}

/// 言の葉舞い散る夏の風鈴's music mode: the volume and the scroll thumb are
/// reached from the down arrow.
fn own_music(at: i32, key: Arrow) -> Move {
    let to = Move::To;
    match (key, at) {
        (Arrow::Up, 0x102) => to(0x101),
        (Arrow::Up, 0x200) => Move::Stay,
        (Arrow::Down, 0x101) => to(0x200),
        (Arrow::Left, 0x200) => Move::Stay,
        (Arrow::Right, 0x300) => to(7),
        _ => music(at, key),
    }
}

/// CG mode and scene mode: a grid of three columns and up to four rows, the pages and arrows to its right, the tabs to its left.
fn cg(
    at: i32,
    key: Arrow,
    on: &dyn Fn(i32) -> bool,
    keys: &PageKeys,
    gallery: bool,
) -> Option<i32> {
    if at == -1 {
        return Some(0);
    }
    let (g, k) = (at >> 8, at & 0xff);
    let left_cell = || if on(2) { 2 } else { 1 };
    match key {
        Arrow::Up => match g {
            0 => (k > 2).then_some(k - 3),
            1 if k == 1 => keys.up_from_next.map(|p| id(2, p)),
            1 => None,
            2 => Some(if k == 0 { 0x100 } else { id(2, k - 1) }),
            3 => Some(0xa02),
            10 if gallery => (k != 1).then_some(0xa01),
            10 => (k != 0).then_some(0xa00),
            _ => None,
        },
        Arrow::Down => match g {
            0 => (k < keys.down_cells && on(k + 3)).then_some(k + 3),
            1 => (k == 0).then_some(0x200),
            2 => Some(if k == keys.last_page {
                0x101
            } else {
                id(2, k + 1)
            }),
            10 => Some(if k == 2 { 0x300 } else { 0xa02 }),
            _ => None,
        },
        Arrow::Left => match g {
            0 if k % 3 == 0 => Some(if gallery { 0xa01 } else { 0xa00 }),
            0 => Some(k - 1),
            1 if k > 1 => None,
            1 | 2 => Some(left_cell()),
            _ => None,
        },
        Arrow::Right => match g {
            0 if k % 3 == 2 => Some(0x200),
            0 => on(k + 1).then_some(k + 1),
            3 | 10 => Some(0),
            _ => None,
        },
    }
}

/// The grid of a CG entry: four columns and three rows, its arrows and
/// back below.
fn grid(at: i32, key: Arrow, on: &dyn Fn(i32) -> bool) -> Option<i32> {
    if at == -1 {
        return Some(0);
    }
    let (g, k) = (at >> 8, at & 0xff);
    match key {
        Arrow::Up => match g {
            0 => (k > 3).then_some(k - 4),
            1 | 3 => (0..12).rev().find(|&i| on(i)),
            _ => None,
        },
        Arrow::Down => match g {
            0 if k < 10 && on(k + 4) => Some(k + 4),
            0 => Some(0x100),
            _ => None,
        },
        Arrow::Left => match g {
            0 => (k % 4 != 0).then_some(k - 1),
            1 => (k == 1).then_some(0x100),
            3 => Some(0x101),
            _ => None,
        },
        Arrow::Right => match g {
            0 => (k % 4 != 3 && on(k + 1)).then_some(k + 1),
            1 if k == 0 => Some(0x101),
            1 if k == 1 => Some(0x300),
            _ => None,
        },
    }
}

/// Music mode: eight rows, the arrows and the volume to their right.
fn music(at: i32, key: Arrow) -> Move {
    let to = Move::To;
    let (g, k) = (at / 256, at % 256);
    match key {
        Arrow::Up if at == -1 => to(0x100),
        Arrow::Up => match g {
            0 if k != 0 => to(k - 1),
            1 if k == 1 => to(0x100),
            2 => to(7),
            3 => to(0xa01),
            10 if k == 1 => to(0xa00),
            _ => Move::Stay,
        },
        Arrow::Down if at == -1 => to(0),
        Arrow::Down => match g {
            0 if k == 7 => Move::ScrollDown,
            0 => to(k + 1),
            1 if k == 0 => to(0x101),
            10 if k == 0 => to(0xa01),
            10 if k == 1 => to(0x300),
            _ => Move::Stay,
        },
        // None counts as cell 0 here (the original's id / 256).
        Arrow::Left => match g {
            0 => to(0xa00),
            1 => to(0),
            2 => to(0x300),
            _ => Move::Stay,
        },
        Arrow::Right => match g {
            0 => to(0x100),
            3 | 10 => to(0),
            _ => Move::Stay,
        },
    }
}

/// The session's ids of a CG entry's grid, from the original's.
pub(crate) fn from_view(id: i32) -> i32 {
    match id {
        0x100 => ids::VIEW_PREVIOUS,
        0x101 => ids::VIEW_NEXT,
        0x300 => ids::VIEW_BACK,
        i => ids::VIEW_CELL + i,
    }
}

/// The original's ids of a CG entry's grid.
pub fn to_view(id: i32) -> i32 {
    match id {
        ids::VIEW_PREVIOUS => 0x100,
        ids::VIEW_NEXT => 0x101,
        ids::VIEW_BACK => 0x300,
        i if i >= ids::VIEW_CELL => i - ids::VIEW_CELL,
        i => i,
    }
}

/// Middle of a button.
pub fn centre(areas: &[Area], o: &Omake, id: i32) -> Option<(i32, i32)> {
    if let Some(v) = &o.view {
        let (l, t, r, b) = omake::view_rect(o.t, v, id)?;
        return Some(((l + r) / 2, (t + b) / 2));
    }
    let a = areas.iter().find(|a| a.id == id)?;
    Some(((a.left + a.right) / 2, (a.top + a.bottom) / 2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cg_mode() {
        let all = |_| true;
        let o = Omake::default();
        let k = |at, key| arrow(Extras::Gallery, &o, at, key, &all);
        assert_eq!(k(-1, Arrow::Up), Move::To(0));
        assert_eq!(k(4, Arrow::Up), Move::To(1));
        assert_eq!(k(3, Arrow::Left), Move::To(0xa01));
        assert_eq!(k(5, Arrow::Right), Move::To(0x200));
        assert_eq!(k(0x207, Arrow::Down), Move::To(0x101));
        assert_eq!(k(0x101, Arrow::Up), Move::To(0x207));
        // Casablanca has 3x3 cells and five pages; up from the next arrow
        // goes nowhere there, in scene mode it goes to the last page.
        let c = Omake::new(&omake::CASABLANCA);
        let kc = |at, key| arrow(Extras::Gallery, &c, at, key, &all);
        assert_eq!(kc(0x101, Arrow::Up), Move::Stay);
        assert_eq!(kc(0x204, Arrow::Down), Move::To(0x101));
        assert_eq!(kc(5, Arrow::Down), Move::To(8));
        assert_eq!(kc(6, Arrow::Down), Move::Stay);
        let sc = |at, key| arrow(Extras::Scenes, &c, at, key, &all);
        assert_eq!(sc(0x101, Arrow::Up), Move::To(0x202));
        assert_eq!(sc(0x202, Arrow::Down), Move::To(0x101));
        assert_eq!(sc(2, Arrow::Down), Move::To(5));
        assert_eq!(sc(3, Arrow::Down), Move::Stay);
        assert_eq!(k(0xa02, Arrow::Down), Move::To(0x300));
        let s = |at, key| arrow(Extras::Scenes, &o, at, key, &all);
        assert_eq!(s(0x205, Arrow::Down), Move::To(0x101));
        assert_eq!(s(0, Arrow::Left), Move::To(0xa00));
    }

    #[test]
    fn music_and_grid() {
        let o = Omake::default();
        let m = |at, key| arrow(Extras::Music, &o, at, key, &|_| true);
        assert_eq!(m(7, Arrow::Down), Move::ScrollDown);
        assert_eq!(m(2, Arrow::Right), Move::To(0x100));
        assert_eq!(grid(5, Arrow::Down, &|i| i < 7), Some(0x100));
        assert_eq!(grid(0x300, Arrow::Up, &|i| i < 7), Some(6));
    }
}

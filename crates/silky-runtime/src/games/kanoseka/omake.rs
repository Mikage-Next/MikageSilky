//! The extras of 缶詰少女ノ終末世界, read from its executable. The flow, the
//! grid of an entry's pictures and the full pictures are
//! [`apeiria`](crate::games::apeiria::omake)'s; the three pages and the arrow
//! keys are laid out their own way.
//!
//! Each page is its background with the bar along the bottom; CG and scene
//! mode show their own completion in large figures in the header. There is no
//! line of help. CG mode has twelve entries a page, scene mode six, and the
//! music mode five rows of its thirty tracks.

use std::sync::Arc;

use silky_format::akb::Image;

use crate::assets::Assets;
use crate::canvas::Canvas;
use crate::games::apeiria::keys::{from_view, Arrow, Move};
use crate::games::apeiria::omake::{
    cg_percent, entry_pictures, first_seen, ids, item, mode_open, part, scene_percent, scene_seen,
    st, track_heard, view_cell, view_count, view_pages, Counter, Digits, Draw, Figure, Grid, Look,
    MusicLook, Omake, Own, Percents, View,
};
use crate::ui::Ui;
use crate::{Extras, Result};

/// The mode buttons of a page, in the order of their ids.
const KINDS: [Extras; 3] = [Extras::Gallery, Extras::Scenes, Extras::Music];
/// The bar along the bottom: place on the sheets, on screen, and size.
const BAR: ((u32, u32), (i32, i32), (u32, u32)) = ((0, 855), (0, 655), (1280, 65));
/// Sheet x of the back button on each mode's sheet, and the y of its (and
/// the arrows' and page buttons') first state row.
const BACK_X: [u32; 3] = [1268, 1346, 779];
/// The back button's first state row on each sheet: music mode's sheet
/// keeps its back button in the top rows.
const BACK_ROWS: [u32; 3] = [104, 104, 0];
const ROWS_Y: u32 = 104;
/// The completion in the header: the per cent sign's sheet and screen place.
const SIGN: ((u32, u32), (i32, i32)) = ((1194, 0), (1019, 98));

/// CG mode: cells in four columns, their frames on the sheet (x, then the y of
/// each look), thumbnails set in by `INSET`.
const COLUMNS: usize = 4;
const CARD: (u32, u32) = (234, 134);
const THUMB: (u32, u32) = (228, 128);
const INSET: i32 = 3;
const FRAMES: u32 = 474;
const SEEN_Y: u32 = 104;
const HOVER_Y: u32 = 238;
const PRESSED_Y: u32 = 372;
const LOCKED_Y: u32 = 506;
/// Figures of a cell's count and of the grid's pages.
const LARGE: Digits = Digits {
    src: (474, 77),
    size: (28, 27),
};
const SMALL: Digits = Digits {
    src: (782, 77),
    size: (23, 23),
};
const SLASH: (u32, u32) = (754, 77);
/// Page buttons a row of the sheet's block holds.
const PAGE_BLOCK: usize = 5;

/// Scene mode: cells in three columns, their thumbnails, frames and the page
/// arrows and buttons on its sheet.
const SCENE_COLUMNS: usize = 3;
const SCENE_CARD: (u32, u32) = (312, 178);
const SCENE_THUMB: (u32, u32) = (306, 172);
const SCENE_HOVER_Y: u32 = 282;
const SCENE_PRESSED_Y: u32 = 460;
const SCENE_LOCKED_Y: u32 = 638;
const SCENE_ARROWS: [u32; 2] = [1186, 1266];
const SCENE_PAGE_SRC: u32 = 786;

/// Music mode: tracks a row of the list's sheet, the thumb's x, and the
/// volume strip that is cleared before it is drawn.
const LIST_COLUMNS: usize = 2;
const THUMB_X: i32 = 1152;

pub static LOOK: Look = Look {
    frames: FRAMES,
    mode: (158, 129),
    modes: [(2, 196), (2, 328), (2, 460)],
    back: (BACK_X[0], (48, 48), (1165, 664)),
    percent: Percents {
        digit: (72, 77),
        music_src: (474, 0),
        other_src: (474, 0),
        sign: (72, 77),
        y: 98,
        step: 55,
        xs: [(961, 1019); 3],
    },
    previous_src: (1108, ROWS_Y),
    next_src: (1188, ROWS_Y),
    arrow: (80, 56),
    arrow_x: 1148,
    page_src: 708,
    page_button: (80, 42),
    page_block: PAGE_BLOCK,
    page_x: 1148,
    page_step: 46,
    counter: Counter::Pair,
    grid: Grid {
        dim: 0xcb,
        // The original copies a piece of the sheet that is empty.
        bar: ((0, 661), (0, 655), (0, 0)),
        pitch: 239,
        pitch_y: 139,
        card: CARD,
        previous: (381, 658, 436, 716),
        next: (862, 658, 917, 716),
        back: (1165, 664, 1213, 712),
        previous_src: (1316, ROWS_Y),
        next_src: (1370, ROWS_Y),
        arrow: (55, 58),
        page: Figure {
            digits: LARGE,
            tens: 597,
            ones: 620,
            y: 667,
        },
        pages: Figure {
            digits: SMALL,
            tens: 651,
            ones: 669,
            y: 679,
        },
        slash: (SLASH, (28, 27), (637, 671)),
    },
    music: MusicLook {
        rows: 5,
        list: "musicmode_list.akb",
        row: (812, 56),
        row_at: (228, 197),
        row_step: (0, 70),
        column: ((903, 0), (82, 276), (1149, 250)),
        up: ((619, 0), (1150, 185)),
        down: ((699, 0), (1150, 535)),
        arrow: (80, 56),
        thumb: (827, (76, 54), (THUMB_X, 253)),
        travel: 216,
        drag_from: 280,
        bar: ((0, 516), (768, 558), (274, 35)),
        fill: ((0, 551), (768, 558)),
        width: 270.0,
        round: true,
        knob: ((274, 516), (0, 36), (25, 36), (757, 558)),
        volume_from: 769,
    },
    own_input: true,
    hint: None,
    own: Some(Own {
        draw,
        keys,
        // ev67_01.
        white_row: 523,
    }),
};

fn sheet_of(kind: Extras) -> (&'static str, &'static str, usize) {
    match kind {
        Extras::Gallery => ("cgmode_bg.akb", "cgmode_p.akb", 0),
        Extras::Scenes => ("scenemode_bg.akb", "scenemode_p.akb", 1),
        Extras::Music => ("musicmode_bg.akb", "musicmode_p.akb", 2),
    }
}

fn draw(canvas: &mut Canvas, assets: &mut Assets, ui: &Ui, d: &Draw) -> Result<()> {
    let (bg, sheet, mode) = sheet_of(d.kind);
    canvas.draw(&assets.image(bg)?, 0, 0, false);
    let sheet = assets.image(sheet)?;
    let (src, at, size) = BAR;
    part(canvas, &sheet, src, at, size);
    match d.kind {
        Extras::Gallery => draw_cg(canvas, assets, &sheet, ui, d)?,
        Extras::Scenes => draw_scenes(canvas, assets, &sheet, ui, d)?,
        Extras::Music => draw_music(canvas, assets, &sheet, ui, d)?,
    }
    draw_modes(canvas, &sheet, ui, d, mode);
    match d.kind {
        Extras::Gallery => draw_percent(canvas, &sheet, cg_percent(d.omake.t, d.bytes)),
        Extras::Scenes => draw_percent(canvas, &sheet, scene_percent(d.omake.t, d.bytes)),
        Extras::Music => {}
    }
    if let Some(v) = &d.omake.view {
        draw_grid(canvas, assets, &sheet, ui, d, v)?;
    }
    Ok(())
}

/// The three mode buttons (the current one pressed) and back.
fn draw_modes(canvas: &mut Canvas, sheet: &Arc<Image>, ui: &Ui, d: &Draw, mode: usize) {
    let (w, h) = LOOK.mode;
    for (k, kind) in KINDS.into_iter().enumerate() {
        let row = if kind == d.kind {
            2
        } else {
            st(ui, ids::MODE + k as i32, mode_open(d.bytes, kind))
        };
        part(
            canvas,
            sheet,
            (w * k as u32, h * row),
            LOOK.modes[k],
            (w, h),
        );
    }
    let (_, size, at) = LOOK.back;
    let src = (
        BACK_X[mode],
        BACK_ROWS[mode] + size.1 * st(ui, ids::BACK, true),
    );
    part(canvas, sheet, src, at, size);
}

/// Where the figures of a completion go: digit and left, from the last.
fn percent_figures(mut v: u32) -> Vec<(u32, i32)> {
    let p = &LOOK.percent;
    let mut x = p.xs[0].0;
    let mut out = Vec::new();
    loop {
        out.push((v % 10, x));
        v /= 10;
        x -= p.step;
        if v == 0 {
            return out;
        }
    }
}

fn draw_percent(canvas: &mut Canvas, sheet: &Arc<Image>, value: u32) {
    let p = &LOOK.percent;
    part(canvas, sheet, SIGN.0, SIGN.1, p.sign);
    for (n, x) in percent_figures(value) {
        let src = (p.other_src.0 + p.digit.0 * n, p.other_src.1);
        part(canvas, sheet, src, (x, p.y), p.digit);
    }
}

fn figure(canvas: &mut Canvas, sheet: &Arc<Image>, d: Digits, n: usize, at: (i32, i32)) {
    let src = (d.src.0 + d.size.0 * (n % 10) as u32, d.src.1);
    part(canvas, sheet, src, at, d.size);
}

/// How many pictures of a cell at (x, y) are seen, of how many.
fn draw_count(
    canvas: &mut Canvas,
    sheet: &Arc<Image>,
    (x, y): (i32, i32),
    seen: usize,
    count: usize,
) {
    if seen > 9 {
        figure(canvas, sheet, LARGE, seen / 10, (x + 133, y + 95));
    }
    figure(canvas, sheet, LARGE, seen, (x + 156, y + 98));
    part(canvas, sheet, SLASH, (x + 173, y + 99), LARGE.size);
    let all: &[usize] = &if count > 9 {
        vec![count / 10, count]
    } else {
        vec![count]
    };
    for (k, &n) in all.iter().enumerate() {
        figure(canvas, sheet, SMALL, n, (x + 187 + 18 * k as i32, y + 107));
    }
}

/// Where cell `i` of a CG or scene page goes.
fn cell(d: &Draw, i: usize) -> (i32, i32) {
    let (l, columns) = match d.kind {
        Extras::Scenes => (&d.omake.t.scene, SCENE_COLUMNS),
        _ => (&d.omake.t.cg, COLUMNS),
    };
    let (x, y, dx, dy) = l.cell;
    (x + dx * (i % columns) as i32, y + dy * (i / columns) as i32)
}

/// The hover or pressed frame of a button's state.
fn lit(ui: &Ui, id: i32, hover: u32, pressed: u32) -> Option<u32> {
    match st(ui, id, true) {
        1 => Some(hover),
        2 => Some(pressed),
        _ => None,
    }
}

/// Page arrows and page buttons on the right: `arrows` are their sheet
/// columns, `pages_x` the first page button's.
fn draw_pages(
    canvas: &mut Canvas,
    sheet: &Arc<Image>,
    ui: &Ui,
    d: &Draw,
    arrows: [u32; 2],
    pages_x: u32,
) {
    let l = match d.kind {
        Extras::Scenes => &d.omake.t.scene,
        _ => &d.omake.t.cg,
    };
    let (pages, (previous_y, next_y, first_y)) = (l.pages, l.arrows);
    let (w, h) = LOOK.arrow;
    for (at_end, id, x, y) in [
        (d.page == 0, ids::PREVIOUS, arrows[0], previous_y),
        (d.page + 1 == pages, ids::NEXT, arrows[1], next_y),
    ] {
        let state = if at_end { 3 } else { st(ui, id, true) };
        let src = (x, ROWS_Y + h * state);
        part(canvas, sheet, src, (LOOK.arrow_x, y), (w, h));
    }
    let (w, h) = LOOK.page_button;
    for p in 0..pages {
        let id = ids::PAGE + p as i32;
        let row = if p == d.page { 2 } else { st(ui, id, true) };
        let row = row + 4 * (p / PAGE_BLOCK) as u32;
        part(
            canvas,
            sheet,
            (pages_x + w * (p % PAGE_BLOCK) as u32, ROWS_Y + h * row),
            (LOOK.page_x, first_y + LOOK.page_step * p as i32),
            (w, h),
        );
    }
}

/// Tile `k` of a strip or atlas of thumbnails, four a row.
fn tile(k: usize) -> (u32, u32) {
    (
        (k % COLUMNS) as u32 * THUMB.0,
        (k / COLUMNS) as u32 * THUMB.1,
    )
}

fn draw_cg(
    canvas: &mut Canvas,
    assets: &mut Assets,
    sheet: &Arc<Image>,
    ui: &Ui,
    d: &Draw,
) -> Result<()> {
    let t = d.omake.t;
    // The page's atlas of first pictures.
    let atlas = assets.image(&format!("cgmode_thm{:02}.akb", d.page)).ok();
    for i in 0..t.cg.cells {
        let Some(entry) = item(t, Extras::Gallery, d.page, 0, i) else {
            continue;
        };
        let (x, y) = cell(d, i);
        let Some(first) = first_seen(t, d.bytes, entry) else {
            part(canvas, sheet, (FRAMES, LOCKED_Y), (x, y), CARD);
            continue;
        };
        part(canvas, sheet, (FRAMES, SEEN_Y), (x, y), CARD);
        let at = (x + INSET, y + INSET);
        if first == 0 {
            if let Some(a) = &atlas {
                part(canvas, a, tile(i), at, THUMB);
            }
        } else if let Ok(strip) = assets.image(&format!("{}.akb", t.cg_entries[entry].2)) {
            part(canvas, &strip, tile(first), at, THUMB);
        }
        let count = t.cg_entries[entry].1;
        if count > 1 {
            let seen = entry_pictures(t, entry)
                .filter(|&p| t.row_seen(d.bytes, p))
                .count();
            draw_count(canvas, sheet, (x, y), seen, count);
        }
        if d.omake.view.is_none() {
            if let Some(v) = lit(ui, i as i32, HOVER_Y, PRESSED_Y) {
                part(canvas, sheet, (FRAMES, v), (x, y), CARD);
            }
        }
    }
    draw_pages(
        canvas,
        sheet,
        ui,
        d,
        [LOOK.previous_src.0, LOOK.next_src.0],
        LOOK.page_src,
    );
    Ok(())
}

fn draw_scenes(
    canvas: &mut Canvas,
    assets: &mut Assets,
    sheet: &Arc<Image>,
    ui: &Ui,
    d: &Draw,
) -> Result<()> {
    let t = d.omake.t;
    let thumbs = assets.image("scene_thumb.akb").ok();
    let (tw, th) = SCENE_THUMB;
    for i in 0..t.scene.cells {
        let Some(scene) = item(t, Extras::Scenes, d.page, 0, i) else {
            continue;
        };
        let (x, y) = cell(d, i);
        if !scene_seen(t, d.bytes, scene) {
            part(canvas, sheet, (FRAMES, SCENE_LOCKED_Y), (x, y), SCENE_CARD);
            continue;
        }
        part(canvas, sheet, (FRAMES, SEEN_Y), (x, y), SCENE_CARD);
        let at = (x + INSET, y + INSET);
        match d.omake.preview.filter(|p| p.0 == scene) {
            Some((_, since)) => {
                let strip = assets.image(&format!("scene_thumb{scene:02}.akb"))?;
                let ms = d.clock.saturating_sub(since);
                let (current, next, alpha) = slide(ms, u64::from(t.scene_frames[scene].max(1)));
                part(canvas, &strip, (current * tw, 0), at, SCENE_THUMB);
                if alpha > 0 {
                    let src = (next * tw, 0, tw, th);
                    canvas.draw_part(&strip, src, at.0, at.1, false, alpha);
                }
            }
            None => {
                if let Some(a) = &thumbs {
                    // Three scenes a row of the sheet.
                    let src = (
                        (scene % SCENE_COLUMNS) as u32 * tw,
                        (scene / SCENE_COLUMNS) as u32 * th,
                    );
                    part(canvas, a, src, at, SCENE_THUMB);
                }
            }
        }
        if let Some(v) = lit(ui, i as i32, SCENE_HOVER_Y, SCENE_PRESSED_Y) {
            part(canvas, sheet, (FRAMES, v), (x, y), SCENE_CARD);
        }
    }
    draw_pages(canvas, sheet, ui, d, SCENE_ARROWS, SCENE_PAGE_SRC);
    Ok(())
}

/// The slide show `ms` after the pointer came: each of `n` pictures holds a
/// second, then fades into the next over a second; the show starts half a
/// second in. The picture, the next and how far it is in.
fn slide(ms: u64, n: u64) -> (u32, u32, u8) {
    let t = ms + 500;
    let (k, r) = (t / 2000, t % 2000);
    let alpha = (r.saturating_sub(1000) * 255 / 1000).min(255) as u8;
    ((k % n) as u32, ((k + 1) % n) as u32, alpha)
}

/// Sheet place of a track's row in a state.
fn row_src(track: usize, state: u32) -> (u32, u32) {
    let (w, h) = LOOK.music.row;
    (
        (track % LIST_COLUMNS) as u32 * w,
        (state + 4 * (track / LIST_COLUMNS) as u32) * h,
    )
}

fn draw_music(
    canvas: &mut Canvas,
    assets: &mut Assets,
    sheet: &Arc<Image>,
    ui: &Ui,
    d: &Draw,
) -> Result<()> {
    let t = d.omake.t;
    let m = &LOOK.music;
    let (src, size, at) = m.column;
    part(canvas, sheet, src, at, size);
    let (volume, on) = d.volume;
    let (src, at, size) = m.bar;
    part(canvas, sheet, src, at, size);
    if on {
        let w = (volume.clamp(0.0, 1.0) * m.width).round() as u32;
        let (src, at) = m.fill;
        part(canvas, sheet, src, at, (w, m.bar.2 .1));
        let state = if d.omake.dragging_volume {
            2
        } else {
            st(ui, ids::VOLUME, true).min(1)
        };
        let ((sx, sy), (_, step), size, (x, y)) = m.knob;
        part(
            canvas,
            sheet,
            (sx, sy + step * state),
            (x + w as i32, y),
            size,
        );
    }
    for (at_end, id, ((sx, _), at)) in [
        (d.scroll == 0, ids::PREVIOUS, m.up),
        (d.scroll == t.max_scroll(), ids::NEXT, m.down),
    ] {
        let state = if at_end { 3 } else { st(ui, id, true) };
        part(canvas, sheet, (sx, m.arrow.1 * state), at, m.arrow);
    }
    let thumb = if d.omake.dragging_scroll {
        2
    } else {
        st(ui, ids::SCROLL, true).min(1)
    };
    let (sx, size, (x, _)) = m.thumb;
    let at = (x, thumb_top(d.scroll, t.max_scroll()));
    part(canvas, sheet, (sx, size.1 * thumb), at, size);
    let list = assets.image(m.list)?;
    for i in 0..m.rows {
        let Some(track) = item(t, Extras::Music, 0, d.scroll, i) else {
            continue;
        };
        let state = if !track_heard(t, d.bytes, track) {
            3
        } else if d.playing == Some(track) {
            2
        } else {
            st(ui, i as i32, true).min(2)
        };
        let at = (m.row_at.0, m.row_at.1 + m.row_step.1 * i as i32);
        part(canvas, &list, row_src(track, state), at, m.row);
    }
    Ok(())
}

/// Top of the scroll thumb at a first row.
fn thumb_top(scroll: usize, max: usize) -> i32 {
    let m = &LOOK.music;
    m.thumb.2 .1 + scroll as i32 * m.travel / max as i32
}

/// The grid of an entry's pictures over its dimmed page.
fn draw_grid(
    canvas: &mut Canvas,
    assets: &mut Assets,
    sheet: &Arc<Image>,
    ui: &Ui,
    d: &Draw,
    v: &View,
) -> Result<()> {
    let t = d.omake.t;
    let g = &LOOK.grid;
    canvas.fill(0, 0, 1280, 720, [0, 0, 0, g.dim]);
    let (first, _, name) = t.cg_entries[v.entry];
    let strip = assets.image(&format!("{name}.akb")).ok();
    let n = view_count(t, v);
    for i in 0..n {
        let k = v.page * (COLUMNS * 3) + i;
        let (x, y) = view_cell(t, i, n);
        if !t.row_seen(d.bytes, first + k) {
            part(canvas, sheet, (FRAMES, LOCKED_Y), (x, y), CARD);
            continue;
        }
        part(canvas, sheet, (FRAMES, SEEN_Y), (x, y), CARD);
        if let Some(s) = &strip {
            part(canvas, s, tile(k), (x + INSET, y + INSET), THUMB);
        }
        if let Some(src) = lit(ui, ids::VIEW_CELL + i as i32, HOVER_Y, PRESSED_Y) {
            part(canvas, sheet, (FRAMES, src), (x, y), CARD);
        }
    }
    let pages = view_pages(t, v.entry);
    if pages > 1 {
        for (at_end, id, (sx, sy), r) in [
            (v.page == 0, ids::VIEW_PREVIOUS, g.previous_src, g.previous),
            (v.page + 1 == pages, ids::VIEW_NEXT, g.next_src, g.next),
        ] {
            let state = if at_end { 3 } else { st(ui, id, true) };
            let src = (sx, sy + g.arrow.1 * state);
            part(canvas, sheet, src, (r.0, r.1), g.arrow);
        }
        for (f, value) in [(&g.page, v.page + 1), (&g.pages, pages)] {
            if value > 9 {
                figure(canvas, sheet, f.digits, value / 10, (f.tens, f.y));
            }
            figure(canvas, sheet, f.digits, value, (f.ones, f.y));
        }
        let (src, size, at) = g.slash;
        part(canvas, sheet, src, at, size);
    }
    let (_, size, at) = LOOK.back;
    let src = (BACK_X[0], ROWS_Y + size.1 * st(ui, ids::VIEW_BACK, true));
    part(canvas, sheet, src, at, size);
    Ok(())
}

/// Original ids of the buttons the keys go to.
const PREVIOUS: i32 = 0x100;
const NEXT: i32 = 0x101;
const PAGE: i32 = 0x200;
const VOLUME: i32 = 0x200;
const BACK: i32 = 0x300;
const CG: i32 = 0xa00;
const SCENE: i32 = 0xa01;
const MUSIC: i32 = 0xa02;

/// The move from button `at` (original ids, -1 for none); `on` says whether
/// cell `i` holds something that can be opened.
fn keys(kind: Extras, o: &Omake, at: i32, key: Arrow, on: &dyn Fn(i32) -> bool) -> Move {
    if let Some(v) = &o.view {
        if v.picture.is_some() {
            return match key {
                Arrow::Left => Move::Picture { next: false },
                Arrow::Right => Move::Picture { next: true },
                _ => Move::Stay,
            };
        }
        return grid_keys(at, key, view_pages(o.t, v.entry) == 1, on)
            .map_or(Move::Stay, |to| Move::To(from_view(to)));
    }
    let to = match kind {
        Extras::Gallery => cg_keys(at, key, on),
        Extras::Scenes => scene_keys(at, key, on),
        Extras::Music => return music_keys(at, key),
    };
    to.map_or(Move::Stay, Move::To)
}

/// CG mode: four columns and three rows, seven page buttons.
fn cg_keys(at: i32, key: Arrow, on: &dyn Fn(i32) -> bool) -> Option<i32> {
    const LAST: i32 = 6;
    if at == -1 {
        return Some(0);
    }
    let (g, k) = (at >> 8, at & 0xff);
    match key {
        Arrow::Up => match at {
            4..=11 => Some(at - 4),
            NEXT => Some(PAGE + LAST),
            PAGE => Some(PREVIOUS),
            _ if g == 2 => Some(at - 1),
            BACK => Some(NEXT),
            MUSIC => Some(SCENE),
            _ => None,
        },
        Arrow::Down => match g {
            0 if k < 8 => on(k + 4).then_some(k + 4),
            0 => Some(BACK),
            1 if k == 0 => Some(PAGE),
            1 => Some(BACK),
            2 if k == LAST => Some(NEXT),
            2 => Some(at + 1),
            10 if k < 2 => Some(at + 1),
            _ => None,
        },
        Arrow::Left => match g {
            0 if k % 4 == 0 => Some(SCENE),
            0 => Some(k - 1),
            1 | 2 => Some(if on(3) { 3 } else { 1 }),
            _ => None,
        },
        Arrow::Right => match g {
            0 if k % 4 == 3 => Some(PAGE),
            0 => on(k + 1).then_some(k + 1),
            3 | 10 => Some(0),
            _ => None,
        },
    }
}

/// Scene mode: three columns and two rows, two page buttons.
fn scene_keys(at: i32, key: Arrow, on: &dyn Fn(i32) -> bool) -> Option<i32> {
    if at == -1 {
        return Some(0);
    }
    let (g, k) = (at >> 8, at & 0xff);
    match key {
        Arrow::Up => match at {
            3..=5 => Some(at - 3),
            NEXT => Some(PAGE + 1),
            _ if at == PAGE + 1 => Some(PAGE),
            PAGE => Some(PREVIOUS),
            BACK => Some(NEXT),
            SCENE | MUSIC => Some(CG),
            _ => None,
        },
        Arrow::Down => match at {
            0..=2 => on(at + 3).then_some(at + 3),
            PREVIOUS => Some(PAGE),
            NEXT => Some(BACK),
            PAGE => Some(PAGE + 1),
            _ if at == PAGE + 1 => Some(NEXT),
            CG | SCENE => Some(MUSIC),
            _ => None,
        },
        Arrow::Left => match g {
            0 if k % 3 == 0 => Some(CG),
            0 => Some(k - 1),
            1 | 2 => Some(if on(2) { 2 } else { 1 }),
            _ => None,
        },
        Arrow::Right => match g {
            0 if k % 3 == 2 => Some(PAGE),
            0 => on(k + 1).then_some(k + 1),
            3 | 10 => Some(0),
            _ => None,
        },
    }
}

/// Music mode: five rows, the arrows and the volume.
fn music_keys(at: i32, key: Arrow) -> Move {
    let to = Move::To;
    match key {
        Arrow::Up => match at {
            -1 => to(PREVIOUS),
            1..=4 => to(at - 1),
            NEXT => to(PREVIOUS),
            VOLUME => to(4),
            BACK => to(NEXT),
            SCENE => to(CG),
            _ => Move::Stay,
        },
        Arrow::Down => match at {
            -1 => to(0),
            0..=3 => to(at + 1),
            4 => Move::Knob,
            PREVIOUS => to(NEXT),
            NEXT => to(BACK),
            CG => to(SCENE),
            _ => Move::Stay,
        },
        Arrow::Left => match at {
            -1 | PREVIOUS | NEXT | 0x102 => to(0),
            0..=4 | VOLUME => to(CG),
            BACK => to(SCENE),
            _ => Move::Stay,
        },
        Arrow::Right => match at {
            -1 | CG..=MUSIC => to(0),
            0..=4 => to(PREVIOUS),
            VOLUME => to(NEXT),
            _ => Move::Stay,
        },
    }
}

/// The grid of an entry: four columns, its page arrows and back below.
fn grid_keys(at: i32, key: Arrow, one_page: bool, on: &dyn Fn(i32) -> bool) -> Option<i32> {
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
            0 if k < 8 && on(k + 4) => Some(k + 4),
            0 => Some(if one_page { BACK } else { PREVIOUS }),
            _ => None,
        },
        Arrow::Left => match at {
            NEXT => Some(PREVIOUS),
            BACK => Some(NEXT),
            _ if g == 0 && k % 4 != 0 => Some(k - 1),
            _ => None,
        },
        Arrow::Right => match at {
            PREVIOUS => Some(NEXT),
            NEXT => Some(BACK),
            _ if g == 0 && k % 4 != 3 => on(k + 1).then_some(k + 1),
            _ => None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::apeiria::omake::{scroll_at, volume_at};
    use crate::games::kanoseka::tables::TABLES;

    #[test]
    fn the_tables() {
        assert_eq!(TABLES.cg_entries.len(), 80);
        assert_eq!(TABLES.cg_images.len(), 647);
        assert_eq!(TABLES.cg_images[523], ["ev67_01"]);
        let pictures: usize = TABLES.cg_entries.iter().map(|e| e.1).sum();
        assert_eq!(pictures, 647);
    }

    #[test]
    fn the_completion_figures() {
        assert_eq!(percent_figures(0), [(0, 961)]);
        assert_eq!(percent_figures(100), [(0, 961), (0, 906), (1, 851)]);
    }

    #[test]
    fn the_music_bars() {
        assert_eq!(volume_at(&TABLES, 769), 0.0);
        assert_eq!(volume_at(&TABLES, 1039), 1.0);
        assert_eq!(scroll_at(&TABLES, 0), 0);
        assert_eq!(scroll_at(&TABLES, 280 + 216), 25);
        assert_eq!(TABLES.max_scroll(), 25);
        assert_eq!((thumb_top(0, 25), thumb_top(25, 25)), (253, 469));
        assert_eq!(row_src(29, 3), (812, 59 * 56));
    }

    #[test]
    fn the_slide_show() {
        assert_eq!(slide(0, 3), (0, 1, 0));
        assert_eq!(slide(1000, 3), (0, 1, 127));
        assert_eq!(slide(1500, 3), (1, 2, 0));
        assert_eq!(slide(5500, 3), (0, 1, 0));
    }

    #[test]
    fn arrow_keys() {
        let all = |_| true;
        assert_eq!(cg_keys(NEXT, Arrow::Up, &all), Some(0x206));
        assert_eq!(cg_keys(9, Arrow::Down, &all), Some(BACK));
        assert_eq!(cg_keys(8, Arrow::Left, &all), Some(SCENE));
        assert_eq!(cg_keys(MUSIC, Arrow::Down, &all), None);
        assert_eq!(scene_keys(4, Arrow::Down, &all), None);
        assert_eq!(scene_keys(2, Arrow::Right, &all), Some(PAGE));
        assert_eq!(music_keys(4, Arrow::Down), Move::Knob);
        assert_eq!(music_keys(BACK, Arrow::Up), Move::To(NEXT));
        assert_eq!(grid_keys(NEXT, Arrow::Right, false, &all), Some(BACK));
        assert_eq!(grid_keys(5, Arrow::Down, true, &|i| i < 8), Some(BACK));
    }
}

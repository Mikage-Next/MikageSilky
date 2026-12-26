//! The pictures 缶詰少女ノ終末世界's effects work out pixel by pixel: static,
//! the spiral, the text reveals and the piles of photographs.
//!
//! Each [`KanoLook`] holds only the numbers of one frame; the picture is made
//! from them when it is drawn, so that stepping the effects costs nothing and
//! a frame that is not drawn is not worked out.

use std::collections::HashMap;
use std::sync::Arc;

use silky_format::akb::Image;

use crate::assets::Assets;
use crate::games::apeiria::effects::rastered;
use crate::games::apeiria::mail::wipe_level;

const W: usize = 1280;
const H: usize = 720;

/// The noise pictures of the colour waves (1328 x 720), the ragged mask of
/// the photographs and the flames.
pub const NOISE: &str = "eff00.akb";
const MASK: &str = "eff05.akb";
const KEY: [u8; 3] = [0, 255, 0];
/// The screen's column 0 is this column of the wavering noise.
pub const NOISE_SHIFT: usize = 24;
/// The waves of the noise: pixels at most, and degrees from row to row.
pub const WAVE: (f32, f32) = (24.0, 1.0);
/// The glitch of `Game.1002` sub 5: pixels, degrees per row and phase.
const GLITCH: (f32, f32, f32) = (80.0, 20.0, 1.0);

/// Photographs of `Game.1001` type 15.
pub const PHOTOS: [&str; 28] = [
    "ev02_01", "ev03_01", "ev05_01", "ev09_01", "ev10_01", "ev12_01", "ev13_01", "ev14_01",
    "ev16_01", "ev17_01", "ev18_01", "ev19_01", "ev21_01", "ev22_01", "ev29_01", "ev32_01",
    "ev45_01", "ev46_01", "ev47_01", "ev50_01", "ev53_01", "ev54_01", "ev56_01", "ev60_01",
    "ev64_01", "ev65_01", "ev66_01", "ev67_04",
];
/// Backgrounds of `Game.1002` sub 6.
pub const PLACES: [&str; 16] = [
    "bg01_06", "bg03", "bg04c", "bg02", "bg21d", "bg22_01", "bg16c", "bg24c", "bg08", "bg18",
    "bg05c", "bg23_01", "bg11", "bg19", "bg15a", "bg13",
];
/// Each photograph lies up to 100 pixels off the screen's place.
const SCATTER: (u32, i32) = (200, 100);
/// A pile that is drawn late catches up with this many photographs at most.
const CATCH_UP: u32 = 8;

/// `COPAnime`: frames of the strip wipe and frames from line to line.
pub const STRIP: i32 = 128;
pub const PERIOD: i32 = 168;
/// Frames of the four texts (`Game.1002` sub 0 with 0, 1 and 2, and sub 8).
pub const TEXT_FRAMES: [i32; 4] = [5 * PERIOD, 9 * PERIOD, 6 * PERIOD, 4 * PERIOD];
/// Rule of the lines (and of the taller ones of sub 8), and of the first
/// background of the second text.
const LINE_RULE: u32 = 300;
const TALL_RULE: u32 = 301;
const FIRST_RULE: u32 = 8;

/// A picture worked out from the numbers of one frame.
#[derive(Debug, Clone, PartialEq)]
pub enum KanoLook {
    /// The background as it is composed (the game's layer 0).
    Layer0,
    /// Layer 0 with `frame` frames of static run: each pixel whose random
    /// byte reaches `threshold` is that grey.
    Noise { frame: u32, threshold: u16 },
    /// Layer 0 twisted by `degrees`.
    Twist { degrees: i32 },
    /// Layer 0 with its rows far apart along a wave, black between.
    Glitch,
    /// The wavering noise in red on black (type 12).
    RedNoise { phase: i32 },
    /// A picture with its columns moved left by `by`, those leaving coming
    /// back on the right.
    Columns { name: &'static str, by: u32 },
    /// Pictures of a list thrown one on another: the first `count` of the
    /// throws `seed` gives.
    Pile {
        places: bool,
        sepia: bool,
        seed: u32,
        count: u32,
    },
    /// Frame `frame` of text `kind` (0 to 3); `sources` are the pictures of
    /// layers 2, 3, 5 and 6.
    Text {
        kind: usize,
        frame: i32,
        sources: Arc<[String; 4]>,
    },
}

/// What the looks are made from and keep between frames.
#[derive(Default)]
pub struct Cache {
    /// The composed background, and what it was composed of.
    pub layer0: Option<(String, Arc<Image>)>,
    /// Piles by sprite: seed, throws drawn and the picture.
    piles: HashMap<u32, (u32, u32, Image)>,
}

impl Cache {
    /// Forgets the piles of sprites that are gone.
    pub fn retain(&mut self, live: impl Fn(u32) -> bool) {
        self.piles.retain(|id, _| live(*id));
    }

    /// What tells one composed background from another.
    pub fn key(&self) -> &str {
        self.layer0.as_ref().map_or("", |(k, _)| k)
    }

    fn layer0(&self) -> Image {
        match &self.layer0 {
            Some((_, img)) => (**img).clone(),
            None => black(W, H),
        }
    }

    /// The picture of `look` for sprite `id`.
    pub fn picture(&mut self, id: u32, look: &KanoLook, assets: &mut Assets) -> Option<Image> {
        Some(match look {
            KanoLook::Layer0 => self.layer0(),
            KanoLook::Noise { frame, threshold } => {
                let mut img = self.layer0();
                add_noise(&mut img.rgba, *frame, *threshold);
                img
            }
            KanoLook::Twist { degrees } => twisted(&self.layer0(), *degrees),
            KanoLook::Glitch => {
                let (amp, step, phase) = GLITCH;
                let mut out = black(W, H);
                over(
                    &mut out,
                    &rastered(&self.layer0(), amp, step, phase),
                    (0, 0),
                );
                out
            }
            KanoLook::RedNoise { phase } => {
                let mut red = (*assets.image(NOISE).ok()?).clone();
                paint(&mut red, [255, 0, 0]);
                let waved = rastered(&red, WAVE.0, WAVE.1, *phase as f32);
                let mut out = black(W, H);
                over(&mut out, &waved, (-(NOISE_SHIFT as i32), 0));
                out
            }
            KanoLook::Columns { name, by } => {
                let mut img = (*assets.image(name).ok()?).clone();
                let row = img.width.max(1) as usize * 4;
                let by = *by as usize % img.width.max(1) as usize * 4;
                for line in img.rgba.chunks_exact_mut(row) {
                    line.rotate_left(by);
                }
                img
            }
            KanoLook::Pile {
                places,
                sepia,
                seed,
                count,
            } => {
                let mask = assets.image(MASK).ok()?;
                let (s, drawn, img) = self
                    .piles
                    .entry(id)
                    .or_insert_with(|| (*seed, 0, clear(W, H)));
                if *s != *seed || *drawn > *count {
                    (*s, *drawn, *img) = (*seed, 0, clear(W, H));
                }
                let list: &[&str] = if *places { &PLACES } else { &PHOTOS };
                for k in (*drawn).max(count.saturating_sub(CATCH_UP))..*count {
                    let (n, at) = throw(*seed, k, list.len() as u32);
                    let Ok(picture) = assets.image(&format!("{}.akb", list[n as usize])) else {
                        continue;
                    };
                    let mut torn = masked(&picture, &mask);
                    if *sepia {
                        to_sepia(&mut torn);
                    }
                    over(img, &torn, at);
                }
                *drawn = *count;
                img.clone()
            }
            KanoLook::Text {
                kind,
                frame,
                sources,
            } => self.text(*kind, *frame, sources, assets)?,
        })
    }

    /// One frame of `COPAnime`.
    fn text(
        &mut self,
        kind: usize,
        i: i32,
        sources: &[String; 4],
        assets: &mut Assets,
    ) -> Option<Image> {
        let [second, third, fifth, sixth] = sources;
        let (k, r) = (i / PERIOD, i % PERIOD);
        let done = i >= TEXT_FRAMES[kind];
        Some(match kind {
            0 => {
                let src = assets.image(second).ok()?;
                let mut out = self.layer0();
                if done {
                    over(&mut out, &src, (0, 0));
                    return Some(out);
                }
                let rule = assets.data(&format!("{LINE_RULE:02}.bin")).ok()?;
                let row = |k: i32| if k < 4 { 132 + 60 * k } else { 420 };
                for j in 0..=k.min(4) {
                    let y = row(j);
                    fill_rows(&mut out, y, 40, [0, 0, 0]);
                    let level = (j == k.min(4) && r <= STRIP).then(|| wipe_level(r as u64, STRIP));
                    blend_rows(&mut out, &src, y, 40, level.map(|l| (l, &rule[..])));
                }
                out
            }
            1 => {
                let a = assets.image(second).ok()?;
                let b = assets.image(third).ok()?;
                let c = assets.image(sixth).ok()?;
                // The difference picture the script copies over layer 6,
                // leaving out its pure green (`Sprite.4`).
                let part = sixth.trim_end_matches(".akb");
                let c = match assets.image(&format!("{part}_h01.akb")) {
                    Ok(h) => {
                        let mut both = (*c).clone();
                        let mut h = (*h).clone();
                        for p in h.rgba.chunks_exact_mut(4) {
                            if p[..3] == KEY {
                                p[3] = 0;
                            }
                        }
                        over(&mut both, &h, (0, 0));
                        Arc::new(both)
                    }
                    Err(_) => c,
                };
                let text = assets.image(fifth).ok()?;
                let mut out = black(W, H);
                if k >= 9 {
                    out = (*c).clone();
                } else {
                    let mix = |from: i32| ((i - from * PERIOD) * 255 / (3 * PERIOD)).clamp(0, 255);
                    let back = match k {
                        0..=3 => crossed(&a, &b, mix(1)),
                        4..=6 => crossed(&b, &c, mix(4)),
                        _ => (*c).clone(),
                    };
                    let rule = assets.data(&format!("{FIRST_RULE:02}.bin")).ok()?;
                    let level = wipe_level(i as u64, 8 * PERIOD);
                    wiped(&mut out, &back, level, &rule);
                }
                if done {
                    out = (*c).clone();
                    over(&mut out, &text, (0, 0));
                    return Some(out);
                }
                if k >= 8 {
                    over(&mut out, &text, (0, 0));
                } else if k >= 1 {
                    let y = if k == 7 { 512 } else { 100 + 60 * (k - 1) };
                    let rule = assets.data(&format!("{LINE_RULE:02}.bin")).ok()?;
                    if r < STRIP {
                        blend_rows(&mut out, &text, 100, 60 * (k - 1).min(6), None);
                        let level = wipe_level(r as u64, STRIP);
                        blend_rows(&mut out, &text, y, 40, Some((level, &rule)));
                    } else if k == 7 {
                        over(&mut out, &text, (0, 0));
                    } else {
                        blend_rows(&mut out, &text, 100, 60 * k, None);
                    }
                }
                out
            }
            _ => {
                let src = assets.image(second).ok()?;
                if done {
                    return Some((*src).clone());
                }
                let (top, h, rule, lines) = if kind == 2 {
                    (100, 40, LINE_RULE, 6)
                } else {
                    (156, 48, TALL_RULE, 4)
                };
                let rule = assets.data(&format!("{rule:02}.bin")).ok()?;
                let mut out = clear(W, H);
                for j in 0..=k.min(lines - 1) {
                    let y = top + 60 * j;
                    let now = j == k;
                    // The finished row of the taller lines is copied 40
                    // rows high.
                    let h = if now && r == STRIP { 40 } else { h };
                    let level = (now && r < STRIP).then(|| wipe_level(r as u64, STRIP));
                    copy_rows(&mut out, &src, y, h, level.map(|l| (l, &rule[..])));
                }
                out
            }
        })
    }
}

/// The opacity a rule wipe at `level` leaves a pixel of opacity `a`.
fn under_rule(a: u8, level: f32, rule: u8) -> u8 {
    (level as i32 - rule as i32).clamp(0, a as i32) as u8
}

fn black(w: usize, h: usize) -> Image {
    let mut img = clear(w, h);
    for p in img.rgba.chunks_exact_mut(4) {
        p[3] = 255;
    }
    img
}

fn clear(w: usize, h: usize) -> Image {
    Image {
        width: w as u32,
        height: h as u32,
        rgba: vec![0; w * h * 4],
    }
}

fn paint(img: &mut Image, colour: [u8; 3]) {
    for p in img.rgba.chunks_exact_mut(4) {
        p[..3].copy_from_slice(&colour);
    }
}

/// `s` laid over `d`, both with straight alpha.
fn over_pixel(d: &mut [u8], s: &[u8], sa: u8) {
    let (sa, da) = (sa as u32, d[3] as u32);
    if sa == 0 {
        return;
    }
    if sa == 255 {
        d[..3].copy_from_slice(&s[..3]);
        d[3] = 255;
        return;
    }
    let under = da * (255 - sa) / 255;
    let a = sa + under;
    for c in 0..3 {
        d[c] = ((s[c] as u32 * sa + d[c] as u32 * under + a / 2) / a) as u8;
    }
    d[3] = a as u8;
}

/// `src` laid over `dst` with its corner at `at`.
fn over(dst: &mut Image, src: &Image, at: (i32, i32)) {
    let (dw, dh) = (dst.width as i32, dst.height as i32);
    let (sw, sh) = (src.width as i32, src.height as i32);
    let x0 = at.0.max(0);
    let x1 = (at.0 + sw).min(dw);
    for y in at.1.max(0)..(at.1 + sh).min(dh) {
        if x1 <= x0 {
            break;
        }
        let n = (x1 - x0) as usize * 4;
        let d = (y * dw + x0) as usize * 4;
        let s = ((y - at.1) * sw + x0 - at.0) as usize * 4;
        for (d, s) in dst.rgba[d..d + n]
            .chunks_exact_mut(4)
            .zip(src.rgba[s..s + n].chunks_exact(4))
        {
            over_pixel(d, s, s[3]);
        }
    }
}

fn fill_rows(dst: &mut Image, y: i32, h: i32, colour: [u8; 3]) {
    let row = dst.width as usize * 4;
    for y in y.max(0)..(y + h).min(dst.height as i32) {
        for p in dst.rgba[y as usize * row..][..row].chunks_exact_mut(4) {
            p[..3].copy_from_slice(&colour);
        }
    }
}

/// Calls `f` with each pixel of rows `y..y + h` of `dst` and `src` and the
/// source's opacity there, under the rule of a strip that starts at `y`.
fn rows(
    dst: &mut Image,
    src: &Image,
    y: i32,
    h: i32,
    wipe: Option<(f32, &[u8])>,
    mut f: impl FnMut(&mut [u8], &[u8], u8),
) {
    let width = dst.width.min(src.width) as usize;
    let bottom = (y + h).min(dst.height as i32).min(src.height as i32);
    for line in y.max(0)..bottom {
        let d = line as usize * dst.width as usize;
        let s = line as usize * src.width as usize;
        let r = (line - y) as usize * W;
        for x in 0..width {
            let sp = &src.rgba[(s + x) * 4..][..4];
            let a = match wipe {
                Some((level, rule)) => {
                    under_rule(sp[3], level, rule.get(r + x).copied().unwrap_or(255))
                }
                None => sp[3],
            };
            f(&mut dst.rgba[(d + x) * 4..][..4], sp, a);
        }
    }
}

fn blend_rows(dst: &mut Image, src: &Image, y: i32, h: i32, wipe: Option<(f32, &[u8])>) {
    rows(dst, src, y, h, wipe, |d, s, a| over_pixel(d, s, a));
}

fn copy_rows(dst: &mut Image, src: &Image, y: i32, h: i32, wipe: Option<(f32, &[u8])>) {
    rows(dst, src, y, h, wipe, |d, s, a| {
        d.copy_from_slice(&[s[0], s[1], s[2], a]);
    });
}

/// `src`'s colours laid over `dst` through a rule wipe at `level`.
fn wiped(dst: &mut Image, src: &Image, level: f32, rule: &[u8]) {
    for (i, (d, s)) in dst
        .rgba
        .chunks_exact_mut(4)
        .zip(src.rgba.chunks_exact(4))
        .enumerate()
    {
        let a = under_rule(255, level, rule.get(i).copied().unwrap_or(255));
        over_pixel(d, s, a);
    }
}

/// `a` going over into `b`, `mix` from 0 to 255.
fn crossed(a: &Image, b: &Image, mix: i32) -> Image {
    let t = mix as u32;
    let mut out = a.clone();
    for (x, y) in out.rgba.iter_mut().zip(&b.rgba) {
        *x = ((*x as u32 * (255 - t) + *y as u32 * t + 127) / 255) as u8;
    }
    out
}

/// The generator of the static (`s = s * 9 + 5` for each pixel) `n` steps
/// after 0.
fn skipped(mut n: u64) -> u32 {
    let (mut mul, mut add) = (9u32, 5u32);
    let mut s = 0u32;
    while n > 0 {
        if n & 1 == 1 {
            s = s.wrapping_mul(mul).wrapping_add(add);
        }
        add = add.wrapping_mul(mul.wrapping_add(1));
        mul = mul.wrapping_mul(mul);
        n >>= 1;
    }
    s
}

fn add_noise(rgba: &mut [u8], frame: u32, threshold: u16) {
    if threshold > 255 {
        return;
    }
    let mut s = skipped(u64::from(frame) * (rgba.len() / 4) as u64);
    for p in rgba.chunks_exact_mut(4) {
        s = s.wrapping_mul(9).wrapping_add(5);
        let b = (s >> 16) as u8;
        if u16::from(b) >= threshold {
            p[..3].copy_from_slice(&[b; 3]);
        }
    }
}

/// Where the twisted picture takes each of the four pixels that mirror
/// (`x`, `y`), a point of the top left quarter counted from the middle.
fn twist_sources(x: i32, y: i32, amount: i32) -> [(i32, i32); 4] {
    let r = ((x * x + y * y) as f64).sqrt() as f32;
    let angle = f64::from(amount as f32 / (r + 1e-6));
    let (s, c) = ((angle.sin() * 256.0) as i32, (angle.cos() * 256.0) as i32);
    [
        (((x * c + y * s) >> 8) + 640, ((y * c - x * s) >> 8) + 360),
        (((y * s - x * c) >> 8) + 640, ((y * c + x * s) >> 8) + 360),
        (((x * c - y * s) >> 8) + 640, 360 - ((y * c + x * s) >> 8)),
        (640 - ((x * c + y * s) >> 8), ((x * s - y * c) >> 8) + 360),
    ]
}

fn twisted(src: &Image, degrees: i32) -> Image {
    if degrees == 0 || (src.width as usize, src.height as usize) != (W, H) {
        return src.clone();
    }
    let amount = 4 * degrees + if degrees < 0 { 720 } else { 0 };
    let mut out = src.clone();
    for y in -360..0 {
        let row = (y + 360) as usize;
        for x in -640..0 {
            let col = (x + 640) as usize;
            let at = [
                (col, row),
                (W - 1 - col, row),
                (col, H - 1 - row),
                (W - 1 - col, H - 1 - row),
            ];
            for ((dx, dy), (sx, sy)) in at.into_iter().zip(twist_sources(x, y, amount)) {
                let s = sy.clamp(0, H as i32 - 1) as usize * W + sx.clamp(0, W as i32 - 1) as usize;
                let d = dy * W + dx;
                out.rgba[d * 4..d * 4 + 3].copy_from_slice(&src.rgba[s * 4..s * 4 + 3]);
            }
        }
    }
    out
}

/// Throw `k` of a pile: which of `n` pictures and where.
fn throw(seed: u32, k: u32, n: u32) -> (u32, (i32, i32)) {
    let mut state = u64::from(seed) << 32 | u64::from(k);
    let mut next = |below: u32| {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % u64::from(below)) as u32
    };
    let dx = next(SCATTER.0) as i32 - SCATTER.1;
    let dy = next(SCATTER.0) as i32 - SCATTER.1;
    (next(n), (dx, dy))
}

/// The colours of `picture` with the opacity of `mask`.
fn masked(picture: &Image, mask: &Image) -> Image {
    let mut out = mask.clone();
    let w = out.width.min(picture.width) as usize;
    let h = out.height.min(picture.height) as usize;
    for y in 0..h {
        for x in 0..w {
            let (d, s) = (
                (y * out.width as usize + x) * 4,
                (y * picture.width as usize + x) * 4,
            );
            out.rgba[d..d + 3].copy_from_slice(&picture.rgba[s..s + 3]);
        }
    }
    out
}

fn to_sepia(img: &mut Image) {
    for p in img.rgba.chunks_exact_mut(4) {
        let y =
            ((u32::from(p[0]) * 306 + u32::from(p[1]) * 600 + u32::from(p[2]) * 117) >> 10) & 255;
        p[..3].copy_from_slice(&[
            (y * 240 / 255) as u8,
            (y * 200 / 255) as u8,
            (y * 145 / 255) as u8,
        ]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_noise_generator_can_skip_frames() {
        let mut s = 0u32;
        for n in 1..=1000u64 {
            s = s.wrapping_mul(9).wrapping_add(5);
            assert_eq!(skipped(n), s);
        }
    }

    #[test]
    fn static_covers_what_its_threshold_says() {
        let share = |threshold| {
            let mut px = vec![1u8; W * H * 4];
            add_noise(&mut px, 3, threshold);
            px.chunks_exact(4).filter(|p| p[0] != 1).count() as f32 / (W * H) as f32
        };
        assert!((share(127) - 0.5).abs() < 0.02);
        assert!((share(249) - 0.027).abs() < 0.005);
        assert!(share(0) > 0.99);
        assert_eq!(share(256), 0.0);
    }

    #[test]
    fn the_twist_turns_the_middle_and_hardly_the_corners() {
        // A corner is 734 pixels out: 720 / 734 radians, so S=212, C=142.
        let [(x, y), ..] = twist_sources(-640, -360, 720);
        assert_eq!((x, y), (-14, 690));
        let [a, b, c, d] = twist_sources(-10, -10, 0);
        assert_eq!(
            [a, b, c, d],
            [(630, 350), (650, 350), (630, 370), (650, 370)]
        );
    }

    #[test]
    fn throws_stay_within_a_hundred_pixels() {
        for k in 0..500 {
            let (n, (dx, dy)) = throw(5, k, 28);
            assert!(n < 28 && (-100..100).contains(&dx) && (-100..100).contains(&dy));
        }
    }
}

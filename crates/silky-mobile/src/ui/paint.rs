//! Drawing the app's pages in software. Callers work in points; the
//! painter turns them into the canvas's pixels. Shapes are filled by rows,
//! and only their edges need coverage maths.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use silky_format::akb::Image;
use silky_runtime::render::Canvas;
use silky_runtime::text::TextRenderer;

use super::icons::{self, Icon};

pub type Color = [u8; 4];

pub const BG: Color = [0x17, 0x12, 0x1f, 255];
pub const S1: Color = [0x25, 0x1d, 0x31, 255];
pub const S2: Color = [0x33, 0x28, 0x3f, 255];
pub const LN: Color = [0x43, 0x36, 0x4f, 255];
pub const TX: Color = [0xf5, 0xef, 0xf8, 255];
pub const DM: Color = [0xb8, 0xab, 0xc4, 255];
pub const AC: Color = [0xf3, 0x9a, 0xc0, 255];
pub const ON: Color = [0x2a, 0x0f, 0x1f, 255];
pub const DANGER: Color = [0xff, 0xb1, 0x99, 255];
pub const GOOD: Color = [0xa8, 0xdc, 0xc0, 255];
pub const BLACK: Color = [0, 0, 0, 255];

/// A slightly lighter fill, for what is under a finger.
pub fn lighter(c: Color) -> Color {
    let up = |v: u8| v + ((255 - v as u16) / 9) as u8;
    [
        up(c[0]),
        up(c[1]),
        up(c[2]),
        c[3].saturating_add(if c[3] == 0 { 24 } else { 0 }),
    ]
}

/// An area in points.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn holds(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

/// A picture with a number that tells it apart in the cache of scaled
/// copies.
#[derive(Clone)]
pub struct Picture {
    id: u64,
    image: Arc<Image>,
}

impl Picture {
    pub fn new(image: Image) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            image: Arc::new(image),
        }
    }
}

/// What is costly to make again from one redraw to the next.
#[derive(Default)]
pub struct Cache {
    scaled: HashMap<(u64, u32, u32), Arc<Vec<u8>>>,
    scaled_bytes: usize,
    icons: HashMap<(Icon, u32), Arc<icons::Mask>>,
}

/// Scaled pictures kept before the cache starts over.
const SCALED_BYTES: usize = 48 << 20;

impl Cache {
    fn scaled(&mut self, p: &Picture, w: u32, h: u32) -> Arc<Vec<u8>> {
        if let Some(s) = self.scaled.get(&(p.id, w, h)) {
            return s.clone();
        }
        let s = Arc::new(cover_fit(&p.image, w, h));
        if self.scaled_bytes + s.len() > SCALED_BYTES {
            self.scaled.clear();
            self.scaled_bytes = 0;
        }
        self.scaled_bytes += s.len();
        self.scaled.insert((p.id, w, h), s.clone());
        s
    }
}

/// The picture cut to the shape asked for and scaled to it: by box
/// averages when it gets smaller, else bilinear.
fn cover_fit(img: &Image, w: u32, h: u32) -> Vec<u8> {
    let mut out = vec![255u8; (w * h * 4) as usize];
    let (sw, sh) = (img.width as u64, img.height as u64);
    if sw == 0 || sh == 0 || img.rgba.len() < (sw * sh * 4) as usize {
        return out;
    }
    let (w64, h64) = (w as u64, h as u64);
    // The part of the source that is shown, in 1/256 pixels.
    let (cw, ch) = if sw * h64 > sh * w64 {
        (sh * w64 * 256 / h64.max(1), sh * 256)
    } else {
        (sw * 256, sw * h64 * 256 / w64.max(1))
    };
    let (ox, oy) = ((sw * 256 - cw) / 2, (sh * 256 - ch) / 2);
    let shrink = cw > w64 * 256;
    let at = |x: u64, y: u64| ((y * sw + x) * 4) as usize;
    for y in 0..h64 {
        for x in 0..w64 {
            let o = ((y * w64 + x) * 4) as usize;
            if shrink {
                let x0 = ((ox + x * cw / w64) / 256).min(sw - 1);
                let x1 = ((ox + (x + 1) * cw / w64) / 256).clamp(x0 + 1, sw);
                let y0 = ((oy + y * ch / h64) / 256).min(sh - 1);
                let y1 = ((oy + (y + 1) * ch / h64) / 256).clamp(y0 + 1, sh);
                let mut sum = [0u64; 3];
                for sy in y0..y1 {
                    let row = &img.rgba[at(x0, sy)..at(x1, sy)];
                    for p in row.chunks_exact(4) {
                        for k in 0..3 {
                            sum[k] += p[k] as u64;
                        }
                    }
                }
                let n = (x1 - x0) * (y1 - y0);
                for k in 0..3 {
                    out[o + k] = (sum[k] / n) as u8;
                }
            } else {
                let fx = (ox + (2 * x + 1) * cw / (2 * w64)).saturating_sub(128);
                let fy = (oy + (2 * y + 1) * ch / (2 * h64)).saturating_sub(128);
                let (x0, y0) = ((fx / 256).min(sw - 1), (fy / 256).min(sh - 1));
                let (x1, y1) = ((x0 + 1).min(sw - 1), (y0 + 1).min(sh - 1));
                let (tx, ty) = (fx % 256, fy % 256);
                for k in 0..3 {
                    let p = |x, y| img.rgba[at(x, y) + k] as u64;
                    let top = p(x0, y0) * (256 - tx) + p(x1, y0) * tx;
                    let bottom = p(x0, y1) * (256 - tx) + p(x1, y1) * tx;
                    out[o + k] = ((top * (256 - ty) + bottom * ty) >> 16) as u8;
                }
            }
        }
    }
    out
}

fn blend(d: &mut [u8], c: Color, a: u32) {
    for k in 0..3 {
        d[k] = ((c[k] as u32 * a + d[k] as u32 * (255 - a) + 127) / 255) as u8;
    }
}

/// How much of pixel `i` of a side `n` long, in a corner of radius `r`,
/// lies inside the rounding; `j` of `m` is the other axis.
fn corner(i: i32, n: i32, j: i32, m: i32, r: f32) -> f32 {
    let along = |i: i32, n: i32| {
        let p = i as f32 + 0.5;
        (r - p).max(p - (n as f32 - r)).max(0.0)
    };
    let (dx, dy) = (along(i, n), along(j, m));
    if dx == 0.0 || dy == 0.0 {
        1.0
    } else {
        (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0)
    }
}

pub struct Painter<'a> {
    pub canvas: Canvas,
    /// Pixels per point.
    pub s: f32,
    text: Option<&'a TextRenderer>,
    cache: &'a mut Cache,
}

impl<'a> Painter<'a> {
    /// A painter for a canvas of `w` x `h` pixels, filled with `bg`.
    pub fn new(
        (w, h): (u32, u32),
        s: f32,
        bg: Color,
        text: Option<&'a TextRenderer>,
        cache: &'a mut Cache,
    ) -> Self {
        let mut canvas = Canvas::new(w, h);
        for p in canvas.rgba.chunks_exact_mut(4) {
            p.copy_from_slice(&bg);
        }
        Self {
            canvas,
            s,
            text,
            cache,
        }
    }

    fn px(&self, v: f32) -> i32 {
        (v * self.s).round() as i32
    }

    /// Whether a band of the page from `y`, `h` high, shows at all.
    pub fn sees(&self, y: f32, h: f32) -> bool {
        self.px(y + h) > 0 && self.px(y) < self.canvas.height as i32
    }

    /// Calls `f` with each row of the rounded rectangle that is on the
    /// canvas: its number in the shape, the pixels, and the column in the
    /// shape of the first of them.
    fn rows(&mut self, r: Rect, mut f: impl FnMut(i32, &mut [u8], i32, i32, i32)) {
        let (x0, y0) = (self.px(r.x), self.px(r.y));
        let (x1, y1) = (self.px(r.x + r.w), self.px(r.y + r.h));
        let (w, h) = (self.canvas.width as i32, self.canvas.height as i32);
        let (a, b) = (x0.max(0), x1.min(w));
        if a >= b {
            return;
        }
        for y in y0.max(0)..y1.min(h) {
            let from = ((y * w + a) * 4) as usize;
            let to = ((y * w + b) * 4) as usize;
            f(
                y - y0,
                &mut self.canvas.rgba[from..to],
                a - x0,
                x1 - x0,
                y1 - y0,
            );
        }
    }

    pub fn fill(&mut self, r: Rect, radius: f32, c: Color) {
        let rad = (radius * self.s)
            .min(r.w * self.s / 2.0)
            .min(r.h * self.s / 2.0)
            .max(0.0);
        let edge = rad.ceil() as i32;
        let a = c[3] as u32;
        self.rows(r, |j, row, first, n, m| {
            let round = j < edge || j >= m - edge;
            let cols = row.len() as i32 / 4;
            // The straight middle of the row, as columns of `row`.
            let (lo, hi) = if round {
                (
                    (edge - first).clamp(0, cols),
                    (n - edge - first).clamp(0, cols),
                )
            } else {
                (0, cols)
            };
            let hi = hi.max(lo);
            let mid = &mut row[lo as usize * 4..hi as usize * 4];
            if a == 255 {
                for p in mid.chunks_exact_mut(4) {
                    p.copy_from_slice(&c);
                }
            } else {
                for p in mid.chunks_exact_mut(4) {
                    blend(p, c, a);
                }
            }
            if round {
                for i in (0..lo).chain(hi..cols) {
                    let cov = corner(first + i, n, j, m, rad);
                    let p = &mut row[i as usize * 4..][..4];
                    blend(p, c, (a as f32 * cov) as u32);
                }
            }
        });
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, c: Color) {
        self.fill(Rect::new(cx - r, cy - r, r * 2.0, r * 2.0), r, c);
    }

    /// A line one point high.
    pub fn line(&mut self, x: f32, y: f32, w: f32, c: Color) {
        self.fill(Rect::new(x, y, w, 1.0), 0.0, c);
    }

    /// A filled shape given by its outline, smoothed.
    pub fn polygon(&mut self, points: &[(f32, f32)], c: Color) {
        let pts: Vec<(f32, f32)> = points
            .iter()
            .map(|p| (p.0 * self.s, p.1 * self.s))
            .collect();
        let (w, h) = (self.canvas.width as i32, self.canvas.height as i32);
        let low = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min);
        let high = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max);
        let mut cover = vec![0f32; w as usize];
        for y in (low.floor() as i32).max(0)..(high.ceil() as i32).min(h) {
            cover.fill(0.0);
            for sub in 0..4 {
                let at = y as f32 + (sub as f32 + 0.5) / 4.0;
                let mut xs: Vec<f32> = (0..pts.len())
                    .filter_map(|i| {
                        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                        ((a.1 <= at) != (b.1 <= at))
                            .then(|| a.0 + (at - a.1) * (b.0 - a.0) / (b.1 - a.1))
                    })
                    .collect();
                xs.sort_by(f32::total_cmp);
                for pair in xs.chunks_exact(2) {
                    let (a, b) = (pair[0].max(0.0), pair[1].min(w as f32));
                    for x in a.floor() as i32..b.ceil() as i32 {
                        let part = b.min(x as f32 + 1.0) - a.max(x as f32);
                        cover[x as usize] += part.max(0.0) / 4.0;
                    }
                }
            }
            for (x, &v) in cover.iter().enumerate() {
                if v > 0.0 {
                    let i = (y as usize * w as usize + x) * 4;
                    let a = (v.min(1.0) * c[3] as f32) as u32;
                    blend(&mut self.canvas.rgba[i..i + 4], c, a);
                }
            }
        }
    }

    /// A picture filling a rounded rectangle.
    pub fn picture(&mut self, p: &Picture, r: Rect, radius: f32) {
        if !self.sees(r.y, r.h) {
            return;
        }
        let (w, h) = (
            self.px(r.x + r.w) - self.px(r.x),
            self.px(r.y + r.h) - self.px(r.y),
        );
        if w <= 0 || h <= 0 {
            return;
        }
        let src = self.cache.scaled(p, w as u32, h as u32);
        let rad = (radius * self.s)
            .min(w as f32 / 2.0)
            .min(h as f32 / 2.0)
            .max(0.0);
        let edge = rad.ceil() as i32;
        self.rows(r, |j, row, first, n, m| {
            let cols = row.len() / 4;
            let line = &src[((j * n + first) * 4) as usize..][..cols * 4];
            if j >= edge && j < m - edge {
                row.copy_from_slice(line);
                return;
            }
            for (i, (d, s)) in row
                .chunks_exact_mut(4)
                .zip(line.chunks_exact(4))
                .enumerate()
            {
                let cov = corner(first + i as i32, n, j, m, rad);
                blend(d, [s[0], s[1], s[2], 255], (cov * 255.0) as u32);
            }
        });
    }

    /// An icon `size` points square with its top left at (x, y).
    pub fn icon(&mut self, icon: Icon, x: f32, y: f32, size: f32, c: Color) {
        let px = (size * self.s).round().max(1.0) as u32;
        if !self.sees(y, size) {
            return;
        }
        let mask = self
            .cache
            .icons
            .entry((icon, px))
            .or_insert_with(|| Arc::new(icons::mask(icon, px)))
            .clone();
        let (x, y) = (
            self.px(x) - mask.margin as i32,
            self.px(y) - mask.margin as i32,
        );
        let (w, h) = (self.canvas.width as i32, self.canvas.height as i32);
        for j in 0..mask.side as i32 {
            for i in 0..mask.side as i32 {
                let cov = mask.data[(j * mask.side as i32 + i) as usize] as u32;
                let (cx, cy) = (x + i, y + j);
                if cov > 0 && cx >= 0 && cy >= 0 && cx < w && cy < h {
                    let at = ((cy * w + cx) * 4) as usize;
                    blend(
                        &mut self.canvas.rgba[at..at + 4],
                        c,
                        cov * c[3] as u32 / 255,
                    );
                }
            }
        }
    }

    pub fn width(&self, line: &str, size: f32) -> f32 {
        self.text
            .map_or(0.0, |t| t.width(line, size * self.s) / self.s)
    }

    /// One line with its baseline at `y`, from `x`.
    pub fn text(&mut self, line: &str, x: f32, y: f32, size: f32, c: Color) {
        if !self.sees(y - size, size * 1.5) {
            return;
        }
        if let Some(t) = self.text {
            t.draw_plain(
                &mut self.canvas,
                line,
                x * self.s,
                y * self.s,
                size * self.s,
                c,
            );
        }
    }

    /// Bold by drawing twice, a hair apart: no bold faces are loaded.
    /// Whole pixels, or some letters would come out bolder than others.
    pub fn bold(&mut self, line: &str, x: f32, y: f32, size: f32, c: Color) {
        self.text(line, x, y, size, c);
        let apart = (size * self.s / 32.0).round().max(1.0) / self.s;
        self.text(line, x + apart, y, size, c);
    }

    /// A line cut to a width, with an ellipsis when it was longer.
    pub fn fit(&self, line: &str, size: f32, width: f32) -> String {
        if self.width(line, size) <= width {
            return line.to_string();
        }
        let room = width - self.width("…", size);
        let mut used = 0.0;
        let mut s = String::new();
        for c in line.chars() {
            used += self.width(c.encode_utf8(&mut [0; 4]), size);
            if used > room {
                break;
            }
            s.push(c);
        }
        s + "…"
    }

    /// The lines of a text in a width; a word wider than that is cut.
    pub fn wrap(&self, text: &str, size: f32, width: f32) -> Vec<String> {
        let Some(t) = self.text else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for line in t.wrap(text, size * self.s, width * self.s) {
            if self.width(&line, size) <= width {
                out.push(line);
                continue;
            }
            let mut part = String::new();
            let mut used = 0.0;
            for c in line.chars() {
                let w = self.width(c.encode_utf8(&mut [0; 4]), size);
                if used + w > width && !part.is_empty() {
                    out.push(std::mem::take(&mut part));
                    used = 0.0;
                }
                part.push(c);
                used += w;
            }
            out.push(part);
        }
        out
    }
}

/// Where the baseline of a line of `size` sits in a box `height` high
/// that starts at `top`.
pub fn baseline(top: f32, height: f32, size: f32) -> f32 {
    top + height / 2.0 + size * 0.36
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rounded_fill_keeps_its_corners_clear() {
        let mut cache = Cache::default();
        let mut p = Painter::new((20, 20), 1.0, BLACK, None, &mut cache);
        p.fill(Rect::new(0.0, 0.0, 20.0, 20.0), 8.0, TX);
        let at = |x: usize, y: usize| p.canvas.rgba[(y * 20 + x) * 4];
        assert_eq!(at(0, 0), 0);
        assert_eq!(at(10, 0), TX[0]);
        assert_eq!(at(10, 10), TX[0]);
        assert_eq!(at(19, 19), 0);
    }

    #[test]
    fn shapes_off_the_canvas_are_cut() {
        let mut cache = Cache::default();
        let mut p = Painter::new((8, 8), 2.0, BLACK, None, &mut cache);
        p.fill(Rect::new(-10.0, -10.0, 100.0, 100.0), 30.0, TX);
        p.polygon(&[(-5.0, -5.0), (20.0, -5.0), (0.0, 30.0)], AC);
        p.icon(Icon::Play, -10.0, 1.0, 22.0, TX);
        let picture = Picture::new(Image {
            width: 3,
            height: 2,
            rgba: vec![255; 24],
        });
        p.picture(&picture, Rect::new(-2.0, -2.0, 20.0, 20.0), 4.0);
    }
}

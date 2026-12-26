//! RGBA frames in game pixels, with text kept sharp at the output size.
//!
//! The games lay everything out in their own pixels (1280 x 720), and their
//! pictures are stored at that size, so pictures are composed at that size.
//! The output can be larger (1920 x 1080, a phone screen): a canvas with an
//! output scale then keeps a second, larger buffer for the places where
//! text was drawn. Where text goes, that part of the frame is copied up to
//! the larger buffer and the glyphs are drawn there at full resolution;
//! anything drawn over such a place later is drawn into both buffers, so
//! the order of drawing holds. [`Canvas::present`] scales the picture up
//! once and puts the sharp parts on top.
//!
//! A canvas can also record instead of drawing ([`Canvas::recording`]):
//! it then keeps the list of what was drawn ([`Op`]) for a GPU compositor,
//! which draws everything at output size. [`Canvas::rasterize`] plays such
//! a list back in software, with the same result as drawing directly.

use std::sync::Arc;

use silky_format::akb::Image;

/// Side of the squares, in game pixels, that are kept at output size once
/// text touches them.
const TILE: u32 = 16;

/// An RGBA8 frame in game pixels.
#[derive(Clone)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    /// The pixels; empty while recording.
    pub rgba: Vec<u8>,
    /// Output pixels per game pixel; 1 keeps everything at game size.
    scale: f32,
    /// The parts at output size, made when text is first drawn.
    sharp: Option<Box<Sharp>>,
    /// What was drawn, over black, when recording. Shared until changed,
    /// so a compositor can tell an unchanged list by its address.
    ops: Option<Arc<Vec<Op>>>,
}

/// A glyph's coverage mask.
#[derive(Debug)]
pub struct Glyph {
    pub xmin: i32,
    pub ymin: i32,
    pub width: usize,
    pub height: usize,
    pub mask: Vec<u8>,
}

/// How an image is put on the canvas, in game pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Placing {
    /// 1:1 with the top left at (x, y), alpha scaled by `opacity`.
    Part { x: i32, y: i32, opacity: u8 },
    /// Reduced by `scale`, averaging ([`Canvas::draw_scaled`]).
    Scaled { x: f32, y: f32, scale: f32 },
    /// Enlarged by `scale`, bilinear ([`Canvas::draw_zoomed`]).
    Zoomed { x: f32, y: f32, scale: f32 },
}

/// How an E-mote model is drawn.
#[cfg(feature = "emote")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelLook {
    /// Opacity of the finished picture.
    pub alpha: u8,
    /// Factor every sprite's colour is multiplied by before it blends.
    pub tint: f32,
    /// Sideways shift in game pixels.
    pub dx: f32,
}

#[cfg(feature = "emote")]
impl ModelLook {
    pub const PLAIN: Self = Self {
        alpha: 255,
        tint: 1.0,
        dx: 0.0,
    };
}

/// One drawing step of a recorded canvas.
#[derive(Clone)]
pub enum Op {
    /// The `part` (left, top, width, height) of an image; with `green_key`
    /// pure green is transparent.
    Image {
        image: Arc<Image>,
        part: (u32, u32, u32, u32),
        placing: Placing,
        green_key: bool,
    },
    /// A rectangle in a colour, alpha blended.
    Fill {
        x: i32,
        y: i32,
        w: u32,
        h: u32,
        color: [u8; 4],
    },
    /// A glyph in `color` with its top left at (x, y): output pixels when
    /// `sharp`, game pixels otherwise.
    Glyph {
        glyph: Arc<Glyph>,
        x: i32,
        y: i32,
        sharp: bool,
        color: [u8; 4],
    },
    /// An E-mote model as it stands.
    #[cfg(feature = "emote")]
    Model(Arc<crate::emote::ModelFrame>, ModelLook),
    /// Two frames mixed, as [`Canvas::blend`]; replaces what was drawn.
    Blend {
        from: Arc<Vec<Op>>,
        to: Arc<Vec<Op>>,
        t: f32,
        rule: Option<Arc<Vec<u8>>>,
        /// Width of the soft band, in rule levels.
        edge: f32,
    },
    /// A picture part (or, without a picture, a rectangle of `part`'s
    /// size) mapped onto the parallelogram whose top left, top right and
    /// bottom left corners are given in game pixels, multiplied by `color`
    /// (straight alpha), laid over or (`add`) added to what is there.
    Sprite {
        image: Option<Arc<Image>>,
        part: (u32, u32, u32, u32),
        corners: [[f32; 2]; 3],
        color: [u8; 4],
        add: bool,
    },
    /// The frame so far scaled by `scale` and moved by (dx, dy) game
    /// pixels, then turned `turn` degrees clockwise about the middle of
    /// the frame, over black; replaces what was drawn.
    Transform {
        ops: Arc<Vec<Op>>,
        scale: f32,
        dx: f32,
        dy: f32,
        turn: f32,
    },
}

#[derive(Clone)]
struct Sharp {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    /// Tiles (row by row, [`TILE`] game pixels square) held in `rgba`.
    tiles: Vec<bool>,
    columns: u32,
}

/// Blends `src` (straight alpha) onto an opaque pixel.
fn blend_into(d: &mut [u8], src: [u8; 4]) {
    let a = src[3] as u32;
    if a == 0 {
        return;
    }
    for k in 0..3 {
        d[k] = ((src[k] as u32 * a + d[k] as u32 * (255 - a) + 127) / 255) as u8;
    }
    d[3] = 255;
}

/// Adds `src` (straight alpha) to an opaque pixel.
fn add_into(d: &mut [u8], src: [u8; 4]) {
    let a = src[3] as u32;
    for k in 0..3 {
        d[k] = (d[k] as u32 + (src[k] as u32 * a + 127) / 255).min(255) as u8;
    }
}

/// Bilinear sample of the `part` (left, top, width, height) of an image at
/// (u, v), in part pixels with (0, 0) the top left corner. `None` outside.
/// With `green_key`, pure green counts as transparent, nearest pixel.
fn sample(
    img: &Image,
    part: (u32, u32, u32, u32),
    u: f32,
    v: f32,
    green_key: bool,
) -> Option<[u8; 4]> {
    let (pl, pt, pw, ph) = part;
    let pw = pw.min(img.width.saturating_sub(pl));
    let ph = ph.min(img.height.saturating_sub(pt));
    if u < 0.0 || v < 0.0 || u >= pw as f32 || v >= ph as f32 {
        return None;
    }
    let at = |x: u32, y: u32| {
        let i = (((pt + y) * img.width + pl + x) * 4) as usize;
        [
            img.rgba[i],
            img.rgba[i + 1],
            img.rgba[i + 2],
            img.rgba[i + 3],
        ]
    };
    if green_key {
        let p = at(u as u32, v as u32);
        return (p != [0, 255, 0, p[3]]).then_some(p);
    }
    let fx = (u - 0.5).clamp(0.0, (pw - 1) as f32);
    let fy = (v - 0.5).clamp(0.0, (ph - 1) as f32);
    let (x0, y0) = (fx as u32, fy as u32);
    let (x1, y1) = ((x0 + 1).min(pw - 1), (y0 + 1).min(ph - 1));
    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
    let mut acc = [0f32; 4];
    for (p, w) in [
        (at(x0, y0), (1.0 - tx) * (1.0 - ty)),
        (at(x1, y0), tx * (1.0 - ty)),
        (at(x0, y1), (1.0 - tx) * ty),
        (at(x1, y1), tx * ty),
    ] {
        let a = p[3] as f32 * w;
        for k in 0..3 {
            acc[k] += p[k] as f32 * a;
        }
        acc[3] += a;
    }
    if acc[3] <= 0.0 {
        return Some([0, 0, 0, 0]);
    }
    Some([
        (acc[0] / acc[3]).round() as u8,
        (acc[1] / acc[3]).round() as u8,
        (acc[2] / acc[3]).round() as u8,
        acc[3].round().min(255.0) as u8,
    ])
}

impl Canvas {
    pub fn new(width: u32, height: u32) -> Self {
        let mut rgba = vec![0u8; (width * height * 4) as usize];
        for px in rgba.chunks_exact_mut(4) {
            px[3] = 255;
        }
        Self::from_rgba(width, height, rgba)
    }

    pub fn from_rgba(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        Self {
            width,
            height,
            rgba,
            scale: 1.0,
            sharp: None,
            ops: None,
        }
    }

    /// A black frame that records what is drawn instead of drawing it.
    pub fn recording(width: u32, height: u32, scale: f32) -> Self {
        Self {
            width,
            height,
            rgba: Vec::new(),
            scale: if scale > 1.0 { scale } else { 1.0 },
            sharp: None,
            ops: Some(Arc::default()),
        }
    }

    /// The recorded steps, if recording.
    pub fn ops(&self) -> Option<&Arc<Vec<Op>>> {
        self.ops.as_ref()
    }

    fn record(&mut self, op: Op) -> bool {
        match &mut self.ops {
            Some(ops) => {
                Arc::make_mut(ops).push(op);
                true
            }
            None => false,
        }
    }

    /// The frame drawn in software: itself, or its recording played back.
    pub fn rasterize(&self) -> Canvas {
        match &self.ops {
            None => self.clone(),
            Some(ops) => {
                let mut c = Canvas::with_scale(self.width, self.height, self.scale);
                c.replay(ops);
                c
            }
        }
    }

    fn replay(&mut self, ops: &[Op]) {
        for op in ops {
            match op {
                Op::Image {
                    image,
                    part,
                    placing,
                    green_key,
                } => match *placing {
                    Placing::Part { x, y, opacity } => {
                        self.draw_part(image, *part, x, y, *green_key, opacity)
                    }
                    Placing::Scaled { x, y, scale } => self.draw_scaled(image, x, y, scale),
                    Placing::Zoomed { x, y, scale } => self.draw_zoomed(image, x, y, scale),
                },
                Op::Fill { x, y, w, h, color } => self.fill(*x, *y, *w, *h, *color),
                Op::Sprite {
                    image,
                    part,
                    corners,
                    color,
                    add,
                } => self.draw_sprite(image.as_ref(), *part, *corners, *color, *add),
                Op::Glyph {
                    glyph,
                    x,
                    y,
                    sharp,
                    color,
                } => self.draw_glyph(glyph, *x, *y, *sharp, *color),
                #[cfg(feature = "emote")]
                Op::Model(m, look) => self.draw_model(m, *look),
                Op::Blend {
                    from,
                    to,
                    t,
                    rule,
                    edge,
                } => {
                    let mut a = Canvas::with_scale(self.width, self.height, self.scale);
                    a.replay(from);
                    let mut b = Canvas::with_scale(self.width, self.height, self.scale);
                    b.replay(to);
                    *self = Canvas::blend_edge(&a, &b, *t, rule.clone(), *edge);
                }
                Op::Transform {
                    ops,
                    scale,
                    dx,
                    dy,
                    turn,
                } => {
                    let mut inner = Canvas::with_scale(self.width, self.height, self.scale);
                    inner.replay(ops);
                    if *turn != 0.0 {
                        inner.spin_whole(*scale, *turn);
                        *self = inner;
                    } else if *scale == 1.0 {
                        inner.shift(dx.round() as i32, dy.round() as i32);
                        *self = inner;
                    } else {
                        inner.zoom_whole(*scale, *dx, *dy);
                        *self = inner;
                    }
                }
            }
        }
    }

    /// A black frame whose text is drawn at `scale` output pixels per game
    /// pixel (see [`Canvas::present`]).
    pub fn with_scale(width: u32, height: u32, scale: f32) -> Self {
        let mut c = Self::new(width, height);
        c.scale = if scale > 1.0 { scale } else { 1.0 };
        c
    }

    /// Output pixels per game pixel.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Size of [`Canvas::present`]'s frame.
    pub fn output_size(&self) -> (u32, u32) {
        (
            (self.width as f32 * self.scale).round() as u32,
            (self.height as f32 * self.scale).round() as u32,
        )
    }

    // ---- the output-size parts ---------------------------------------

    fn sharp_mut(&mut self) -> &mut Sharp {
        if self.sharp.is_none() {
            let (w, h) = self.output_size();
            let columns = self.width.div_ceil(TILE);
            let rows = self.height.div_ceil(TILE);
            self.sharp = Some(Box::new(Sharp {
                width: w,
                height: h,
                rgba: vec![0; (w * h * 4) as usize],
                tiles: vec![false; (columns * rows) as usize],
                columns,
            }));
        }
        self.sharp.as_mut().unwrap()
    }

    /// Output pixel rectangle (x0, y0, x1, y1) of a tile.
    fn tile_rect(&self, column: u32, row: u32) -> (u32, u32, u32, u32) {
        let (w, h) = self.output_size();
        let s = self.scale;
        let edge = |t: u32, max: u32| (((t * TILE) as f32 * s).round() as u32).min(max);
        (
            edge(column, w),
            edge(row, h),
            edge(column + 1, w),
            edge(row + 1, h),
        )
    }

    /// Bilinear sample of the game-size picture at game coordinates.
    fn sample_low(&self, gx: f32, gy: f32) -> [u8; 4] {
        let (w, h) = (self.width, self.height);
        let fx = (gx - 0.5).clamp(0.0, (w - 1) as f32);
        let fy = (gy - 0.5).clamp(0.0, (h - 1) as f32);
        let (x0, y0) = (fx as u32, fy as u32);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let at = |x: u32, y: u32, k: usize| self.rgba[((y * w + x) * 4) as usize + k] as f32;
        let mut out = [255u8; 4];
        for (k, o) in out.iter_mut().enumerate().take(3) {
            let top = at(x0, y0, k) + (at(x1, y0, k) - at(x0, y0, k)) * tx;
            let bottom = at(x0, y1, k) + (at(x1, y1, k) - at(x0, y1, k)) * tx;
            *o = (top + (bottom - top) * ty).round() as u8;
        }
        out
    }

    /// Copies the tiles under the game rectangle up to output size, so
    /// text can be drawn there.
    fn make_sharp(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        if self.scale <= 1.0 {
            return;
        }
        let tiles = self.tiles_in(x0, y0, x1, y1);
        let s = self.scale;
        self.sharp_mut();
        for (c, r) in tiles {
            let sharp = self.sharp.as_ref().unwrap();
            let i = (r * sharp.columns + c) as usize;
            if sharp.tiles[i] {
                continue;
            }
            let (ox0, oy0, ox1, oy1) = self.tile_rect(c, r);
            let mut pixels = Vec::with_capacity(((ox1 - ox0) * (oy1 - oy0)) as usize);
            for oy in oy0..oy1 {
                for ox in ox0..ox1 {
                    pixels.push(self.sample_low((ox as f32 + 0.5) / s, (oy as f32 + 0.5) / s));
                }
            }
            let sharp = self.sharp.as_mut().unwrap();
            let mut it = pixels.into_iter();
            for oy in oy0..oy1 {
                for ox in ox0..ox1 {
                    let d = ((oy * sharp.width + ox) * 4) as usize;
                    sharp.rgba[d..d + 4].copy_from_slice(&it.next().unwrap());
                }
            }
            sharp.tiles[i] = true;
        }
    }

    /// Tiles (column, row) under a game rectangle.
    fn tiles_in(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<(u32, u32)> {
        let columns = self.width.div_ceil(TILE) as i64;
        let rows = self.height.div_ceil(TILE) as i64;
        let t = TILE as f32;
        let c0 = ((x0 / t).floor() as i64).max(0);
        let r0 = ((y0 / t).floor() as i64).max(0);
        let c1 = ((x1 / t).ceil() as i64).min(columns);
        let r1 = ((y1 / t).ceil() as i64).min(rows);
        let mut out = Vec::new();
        for r in r0..r1 {
            for c in c0..c1 {
                out.push((c as u32, r as u32));
            }
        }
        out
    }

    /// Draws into the sharp tiles under a game rectangle: `paint` gives
    /// the colour at a game position, or `None` to leave it.
    fn paint_sharp(
        &mut self,
        rect: (f32, f32, f32, f32),
        paint: impl Fn(f32, f32) -> Option<[u8; 4]>,
    ) {
        self.paint_sharp_as(rect, false, paint);
    }

    /// [`Canvas::paint_sharp`], adding the colours when `add` is set.
    fn paint_sharp_as(
        &mut self,
        (x0, y0, x1, y1): (f32, f32, f32, f32),
        add: bool,
        paint: impl Fn(f32, f32) -> Option<[u8; 4]>,
    ) {
        let Some(sharp) = &self.sharp else {
            return;
        };
        let s = self.scale;
        let held: Vec<(u32, u32)> = self
            .tiles_in(x0, y0, x1, y1)
            .into_iter()
            .filter(|&(c, r)| sharp.tiles[(r * sharp.columns + c) as usize])
            .collect();
        for (c, r) in held {
            let (tx0, ty0, tx1, ty1) = self.tile_rect(c, r);
            let ox0 = tx0.max((x0 * s).floor().max(0.0) as u32);
            let oy0 = ty0.max((y0 * s).floor().max(0.0) as u32);
            let ox1 = tx1.min((x1 * s).ceil().max(0.0) as u32);
            let oy1 = ty1.min((y1 * s).ceil().max(0.0) as u32);
            let sharp = self.sharp.as_mut().unwrap();
            for oy in oy0..oy1 {
                for ox in ox0..ox1 {
                    if let Some(px) = paint((ox as f32 + 0.5) / s, (oy as f32 + 0.5) / s) {
                        let d = ((oy * sharp.width + ox) * 4) as usize;
                        if add {
                            add_into(&mut sharp.rgba[d..d + 4], px);
                        } else {
                            blend_into(&mut sharp.rgba[d..d + 4], px);
                        }
                    }
                }
            }
        }
    }

    /// The frame at output size: the picture scaled up, with the parts
    /// that hold text at full resolution.
    pub fn present(&self) -> Canvas {
        if self.ops.is_some() {
            return self.rasterize().present();
        }
        if self.scale <= 1.0 {
            return Canvas::from_rgba(self.width, self.height, self.rgba.clone());
        }
        let (w, h) = self.output_size();
        let s = self.scale;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for oy in 0..h {
            for ox in 0..w {
                let d = ((oy * w + ox) * 4) as usize;
                rgba[d..d + 4].copy_from_slice(
                    &self.sample_low((ox as f32 + 0.5) / s, (oy as f32 + 0.5) / s),
                );
            }
        }
        if let Some(sharp) = &self.sharp {
            for (i, _) in sharp.tiles.iter().enumerate().filter(|(_, &t)| t) {
                let (c, r) = (i as u32 % sharp.columns, i as u32 / sharp.columns);
                let (x0, y0, x1, y1) = self.tile_rect(c, r);
                for oy in y0..y1 {
                    let a = ((oy * w + x0) * 4) as usize;
                    let b = ((oy * w + x1) * 4) as usize;
                    rgba[a..b].copy_from_slice(&sharp.rgba[a..b]);
                }
            }
        }
        Canvas::from_rgba(w, h, rgba)
    }

    // ---- drawing -------------------------------------------------------

    fn blend_px(&mut self, x: i32, y: i32, src: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 || src[3] == 0 {
            return;
        }
        let i = ((y as u32 * self.width + x as u32) * 4) as usize;
        blend_into(&mut self.rgba[i..i + 4], src);
    }

    /// Draws an image at (x, y), 1:1. Pure green (0, 255, 0) counts as
    /// transparent when `green_key` is set, as in event difference pictures.
    pub fn draw(&mut self, img: &Arc<Image>, x: i32, y: i32, green_key: bool) {
        self.draw_part(img, (0, 0, img.width, img.height), x, y, green_key, 255);
    }

    /// Draws the rectangle (left, top, width, height) of an image at (x, y),
    /// with its alpha scaled by `opacity` (255 = as stored).
    pub fn draw_part(
        &mut self,
        img: &Arc<Image>,
        part: (u32, u32, u32, u32),
        x: i32,
        y: i32,
        green_key: bool,
        opacity: u8,
    ) {
        if self.record(Op::Image {
            image: img.clone(),
            part,
            placing: Placing::Part { x, y, opacity },
            green_key,
        }) {
            return;
        }
        let (pl, pt, pw, ph) = part;
        let pw = pw.min(img.width.saturating_sub(pl));
        let ph = ph.min(img.height.saturating_sub(pt));
        for row in 0..ph {
            let dy = y + row as i32;
            if dy < 0 || dy >= self.height as i32 {
                continue;
            }
            for col in 0..pw {
                let i = (((pt + row) * img.width + pl + col) * 4) as usize;
                let s = &img.rgba[i..i + 4];
                if green_key && s[0] == 0 && s[1] == 255 && s[2] == 0 {
                    continue;
                }
                let a = (s[3] as u32 * opacity as u32 + 127) / 255;
                self.blend_px(x + col as i32, dy, [s[0], s[1], s[2], a as u8]);
            }
        }
        let (fx, fy) = (x as f32, y as f32);
        self.paint_sharp((fx, fy, fx + pw as f32, fy + ph as f32), |gx, gy| {
            sample(img, (pl, pt, pw, ph), gx - fx, gy - fy, green_key).map(|mut p| {
                p[3] = ((p[3] as u32 * opacity as u32 + 127) / 255) as u8;
                p
            })
        });
    }

    /// Draws an image scaled by `scale` with its top left at (x, y),
    /// averaging the source pixels under each target pixel.
    pub fn draw_scaled(&mut self, img: &Arc<Image>, x: f32, y: f32, scale: f32) {
        if self.record(Op::Image {
            image: img.clone(),
            part: (0, 0, img.width, img.height),
            placing: Placing::Scaled { x, y, scale },
            green_key: false,
        }) {
            return;
        }
        let dw = (img.width as f32 * scale).round() as i32;
        let dh = (img.height as f32 * scale).round() as i32;
        let (x0, y0) = (x.round() as i32, y.round() as i32);
        let inv = 1.0 / scale;
        let taps = (inv.ceil() as u32).clamp(1, 4);
        for ty in 0..dh {
            let sy = y0 + ty;
            if sy < 0 || sy >= self.height as i32 {
                continue;
            }
            for tx in 0..dw {
                let sx = x0 + tx;
                if sx < 0 || sx >= self.width as i32 {
                    continue;
                }
                let mut acc = [0u32; 4];
                let mut n = 0;
                for j in 0..taps {
                    for i in 0..taps {
                        let u = ((tx as f32 + (i as f32 + 0.5) / taps as f32) * inv) as u32;
                        let v = ((ty as f32 + (j as f32 + 0.5) / taps as f32) * inv) as u32;
                        if u >= img.width || v >= img.height {
                            continue;
                        }
                        let k = ((v * img.width + u) * 4) as usize;
                        let a = img.rgba[k + 3] as u32;
                        for (sum, &v) in acc.iter_mut().zip(&img.rgba[k..k + 3]) {
                            *sum += v as u32 * a;
                        }
                        acc[3] += a;
                        n += 1;
                    }
                }
                if n == 0 || acc[3] == 0 {
                    continue;
                }
                let px = [
                    (acc[0] / acc[3]) as u8,
                    (acc[1] / acc[3]) as u8,
                    (acc[2] / acc[3]) as u8,
                    (acc[3] / n) as u8,
                ];
                self.blend_px(sx, sy, px);
            }
        }
        let (fx, fy) = (x0 as f32, y0 as f32);
        let full = (0, 0, img.width, img.height);
        self.paint_sharp((fx, fy, fx + dw as f32, fy + dh as f32), |gx, gy| {
            sample(img, full, (gx - fx) * inv, (gy - fy) * inv, false)
        });
    }

    /// Draws an opaque picture enlarged by `scale` (> 1) with its top left
    /// at (x, y), with bilinear filtering.
    pub fn draw_zoomed(&mut self, img: &Arc<Image>, x: f32, y: f32, scale: f32) {
        if self.record(Op::Image {
            image: img.clone(),
            part: (0, 0, img.width, img.height),
            placing: Placing::Zoomed { x, y, scale },
            green_key: false,
        }) {
            return;
        }
        if img.width == 0 || img.height == 0 {
            return;
        }
        let (w, h) = (img.width as usize, img.height as usize);
        let px = |u: usize, v: usize| &img.rgba[(v * w + u) * 4..(v * w + u) * 4 + 4];
        for ty in 0..self.height as usize {
            let fy = ((ty as f32 + 0.5 - y) / scale - 0.5).clamp(0.0, (h - 1) as f32);
            if (ty as f32) < y || ty as f32 >= y + h as f32 * scale {
                continue;
            }
            let (v0, wy) = (fy as usize, fy.fract());
            let v1 = (v0 + 1).min(h - 1);
            for tx in 0..self.width as usize {
                if (tx as f32) < x || tx as f32 >= x + w as f32 * scale {
                    continue;
                }
                let fx = ((tx as f32 + 0.5 - x) / scale - 0.5).clamp(0.0, (w - 1) as f32);
                let (u0, wx) = (fx as usize, fx.fract());
                let u1 = (u0 + 1).min(w - 1);
                let (a, b, c, d) = (px(u0, v0), px(u1, v0), px(u0, v1), px(u1, v1));
                let mut out = [0u8; 4];
                for k in 0..4 {
                    let top = a[k] as f32 * (1.0 - wx) + b[k] as f32 * wx;
                    let bottom = c[k] as f32 * (1.0 - wx) + d[k] as f32 * wx;
                    out[k] = (top * (1.0 - wy) + bottom * wy + 0.5) as u8;
                }
                self.blend_px(tx as i32, ty as i32, out);
            }
        }
        let full = (0, 0, img.width, img.height);
        let (x1, y1) = (x + w as f32 * scale, y + h as f32 * scale);
        self.paint_sharp((x, y, x1, y1), |gx, gy| {
            sample(img, full, (gx - x) / scale, (gy - y) / scale, false)
        });
    }

    /// Moves the picture by (dx, dy), filling the uncovered edge with black.
    pub fn shift(&mut self, dx: i32, dy: i32) {
        if let Some(ops) = self.ops.take() {
            self.ops = Some(Arc::new(vec![Op::Transform {
                ops,
                scale: 1.0,
                dx: dx as f32,
                dy: dy as f32,
                turn: 0.0,
            }]));
            return;
        }
        if self.sharp.is_some() {
            // Rare (a shake over drawn text): keep the text sharp by
            // shifting the whole output-size frame.
            let mut big = self.present();
            let s = self.scale;
            big.shift(
                (dx as f32 * s).round() as i32,
                (dy as f32 * s).round() as i32,
            );
            self.shift_low(dx, dy);
            let sharp = self.sharp_mut();
            sharp.rgba = big.rgba;
            sharp.tiles.iter_mut().for_each(|t| *t = true);
            return;
        }
        self.shift_low(dx, dy);
    }

    fn shift_low(&mut self, dx: i32, dy: i32) {
        let (w, h) = (self.width as i32, self.height as i32);
        let src = std::mem::replace(&mut self.rgba, Canvas::new(self.width, self.height).rgba);
        for y in 0..h {
            let sy = y - dy;
            if sy < 0 || sy >= h {
                continue;
            }
            for x in 0..w {
                let sx = x - dx;
                if sx < 0 || sx >= w {
                    continue;
                }
                let (d, s) = (((y * w + x) * 4) as usize, ((sy * w + sx) * 4) as usize);
                self.rgba[d..d + 4].copy_from_slice(&src[s..s + 4]);
            }
        }
    }

    /// Enlarges the whole frame by `scale` with its top left moved to
    /// (x, y), over black. Text drawn so far is not kept sharp.
    pub fn zoom_whole(&mut self, scale: f32, x: f32, y: f32) {
        if let Some(ops) = self.ops.take() {
            self.ops = Some(Arc::new(vec![Op::Transform {
                ops,
                scale,
                dx: x,
                dy: y,
                turn: 0.0,
            }]));
            return;
        }
        let img = Arc::new(Image {
            width: self.width,
            height: self.height,
            rgba: std::mem::take(&mut self.rgba),
        });
        *self = Canvas::with_scale(self.width, self.height, self.scale);
        self.draw_zoomed(&img, x, y, scale);
    }

    /// Scales the picture by `scale` and turns it `turn` degrees clockwise,
    /// both about the middle of the frame, over black.
    pub fn spin_whole(&mut self, scale: f32, turn: f32) {
        let (w, h) = (self.width as f32, self.height as f32);
        if let Some(ops) = self.ops.take() {
            self.ops = Some(Arc::new(vec![Op::Transform {
                ops,
                scale,
                dx: w * (1.0 - scale) / 2.0,
                dy: h * (1.0 - scale) / 2.0,
                turn,
            }]));
            return;
        }
        let img = Image {
            width: self.width,
            height: self.height,
            rgba: std::mem::take(&mut self.rgba),
        };
        *self = Canvas::with_scale(self.width, self.height, self.scale);
        if scale <= 0.0 {
            return;
        }
        let (sin, cos) = turn.to_radians().sin_cos();
        let (cx, cy) = (w / 2.0, h / 2.0);
        let full = (0, 0, img.width, img.height);
        for ty in 0..self.height {
            for tx in 0..self.width {
                // Back from the screen to the picture: turn the other way,
                // then undo the scale.
                let (x, y) = (tx as f32 + 0.5 - cx, ty as f32 + 0.5 - cy);
                let u = (x * cos + y * sin) / scale + cx;
                let v = (-x * sin + y * cos) / scale + cy;
                if u < 0.0 || v < 0.0 || u >= w || v >= h {
                    continue;
                }
                if let Some(px) = sample(&img, full, u, v, false) {
                    self.blend_px(tx as i32, ty as i32, px);
                }
            }
        }
    }

    /// Mixes two frames of the same size: `t` from 0 (all `from`) to 1
    /// (all `to`). With a rule mask (one byte per pixel), pixels change in
    /// the order of their mask value, with a soft edge.
    pub fn blend(from: &Canvas, to: &Canvas, t: f32, rule: Option<&[u8]>) -> Canvas {
        Self::blend_shared(from, to, t, rule.map(|r| Arc::new(r.to_vec())))
    }

    /// [`Canvas::blend`] with a rule mask a recording can keep.
    pub fn blend_shared(from: &Canvas, to: &Canvas, t: f32, rule: Option<Arc<Vec<u8>>>) -> Canvas {
        Self::blend_edge(from, to, t, rule, 32.0)
    }

    /// [`Canvas::blend_shared`] with the soft band `edge` rule levels wide.
    pub fn blend_edge(
        from: &Canvas,
        to: &Canvas,
        t: f32,
        rule: Option<Arc<Vec<u8>>>,
        edge: f32,
    ) -> Canvas {
        if let (Some(f), Some(g)) = (&from.ops, &to.ops) {
            let mut c = Canvas::recording(to.width, to.height, from.scale.max(to.scale));
            c.record(Op::Blend {
                from: f.clone(),
                to: g.clone(),
                t: t.clamp(0.0, 1.0),
                rule,
                edge,
            });
            return c;
        }
        let rule = rule.as_deref().map(Vec::as_slice);
        let t = t.clamp(0.0, 1.0);
        let n = (to.width * to.height) as usize;
        let rule = rule.filter(|r| r.len() >= n);
        let amount = |i: usize| match rule {
            Some(r) => ((t * (255.0 + edge) - r[i] as f32) / edge).clamp(0.0, 1.0),
            None => t,
        };
        Self::blend_with(from, to, &amount)
    }

    /// A wipe of a picture whose own opacity is `own` (one byte per
    /// pixel): at wipe level `level` (0 to 512 in the executable) a pixel
    /// of rule value `r` is shown at opacity `min(own, level - r)`, so
    /// `from` turns into `to` by the fraction of that opacity reached.
    pub fn blend_capped(
        from: &Canvas,
        to: &Canvas,
        level: f32,
        rule: Option<&[u8]>,
        own: &[u8],
    ) -> Canvas {
        let n = (to.width * to.height) as usize;
        let rule = rule.filter(|r| r.len() >= n);
        let amount = |i: usize| {
            let own = own.get(i).copied().unwrap_or(255) as f32;
            if own <= 0.0 {
                return 1.0;
            }
            let reached = match rule {
                Some(r) => (level - r[i] as f32).clamp(0.0, 255.0),
                None => 255.0,
            };
            (reached.min(own) / own).clamp(0.0, 1.0)
        };
        Self::blend_with(from, to, &amount)
    }

    /// Mixes `from` into `to` pixel by pixel: `amount(i)` is the share of
    /// `to` at pixel `i`.
    fn blend_with(from: &Canvas, to: &Canvas, amount: &dyn Fn(usize) -> f32) -> Canvas {
        let (from, to) = (&from.rasterize(), &to.rasterize());
        let mut out = to.clone();
        out.scale = from.scale.max(to.scale);
        let n = (to.width * to.height) as usize;
        for i in 0..n {
            let a = amount(i);
            if a >= 1.0 {
                continue;
            }
            for k in 0..3 {
                let (f, g) = (from.rgba[i * 4 + k] as f32, to.rgba[i * 4 + k] as f32);
                out.rgba[i * 4 + k] = (f + (g - f) * a).round() as u8;
            }
        }
        if from.sharp.is_none() && to.sharp.is_none() {
            return out;
        }
        // Text on either side: mix at output size where either has it.
        let mut from = from.clone();
        let mut to = to.clone();
        let (w, h) = (to.width as f32, to.height as f32);
        for side in [&mut from, &mut to] {
            side.scale = out.scale.max(side.scale);
        }
        let held = |c: &Canvas| c.sharp.as_ref().map(|s| s.tiles.clone());
        let tiles: Vec<bool> = match (held(&from), held(&to)) {
            (Some(a), Some(b)) => a.iter().zip(&b).map(|(x, y)| *x || *y).collect(),
            (Some(a), None) | (None, Some(a)) => a,
            (None, None) => unreachable!(),
        };
        let columns = to.width.div_ceil(TILE);
        for (i, _) in tiles.iter().enumerate().filter(|(_, &x)| x) {
            let (c, r) = ((i as u32 % columns) as f32, (i as u32 / columns) as f32);
            let t = TILE as f32;
            let rect = (c * t, r * t, ((c + 1.0) * t).min(w), ((r + 1.0) * t).min(h));
            from.make_sharp(rect.0, rect.1, rect.2, rect.3);
            to.make_sharp(rect.0, rect.1, rect.2, rect.3);
            out.make_sharp(rect.0, rect.1, rect.2, rect.3);
        }
        let s = out.scale;
        let (fs, ts) = (from.sharp.take().unwrap(), to.sharp.take().unwrap());
        let os = out.sharp.as_mut().unwrap();
        for (i, _) in tiles.iter().enumerate().filter(|(_, &x)| x) {
            let (c, r) = (i as u32 % columns, i as u32 / columns);
            let (x0, y0, x1, y1) = to.tile_rect(c, r);
            for oy in y0..y1 {
                for ox in x0..x1 {
                    let gx = ((ox as f32 + 0.5) / s) as usize;
                    let gy = ((oy as f32 + 0.5) / s) as usize;
                    let a = amount(
                        gy.min(to.height as usize - 1) * to.width as usize
                            + gx.min(to.width as usize - 1),
                    );
                    let d = ((oy * os.width + ox) * 4) as usize;
                    for k in 0..3 {
                        let (f, g) = (fs.rgba[d + k] as f32, ts.rgba[d + k] as f32);
                        os.rgba[d + k] = (f + (g - f) * a).round() as u8;
                    }
                    os.rgba[d + 3] = 255;
                }
            }
        }
        out
    }

    /// Draws an effect sprite: see [`Op::Sprite`].
    pub fn draw_sprite(
        &mut self,
        image: Option<&Arc<Image>>,
        part: (u32, u32, u32, u32),
        corners: [[f32; 2]; 3],
        color: [u8; 4],
        add: bool,
    ) {
        if self.record(Op::Sprite {
            image: image.cloned(),
            part,
            corners,
            color,
            add,
        }) {
            return;
        }
        let (pw, ph) = match image {
            Some(img) => (
                part.2.min(img.width.saturating_sub(part.0)),
                part.3.min(img.height.saturating_sub(part.1)),
            ),
            None => (part.2, part.3),
        };
        if pw == 0 || ph == 0 || color[3] == 0 {
            return;
        }
        let [p0, p1, p2] = corners;
        let ex = [(p1[0] - p0[0]) / pw as f32, (p1[1] - p0[1]) / pw as f32];
        let ey = [(p2[0] - p0[0]) / ph as f32, (p2[1] - p0[1]) / ph as f32];
        let det = ex[0] * ey[1] - ex[1] * ey[0];
        if det.abs() < 1e-6 {
            return;
        }
        let p3 = [p1[0] + p2[0] - p0[0], p1[1] + p2[1] - p0[1]];
        let xs = [p0[0], p1[0], p2[0], p3[0]];
        let ys = [p0[1], p1[1], p2[1], p3[1]];
        let min = |v: [f32; 4]| v.iter().cloned().fold(f32::MAX, f32::min);
        let max = |v: [f32; 4]| v.iter().cloned().fold(f32::MIN, f32::max);
        let rect = (min(xs), min(ys), max(xs), max(ys));
        let part = (part.0, part.1, pw, ph);
        let paint = |gx: f32, gy: f32| -> Option<[u8; 4]> {
            let d = [gx - p0[0], gy - p0[1]];
            let u = (d[0] * ey[1] - d[1] * ey[0]) / det;
            let v = (ex[0] * d[1] - ex[1] * d[0]) / det;
            if u < 0.0 || v < 0.0 || u >= pw as f32 || v >= ph as f32 {
                return None;
            }
            let src = match image {
                Some(img) => sample(img, part, u, v, false)?,
                None => [255; 4],
            };
            let m = |a: u8, b: u8| ((a as u32 * b as u32 + 127) / 255) as u8;
            Some([
                m(src[0], color[0]),
                m(src[1], color[1]),
                m(src[2], color[2]),
                m(src[3], color[3]),
            ])
        };
        let x0 = rect.0.floor().max(0.0) as i32;
        let y0 = rect.1.floor().max(0.0) as i32;
        let x1 = (rect.2.ceil() as i32).min(self.width as i32);
        let y1 = (rect.3.ceil() as i32).min(self.height as i32);
        // A picture at whole pixels, unscaled: each pixel is one of its
        // own, so no sampling.
        let plain = image.filter(|_| {
            p0[0].fract() == 0.0
                && p0[1].fract() == 0.0
                && p1 == [p0[0] + pw as f32, p0[1]]
                && p2 == [p0[0], p0[1] + ph as f32]
        });
        if let Some(img) = plain {
            let (left, top) = (p0[0] as i32, p0[1] as i32);
            let n = (x1 - x0).max(0) as usize;
            for y in y0..y1 {
                let s = (((part.1 as i32 + y - top) as u32 * img.width
                    + (part.0 as i32 + x0 - left) as u32)
                    * 4) as usize;
                let d = ((y as u32 * self.width + x0 as u32) * 4) as usize;
                let m = |a: u8, b: u8| ((a as u32 * b as u32 + 127) / 255) as u8;
                for (d, s) in self.rgba[d..d + n * 4]
                    .chunks_exact_mut(4)
                    .zip(img.rgba[s..s + n * 4].chunks_exact(4))
                {
                    let px = [
                        m(s[0], color[0]),
                        m(s[1], color[1]),
                        m(s[2], color[2]),
                        m(s[3], color[3]),
                    ];
                    if add {
                        add_into(d, px);
                    } else if px[3] == 255 {
                        d.copy_from_slice(&px);
                    } else {
                        blend_into(d, px);
                    }
                }
            }
            self.paint_sharp_as(rect, add, paint);
            return;
        }
        for y in y0..y1 {
            for x in x0..x1 {
                if let Some(px) = paint(x as f32 + 0.5, y as f32 + 0.5) {
                    let i = ((y as u32 * self.width + x as u32) * 4) as usize;
                    if add {
                        add_into(&mut self.rgba[i..i + 4], px);
                    } else {
                        blend_into(&mut self.rgba[i..i + 4], px);
                    }
                }
            }
        }
        self.paint_sharp_as(rect, add, paint);
    }

    /// Fills a rectangle with a colour (alpha blended).
    pub fn fill(&mut self, x: i32, y: i32, w: u32, h: u32, color: [u8; 4]) {
        if self.record(Op::Fill { x, y, w, h, color }) {
            return;
        }
        for row in 0..h as i32 {
            for col in 0..w as i32 {
                self.blend_px(x + col, y + row, color);
            }
        }
        let (fx, fy) = (x as f32, y as f32);
        self.paint_sharp((fx, fy, fx + w as f32, fy + h as f32), |_, _| Some(color));
    }

    /// Draws an E-mote model as it stands.
    #[cfg(feature = "emote")]
    pub fn draw_model(&mut self, m: &Arc<crate::emote::ModelFrame>, look: ModelLook) {
        if look.alpha == 0 || self.record(Op::Model(m.clone(), look)) {
            return;
        }
        if let Some((img, x, y)) = m.rasterize_tinted(look.tint) {
            let (x, y) = ((x + look.dx).round() as i32, y.round() as i32);
            let part = (0, 0, img.width, img.height);
            self.draw_part(&Arc::new(img), part, x, y, false, look.alpha);
        }
    }

    /// Blends a glyph in `color` with its top left at (x, y): output
    /// pixels when `sharp` (on a canvas with an output scale above 1),
    /// game pixels otherwise.
    pub fn draw_glyph(&mut self, g: &Arc<Glyph>, x: i32, y: i32, sharp: bool, color: [u8; 4]) {
        if self.record(Op::Glyph {
            glyph: g.clone(),
            x,
            y,
            sharp,
            color,
        }) {
            return;
        }
        if sharp {
            self.blend_mask_sharp(x, y, g.width, g.height, &g.mask, color);
        } else {
            self.blend_mask(x, y, g.width, g.height, &g.mask, color);
        }
    }

    /// Blends a coverage mask (a glyph) in `color`, in game pixels.
    fn blend_mask(&mut self, x: i32, y: i32, w: usize, h: usize, mask: &[u8], color: [u8; 4]) {
        for row in 0..h {
            for col in 0..w {
                let cov = mask[row * w + col] as u32;
                if cov == 0 {
                    continue;
                }
                let a = (cov * color[3] as u32 / 255) as u8;
                self.blend_px(
                    x + col as i32,
                    y + row as i32,
                    [color[0], color[1], color[2], a],
                );
            }
        }
    }

    /// Blends a coverage mask (a glyph rasterized at output size) with its
    /// top left at output pixel (x, y). Only for a canvas with an output
    /// scale above 1 (see [`Canvas::scale`]).
    fn blend_mask_sharp(
        &mut self,
        x: i32,
        y: i32,
        w: usize,
        h: usize,
        mask: &[u8],
        color: [u8; 4],
    ) {
        let s = self.scale;
        let (gx0, gy0) = (x as f32 / s, y as f32 / s);
        self.make_sharp(gx0, gy0, gx0 + w as f32 / s, gy0 + h as f32 / s);
        let Some(sharp) = self.sharp.as_mut() else {
            return;
        };
        for row in 0..h {
            let oy = y + row as i32;
            if oy < 0 || oy >= sharp.height as i32 {
                continue;
            }
            for col in 0..w {
                let ox = x + col as i32;
                let cov = mask[row * w + col] as u32;
                if cov == 0 || ox < 0 || ox >= sharp.width as i32 {
                    continue;
                }
                let a = (cov * color[3] as u32 / 255) as u8;
                let d = ((oy as u32 * sharp.width + ox as u32) * 4) as usize;
                blend_into(&mut sharp.rgba[d..d + 4], [color[0], color[1], color[2], a]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blend_edge_widens_the_soft_band() {
        let mut from = Canvas::with_scale(4, 4, 1.0);
        from.fill(0, 0, 4, 4, [0, 0, 0, 255]);
        let mut to = Canvas::with_scale(4, 4, 1.0);
        to.fill(0, 0, 4, 4, [255, 255, 255, 255]);
        let rule = Some(Arc::new(vec![127u8; 16]));
        let out = Canvas::blend_edge(&from, &to, 0.5, rule.clone(), 255.0);
        // (0.5 * 510 - 127) / 255 = 0.502 of white.
        assert!((out.rgba[0] as i32 - 128).abs() <= 1, "{}", out.rgba[0]);
        // The default band of 32 is also half way there ((143.5 - 127) / 32).
        let sharp = Canvas::blend_shared(&from, &to, 0.5, rule);
        assert!((sharp.rgba[0] as i32 - 132).abs() <= 1, "{}", sharp.rgba[0]);
        // And fully `to` where the rule is lower.
        let low = Some(Arc::new(vec![100u8; 16]));
        let sharp = Canvas::blend_shared(&from, &to, 0.5, low);
        assert_eq!(sharp.rgba[0], 255);
    }

    #[test]
    fn text_tiles_stay_sharp_and_ordered() {
        let mut c = Canvas::with_scale(32, 16, 2.0);
        c.fill(0, 0, 32, 16, [100, 100, 100, 255]);
        // A one-output-pixel glyph at output (3, 3): game (1.5, 1.5).
        c.blend_mask_sharp(3, 3, 1, 1, &[255], [255, 255, 255, 255]);
        let out = c.present();
        assert_eq!((out.width, out.height), (64, 32));
        let at = |o: &Canvas, x: u32, y: u32| o.rgba[((y * o.width + x) * 4) as usize];
        assert_eq!(at(&out, 3, 3), 255);
        assert_eq!(at(&out, 2, 3), 100);
        // Drawn over afterwards: covered in the output too.
        c.fill(0, 0, 4, 4, [0, 0, 0, 255]);
        assert_eq!(at(&c.present(), 3, 3), 0);
        // The right half has no text: scaled from the game-size picture.
        assert_eq!(at(&c.present(), 40, 3), 100);
    }

    #[test]
    fn no_scale_presents_as_is() {
        let c = Canvas::new(2, 2);
        assert_eq!(c.present().rgba, c.rgba);
    }
}

//! The overlays of バタフライシーカー's `Game` commands 16 to 19, 24, 25 and
//! 1002, read from its executable: the web background with butterflies
//! (16), the search view (17), the monitor (18), the picture in the band
//! (19), the picture on layer 6 (24), the tutorial screens (25) and the
//! mosaic transition (1002). See `docs/games/butterflyseeker.md`.
//!
//! Everything here counts frames of 1/60 s and is stepped by
//! [`Overlays::advance`]; the numbers are integers so a scene can still be
//! compared and saved.

use std::sync::Arc;

use silky_format::akb::Image;

use crate::assets::Assets;
use crate::canvas::Canvas;
use crate::games::apeiria::mail::wipe_level;
use crate::games::chaosnightmare::pan::Pan;
use crate::render::Renderer;
use crate::scene::Scene;
use crate::Result;

/// Frames of the turn on and off of the monitor and the band.
pub const SQUASH_FRAMES: i32 = 4;
/// Frames of the crossfade of the band's second picture.
pub const BAND_FADE_FRAMES: i32 = 32;
/// Frames of the wipe of the layer 6 picture, and its rule picture.
pub const PLATE_FRAMES: i32 = 12;
pub const PLATE_RULE: u32 = 19;
/// Frames of the tutorial's fade in and out.
pub const TUTORIAL_FADE: i32 = 8;
/// Frames of each half of the slush flash.
pub const SLUSH_FRAMES: i32 = 4;
/// The rule picture (`00.BIN`) of its wipe in and wipe out.
pub const SLUSH_RULE: u32 = 0;

/// Everything the commands put on screen apart from the deduction screens.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Overlays {
    pub bg30: Option<Bg30>,
    pub view: Option<View>,
    pub monitor: Option<Monitor>,
    pub band: Option<Band>,
    pub plate: Option<Plate>,
    pub mosaic: Option<Mosaic>,
    /// The screen is black after a mosaic out, until the next one in.
    pub black: bool,
    pub slush: Option<i32>,
    /// The slide of the fan disc's 1002.3 and 1002.4.
    pub pan: Option<Pan>,
    pub tutorial: Option<Tutorial>,
    /// Milliseconds times 60 not yet turned into frames.
    rem: u64,
    rng: u32,
}

impl Overlays {
    /// Steps by `ms` milliseconds. Whether something changed.
    pub fn advance(&mut self, ms: u64) -> bool {
        self.rem += ms * 60;
        let frames = (self.rem / 1000).min(600);
        self.rem %= 1000;
        let mut moved = false;
        for _ in 0..frames {
            moved |= self.step();
        }
        moved
    }

    /// Whether anything is up that changes by itself.
    pub fn busy(&self) -> bool {
        self.bg30.as_ref().is_some_and(|b| b.shown)
            || self.view.as_ref().is_some_and(|v| v.shown)
            || self.monitor.as_ref().is_some_and(|m| m.running)
            || self.mosaic.is_some()
            || self.slush.is_some()
            || self.pan.is_some()
            || self.plate.as_ref().is_some_and(|p| p.wipe.is_some())
            || self.band.as_ref().is_some_and(|b| b.anim.is_some())
            || self.tutorial.is_some()
    }

    fn random(&mut self) -> u32 {
        if self.rng == 0 {
            self.rng = 0x2545_f491;
        }
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }

    fn step(&mut self) -> bool {
        let mut moved = false;
        if let Some(mut b) = self.bg30.take() {
            if b.shown {
                b.step(self);
                moved = true;
            }
            self.bg30 = Some(b);
        }
        if let Some(mut v) = self.view.take() {
            if v.shown {
                v.step(self);
                moved = true;
            }
            self.view = Some(v);
        }
        if let Some(m) = &mut self.monitor {
            moved |= m.step();
        }
        if let Some(b) = &mut self.band {
            moved |= b.step();
        }
        if let Some(p) = &mut self.plate {
            moved |= p.step();
        }
        if let Some(m) = &mut self.mosaic {
            m.at += 1;
            moved = true;
            if m.at >= m.frames {
                self.black = m.out;
                self.mosaic = None;
            }
        }
        if let Some(s) = &mut self.slush {
            *s += 1;
            moved = true;
            if *s >= 2 * SLUSH_FRAMES {
                self.slush = None;
            }
        }
        if let Some(p) = &mut self.pan {
            p.step();
            moved = true;
            if p.over() {
                self.pan = None;
            }
        }
        if let Some(t) = &mut self.tutorial {
            moved |= t.step();
            if t.gone() {
                self.tutorial = None;
            }
        }
        moved
    }
}

// ---- 16: the web background --------------------------------------------

/// Height of the screen, and the width of the pictures.
const W: i32 = 1280;
const H: i32 = 720;
/// Most butterflies at once.
const MAX_FLIES: usize = 30;
/// Where a butterfly starts (top left of its 128 pixel cell), and the
/// rows its goal can be in.
const FLY_FROM: (i32, i32) = (384, 976);

/// `bg30.akb` scrolls over the scene, with butterflies of `bg30_1.akb`
/// flying up and drifting down. The web steps every other frame.
///
/// The layer keeps a picture of its own, one row of `bg30.akb` (or the
/// opaque black it starts with) for each of its 720 rows; every step
/// copies rows into it and nothing else draws on it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Bg30 {
    /// The layer is shown (the animation runs).
    pub shown: bool,
    pub mode: i32,
    /// Position in the scroll of modes 1 and 2.
    pub counter: i32,
    /// Mode 0: the intro's length so far, and its scroll after it.
    pub head: i32,
    pub spin: i32,
    /// Frame parity: the web steps on the even ones.
    pub parity: i32,
    pub flies: Vec<Fly>,
    /// The layer's picture: the row of the web in each of its rows, -1
    /// for black.
    surface: Vec<i16>,
    /// What the layer showed when mode 1 began; the slide of mode 1 moves
    /// it down.
    keep: Vec<i16>,
    /// Mode 2 began while the slide ran and its picture was put on
    /// layer 6 (it fades there).
    kept: bool,
    /// That picture's rows and opacity.
    veil: Option<(Vec<i16>, i32)>,
}

/// Opacity the frozen slide loses a frame.
const VEIL_STEP: i32 = 4;
/// Row of `bg30.akb` where the intro's loop begins, and the counter
/// where the cyclic scroll of mode 2 begins.
const LOOP_FROM: i32 = 1440;
const BLACK: i16 = -1;

/// One butterfly.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Fly {
    /// 0 flies up, 1 drifts down.
    pub state: u8,
    pub delay: i32,
    pub at: i32,
    pub frames: i32,
    pub cell: i32,
    /// The cell of `bg30_1.akb` it shows.
    pub face: i32,
    pub toggle: i32,
    pub goal: (i32, i32),
    pub pos: (i32, i32),
    /// Steps of the shrinking from 4 times its size.
    pub shrink: i32,
    /// Degrees, clockwise.
    pub angle: i32,
    /// Its picture has been drawn once (before that it is empty).
    pub drawn: bool,
    pub shown: bool,
}

impl Bg30 {
    pub fn new() -> Self {
        Bg30 {
            shown: false,
            mode: 0,
            counter: 0,
            head: 1,
            spin: 0,
            parity: 0,
            flies: Vec::new(),
            surface: vec![BLACK; H as usize],
            keep: vec![BLACK; H as usize],
            kept: false,
            veil: None,
        }
    }

    /// Sets the mode as `16.2` (`start`) and `16.3` do.
    pub fn set_mode(&mut self, n: i32, start: bool) {
        match n {
            0 => {
                self.head = 1;
                self.spin = 0;
                self.mode = 0;
            }
            1 => {
                self.counter = 0;
                self.mode = 1;
            }
            2 => {
                if start {
                    self.counter = LOOP_FROM;
                }
                self.kept = false;
                self.mode = 2;
            }
            _ => self.mode = n,
        }
    }

    /// The pieces of the web picture drawn this frame: (destination y,
    /// source y, height), all the full width; a source y of -1 is black.
    pub fn rows(&self) -> Vec<(i32, i32, i32)> {
        pieces(&self.surface)
    }

    /// The picture frozen on layer 6 and its opacity, while it fades.
    pub fn veil(&self) -> Option<(Vec<(i32, i32, i32)>, i32)> {
        self.veil.as_ref().map(|(r, a)| (pieces(r), *a))
    }

    /// Copies `h` rows of the source (a list of web rows) into the
    /// surface from row `dy`.
    fn put(&mut self, dy: i32, rows: &[i16]) {
        for (i, r) in rows.iter().enumerate() {
            if let Some(d) = self.surface.get_mut(dy as usize + i) {
                *d = *r;
            }
        }
    }

    /// Copies web rows `from..from + h` into the surface from row `dy`.
    fn put_web(&mut self, dy: i32, from: i32, h: i32) {
        let rows: Vec<i16> = (0..h).map(|i| (from + i) as i16).collect();
        self.put(dy, &rows);
    }

    /// The scroll's step: what the layer's picture gets this time.
    fn scroll(&mut self) {
        if self.mode == 0 {
            if self.head > 730 {
                let s = self.spin % H;
                self.put_web(s, LOOP_FROM, H - s);
                if s != 0 {
                    self.put_web(0, LOOP_FROM + H - s, s);
                }
                self.spin += 1;
            } else {
                self.put_web(0, 2171 - self.head, self.head.min(H));
            }
            self.head += 1;
            return;
        }
        if self.counter == 0 {
            self.keep = self.surface.clone();
            self.counter = 1;
        }
        let c = self.counter;
        if c < H {
            // The old picture slides down, the web comes in above it.
            let old: Vec<i16> = self.keep[..(H - c) as usize].to_vec();
            self.put(c, &old);
            self.put_web(0, LOOP_FROM - c, c);
        } else if c < LOOP_FROM {
            self.put_web(0, LOOP_FROM - c, H);
        } else {
            let s = c % H;
            self.put_web(s, 0, H - s);
            if s != 0 {
                self.put_web(0, H - s, s);
            }
        }
        self.counter += 1;
    }

    fn step(&mut self, o: &mut Overlays) {
        // The butterflies that went past the bottom leave.
        self.flies.retain(|f| !(f.state == 1 && f.pos.1 >= H));
        if self.parity == 0 {
            self.scroll();
        }
        // Mode 2 reached while the slide still runs: the picture so far
        // is put on layer 6 and fades out over the new web.
        if self.mode == 2 && !self.kept && self.counter < H {
            self.veil = Some((self.surface.clone(), 255));
            self.counter = LOOP_FROM;
            self.kept = true;
        } else if let Some((_, a)) = &mut self.veil {
            *a = (*a - VEIL_STEP).max(0);
            if *a == 0 {
                self.veil = None;
            }
        }
        for f in &mut self.flies {
            f.step(o);
        }
        if self.mode > 1 {
            self.spawn(o);
        }
        self.parity ^= 1;
    }

    fn spawn(&mut self, o: &mut Overlays) {
        if self.flies.len() >= MAX_FLIES {
            return;
        }
        // The row of the goal counts the new butterfly too.
        let group = ((self.flies.len() + 1) / 3) as i32;
        let col = (o.random() % 10) as i32;
        let frames = (o.random() % 64) as i32 + 64;
        let delay = if group == 0 {
            0
        } else {
            (o.random() % 64) as i32 + 32
        };
        self.flies.push(Fly {
            state: 0,
            delay,
            at: 0,
            frames,
            cell: 0,
            face: 0,
            toggle: 0,
            goal: (col << 7, (-1 - group) * 128),
            pos: FLY_FROM,
            shrink: 0,
            angle: fly_angle(col << 7),
            drawn: false,
            shown: true,
        });
    }
}

impl Default for Bg30 {
    fn default() -> Self {
        Self::new()
    }
}

/// Runs of the rows as (destination y, source y, height).
fn pieces(rows: &[i16]) -> Vec<(i32, i32, i32)> {
    let mut out: Vec<(i32, i32, i32)> = Vec::new();
    for (y, &r) in rows.iter().enumerate() {
        let (y, r) = (y as i32, r as i32);
        match out.last_mut() {
            Some((_, sy, h)) if (r == BLACK as i32 && *sy < 0) || (r >= 0 && r == *sy + *h) => {
                *h += 1;
            }
            _ => out.push((y, r, 1)),
        }
    }
    out
}

/// How far a butterfly leans for the column it flies to.
fn fly_angle(x: i32) -> i32 {
    if x <= 384 {
        ((384 - x) / 64 - 1).max(0) * -2
    } else {
        ((x - 384) / 64 - 1).max(0) * 2
    }
}

impl Fly {
    fn step(&mut self, o: &mut Overlays) {
        if self.state == 0 {
            if self.delay > 0 {
                self.delay -= 1;
                return;
            }
            self.drawn = true;
            self.face = self.cell;
            self.cell = (self.cell + 1) % 30;
            self.shrink += 1;
            let (fx, fy) = FLY_FROM;
            let (gx, gy) = self.goal;
            let d = self.frames.max(1);
            self.pos = ((gx - fx) * self.at / d + fx, (gy - fy) * self.at / d + fy);
            self.at += 1;
            if self.pos.1 < -127 {
                self.state = 1;
                self.cell = 0;
                self.delay = (o.random() % 100) as i32;
                self.pos = self.goal;
                self.shrink = 75;
                self.angle = 30 - (o.random() % 60) as i32;
            }
        } else {
            if self.delay == 0 {
                self.face = self.cell + 7;
                self.cell = (self.cell + 1) % 5;
                if self.cell == 0 {
                    self.delay = (o.random() % 100) as i32;
                }
            } else {
                self.delay -= 1;
            }
            if self.toggle == 0 {
                self.pos.1 += 1;
            }
            self.toggle ^= 1;
            if self.pos.1 > H - 1 {
                self.shown = false;
            }
        }
    }

    fn scale(&self) -> f32 {
        (4.0 - 0.04 * self.shrink as f32).max(1.0)
    }
}

// ---- 17: the search view ------------------------------------------------

/// Points of the 11 pan segments (3 each) the picture moves along, in
/// the pixels of the screen; the layer is 4 times the picture.
const PAN: [[(i32, i32); 3]; 11] = [
    [(0, 0), (1280, 180), (640, 360)],
    [(640, 360), (0, 720), (1280, 720)],
    [(1280, 720), (1280, 0), (0, 0)],
    [(0, 0), (1280, 720), (0, 720)],
    [(0, 720), (1280, 0), (0, 0)],
    [(0, 0), (0, 720), (1280, 720)],
    [(1280, 720), (1280, 0), (0, 720)],
    [(0, 720), (0, 0), (1280, 720)],
    [(1280, 720), (0, 720), (0, 720)],
    [(0, 720), (0, 360), (1280, 360)],
    [(1280, 360), (1280, 0), (0, 0)],
];
/// The pan moves 1/102.4 of a segment parameter a frame, from -1.
const PAN_STEP: f64 = 0.009765625;
const VIEW_W: i32 = 640;
const VIEW_H: i32 = 360;
/// A change of picture blends in 16 steps of 16.
const CHANGE_STEP: i32 = 16;

/// The picture, enlarged 4 times and panned, with the eye over it.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct View {
    pub name: String,
    /// A picture has been loaded (`17.2`).
    pub shown: bool,
    pub seg: i32,
    /// Frames into the segment.
    pub k: i32,
    pub first: bool,
    /// Where the layer's corner is (negated).
    pub pos: (i32, i32),
    /// The frame is the glitch.
    pub glitch: bool,
    /// The next picture and how far it has blended in.
    pub change: Option<(String, i32)>,
}

impl View {
    pub fn load(&mut self, name: &str) {
        self.name = name.to_string();
        self.shown = true;
        self.seg = -1;
        self.k = 0;
        self.first = true;
        self.pos = (0, 0);
        self.glitch = false;
        self.change = None;
    }

    fn step(&mut self, o: &mut Overlays) {
        // The pan: a segment ends when its last point was reached.
        let last = PAN.get(self.seg.max(0) as usize).map(|s| s[2]);
        if self.first || Some(self.pos) == last {
            self.first = false;
            self.k = 0;
            self.seg = (self.seg + 1).rem_euclid(PAN.len() as i32);
        }
        self.pos = pan_at(self.seg as usize, self.k);
        self.k += 1;
        if let Some((_, alpha)) = &mut self.change {
            *alpha += CHANGE_STEP;
            self.glitch = false;
            if *alpha >= 255 {
                if let Some((n, _)) = self.change.take() {
                    self.name = n;
                }
            }
            return;
        }
        // A flicker of the picture on 23 in 100 frames, never twice in a
        // row.
        let r = o.random() % 100;
        self.glitch = (41..64).contains(&r) && !self.glitch;
    }
}

/// Where the pan is `k` frames into segment `seg`: a uniform cubic
/// B-spline through its three points, held at the last one at the end.
pub fn pan_at(seg: usize, k: i32) -> (i32, i32) {
    let pts = &PAN[seg % PAN.len()];
    let t = -1.0 + k as f64 * PAN_STEP;
    if t as i32 == pts.len() as i32 {
        return pts[2];
    }
    let (mut x, mut y) = (0.0, 0.0);
    for i in -2..=(pts.len() as i32 + 1) {
        let p = pts[i.clamp(0, pts.len() as i32 - 1) as usize];
        let d = (t - i as f64).abs();
        let w = if d < 1.0 {
            (3.0 * d * d * d - 6.0 * d * d + 4.0) / 6.0
        } else if d < 2.0 {
            (2.0 - d).powi(3) / 6.0
        } else {
            0.0
        };
        x += w * p.0 as f64;
        y += w * p.1 as f64;
    }
    (x as i32, y as i32)
}

/// Frames of a segment until it holds at its last point.
pub fn pan_frames() -> i32 {
    (4.0 / PAN_STEP).ceil() as i32
}

/// The picture with every row shifted sideways by a sine wave: the
/// flicker (40 degrees a row, 80 pixels wide).
fn glitched(img: &Image) -> Image {
    let (w, h) = (img.width as i32, img.height as i32);
    let mut rgba = vec![0u8; img.rgba.len()];
    let mut phase = 1.0f64;
    for y in 0..h {
        phase += 40.0;
        let shift = ((phase * std::f64::consts::PI / 180.0).sin() * 80.0) as i32;
        let (dst, src) = if shift < 0 { (0, -shift) } else { (shift, 0) };
        let n = (w - dst.max(src)).max(0);
        for x in 0..n {
            let (d, s) = (
                ((y * w + dst + x) * 4) as usize,
                ((y * w + src + x) * 4) as usize,
            );
            rgba[d..d + 4].copy_from_slice(&img.rgba[s..s + 4]);
        }
    }
    Image {
        width: img.width,
        height: img.height,
        rgba,
    }
}

// ---- 18: the monitor ----------------------------------------------------

/// The monitor's picture sits at (320, 80) with a border of 3 pixels.
const MONITOR_AT: (i32, i32) = (320, 80);
const MONITOR_BORDER: i32 = 3;

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Monitor {
    pub name: String,
    pub loaded: bool,
    /// Visible (after the turn on has begun).
    pub shown: bool,
    /// The scan lines roll (`18.4`).
    pub running: bool,
    /// Rolling counter: 25 a frame, the lines move every 100.
    pub ticks: i32,
    /// Turning on (true) or off, and the frame of it.
    pub anim: Option<(bool, i32)>,
}

impl Monitor {
    /// How far the monitor is open, 0 to 1.
    pub fn open(&self) -> f32 {
        match self.anim {
            Some((on, f)) => {
                let t = f as f32 / SQUASH_FRAMES as f32;
                if on {
                    t
                } else {
                    1.0 - t
                }
            }
            None => 1.0,
        }
    }

    fn phase(&self) -> i32 {
        (self.ticks / 100) & 3
    }

    fn step(&mut self) -> bool {
        let mut moved = false;
        if self.running {
            self.ticks += 25;
            moved = true;
        }
        if let Some((on, f)) = &mut self.anim {
            *f += 1;
            moved = true;
            if *f >= SQUASH_FRAMES {
                if !*on {
                    self.shown = false;
                }
                self.anim = None;
            }
        }
        moved
    }
}

// ---- 19: the picture in the band ---------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Band {
    pub name: String,
    pub shown: bool,
    pub anim: Option<BandAnim>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BandKind {
    /// Opens from a line (scale 0 to 1 in height).
    In,
    Out,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BandAnim {
    pub kind: BandKind,
    pub at: i32,
    /// The second picture crossfading in, with its own length.
    pub next: Option<String>,
}

impl Band {
    /// Height scale, and the opacity of the second picture.
    pub fn look(&self) -> (f32, f32) {
        match &self.anim {
            Some(BandAnim {
                kind: BandKind::In,
                at,
                next: None,
            }) => (*at as f32 / SQUASH_FRAMES as f32, 1.0),
            Some(BandAnim {
                kind: BandKind::Out,
                at,
                next: None,
            }) => (1.0 - *at as f32 / SQUASH_FRAMES as f32, 1.0),
            Some(BandAnim {
                at, next: Some(_), ..
            }) => (1.0, *at as f32 / BAND_FADE_FRAMES as f32),
            None => (1.0, 1.0),
        }
    }

    fn step(&mut self) -> bool {
        let Some(a) = &mut self.anim else {
            return false;
        };
        a.at += 1;
        let len = if a.next.is_some() {
            BAND_FADE_FRAMES
        } else {
            SQUASH_FRAMES
        };
        if a.at >= len {
            if let Some(n) = a.next.take() {
                self.name = n;
            } else if a.kind == BandKind::Out {
                self.shown = false;
            }
            self.anim = None;
        }
        true
    }
}

// ---- 24: the picture on layer 6 -----------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Plate {
    pub name: String,
    pub shown: bool,
    /// A wipe in (true) or out, and its frame.
    pub wipe: Option<(bool, i32)>,
}

impl Plate {
    fn step(&mut self) -> bool {
        let Some((coming, f)) = &mut self.wipe else {
            return false;
        };
        *f += 1;
        if *f >= PLATE_FRAMES {
            self.shown = *coming;
            self.wipe = None;
        }
        true
    }
}

// ---- 1002: the mosaic ---------------------------------------------------

/// The picture turns into larger and larger blocks while it fades to
/// black (`out`), or the other way round.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Mosaic {
    pub from: i32,
    pub to: i32,
    pub frames: i32,
    pub at: i32,
    pub out: bool,
}

impl Mosaic {
    pub fn new(from: i32, to: i32, frames: i32) -> Self {
        Mosaic {
            from,
            to,
            frames: frames.max(1),
            at: 0,
            out: from < to,
        }
    }

    /// Side of the blocks on this frame.
    pub fn block(&self) -> i32 {
        let step = (self.to - self.from) as f32 / self.frames as f32;
        (self.from as f32 + step * self.at as f32) as i32
    }

    /// Opacity of the black over it, 0 to 255.
    pub fn black(&self) -> u8 {
        let per = 255.0 / self.frames as f32;
        let a = if self.out {
            per * self.at as f32
        } else {
            255.0 - per * self.at as f32
        };
        a.clamp(0.0, 255.0) as u8
    }
}

/// Averages the colour over squares of `block` pixels.
pub fn mosaic(canvas: &mut Canvas, block: i32) {
    if block <= 1 {
        return;
    }
    *canvas = canvas.rasterize();
    let (w, h) = (canvas.width as i32, canvas.height as i32);
    let mut y = 0;
    while y < h {
        let mut x = 0;
        while x < w {
            let (bw, bh) = (block.min(w - x), block.min(h - y));
            let mut sum = [0u32; 3];
            for j in 0..bh {
                for i in 0..bw {
                    let k = (((y + j) * w + x + i) * 4) as usize;
                    for c in 0..3 {
                        sum[c] += canvas.rgba[k + c] as u32;
                    }
                }
            }
            let n = (bw * bh) as u32;
            for j in 0..bh {
                for i in 0..bw {
                    let k = (((y + j) * w + x + i) * 4) as usize;
                    for c in 0..3 {
                        canvas.rgba[k + c] = (sum[c] / n) as u8;
                    }
                    canvas.rgba[k + 3] = 255;
                }
            }
            x += block;
        }
        y += block;
    }
}

// ---- 25: the tutorial ---------------------------------------------------

/// Where the OK button is, and its size in `OKbotton.akb` (rows: normal,
/// pointer over, pressed).
pub const OK_RECT: (i32, i32, u32, u32) = (1028, 566, 102, 44);
/// The one hit area of `TUTORIAL.AREA`.
pub const OK_AREA: i32 = 1;
pub const SOUND_CHANNEL: i32 = 4;
pub const SOUND_OPEN: &str = "ses_009.wav";

/// A tutorial picture (`tutorial01.akb` to `tutorial04.akb`, two more on
/// the fan disc) with an OK
/// button, shown until the button is clicked.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Tutorial {
    pub n: i32,
    pub hover: bool,
    pub pressed: bool,
    /// Frames since it opened.
    pub age: i32,
    /// Frames since it was closed; it fades out and goes.
    pub closing: Option<i32>,
}

impl Tutorial {
    pub fn new(n: i32) -> Self {
        Tutorial {
            n,
            hover: false,
            pressed: false,
            age: 0,
            closing: None,
        }
    }

    pub fn picture(&self) -> String {
        format!("tutorial{:02}.akb", self.n.clamp(0, 5) + 1)
    }

    pub fn up(&self) -> bool {
        self.closing.is_none()
    }

    fn gone(&self) -> bool {
        self.closing.is_some_and(|c| c >= TUTORIAL_FADE)
    }

    fn step(&mut self) -> bool {
        match &mut self.closing {
            Some(c) => *c += 1,
            None if self.age < TUTORIAL_FADE => self.age += 1,
            None => return false,
        }
        true
    }

    /// Opacity of the picture, 0 to 255.
    pub fn alpha(&self) -> u8 {
        let f = match self.closing {
            Some(c) => TUTORIAL_FADE - c,
            None => self.age,
        };
        (f.clamp(0, TUTORIAL_FADE) * 255 / TUTORIAL_FADE) as u8
    }

    pub fn on_button(x: i32, y: i32) -> bool {
        let (l, t, w, h) = OK_RECT;
        x >= l && y >= t && x < l + w as i32 && y < t + h as i32
    }
}

// ---- drawing ------------------------------------------------------------

fn sprite(
    canvas: &mut Canvas,
    img: &Arc<Image>,
    part: (u32, u32, u32, u32),
    corners: [[f32; 2]; 3],
    alpha: u8,
) {
    canvas.draw_sprite(Some(img), part, corners, [255, 255, 255, alpha], false);
}

fn draw_flies(canvas: &mut Canvas, b: &Bg30, sheet: &Arc<Image>) {
    for f in b.flies.iter().filter(|f| f.shown && f.drawn) {
        let cell = f.face;
        let part = ((cell % 6 * 128) as u32, (cell / 6 * 128) as u32, 128, 128);
        let s = f.scale();
        let (cx, cy) = (f.pos.0 as f32 + 64.0, f.pos.1 as f32 + 64.0);
        let (sin, cos) = (f.angle as f32).to_radians().sin_cos();
        let half = 64.0 * s;
        let at = |dx: f32, dy: f32| [cx + dx * cos - dy * sin, cy + dx * sin + dy * cos];
        let corners = [at(-half, -half), at(half, -half), at(-half, half)];
        sprite(canvas, sheet, part, corners, 255);
    }
}

/// The web's rows over black, as layer 6 holds them when the slide of
/// the web is frozen there.
fn veil_image(web: &Image, rows: &[(i32, i32, i32)]) -> Image {
    let mut rgba = vec![0u8; (W * H * 4) as usize];
    for px in rgba.chunks_exact_mut(4) {
        px[3] = 255;
    }
    for &(dy, sy, h) in rows.iter().filter(|r| r.1 >= 0) {
        for y in 0..h {
            for x in 0..W {
                let (Some(src), d) = (
                    web.rgba.get((((sy + y) * W + x) * 4) as usize..),
                    (((dy + y) * W + x) * 4) as usize,
                ) else {
                    continue;
                };
                let a = src[3] as u32;
                for c in 0..3 {
                    rgba[d + c] = (src[c] as u32 * a / 255) as u8;
                }
            }
        }
    }
    Image {
        width: W as u32,
        height: H as u32,
        rgba,
    }
}

fn draw_view(canvas: &mut Canvas, v: &View, assets: &mut Assets) {
    let corners = |h: f32| {
        let (x, y) = (-v.pos.0 as f32, -v.pos.1 as f32);
        [
            [x, y],
            [x + (VIEW_W * 4) as f32, y],
            [x, y + (VIEW_H * 4) as f32 * h],
        ]
    };
    if let Ok(img) = assets.image(&v.name) {
        let shown = if v.glitch {
            Arc::new(glitched(&img))
        } else {
            img.clone()
        };
        sprite(
            canvas,
            &shown,
            (0, 0, img.width, img.height),
            corners(1.0),
            255,
        );
    }
    if let Some((next, alpha)) = &v.change {
        if let Ok(img) = assets.image(next) {
            let a = (*alpha).clamp(0, 255) as u8;
            sprite(canvas, &img, (0, 0, img.width, img.height), corners(1.0), a);
        }
    }
    if let Ok(eye) = assets.image("search_eye.akb") {
        canvas.draw_part(&eye, (0, 0, eye.width, eye.height), 0, 0, false, 255);
    }
}

/// The monitor picture: the picture itself in its 3 pixel border; inside
/// it, the picture's colours dimmed to the scan lines' opacity over black
/// (the lines roll by `phase` rows). The layer stays as opaque as the
/// picture.
fn monitor_image(pic: &Image, lines: &Image, phase: i32) -> Image {
    let (w, h) = (VIEW_W, VIEW_H);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let b = MONITOR_BORDER;
    for y in 0..h.min(pic.height as i32) {
        for x in 0..w.min(pic.width as i32) {
            let k = ((y * w + x) * 4) as usize;
            let p = &pic.rgba[((y * pic.width as i32 + x) * 4) as usize..][..4];
            rgba[k..k + 4].copy_from_slice(p);
            if x < b || y < b || x >= w - b || y >= h - b {
                continue;
            }
            let sy = (y + phase).min(lines.height as i32 - 1);
            let la = lines
                .rgba
                .get(((sy * lines.width as i32 + x) * 4 + 3) as usize)
                .copied()
                .unwrap_or(0) as u32;
            for c in 0..3 {
                rgba[k + c] = match la {
                    0 => 0,
                    255 => p[c],
                    _ => (p[c] as u32 * la / 255) as u8,
                };
            }
        }
    }
    Image {
        width: w as u32,
        height: h as u32,
        rgba,
    }
}

impl Renderer {
    /// Draws the overlays of the commands read in [`self`](crate::games::butterflyseeker::overlay)
    /// over what is drawn so far, under the message window.
    pub(crate) fn draw_butterflyseeker_overlays(
        &mut self,
        canvas: &mut Canvas,
        scene: &Scene,
        assets: &mut Assets,
    ) -> Result<()> {
        let o = &scene.bsfx;
        // What the scene looks like without the overlays: the picture the
        // mosaic works on.
        let base = o.mosaic.is_some().then(|| canvas.clone());
        if let Some(b) = o.bg30.as_ref().filter(|b| b.shown) {
            // The butterflies are under the web's layer.
            if let Ok(sheet) = assets.image("bg30_1.akb") {
                draw_flies(canvas, b, &sheet);
            }
            if let Ok(web) = assets.image("bg30.akb") {
                for (dy, sy, h) in b.rows() {
                    if sy < 0 {
                        canvas.fill(0, dy, W as u32, h as u32, [0, 0, 0, 255]);
                    } else {
                        let part = (0, sy as u32, W as u32, h as u32);
                        canvas.draw_part(&web, part, 0, dy, false, 255);
                    }
                }
                if let Some((rows, a)) = b.veil() {
                    let img = Arc::new(veil_image(&web, &rows));
                    canvas.draw_part(&img, (0, 0, img.width, img.height), 0, 0, false, a as u8);
                }
            }
        }
        if let Some(v) = o.view.as_ref().filter(|v| v.shown) {
            draw_view(canvas, v, assets);
        }
        if let Some(m) = o.monitor.as_ref().filter(|m| m.shown && m.loaded) {
            if let (Ok(pic), Ok(lines)) = (assets.image(&m.name), assets.image("monitor_line.akb"))
            {
                let img = Arc::new(monitor_image(&pic, &lines, m.phase()));
                let s = m.open();
                if s > 0.0 {
                    let (l, t) = MONITOR_AT;
                    let mid = t as f32 + VIEW_H as f32 / 2.0;
                    let half = VIEW_H as f32 / 2.0 * s;
                    let corners = [
                        [l as f32, mid - half],
                        [(l + VIEW_W) as f32, mid - half],
                        [l as f32, mid + half],
                    ];
                    sprite(canvas, &img, (0, 0, img.width, img.height), corners, 255);
                }
            }
        }
        if let Some(b) = o.band.as_ref().filter(|b| b.shown) {
            let (squash, fade) = b.look();
            let mut draw_one = |name: &str, alpha: u8, canvas: &mut Canvas| {
                if let Ok(img) = assets.image(name) {
                    let x = (W - img.width as i32) / 2;
                    let y = (480 - img.height as i32) / 2;
                    let mid = y as f32 + img.height as f32 / 2.0;
                    let half = img.height as f32 / 2.0 * squash;
                    if half <= 0.0 {
                        return;
                    }
                    let corners = [
                        [x as f32, mid - half],
                        [(x + img.width as i32) as f32, mid - half],
                        [x as f32, mid + half],
                    ];
                    sprite(canvas, &img, (0, 0, img.width, img.height), corners, alpha);
                }
            };
            draw_one(&b.name, 255, canvas);
            if let Some(next) = b.anim.as_ref().and_then(|a| a.next.as_deref()) {
                draw_one(next, (fade.clamp(0.0, 1.0) * 255.0) as u8, canvas);
            }
        }
        if let Some(p) = o.plate.as_ref().filter(|p| p.shown || p.wipe.is_some()) {
            if let Ok(img) = assets.image(&p.name) {
                match p.wipe {
                    None => canvas.draw_part(&img, (0, 0, img.width, img.height), 0, 0, false, 255),
                    Some((coming, f)) => self.wipe_picture(
                        canvas,
                        assets,
                        &img,
                        PLATE_RULE,
                        (coming, f),
                        PLATE_FRAMES,
                    )?,
                }
            }
        }
        if let (Some(m), Some(base)) = (&o.mosaic, base) {
            // Layer 6 holds the mosaic of the picture under it, opaque, and
            // covers everything the overlays drew.
            *canvas = base;
            mosaic(canvas, m.block());
            let a = m.black();
            if a > 0 {
                canvas.fill(0, 0, canvas.width, canvas.height, [0, 0, 0, a]);
            }
        } else if o.black {
            canvas.fill(0, 0, canvas.width, canvas.height, [0, 0, 0, 255]);
        }
        if let Some(s) = o.slush {
            if let Ok(img) = assets.image("slush.akb") {
                let step = if s < SLUSH_FRAMES {
                    (true, s)
                } else {
                    (false, s - SLUSH_FRAMES)
                };
                self.wipe_picture(canvas, assets, &img, SLUSH_RULE, step, SLUSH_FRAMES)?;
            }
        }
        if let Some(p) = &o.pan {
            p.draw(canvas, assets);
        }
        if let Some(t) = &o.tutorial {
            if let Ok(img) = assets.image(&t.picture()) {
                canvas.draw_part(&img, (0, 0, img.width, img.height), 0, 0, false, t.alpha());
            }
            if let Ok(sheet) = assets.image("OKbotton.akb") {
                let (l, top, w, h) = OK_RECT;
                let row = if t.pressed {
                    2
                } else if t.hover {
                    1
                } else {
                    0
                };
                canvas.draw_part(&sheet, (0, row * h, w, h), l, top, false, t.alpha());
            }
        }
        Ok(())
    }
}

impl Renderer {
    /// A picture of the full screen wiped in (`coming`) or out through a
    /// rule picture, `frame` frames into the wipe of `frames` frames, as
    /// every sprite rule wipe goes.
    fn wipe_picture(
        &mut self,
        canvas: &mut Canvas,
        assets: &mut Assets,
        img: &Arc<Image>,
        rule: u32,
        (coming, frame): (bool, i32),
        frames: i32,
    ) -> Result<()> {
        let draw = |c: &mut Canvas| -> Result<()> {
            c.draw_part(img, (0, 0, img.width, img.height), 0, 0, false, 255);
            Ok(())
        };
        let (w, h) = (canvas.width, canvas.height);
        let level = wipe_level(frame.max(0) as u64, frames);
        let without = canvas.clone();
        let mut with = canvas.clone();
        draw(&mut with)?;
        let mask = self.rule_mask(assets, rule, (0, 0), (1280, 720), canvas);
        let own = Self::own_opacity(w, h, |c| draw(c))?;
        let rule = mask.as_deref().map(Vec::as_slice);
        *canvas = if coming {
            Canvas::blend_capped(&without, &with, level, rule, &own)
        } else {
            let full = vec![255u8; own.len()];
            Canvas::blend_capped(&with, &without, level, rule, &full)
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pan_starts_and_ends_on_its_points() {
        assert_eq!(pan_at(0, 0), (0, 0));
        // Held at the last point once the parameter reaches 3.
        let end = pan_frames();
        for seg in 0..PAN.len() {
            assert_eq!(pan_at(seg, end), PAN[seg][2], "segment {seg}");
        }
        // Segments join: each ends where the next starts.
        for seg in 0..PAN.len() {
            assert_eq!(PAN[seg][2], PAN[(seg + 1) % PAN.len()][0]);
        }
    }

    #[test]
    fn the_pan_stays_in_the_picture() {
        for seg in 0..PAN.len() {
            for k in 0..=pan_frames() {
                let (x, y) = pan_at(seg, k);
                assert!((0..=1280).contains(&x) && (0..=720).contains(&y));
            }
        }
    }

    #[test]
    fn the_view_changes_segment_after_the_last_point() {
        let mut o = Overlays::default();
        let mut v = View::default();
        v.load("ev17_01.akb");
        v.step(&mut o);
        assert_eq!((v.seg, v.pos), (0, (0, 0)));
        let mut frames = 1;
        while v.seg == 0 {
            v.step(&mut o);
            frames += 1;
            assert!(frames < 1000);
        }
        // 410 frames on the curve, one held on the last point, then the
        // next segment starts.
        assert_eq!(frames, pan_frames() + 2);
        // The curve starts a hair short of the point; the pan truncates.
        assert!((v.pos.0 - 640).abs() <= 1 && (v.pos.1 - 360).abs() <= 1);
    }

    #[test]
    fn the_web_scroll_wraps_over_the_top_rows() {
        let mut o = Overlays::default();
        let mut b = Bg30::new();
        // The layer starts black.
        assert_eq!(b.rows(), vec![(0, -1, 720)]);
        b.set_mode(2, true);
        b.step(&mut o);
        assert_eq!(b.rows(), vec![(0, 0, 720)]);
        // The picture drawn is the one of the counter before the step.
        b.counter = 1440 + 100;
        b.parity = 0;
        b.step(&mut o);
        assert_eq!(b.rows(), vec![(0, 620, 100), (100, 0, 620)]);
        b.counter = 1000;
        b.parity = 0;
        b.step(&mut o);
        assert_eq!(b.rows(), vec![(0, 440, 720)]);
        // The web steps on every other frame.
        b.step(&mut o);
        assert_eq!(b.counter, 1001);
    }

    #[test]
    fn the_intro_drops_the_web_over_black() {
        let mut o = Overlays::default();
        let mut b = Bg30::new();
        b.set_mode(0, true);
        b.step(&mut o);
        assert_eq!(b.rows(), vec![(0, 2170, 1), (1, -1, 719)]);
        for _ in 0..2 * 719 {
            b.step(&mut o);
        }
        assert_eq!(b.rows(), vec![(0, 1451, 720)]);
    }

    #[test]
    fn mode_one_slides_the_old_picture_down() {
        let mut o = Overlays::default();
        let mut b = Bg30::new();
        b.set_mode(2, true);
        b.step(&mut o);
        b.set_mode(1, false);
        b.parity = 0;
        b.step(&mut o);
        // Row 0 is the web's row 1439; the old picture (web rows 0 to 718)
        // begins at row 1.
        assert_eq!(b.rows(), vec![(0, 1439, 1), (1, 0, 719)]);
        b.step(&mut o);
        b.step(&mut o);
        assert_eq!(b.rows(), vec![(0, 1438, 2), (2, 0, 718)]);
    }

    #[test]
    fn mode_two_during_the_slide_freezes_it_and_fades_it_out() {
        let mut o = Overlays::default();
        let mut b = Bg30::new();
        b.set_mode(1, false);
        b.step(&mut o);
        b.set_mode(2, false);
        b.step(&mut o);
        assert_eq!(b.counter, LOOP_FROM);
        assert_eq!(b.veil().map(|v| v.1), Some(255));
        for _ in 0..63 {
            b.step(&mut o);
        }
        assert_eq!(b.veil().map(|v| v.1), Some(3));
        b.step(&mut o);
        assert!(b.veil().is_none());
    }

    #[test]
    fn the_third_butterfly_is_the_first_of_the_second_row() {
        let mut o = Overlays::default();
        let mut b = Bg30::new();
        b.set_mode(2, true);
        for _ in 0..4 {
            b.step(&mut o);
        }
        let rows: Vec<i32> = b.flies.iter().map(|f| f.goal.1).collect();
        assert_eq!(rows, vec![-128, -128, -256, -256]);
        assert_eq!(b.flies[0].delay + b.flies[1].delay, 0);
        assert!(b.flies[2].delay >= 32);
    }

    #[test]
    fn the_monitor_dims_the_picture_to_the_lines_and_stays_opaque() {
        let pic = Image {
            width: 640,
            height: 360,
            rgba: [200, 100, 50, 255].repeat(640 * 360),
        };
        let mut lines = vec![0u8; 640 * 360 * 4];
        for (i, px) in lines.chunks_exact_mut(4).enumerate() {
            let y = i / 640;
            px.copy_from_slice(&[255, 255, 255, if y % 2 == 0 { 255 } else { 200 }]);
        }
        let lines = Image {
            width: 640,
            height: 360,
            rgba: lines,
        };
        let m = monitor_image(&pic, &lines, 0);
        let at = |x: usize, y: usize| m.rgba[(y * 640 + x) * 4..][..4].to_vec();
        // The border is the picture.
        assert_eq!(at(1, 100), vec![200, 100, 50, 255]);
        // Bright line row, dim line row.
        assert_eq!(at(100, 100), vec![200, 100, 50, 255]);
        assert_eq!(at(100, 101), vec![156, 78, 39, 255]);
        // Rolled by a row.
        let m = monitor_image(&pic, &lines, 1);
        assert_eq!(m.rgba[(100 * 640 + 100) * 4], 156);
    }

    #[test]
    fn butterflies_fly_up_then_drift_down() {
        let mut o = Overlays::default();
        let mut b = Bg30::new();
        b.set_mode(2, true);
        b.shown = true;
        for _ in 0..40 {
            b.step(&mut o);
        }
        assert_eq!(b.flies.len(), 30.min(40));
        let first = &b.flies[0];
        assert!(first.drawn);
        assert!(first.pos.1 < FLY_FROM.1);
        for _ in 0..200 {
            b.step(&mut o);
        }
        assert!(b.flies.iter().any(|f| f.state == 1));
        assert!(b.flies.len() <= MAX_FLIES);
    }

    #[test]
    fn the_mosaic_runs_from_one_block_size_to_the_other() {
        let m = Mosaic::new(32, 2, 64);
        assert!(!m.out);
        assert_eq!((m.block(), m.black()), (32, 255));
        let mut m = m;
        m.at = 63;
        assert_eq!((m.block(), m.black()), (2, 3));
        let m = Mosaic::new(2, 32, 64);
        assert!(m.out);
        assert_eq!((m.block(), m.black()), (2, 0));
    }

    #[test]
    fn a_mosaic_out_leaves_the_screen_black() {
        let mut o = Overlays::default();
        o.mosaic = Some(Mosaic::new(2, 32, 64));
        o.advance(64 * 1000 / 60 + 40);
        assert!(o.mosaic.is_none() && o.black);
        o.mosaic = Some(Mosaic::new(32, 2, 64));
        o.advance(64 * 1000 / 60 + 40);
        assert!(o.mosaic.is_none() && !o.black);
    }

    #[test]
    fn mosaic_averages_blocks() {
        let mut c = Canvas::new(4, 4);
        c.fill(0, 0, 2, 4, [200, 0, 0, 255]);
        c.fill(2, 0, 2, 4, [0, 0, 100, 255]);
        mosaic(&mut c, 4);
        let px = &c.rgba[..4];
        assert_eq!(px, [100, 0, 50, 255]);
    }

    #[test]
    fn the_tutorial_fades_in_and_goes_after_closing() {
        let mut o = Overlays::default();
        o.tutorial = Some(Tutorial::new(0));
        assert_eq!(o.tutorial.as_ref().unwrap().alpha(), 0);
        o.advance(1000);
        assert_eq!(o.tutorial.as_ref().unwrap().alpha(), 255);
        o.tutorial.as_mut().unwrap().closing = Some(0);
        o.advance(1000);
        assert!(o.tutorial.is_none());
        assert_eq!(Tutorial::new(3).picture(), "tutorial04.akb");
        assert!(Tutorial::on_button(1030, 570) && !Tutorial::on_button(1027, 570));
    }

    #[test]
    fn the_squash_frames_run_the_monitor_on_and_off() {
        let mut m = Monitor {
            shown: true,
            anim: Some((true, 0)),
            ..Default::default()
        };
        assert_eq!(m.open(), 0.0);
        m.step();
        assert_eq!(m.open(), 0.25);
        for _ in 0..SQUASH_FRAMES {
            m.step();
        }
        assert!(m.anim.is_none() && m.shown && m.open() == 1.0);
        m.anim = Some((false, 0));
        for _ in 0..SQUASH_FRAMES {
            m.step();
        }
        assert!(!m.shown);
    }

    #[test]
    fn glitch_shifts_rows_by_a_sine() {
        let img = Image {
            width: 640,
            height: 360,
            rgba: vec![255; 640 * 360 * 4],
        };
        let g = glitched(&img);
        // Row 0: phase 41 degrees, shift +52 pixels to the right.
        assert_eq!(g.rgba[3], 0);
        assert_eq!(g.rgba[(52 * 4 + 3) as usize], 255);
    }
}

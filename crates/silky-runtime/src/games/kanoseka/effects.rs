//! Screen effects of 缶詰少女ノ終末世界 (`Game.33`, `989`, `1001`, `1002` and
//! `1005`), read from its executable, on the sprite stage of
//! [`crate::games::apeiria::anim`].
//!
//! The drawing order is the sprite priority. The game's layer 0 (the
//! background) is what effects write into at priority [`BACKGROUND`]; what
//! they leave there stays until the background changes. Priorities under
//! [`CHARACTERS`] lie behind the standing characters, layer 6 and the
//! handwritten lines over them. What keeps running is recorded in [`Kept`],
//! which saves keep, and [`Runtime::kanoseka_load`] puts it up again.

use std::sync::Arc;

use silky_vm::Flow;

use super::looks::{KanoLook, NOISE, NOISE_SHIFT, STRIP, TEXT_FRAMES, WAVE};
use crate::games::apeiria::anim::{flag, Key, Look, Sprite, Stage, Step};
use crate::games::apeiria::effects::{rand, User};
use crate::games::Call;
use crate::host::{FollowUp, Runtime};

/// Owners of the stage's sprites, by command; [`LEFT`] owns what stays in
/// the background after its effect.
pub const LETTERS: u32 = 33;
pub const SPIRAL: u32 = 989;
pub const SCREEN: u32 = 1001;
pub const EFFECT: u32 = 1002;
pub const LEFT: u32 = 0x1000;

/// Priorities: layer 0, the sprites just over it, the standing characters,
/// layer 6, the screen's cover over it and the handwritten lines.
pub const BACKGROUND: i32 = 0;
const ABOVE_BACKGROUND: i32 = 1;
pub const CHARACTERS: i32 = 5;
const LAYER6: i32 = 12;
const COVER: i32 = 14;
const LETTER_Z: i32 = 21;

/// Frames of the looping steps of `Game.1001`.
const LOOP: i32 = 640;
/// Markers after the body of the effects that sub 2 lets finish.
const MARKERS: usize = 8;

/// `Game.1001` type 0: turns of the ghost, one segment of 64 frames after
/// another, its opacity and the point it turns about.
const FALL_TURNS: [i32; 6] = [4, 0, 6, 2, 4, 0];
const FALL_SEGMENT: i32 = 64;
const FALL_ALPHA: u8 = 64;
const FALL_CENTRE: (f32, f32) = (320.0, 540.0);
/// Type 5: the colours it goes through, 512 frames from each to the next.
const RASTER_COLOURS: [u32; 6] = [0, 0xff0000, 0x0000ff, 0xffffff, 0x00ff00, 0x0000ff];
const RASTER_SEGMENT: i32 = 512;
const NOISE_WIDTH: f32 = NOISE_SHIFT as f32;
/// Type 6: the red glow, in frames in, held and out.
const ALARM: &str = "eff01.akb";
const ALARM_FRAMES: (i32, i32, i32) = (32, 8, 24);
/// Type 9: the flowers' picture and grid, how many are up at most, and the
/// life of one.
const FLOWER: &str = "eff02.akb";
const FLOWER_SIZE: i32 = 64;
const GRID: (i32, i32) = (20, 12);
const FLOWERS: usize = 40;
const FLOWER_LIFE: i32 = 256;
const FLOWER_ALPHA: i32 = 128;
/// The orders the four quarters of the grid are taken in, four flowers at a
/// time.
#[rustfmt::skip]
const QUARTERS: [[u8; 4]; 24] = [
    [0, 1, 2, 3], [0, 2, 3, 1], [0, 3, 1, 2], [0, 1, 3, 2], [0, 2, 1, 3], [0, 3, 2, 1],
    [1, 2, 3, 0], [1, 3, 0, 2], [1, 0, 2, 3], [1, 2, 0, 3], [1, 3, 2, 0], [1, 0, 3, 2],
    [2, 3, 0, 1], [2, 0, 1, 3], [2, 1, 3, 0], [2, 3, 1, 0], [2, 0, 3, 1], [2, 1, 0, 3],
    [3, 0, 1, 2], [3, 1, 2, 0], [3, 2, 0, 1], [3, 0, 2, 1], [3, 1, 0, 2], [3, 2, 1, 0],
];
/// Type 12: the rule the red waves wipe in through.
const RED_RULE: u32 = 18;
const RED_FRAMES: i32 = 128;
/// Type 14: the flames, their corner, scale and turn.
const FLAMES: &str = "eff04.akb";
const FLAMES_Y: f32 = 100.0;
const FLAMES_SCALE_AT: (f32, f32) = (640.0, 720.0);
const FLAMES_TURN_AT: (f32, f32) = (640.0, 360.0);
/// Type 16: the picture, its opacities and the frames of a pulse.
const BLINK_PICTURE: &str = "ev50_04.akb";
const BLINK_PEAKS: [i32; 3] = [128, 196, 200];
const BLINK_FRAMES: i32 = 136;
/// `Game.1001` types 10 and 11 and `Game.989`: (from, to, frames).
const TWISTS: [(i32, i32, i32); 2] = [(0, 180, 64), (180, 0, 64)];
const SPIRALS: [(i32, i32, i32); 3] = [(0, 180, 24), (0, 30, 1), (30, 0, 24)];

/// `Game.1002` sub 1, the set switched off: frames, the line and the rule.
const OFF_FRAMES: (i32, i32) = (4, 32);
const OFF_LINE: [i32; 4] = [0, 359, 1280, 2];
const OFF_RULE: u32 = 45;
/// Sub 2: frames of the ghost turning back.
const BACK_FRAMES: i32 = 6;
/// Sub 4: the cans, their cell and line, frames and the step between them.
const CANS: &str = "wait.akb";
const CAN: u32 = 108;
const CAN_Y: i32 = 306;
const CAN_STEP: i32 = 40;
const CAN_FRAMES: i32 = 199;
/// Sub 5 and 6 and 7.
const GLITCH_FRAMES: i32 = 4;
const PLACES_FRAMES: i32 = 128;
const RIPPLE_FRAMES: i32 = 128;
const RING: &str = "eff03.akb";
const RINGS: usize = 5;
const RING_AT: (f32, f32) = (384.0, 104.0);
const RING_MIDDLE: (f32, f32) = (256.0, 256.0);
const RING_SCALE: (f32, f32) = (0.0625, 4.0);
const RING_GROW: i32 = 64;
/// Sub 8: the pictures wiped in one after another and their rules.
const LAST_PICTURES: [(&str, u32); 4] = [
    ("ev67_01.akb", 61),
    ("ev67_02.akb", 302),
    ("ev67_03.akb", 303),
    ("ev67_04.akb", 304),
];
const LAST_FRAMES: i32 = 168;
const LAST_FADE: i32 = 128;

/// `Game.33`: frames of sub 2, and frames and rule of sub 3.
const LINE_FADE: i32 = 12;
const PAGE_WIPE: (i32, u32) = (16, 35);
/// The layer the scripts load the handwriting into.
const LETTER_LAYER: i32 = 5;

const WHITE: u32 = 0xff_ffff;

/// What goes on until a command ends it; saved with the game.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Kept {
    /// The type of `Game.1001` running.
    pub effect: Option<i32>,
    /// A background `Game.989` left twisted, and by how much.
    pub twist: Option<(Option<String>, i32)>,
    /// The picture in sprite 5, the engine's store that never shows: the
    /// text of `Game.1002(0, 1)` and the sheets of `Game.33`.
    pub store: Option<String>,
    /// The handwritten lines: the sheet they come from and the parts shown.
    /// The game does not put them back after a load.
    #[serde(skip)]
    pub letters: Option<Letters>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Letters {
    sheet: String,
    pieces: Vec<((u32, u32, u32, u32), (i32, i32))>,
}

/// The hand-written steps of these effects, run once a frame by `driver`.
#[derive(Debug, Clone)]
pub struct Fx {
    owner: u32,
    driver: u32,
    step: Kind,
}

#[derive(Debug, Clone)]
enum Kind {
    Noise {
        target: u32,
        kind: i32,
        frame: u32,
    },
    Fall {
        target: u32,
        frame: i32,
    },
    Raster {
        target: u32,
        frame: i32,
    },
    Red {
        target: u32,
        frame: i32,
    },
    Flames {
        target: u32,
        frame: u32,
    },
    Pile {
        target: u32,
    },
    Blink {
        target: u32,
        peak: i32,
    },
    Flowers(Box<Flowers>),
    Twist {
        from: i32,
        to: i32,
    },
    Text,
    Cans,
    Ripple {
        rings: Vec<u32>,
        ring: usize,
        count: i32,
        age: [i32; RINGS],
        alpha: [i32; RINGS],
    },
}

/// The flowers of type 9: a pair of sprites each.
#[derive(Debug, Clone)]
struct Flowers {
    pairs: Vec<((u32, u32), Option<Flower>)>,
    delay: i32,
    row: Option<usize>,
    taken: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Flower {
    cell: (i32, i32),
    age: i32,
    large: bool,
}

/// The opacity of the static at `frame` of type `kind`, as the threshold a
/// pixel's random byte has to reach.
fn threshold(kind: i32, frame: u32) -> u16 {
    let c = frame as f32;
    let level = match kind {
        1 => 0.02,
        2 => 0.5,
        3 | 4 => {
            let from = if kind == 3 { 0.5 } else { 0.0 };
            if frame > 127 {
                return 0;
            }
            c * (1.0 - from) * (1.0 / 128.0) + from
        }
        7 => 0.7,
        8 => {
            let (to, from): (f32, f32) = (0.01, 0.7);
            if frame > 127 {
                to
            } else {
                (to - from) * c * (1.0 / 128.0) + from
            }
        }
        _ => 1.0,
    };
    ((1.0 - level) * 255.0) as u16
}

/// How far type 0's ghost is turned on frame `c`.
fn fall_angle(c: i32) -> i32 {
    let (segment, f) = (((c / FALL_SEGMENT) % 6) as usize, c % FALL_SEGMENT);
    let before = if segment == 0 {
        0
    } else {
        FALL_TURNS[segment - 1]
    };
    ((FALL_TURNS[segment] - before) as f32 * f as f32 / FALL_SEGMENT as f32 + before as f32) as i32
}

/// The colour of type 5 on frame `t`.
fn raster_colour(t: i32) -> [u8; 3] {
    let (f, k) = (t % RASTER_SEGMENT, ((t / RASTER_SEGMENT) % 6) as usize);
    let (a, b) = (RASTER_COLOURS[k], RASTER_COLOURS[(k + 1) % 6]);
    [16, 8, 0].map(|shift| {
        let (a, b) = ((a >> shift) as u8 as i32, (b >> shift) as u8 as i32);
        (a + (b - a) * f / RASTER_SEGMENT) as u8
    })
}

/// The waves of type 5: the noise in one colour.
fn waves(t: i32) -> Look {
    Look::Raster {
        source: Box::new(Look::Painted {
            source: Box::new(Look::picture(NOISE)),
            colour: raster_colour(t),
        }),
        amp: WAVE.0,
        step: WAVE.1,
        phase: (t + 1) as f32,
    }
}

/// The opacity of type 16's picture on frame `i` of a pulse.
fn blink_alpha(i: i32, peak: i32) -> u8 {
    (match i {
        ..64 => peak * i / 64,
        64..72 => peak,
        72..136 => peak - (i - 72) * peak / 64,
        _ => 0,
    }) as u8
}

/// The cans drawn on step `k` of the waiting sign: (cell, x).
fn cans(k: i32) -> Vec<(u32, i32)> {
    if k >= 4 {
        return vec![(0, 424), (1, 532), (2, 640), (4, 748)];
    }
    let x0 = (1172 - CAN as i32 * k) / 2;
    let mut row: Vec<(u32, i32)> = (0..k).map(|j| (j as u32, x0 + CAN as i32 * j)).collect();
    row.push((3, x0 + CAN as i32 * k));
    row
}

fn can_pieces(row: Vec<(u32, i32)>) -> impl Iterator<Item = ((u32, u32, u32, u32), (i32, i32))> {
    row.into_iter()
        .map(|(cell, x)| ((cell * CAN, 0, CAN, CAN), (x, CAN_Y)))
}

impl Flowers {
    /// One frame: a new flower when one is due.
    fn spawn(&mut self, rng: &mut u32) {
        self.delay -= 1;
        // Once the grid holds all it may, the count runs past and no
        // flower ever comes again.
        if self.delay != 0 || self.pairs.iter().all(|p| p.1.is_some()) {
            return;
        }
        let row = *self.row.get_or_insert_with(|| {
            self.taken = 0;
            rand(rng, 24) as usize
        });
        let cell = loop {
            let (mut col, mut line) = (rand(rng, 10), rand(rng, 6));
            let quarter = QUARTERS[row][self.taken];
            if quarter == 1 || quarter == 2 {
                col += GRID.0 / 2;
            }
            if quarter >= 2 {
                line += GRID.1 / 2;
            }
            if self
                .pairs
                .iter()
                .all(|p| p.1.is_none_or(|f| f.cell != (col, line)))
            {
                break (col, line);
            }
        };
        let large = rand(rng, 2) == 1;
        if let Some(free) = self.pairs.iter_mut().find(|p| p.1.is_none()) {
            free.1 = Some(Flower {
                cell,
                age: 0,
                large,
            });
        }
        self.delay = rand(rng, 16) + 16;
        self.taken += 1;
        if self.taken == 4 {
            self.row = None;
        }
    }
}

impl Flower {
    fn alpha(&self) -> Option<u8> {
        let a = self.age;
        (a < 2 * FLOWER_LIFE).then(|| {
            (if a < FLOWER_LIFE {
                FLOWER_ALPHA * a / FLOWER_LIFE
            } else {
                FLOWER_ALPHA * (2 * FLOWER_LIFE - a) / FLOWER_LIFE
            }) as u8
        })
    }

    /// The turns of its two sprites.
    fn turns(&self) -> (i32, i32) {
        (
            (self.age & 255) * 360 / 256,
            -360 - (self.age % 300) * 360 / 300,
        )
    }
}

fn sprite_of(sprites: &mut [Sprite], id: u32) -> Option<&mut Sprite> {
    sprites.iter_mut().find(|s| s.id == id)
}

impl Fx {
    pub fn owner(&self) -> u32 {
        self.owner
    }

    pub fn sprite(&self) -> u32 {
        self.driver
    }

    /// Frame `f` of `n` of the keyframe that runs it.
    pub fn tick(&mut self, sprites: &mut [Sprite], rng: &mut u32, f: i32, n: i32) {
        let driver = self.driver;
        match &mut self.step {
            Kind::Noise {
                target,
                kind,
                frame,
            } => {
                let threshold = threshold(*kind, *frame);
                *frame += 1;
                if let Some(s) = sprite_of(sprites, *target) {
                    s.look = Look::Kano(Box::new(KanoLook::Noise {
                        frame: *frame,
                        threshold,
                    }));
                }
            }
            Kind::Fall { target, frame } => {
                if let Some(s) = sprite_of(sprites, *target) {
                    s.turn = fall_angle(*frame) as f32;
                }
                *frame += 1;
            }
            Kind::Raster { target, frame } => {
                if let Some(s) = sprite_of(sprites, *target) {
                    s.look = waves(*frame);
                    s.shown = true;
                }
                *frame += 1;
            }
            Kind::Red { target, frame } => {
                if let Some(s) = sprite_of(sprites, *target) {
                    s.look = Look::Kano(Box::new(KanoLook::RedNoise { phase: *frame + 1 }));
                }
                *frame += 1;
            }
            Kind::Flames { target, frame } => {
                *frame += 1;
                if let Some(s) = sprite_of(sprites, *target) {
                    s.look = Look::Kano(Box::new(KanoLook::Columns {
                        name: FLAMES,
                        by: *frame / 4,
                    }));
                }
            }
            Kind::Pile { target } => {
                if let Some(Look::Kano(look)) = sprite_of(sprites, *target).map(|s| &mut s.look) {
                    if let KanoLook::Pile { count, .. } = look.as_mut() {
                        *count += 1;
                    }
                }
            }
            Kind::Blink { target, peak } => {
                if f == 1 {
                    *peak = BLINK_PEAKS[rand(rng, 3) as usize];
                }
                if let Some(s) = sprite_of(sprites, *target) {
                    s.shown = true;
                    s.alpha = blink_alpha(f, *peak);
                }
            }
            Kind::Flowers(flowers) => {
                flowers.spawn(rng);
                for ((a, b), slot) in flowers.pairs.iter_mut() {
                    let Some(flower) = slot else { continue };
                    let (alpha, turns) = (flower.alpha(), flower.turns());
                    for (id, turn) in [(*a, turns.0), (*b, turns.1)] {
                        if let Some(s) = sprite_of(sprites, id) {
                            s.shown = alpha.is_some();
                            s.alpha = alpha.unwrap_or(0);
                            s.turn = turn as f32;
                            s.x = (flower.cell.0 * FLOWER_SIZE) as f32;
                            s.y = (flower.cell.1 * FLOWER_SIZE - 24) as f32;
                            let k = if flower.large { 2.0 } else { 1.0 };
                            s.scale = (k, k);
                        }
                    }
                    flower.age += 1;
                    if alpha.is_none() {
                        *slot = None;
                    }
                }
            }
            Kind::Twist { from, to } => {
                let degrees = *from + (*to - *from) * f / n.max(1);
                if let Some(s) = sprite_of(sprites, driver) {
                    s.look = Look::Kano(Box::new(KanoLook::Twist { degrees }));
                }
            }
            Kind::Text => set_frame(sprites, driver, f),
            Kind::Cans => {
                if f % CAN_STEP == 0 {
                    if let Some(Look::Pieces { pieces, .. }) =
                        sprite_of(sprites, driver).map(|s| &mut s.look)
                    {
                        pieces.extend(can_pieces(cans(f / CAN_STEP)));
                    }
                }
            }
            Kind::Ripple {
                rings,
                ring,
                count,
                age,
                alpha,
            } => {
                if alpha[*ring] < 255 {
                    alpha[*ring] = *count * 255 / 4;
                } else if *ring + 1 < RINGS {
                    *count = 0;
                    *ring += 1;
                }
                for i in 0..=*ring {
                    age[i] = (age[i] + 1).min(RING_GROW);
                    let k = RING_SCALE.0
                        + (RING_SCALE.1 - RING_SCALE.0) * age[i] as f32 / RING_GROW as f32;
                    if let Some(s) = sprite_of(sprites, rings[i]) {
                        s.scale = (k, k);
                        s.alpha = alpha[i].min(255) as u8;
                    }
                }
                *count += 1;
            }
        }
    }

    /// The end of the keyframe, or its being cut.
    pub fn finish(&mut self, sprites: &mut [Sprite]) {
        match &mut self.step {
            Kind::Twist { to, .. } => {
                if let Some(s) = sprite_of(sprites, self.driver) {
                    s.look = Look::Kano(Box::new(KanoLook::Twist { degrees: *to }));
                }
            }
            Kind::Text => set_frame(sprites, self.driver, i32::MAX),
            Kind::Cans => {
                if let Some(Look::Pieces { pieces, .. }) =
                    sprite_of(sprites, self.driver).map(|s| &mut s.look)
                {
                    pieces.extend(can_pieces(cans(4)));
                }
            }
            Kind::Blink { target, .. } => {
                if let Some(s) = sprite_of(sprites, *target) {
                    s.shown = false;
                    s.alpha = 0;
                }
            }
            _ => {}
        }
    }
}

/// Brings the text of sprite `id` to frame `to` (at most its last).
fn set_frame(sprites: &mut [Sprite], id: u32, to: i32) {
    if let Some(Look::Kano(look)) = sprite_of(sprites, id).map(|s| &mut s.look) {
        if let KanoLook::Text { kind, frame, .. } = look.as_mut() {
            *frame = to.min(TEXT_FRAMES[*kind]);
        }
    }
}

fn kano(look: KanoLook) -> Look {
    Look::Kano(Box::new(look))
}

fn black() -> Look {
    Look::Fill {
        color: [0, 0, 0, 255],
        w: 1280,
        h: 720,
    }
}

fn white() -> Look {
    Look::Fill {
        color: [255; 4],
        w: 1280,
        h: 720,
    }
}

/// Puts `sprites` on the stage and starts them together; returns the
/// timeline and the steps.
fn start(st: &mut Stage, sprites: Vec<Sprite>) -> (u32, Vec<Step>) {
    let ids: Vec<u32> = sprites.iter().map(|s| s.id).collect();
    let g = st.id();
    let mut steps: Vec<Step> = sprites.into_iter().map(Step::Add).collect();
    steps.push(Step::Start(g, ids));
    (g, steps)
}

/// Starts sprites the script waits for and takes away those of them that
/// `keep` does not name.
fn blocking(st: &mut Stage, sprites: Vec<Sprite>, keep: &[u32]) {
    let gone = sprites
        .iter()
        .map(|s| s.id)
        .filter(|id| !keep.contains(id))
        .collect();
    let (g, mut steps) = start(st, sprites);
    steps.push(Step::Wait(g));
    steps.push(Step::Remove(gone));
    st.play(steps);
}

fn add_step(st: &mut Stage, owner: u32, driver: u32, step: Kind) -> u32 {
    let u = st.id();
    st.users.insert(
        u,
        User::Kano(Box::new(Fx {
            owner,
            driver,
            step,
        })),
    );
    u
}

/// A sprite that shows nothing and runs `step` once a frame for ever.
fn driver(st: &mut Stage, owner: u32, step: Kind, keys: impl FnOnce(u32) -> Vec<Key>) -> Sprite {
    let id = st.id();
    let u = add_step(st, owner, id, step);
    Sprite::new(id, owner, Look::Nothing, BACKGROUND)
        .shown()
        .keys(keys(u))
}

fn looping(u: u32) -> Vec<Key> {
    vec![Key::new(LOOP).user(u), Key::jump(0)]
}

/// A sprite that shows `look` and stays in layer 0 until the background
/// changes.
fn left(st: &mut Stage, look: Look) -> Sprite {
    let id = st.id();
    st.until_background.push(id);
    Sprite::new(id, LEFT, look, BACKGROUND).shown()
}

/// Takes away what earlier effects left in layer 0.
fn clear_left(st: &mut Stage) {
    st.clear(LEFT);
    st.until_background
        .retain(|id| st.sprites.iter().any(|s| s.id == *id));
}

/// A twist from `from` to `to` over `frames` on layer 0.
fn twist(st: &mut Stage, (from, to, frames): (i32, i32, i32)) -> Sprite {
    clear_left(st);
    let mut s = left(st, kano(KanoLook::Twist { degrees: from }));
    let u = add_step(st, SPIRAL, s.id, Kind::Twist { from, to });
    s.keys = vec![Key::new(frames).user(u)];
    s
}

/// Puts up the effect of `Game.1001` type `kind`.
fn start_screen(st: &mut Stage, kind: i32) {
    st.clear(SCREEN);
    let picture = |st: &mut Stage, look: Look, z: i32| Sprite::new(st.id(), SCREEN, look, z);
    let sprites = match kind {
        0 => {
            let mut s = picture(st, kano(KanoLook::Layer0), LAYER6).shown();
            s.alpha = FALL_ALPHA;
            s.turn_at = FALL_CENTRE;
            let step = Kind::Fall {
                target: s.id,
                frame: 0,
            };
            vec![s, driver(st, SCREEN, step, looping)]
        }
        1..=4 | 7 | 8 | 13 => {
            clear_left(st);
            let look = kano(KanoLook::Noise {
                frame: 0,
                threshold: 256,
            });
            let s = picture(st, look, BACKGROUND).shown();
            let step = Kind::Noise {
                target: s.id,
                kind,
                frame: 0,
            };
            vec![s, driver(st, SCREEN, step, looping)]
        }
        5 => {
            let s = picture(st, Look::Nothing, BACKGROUND).at(-NOISE_WIDTH, 0.0);
            let step = Kind::Raster {
                target: s.id,
                frame: 0,
            };
            vec![s, driver(st, SCREEN, step, looping)]
        }
        6 => {
            let (up, hold, down) = ALARM_FRAMES;
            let mut keys = vec![
                Key::new(up).show(true).fade(0, 255),
                Key::new(1).wait(hold),
                Key::new(down).fade(255, 0),
            ];
            keys.extend(vec![Key::marker(); MARKERS]);
            keys.push(Key::jump(0));
            vec![picture(st, Look::picture(ALARM), BACKGROUND)
                .adding()
                .keys(keys)]
        }
        9 => {
            let mut sprites = Vec::new();
            let mut pairs = Vec::new();
            for _ in 0..FLOWERS {
                let ids = [BACKGROUND, ABOVE_BACKGROUND].map(|z| {
                    let mut s = picture(st, Look::picture(FLOWER), z);
                    let middle = FLOWER_SIZE as f32 / 2.0;
                    (s.scale_at, s.turn_at) = ((middle, middle), (middle, middle));
                    let id = s.id;
                    sprites.push(s);
                    id
                });
                pairs.push(((ids[0], ids[1]), None));
            }
            let step = Kind::Flowers(Box::new(Flowers {
                pairs,
                delay: 1,
                row: None,
                taken: 0,
            }));
            sprites.push(driver(st, SCREEN, step, looping));
            sprites
        }
        10 | 11 => {
            let s = twist(st, TWISTS[(kind - 10) as usize]);
            let (_, steps) = start(st, vec![s]);
            st.play(steps);
            return;
        }
        12 => {
            let look = kano(KanoLook::RedNoise { phase: 1 });
            let v = picture(st, look, BACKGROUND).keys(vec![Key::new(RED_FRAMES)
                .show(true)
                .fade(0, 255)
                .wiping(RED_RULE, true)]);
            let step = Kind::Red {
                target: v.id,
                frame: 0,
            };
            vec![v, driver(st, SCREEN, step, looping)]
        }
        14 => {
            let look = kano(KanoLook::Columns {
                name: FLAMES,
                by: 0,
            });
            let mut s = picture(st, look, BACKGROUND)
                .at(0.0, FLAMES_Y)
                .adding()
                .shown();
            (s.scale, s.scale_at) = ((2.0, 2.0), FLAMES_SCALE_AT);
            (s.turn, s.turn_at) = (8.0, FLAMES_TURN_AT);
            let step = Kind::Flames {
                target: s.id,
                frame: 0,
            };
            vec![s, driver(st, SCREEN, step, looping)]
        }
        15 => {
            let look = kano(KanoLook::Pile {
                places: false,
                sepia: true,
                seed: st.id(),
                count: 0,
            });
            let s = picture(st, look, LAYER6).shown();
            let step = Kind::Pile { target: s.id };
            vec![s, driver(st, SCREEN, step, looping)]
        }
        16 => {
            let s = picture(st, Look::picture(BLINK_PICTURE), LAYER6);
            let step = Kind::Blink {
                target: s.id,
                peak: BLINK_PEAKS[0],
            };
            let d = driver(st, SCREEN, step, |u| {
                let mut keys = vec![Key::new(BLINK_FRAMES).user(u)];
                keys.extend(vec![Key::marker(); MARKERS]);
                keys.push(Key::jump(0));
                keys
            });
            vec![s, d]
        }
        _ => return,
    };
    let (_, steps) = start(st, sprites);
    st.play(steps);
}

/// `Game.1001` sub 1: the effect goes; what it wrote into layer 0 stays.
fn stop_screen(st: &mut Stage) {
    for s in st.sprites.iter_mut().filter(|s| s.owner == SCREEN) {
        if matches!(&s.look, Look::Kano(l) if matches!(**l, KanoLook::Noise { .. })) {
            s.owner = LEFT;
            st.until_background.push(s.id);
        }
    }
    st.clear(SCREEN);
}

/// `Game.1001` sub 2: the loops with markers play to the next one, then go.
fn finish_screen(st: &mut Stage) {
    let marked =
        |s: &Sprite| s.owner == SCREEN && s.keys.iter().any(|k| k.flags & flag::MARKER != 0);
    let Some(s) = st.sprites.iter_mut().find(|s| marked(s)) else {
        stop_screen(st);
        return;
    };
    s.keys.retain(|k| k.flags & flag::JUMP == 0);
    let group = s.group;
    let all = st
        .sprites
        .iter()
        .filter(|s| s.owner == SCREEN)
        .map(|s| s.id)
        .collect();
    st.play(vec![Step::Wait(group), Step::Remove(all)]);
}

impl Runtime {
    /// `Game.1001`.
    pub(crate) fn kanoseka_screen(&mut self, c: &Call) -> Option<silky_vm::Result<Flow>> {
        if self.scene_skip() {
            return self.done();
        }
        match c.sub {
            0 => {
                let kind = c.int(0);
                start_screen(&mut self.scene.effects, kind);
                self.scene.kano.effect = Some(kind);
                self.done()
            }
            1 => {
                stop_screen(&mut self.scene.effects);
                self.scene.kano.effect = None;
                self.done()
            }
            2 => {
                finish_screen(&mut self.scene.effects);
                self.scene.kano.effect = None;
                self.effect_wait()
            }
            _ => None,
        }
    }

    /// `Game.989` (the sub is the kind): the background twists and stays so.
    pub(crate) fn kanoseka_spiral(&mut self, c: &Call) -> Option<silky_vm::Result<Flow>> {
        let kind = usize::try_from(c.sub).ok().filter(|k| *k < SPIRALS.len())?;
        if self.scene_skip() {
            return self.done();
        }
        let spec = SPIRALS[kind];
        let st = &mut self.scene.effects;
        let s = twist(st, spec);
        // Back to untwisted, the background itself is what stays.
        let keep = [s.id];
        blocking(st, vec![s], if spec.1 == 0 { &[] } else { &keep });
        self.scene.kano.twist = (spec.1 != 0).then(|| (self.scene.background.clone(), spec.1));
        self.effect_wait()
    }

    /// `Game.1005` (the sub is its flag): with a flag the white of the
    /// flash stays. `None` for the flash that fades, which is Apeiria's.
    pub(crate) fn kanoseka_flush(&mut self, c: &Call) -> Option<silky_vm::Result<Flow>> {
        if c.sub == 0 {
            return None;
        }
        if self.scene_skip() {
            return self.done();
        }
        self.scene.zoom = Some(120);
        self.then = Some(FollowUp::KanosekaWhite);
        self.handled += 1;
        Some(Ok(self.transition(1, None)))
    }

    /// The white cover that stays after [`Runtime::kanoseka_flush`] and
    /// `Game.1002` sub 6.
    pub(crate) fn kanoseka_white(&mut self) {
        self.scene.zoom = None;
        self.scene.cover = Some(WHITE);
    }

    /// `Game.1002`: every sub makes the script wait.
    pub(crate) fn kanoseka_effect(&mut self, c: &Call) -> Option<silky_vm::Result<Flow>> {
        if self.scene_skip() {
            return self.done();
        }
        match c.sub {
            // (kind): handwriting and titles written out.
            0 => {
                let kind = usize::try_from(c.int(0)).ok().filter(|k| *k < 3)?;
                let sources = self.text_sources();
                let st = &mut self.scene.effects;
                let mut s = text_sprite(st, kind, sources);
                if kind < 2 {
                    clear_left(st);
                    st.until_background.push(s.id);
                } else {
                    s.z = LAYER6;
                    st.until_background.push(s.id);
                }
                s.owner = LEFT;
                let keep = [s.id];
                blocking(st, vec![s], &keep);
                self.effect_wait()
            }
            // (): the picture goes like a set switched off; black stays.
            1 => {
                let st = &mut self.scene.effects;
                clear_left(st);
                let (squeeze, wipe) = OFF_FRAMES;
                let flash = Sprite::new(st.id(), EFFECT, white(), LAYER6)
                    .adding()
                    .keys(vec![Key::new(squeeze).show(true).scaling(
                        (1.0, 1.0),
                        (1.0, 1.0 / 360.0),
                        (640.0, 360.0),
                    )]);
                let dark = left(st, black());
                let line = left(
                    st,
                    Look::Bars {
                        bars: vec![OFF_LINE],
                    },
                );
                let (keep, line_id) = ([dark.id, line.id], line.id);
                blocking(st, vec![dark, line, flash], &keep);
                let shade =
                    Sprite::new(st.id(), EFFECT, black(), LAYER6)
                        .keys(vec![Key::new(wipe).show(true).wiping(OFF_RULE, true)]);
                blocking(st, vec![shade], &[]);
                st.play(vec![Step::Remove(vec![line_id])]);
                self.effect_wait()
            }
            // (): type 0's ghost turns back and goes.
            2 => {
                let st = &mut self.scene.effects;
                let turned = st
                    .sprites
                    .iter()
                    .find(|s| s.owner == SCREEN && s.z == LAYER6)
                    .map(|s| s.turn as i32);
                st.clear(SCREEN);
                self.scene.kano.effect = None;
                if let Some(from) = turned {
                    let mut s =
                        Sprite::new(st.id(), EFFECT, kano(KanoLook::Layer0), LAYER6).keys(vec![
                            Key::new(BACK_FRAMES)
                                .show(true)
                                .turning(from, 360, FALL_CENTRE),
                        ]);
                    s.alpha = FALL_ALPHA;
                    blocking(st, vec![s], &[]);
                }
                self.effect_wait()
            }
            // (frames, to, from): the mosaic of 言の葉舞い散る夏の風鈴.
            3 => {
                self.mosaic(c.int(0), c.int(1), c.int(2));
                self.effect_wait()
            }
            // (): a row of cans, drawn into layer 0.
            4 => {
                let st = &mut self.scene.effects;
                let mut s = left(
                    st,
                    Look::Pieces {
                        name: CANS.into(),
                        w: 1280,
                        h: 720,
                        pieces: can_pieces(cans(0)).collect(),
                    },
                );
                let u = add_step(st, EFFECT, s.id, Kind::Cans);
                s.keys = vec![Key::new(CAN_FRAMES).user(u)];
                let keep = [s.id];
                blocking(st, vec![s], &keep);
                self.effect_wait()
            }
            // (): a glitch of a few frames.
            5 => {
                let st = &mut self.scene.effects;
                let s = Sprite::new(st.id(), EFFECT, kano(KanoLook::Glitch), BACKGROUND)
                    .keys(vec![Key::new(GLITCH_FRAMES).show(true)]);
                blocking(st, vec![s], &[]);
                self.effect_wait()
            }
            // (): places thrown one on another while the screen goes
            // white; the white stays.
            6 => {
                let st = &mut self.scene.effects;
                let seed = st.id();
                let look = kano(KanoLook::Pile {
                    places: true,
                    sepia: false,
                    seed,
                    count: 0,
                });
                let mut s = Sprite::new(st.id(), EFFECT, look, LAYER6);
                let u = add_step(st, EFFECT, s.id, Kind::Pile { target: s.id });
                s.keys = vec![Key::new(PLACES_FRAMES).show(true).user(u)];
                let cover = Sprite::new(st.id(), EFFECT, white(), COVER).keys(vec![Key::new(
                    PLACES_FRAMES,
                )
                .show(true)
                .fade(0, 255)]);
                blocking(st, vec![s, cover], &[]);
                self.then = Some(FollowUp::KanosekaWhite);
                self.effect_wait()
            }
            // (): rings spreading from the middle.
            7 => {
                let st = &mut self.scene.effects;
                let mut sprites: Vec<Sprite> = (0..RINGS)
                    .map(|_| {
                        let mut s = Sprite::new(st.id(), EFFECT, Look::picture(RING), BACKGROUND)
                            .at(RING_AT.0, RING_AT.1)
                            .shown();
                        s.alpha = 0;
                        s.scale_at = RING_MIDDLE;
                        s.scale = (RING_SCALE.0, RING_SCALE.0);
                        s
                    })
                    .collect();
                let step = Kind::Ripple {
                    rings: sprites.iter().map(|s| s.id).collect(),
                    ring: 0,
                    count: 0,
                    age: [0; RINGS],
                    alpha: [0; RINGS],
                };
                sprites.push(driver(st, EFFECT, step, |u| {
                    vec![Key::new(RIPPLE_FRAMES).user(u)]
                }));
                blocking(st, sprites, &[]);
                self.effect_wait()
            }
            // (): the last text over pictures wiping in.
            8 => {
                let sources = self.text_sources();
                let st = &mut self.scene.effects;
                clear_left(st);
                let mut sprites = Vec::new();
                for (j, (name, rule)) in LAST_PICTURES.into_iter().enumerate() {
                    let mut s = left(st, Look::picture(name));
                    s.shown = false;
                    s.keys = vec![Key::new(LAST_FRAMES)
                        .wait(j as i32 * LAST_FRAMES)
                        .show(true)
                        .wiping(rule, true)];
                    sprites.push(s);
                }
                let keep = [sprites[LAST_PICTURES.len() - 1].id];
                let mut text = text_sprite(st, 3, sources);
                text.z = LAYER6;
                text.keys.push(Key::new(LAST_FADE).show(false).fade(255, 0));
                sprites.push(text);
                blocking(st, sprites, &keep);
                self.effect_wait()
            }
            _ => None,
        }
    }

    /// The pictures of layers 2, 3, 5 and 6, which the texts are made of.
    fn text_sources(&self) -> Arc<[String; 4]> {
        Arc::new([2, 3, LETTER_LAYER, 6].map(|i| {
            let name = if i == LETTER_LAYER {
                self.scene.kano.store.as_ref()
            } else {
                self.scene.layers.get(&i)
            };
            name.cloned().unwrap_or_default()
        }))
    }

    /// `Game.33`, the handwritten lines.
    pub(crate) fn kanoseka_letters(&mut self, c: &Call) -> Option<silky_vm::Result<Flow>> {
        if self.scene_skip() {
            return self.done();
        }
        let sheet = || self.scene.kano.store.clone();
        match (c.sub, c.args.len()) {
            // (): an empty sheet over the screen.
            (0, 0) => {
                let letters = Letters {
                    sheet: sheet().unwrap_or_default(),
                    pieces: Vec::new(),
                };
                show_letters(&mut self.scene.effects, &letters);
                self.scene.kano.letters = Some(letters);
                self.done()
            }
            // (rule, frames, height, width, y, x, y on screen, x on
            // screen): a line is written through the rule.
            (1, 8) => {
                let (rule, frames) = (c.int(0).max(0) as u32, c.int(1));
                let (h, w) = (c.int(2).max(0) as u32, c.int(3).max(0) as u32);
                let from = (c.int(5).max(0) as u32, c.int(4).max(0) as u32);
                let at = (c.int(7), c.int(6));
                let sheet = sheet();
                let mut letters = self.scene.kano.letters.take().unwrap_or_default();
                if let Some(sheet) = sheet {
                    letters.sheet = sheet;
                }
                let part = (from.0, from.1, w, h);
                let st = &mut self.scene.effects;
                let look = Look::Reveal {
                    source: Box::new(Look::part(&letters.sheet, part)),
                    rule,
                    threshold: 0.0,
                    erasing: false,
                    stride: 1280,
                };
                let mut line =
                    Sprite::new(st.id(), LETTERS, look, LETTER_Z).at(at.0 as f32, at.1 as f32);
                let u = st.id();
                // The level of a sprite's rule wipe.
                st.users.insert(
                    u,
                    User::Ramp {
                        owner: LETTERS,
                        sprite: line.id,
                        step: 512.0 / (frames - 1).max(1) as f32,
                    },
                );
                line.keys = vec![Key::new(frames).show(true).user(u)];
                blocking(st, vec![line], &[]);
                letters.pieces.push((part, at));
                let id = st.slots.get(&(LETTERS, 0)).copied();
                match id {
                    Some(id) if st.sprites.iter().any(|s| s.id == id) => {
                        st.play(vec![Step::Look(id, letters_look(&letters))]);
                    }
                    _ => {
                        let sheet = letters.clone();
                        show_letters_after(st, &sheet);
                    }
                }
                self.scene.kano.letters = Some(letters);
                self.effect_wait()
            }
            // (): the lines fade away.
            (2, 0) => {
                self.scene.kano.letters = None;
                let st = &mut self.scene.effects;
                if let Some(id) = letter_sheet(st) {
                    let key = Key::new(LINE_FADE).show(false).fade(255, 0);
                    let g = st.id();
                    st.play(vec![
                        Step::Keys(id, vec![key]),
                        Step::Start(g, vec![id]),
                        Step::Wait(g),
                        Step::Remove(vec![id]),
                    ]);
                }
                self.effect_wait()
            }
            // (): the lines are wiped away and the sheet is empty again.
            (3, 0) => {
                if let Some(letters) = &mut self.scene.kano.letters {
                    letters.pieces.clear();
                    let empty = letters_look(letters);
                    let st = &mut self.scene.effects;
                    if let Some(id) = letter_sheet(st) {
                        let (frames, rule) = PAGE_WIPE;
                        let g = st.id();
                        st.play(vec![
                            Step::Keys(id, vec![Key::new(frames).wiping(rule, false)]),
                            Step::Start(g, vec![id]),
                            Step::Wait(g),
                            Step::Look(id, empty),
                        ]);
                        if let Some(s) = st.sprite(id) {
                            s.shown = true;
                        }
                    }
                }
                self.effect_wait()
            }
            _ => None,
        }
    }

    /// `Game.12` as far as the effects mind: a shown picture composes
    /// layer 0 anew, and the mosaic wants the background before the last.
    pub(crate) fn kanoseka_picture(&mut self, c: &Call) {
        match (c.sub, c.args.len()) {
            (0, 1) => self.scene.koto.old_background = self.scene.background.clone(),
            (2 | 3 | 4 | 6 | 11, _) => clear_left(&mut self.scene.effects),
            _ => {}
        }
    }

    /// Puts what keeps running up again after a load.
    pub(crate) fn kanoseka_load(&mut self) {
        let kept = self.scene.kano.clone();
        if let Some((background, degrees)) = kept.twist {
            if background == self.scene.background {
                let st = &mut self.scene.effects;
                clear_left(st);
                let s = left(st, kano(KanoLook::Twist { degrees }));
                st.play(vec![Step::Add(s)]);
            }
        }
        if let Some(kind) = kept.effect {
            start_screen(&mut self.scene.effects, kind);
        }
    }
}

/// A sprite that writes text `kind` out while the script waits.
fn text_sprite(st: &mut Stage, kind: usize, sources: Arc<[String; 4]>) -> Sprite {
    let id = st.id();
    let u = add_step(st, EFFECT, id, Kind::Text);
    let look = kano(KanoLook::Text {
        kind,
        frame: 0,
        sources,
    });
    debug_assert!(STRIP < TEXT_FRAMES[kind]);
    Sprite::new(id, EFFECT, look, BACKGROUND)
        .keys(vec![Key::new(TEXT_FRAMES[kind]).show(true).user(u)])
}

fn letters_look(letters: &Letters) -> Look {
    Look::Pieces {
        name: letters.sheet.clone(),
        w: 1280,
        h: 720,
        pieces: letters.pieces.clone(),
    }
}

/// The sheet of lines, while it is up.
fn letter_sheet(st: &Stage) -> Option<u32> {
    let id = *st.slots.get(&(LETTERS, 0))?;
    st.sprites.iter().any(|s| s.id == id).then_some(id)
}

fn show_letters(st: &mut Stage, letters: &Letters) {
    st.clear(LETTERS);
    show_letters_after(st, letters);
}

/// Puts the sheet up once the steps before are over.
fn show_letters_after(st: &mut Stage, letters: &Letters) {
    let id = st.id();
    st.slots.insert((LETTERS, 0), id);
    let s = Sprite::new(id, LETTERS, letters_look(letters), LETTER_Z).shown();
    st.play(vec![Step::Add(s)]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::apeiria::anim::TICK_MS;

    #[test]
    fn static_thresholds_are_the_programs() {
        for (kind, t) in [(1, 249), (2, 127), (7, 76), (13, 0)] {
            assert_eq!(threshold(kind, 0), t);
        }
        assert_eq!((threshold(3, 0), threshold(3, 128)), (127, 0));
        assert_eq!((threshold(4, 0), threshold(4, 200)), (255, 0));
        assert_eq!((threshold(8, 0), threshold(8, 128)), (76, 252));
    }

    #[test]
    fn the_ghost_turns_from_segment_to_segment() {
        assert_eq!(fall_angle(0), 0);
        assert_eq!(fall_angle(32), 2);
        assert_eq!(fall_angle(64), 4);
        assert_eq!(fall_angle(96), 2);
        assert_eq!(fall_angle(384 + 32), 2);
    }

    #[test]
    fn colours_pulses_and_cans() {
        assert_eq!(raster_colour(0), [0, 0, 0]);
        assert_eq!(raster_colour(256), [127, 0, 0]);
        assert_eq!(raster_colour(1024), [0, 0, 255]);
        assert_eq!(
            [0, 32, 64, 104, 136].map(|i| blink_alpha(i, 128)),
            [0, 64, 128, 64, 0]
        );
        assert_eq!(cans(0), [(3, 586)]);
        assert_eq!(cans(1), [(0, 532), (3, 640)]);
        assert_eq!(cans(4)[3], (4, 748));
    }

    #[test]
    fn flowers_stop_coming_once_the_grid_is_full() {
        let pairs = (0..FLOWERS as u32).map(|i| ((i, i + 100), None)).collect();
        let mut f = Flowers {
            pairs,
            delay: 1,
            row: None,
            taken: 0,
        };
        let mut rng = 3;
        for _ in 0..5000 {
            f.spawn(&mut rng);
        }
        assert!(f.pairs.iter().all(|p| p.1.is_some()));
        assert!(f.delay < 0);
    }

    #[test]
    fn a_marked_loop_plays_out_before_it_goes() {
        let mut st = Stage::default();
        start_screen(&mut st, 6);
        st.advance(10 * TICK_MS);
        finish_screen(&mut st);
        let left = st.blocking_ms().unwrap() / TICK_MS;
        assert!((50..=60).contains(&left), "{left}");
        st.settle();
        assert!(st.sprites.is_empty());
    }

    #[test]
    fn static_stays_when_stopped_until_the_background_changes() {
        let mut st = Stage::default();
        start_screen(&mut st, 2);
        st.advance(5 * TICK_MS);
        stop_screen(&mut st);
        assert_eq!(st.sprites.len(), 1);
        assert_eq!(st.sprites[0].owner, LEFT);
        st.background_changed();
        assert!(st.sprites.is_empty());
    }
}

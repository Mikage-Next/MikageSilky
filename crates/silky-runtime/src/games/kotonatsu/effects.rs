//! Screen effects of 言の葉舞い散る夏の風鈴 (`Game.1001`, `1002`, `2010` to
//! `2013`), read from its executable, on the sprite stage of
//! [`crate::games::apeiria::anim`].
//!
//! Drawing order is the sprite priority: what lies under [`CHARACTERS`] is
//! behind the standing characters. What keeps running is recorded in
//! [`Kept`], which saves keep, and [`Runtime::kotonatsu_load`] puts it up
//! again after a load.

use std::f32::consts::PI;

use silky_vm::{Flow, Vm};

use crate::games::apeiria::anim::{Key, Look, Sprite, Stage, Step};
use crate::games::apeiria::effects::{rand, User};
use crate::games::Call;
use crate::host::Runtime;
use crate::scene::Scene;

use super::libretto::Libretto;
use super::sequence::Sequence;

/// Owners of the stage's sprites, by command.
pub const PULSE: u32 = 1001;
pub const MOSAIC: u32 = 1002;
pub const LIFT: u32 = 2010;
pub const GLOWS: u32 = 2011;
pub const PETALS: u32 = 2012;
pub const FLASH: u32 = 2013;

/// Priority of the standing characters: sprites under it are behind them.
pub const CHARACTERS: i32 = 5;

/// Speed lines: `ef00.akb` (1280 x 1280) at this place, scaled and turned
/// about the middle of the picture, two degrees a frame.
const LINES: &str = "ef00.akb";
const LINES_Z: i32 = 2;
const LINES_AT: (f32, f32) = (-100.0, -280.0);
const LINES_SCALE: f32 = 1.5;
const LINES_MIDDLE: (f32, f32) = (640.0, 640.0);
const LINES_FRAMES: i32 = 180;
/// The pulsing character (kinds 1 and 2): the point of its canvas it is
/// scaled about and the largest scale.
const PULSES: [((f32, f32), (f32, f32)); 2] = [
    ((982.0, 1098.0), (1.02, 1.0)),
    ((967.0, 852.0), (1.05, 1.02)),
];
const PULSE_FRAMES: i32 = 128;
const PULSE_HOLD: i32 = 4;

/// Layer 6, where pictures are composed, and the fade's cover over it.
const LAYER_Z: i32 = 12;
const BLACK_Z: i32 = 13;

/// `Game.2010`: frames of the move and how far sub 0 and sub 1 go.
const LIFT_FRAMES: i32 = 128;
const LIFT_STEPS: [i32; 2] = [-600, 100];

/// The glows: `ef01.akb` (128 x 128) in a colour, added to the picture.
const GLOW: &str = "ef01.akb";
const GLOW_Z: i32 = 10;
const GLOW_HALF: i32 = 64;
const GLOW_SCALE: f32 = 8.0;
/// Opacities a glow takes one of at random every frame.
const FLICKER: [u8; 10] = [128, 100, 160, 152, 128, 100, 140, 152, 128, 100];

/// The petals: cells of `cherry.akb` (75 x 75).
const PETAL_SHEET: &str = "cherry.akb";
const PETAL: u32 = 75;
const PETAL_COUNT: usize = 60;
const PETAL_SIZE: f32 = 0.25;
/// Mode from which no petal starts and those up fade out.
const PETAL_END: i32 = 5;

/// The flash of `Game.2013`: frames in and out, by sub.
const FLASH_PICTURE: &str = "cg8000.akb";
const FLASH_FRAMES: [(i32, i32); 2] = [(2, 2), (2, 16)];

/// Where the drivers of the effects are kept on the stage.
const DRIVER: u32 = 0;

/// What goes on until a command ends it; saved with the game.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Kept {
    /// The kind of `Game.1001` running.
    pub pulse: Option<i32>,
    /// The body of slot 0 the pulse scales.
    pulsing: String,
    /// The numbers given to `Game.2011` since it was made.
    pub glows: Vec<i32>,
    /// The mode of the petals.
    pub petals: Option<i32>,
    /// The pages of vertical text (`Game.40`).
    pub libretto: Option<Libretto>,
    /// The timed sequence (`Game.2014`); the script waits through it, so it
    /// is never saved.
    #[serde(skip)]
    pub sequence: Option<Sequence>,
    /// The background before the last new one, for the mosaic.
    #[serde(skip)]
    pub old_background: Option<String>,
}

/// A glow: centre, colour and way of flickering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Glow {
    at: (i32, i32),
    colour: u32,
    kind: u8,
}

const fn glow(x: i32, y: i32, colour: u32, kind: u8) -> Glow {
    Glow {
        at: (x, y),
        colour,
        kind,
    }
}

/// The three glows numbers 0 to 2 add one by one.
const THREE: [Glow; 3] = [
    glow(329, 539, 0xff007e, 0),
    glow(568, 622, 0x16d47d, 0),
    glow(861, 509, 0xffea00, 0),
];

/// The glows up after the numbers `calls`.
fn glows(calls: &[i32]) -> [Option<Glow>; 3] {
    let mut up = [None; 3];
    for &n in calls {
        match n {
            0..=2 => {
                for i in 0..=n as usize {
                    up[i].get_or_insert(THREE[i]);
                }
            }
            3 => up = [1, 2, 3].map(|k| Some(glow(640, 700, 0xff5200, k))),
            4 => up[0] = Some(glow(428, 620, 0xfffdfa, 0)),
            _ => {}
        }
    }
    up
}

/// A petal under way.
#[derive(Debug, Clone, Default)]
pub struct Petal {
    kind: i32,
    /// Sway in pixels and frames between two turns of the petal.
    sway: i32,
    /// Frames of its fall.
    life: i32,
    from: i32,
    to: i32,
    delay: i32,
    age: i32,
    turn: i32,
    angle: i32,
    state: i32,
    back: bool,
    alpha: i32,
}

impl Petal {
    /// A new petal; `live` petals are up already.
    fn spawn(rng: &mut u32, mode: i32, live: i32) -> Self {
        let life = 720 - rand(rng, 100);
        let kind = rand(rng, 4);
        let sway = rand(rng, 40) + 50;
        let from = rand(rng, 600) + 341;
        let drift = 50 + rand(rng, 200);
        let to = if kind % 2 == 0 {
            from + drift
        } else {
            from - drift
        };
        let v = 100 / mode.max(1);
        Self {
            kind,
            sway,
            life,
            from,
            to,
            delay: (rand(rng, v) + v) * live,
            state: 1,
            ..Self::default()
        }
    }

    /// The cell of the sheet it shows.
    fn cell(&self) -> (u32, u32, u32, u32) {
        let k = self.kind as u32;
        let y = k % 2 * 2 * PETAL + if self.back { PETAL } else { 0 };
        (k / 2 * PETAL, y, PETAL, PETAL)
    }

    /// One frame: the place and horizontal scale, `None` once it is gone.
    fn step(&mut self) -> Option<Option<((i32, i32), f32)>> {
        if self.delay > 0 {
            self.delay -= 1;
            return Some(None);
        }
        match self.state {
            1 => {
                self.alpha = self.age * 16;
                if self.alpha >= 128 {
                    self.state = 0;
                }
            }
            2 => self.alpha = (self.life - self.age - 64) * 128 / 64 + 128,
            3 => self.alpha = (self.alpha - 32).max(0),
            _ => {}
        }
        if self.state >= 2 && self.alpha <= 0 {
            return None;
        }
        self.angle += 1;
        let sway = ((self.angle + 1) as f32 * PI / 180.0).sin() * self.sway as f32;
        let x = self.from + (self.to - self.from) * self.age / self.life + sway as i32;
        let y = 720 * self.age / self.life;
        let (a, b) = if self.back {
            (0.0, PETAL_SIZE)
        } else {
            (PETAL_SIZE, 0.0)
        };
        let scale = a + (b - a) * self.turn as f32 / self.sway as f32;
        self.age += 1;
        self.turn += 1;
        if self.age == self.life - 64 && self.state != 3 {
            self.state = 2;
        }
        if self.age >= self.life {
            return None;
        }
        if self.turn == self.sway {
            self.back = !self.back;
            self.turn = 0;
        }
        Some(Some(((x, y), scale)))
    }
}

/// The hand-written steps of these effects, run once a frame by a sprite
/// that shows nothing.
#[derive(Debug, Clone)]
pub enum Fx {
    /// The glows: (sprite, way of flickering, left edge).
    Glows {
        driver: u32,
        glows: Vec<(u32, u8, i32)>,
    },
    /// The petals, a sprite each.
    Petals {
        driver: u32,
        mode: i32,
        petals: Vec<(u32, Option<Petal>)>,
    },
}

impl Fx {
    pub fn owner(&self) -> u32 {
        match self {
            Fx::Glows { .. } => GLOWS,
            Fx::Petals { .. } => PETALS,
        }
    }

    pub fn sprite(&self) -> u32 {
        match self {
            Fx::Glows { driver, .. } | Fx::Petals { driver, .. } => *driver,
        }
    }

    pub fn tick(&mut self, sprites: &mut [Sprite], rng: &mut u32) {
        match self {
            Fx::Glows { glows, .. } => {
                for &(id, kind, left) in glows.iter() {
                    let Some(s) = sprites.iter_mut().find(|s| s.id == id) else {
                        continue;
                    };
                    let r = rand(rng, 0x0b70_a7c3);
                    s.alpha = FLICKER[(r % 10) as usize];
                    let third = (r % 3) as usize;
                    match kind {
                        1 | 2 => {
                            let k = if kind == 1 { [6, 7, 8] } else { [8, 6, 7] }[third];
                            s.scale = (k as f32, k as f32);
                            s.alpha = 24;
                        }
                        3 => {
                            s.alpha = 192;
                            s.x = (left
                                + match r % 4 {
                                    0 => -12,
                                    2 => 12,
                                    _ => 0,
                                }) as f32;
                        }
                        _ => {}
                    }
                }
            }
            Fx::Petals { mode, petals, .. } => {
                let live = petals.iter().filter(|p| p.1.is_some()).count();
                if *mode != PETAL_END && live < PETAL_COUNT {
                    if let Some(free) = petals.iter_mut().find(|p| p.1.is_none()) {
                        free.1 = Some(Petal::spawn(rng, *mode, live as i32));
                    }
                }
                for (id, slot) in petals.iter_mut() {
                    let Some(p) = slot else { continue };
                    if *mode == PETAL_END {
                        p.state = 3;
                    }
                    let at = p.step();
                    let Some(s) = sprites.iter_mut().find(|s| s.id == *id) else {
                        continue;
                    };
                    match at {
                        None => {
                            *slot = None;
                            s.shown = false;
                        }
                        Some(None) => s.shown = false,
                        Some(Some(((x, y), sx))) => {
                            s.shown = true;
                            (s.x, s.y) = (x as f32, y as f32);
                            s.scale = (sx, PETAL_SIZE);
                            s.alpha = p.alpha.clamp(0, 255) as u8;
                            s.z = if p.kind < 2 { 0 } else { GLOW_Z };
                            s.look = Look::part(PETAL_SHEET, p.cell());
                        }
                    }
                }
            }
        }
    }
}

/// Puts sprites on the stage and starts them; returns their timeline.
fn start(st: &mut Stage, sprites: Vec<Sprite>) -> (u32, Vec<Step>) {
    let ids: Vec<u32> = sprites.iter().map(|s| s.id).collect();
    let g = st.id();
    let mut steps: Vec<Step> = sprites.into_iter().map(Step::Add).collect();
    steps.push(Step::Start(g, ids));
    (g, steps)
}

/// Starts sprites the script waits for and takes them away after.
pub(super) fn blocking(st: &mut Stage, sprites: Vec<Sprite>) {
    let ids = sprites.iter().map(|s| s.id).collect();
    let (g, mut steps) = start(st, sprites);
    steps.push(Step::Wait(g));
    steps.push(Step::Remove(ids));
    st.play(steps);
}

/// A sprite that shows nothing and only carries keyframes.
pub(super) fn driver(st: &mut Stage, owner: u32, keys: Vec<Key>) -> Sprite {
    let id = st.id();
    st.slots.insert((owner, DRIVER), id);
    Sprite::new(id, owner, Look::Nothing, 0).shown().keys(keys)
}

/// The sprite [`driver`] made for `owner`, while it is up.
pub(crate) fn driven(st: &Stage, owner: u32) -> Option<&Sprite> {
    let id = st.slots.get(&(owner, DRIVER))?;
    st.sprites.iter().find(|s| s.id == *id)
}

/// Runs a user step for ever, once a frame.
fn every_frame(st: &mut Stage, owner: u32, sprites: Vec<Sprite>, fx: impl FnOnce(u32) -> Fx) {
    let u = st.id();
    let d = driver(st, owner, vec![Key::new(1).user(u), Key::jump(0)]);
    st.users.insert(u, User::Koto(Box::new(fx(d.id))));
    let mut all = sprites;
    all.push(d);
    let ids: Vec<u32> = vec![all[all.len() - 1].id];
    let g = st.id();
    let mut steps: Vec<Step> = all.into_iter().map(Step::Add).collect();
    steps.push(Step::Start(g, ids));
    st.play(steps);
}

fn start_glows(st: &mut Stage, calls: &[i32]) {
    st.clear(GLOWS);
    let mut sprites = Vec::new();
    let mut list = Vec::new();
    for g in glows(calls).into_iter().flatten() {
        let id = st.id();
        let (x, y) = (g.at.0 - GLOW_HALF, g.at.1 - GLOW_HALF);
        // Only the shape of the picture counts; its own colour is orange.
        let look = Look::Painted {
            source: Box::new(Look::picture(GLOW)),
            colour: [
                (g.colour >> 16) as u8,
                (g.colour >> 8) as u8,
                g.colour as u8,
            ],
        };
        let mut s = Sprite::new(id, GLOWS, look, GLOW_Z)
            .at(x as f32, y as f32)
            .adding()
            .shown();
        s.alpha = 0;
        s.scale = (GLOW_SCALE, GLOW_SCALE);
        s.scale_at = (GLOW_HALF as f32, GLOW_HALF as f32);
        sprites.push(s);
        list.push((id, g.kind, x));
    }
    every_frame(st, GLOWS, sprites, |driver| Fx::Glows {
        driver,
        glows: list,
    });
}

fn start_petals(st: &mut Stage, mode: i32) {
    st.clear(PETALS);
    let sprites: Vec<Sprite> = (0..PETAL_COUNT)
        .map(|_| {
            let mut s = Sprite::new(st.id(), PETALS, Look::Nothing, 0);
            s.scale_at = (PETAL as f32 / 2.0, PETAL as f32 / 2.0);
            s
        })
        .collect();
    let petals = sprites.iter().map(|s| (s.id, None)).collect();
    every_frame(st, PETALS, sprites, |driver| Fx::Petals {
        driver,
        mode,
        petals,
    });
}

/// Gives the petals that are up another mode.
fn petal_mode(st: &mut Stage, to: i32) {
    for u in st.users.values_mut() {
        if let User::Koto(fx) = u {
            if let Fx::Petals { mode, .. } = fx.as_mut() {
                *mode = to;
            }
        }
    }
}

fn start_pulse(st: &mut Stage, kind: i32) {
    st.clear(PULSE);
    let sprite = if kind == 0 {
        let at = LINES_MIDDLE;
        let mut s = Sprite::new(st.id(), PULSE, Look::picture(LINES), LINES_Z)
            .at(LINES_AT.0, LINES_AT.1)
            .shown()
            .keys(vec![
                Key::new(LINES_FRAMES).turning(0, 360, at),
                Key::jump(0),
            ]);
        s.scale = (LINES_SCALE, LINES_SCALE);
        s.scale_at = at;
        s
    } else {
        let (at, to) = PULSES[(kind == 2) as usize];
        let one = (1.0, 1.0);
        let hold = Key::new(1).wait(PULSE_HOLD - 1);
        driver(
            st,
            PULSE,
            vec![
                Key::new(PULSE_FRAMES).scaling(one, to, at),
                hold.clone(),
                Key::new(PULSE_FRAMES).scaling(to, one, at),
                hold,
                Key::jump(0),
            ],
        )
    };
    let (_, steps) = start(st, vec![sprite]);
    st.play(steps);
}

/// The scale of the pulsing character in slot 0 and the point of its canvas
/// it is scaled about.
pub(crate) fn pulse_of(scene: &Scene, slot: i32, body: &str) -> Option<((f32, f32), (f32, f32))> {
    if slot != 0 || scene.koto.pulsing != body {
        return None;
    }
    driven(&scene.effects, PULSE).map(|s| (s.scale, s.scale_at))
}

/// How far the character in slot 0 still is from where `Game.2010` takes
/// it, down the screen.
pub(crate) fn lift_of(scene: &Scene, slot: i32) -> f32 {
    match driven(&scene.effects, LIFT) {
        Some(s) if slot == 0 => s.y,
        _ => 0.0,
    }
}

impl Runtime {
    /// `Game.1001`, `1002` and `2010` to `2013`. With the scene skip
    /// setting on they do nothing at all.
    pub(crate) fn kotonatsu_effect(
        &mut self,
        _vm: &mut Vm,
        c: &Call,
    ) -> Option<silky_vm::Result<Flow>> {
        if self.scene_skip() {
            return self.done();
        }
        match (c.command as u32, c.sub) {
            // (kind): speed lines behind the characters (0), or the
            // character of slot 0 pulsing (1, 2), until sub 1.
            (PULSE, 0) => {
                let kind = c.int(0);
                start_pulse(&mut self.scene.effects, kind);
                self.scene.koto.pulse = Some(kind);
                self.scene.koto.pulsing = self
                    .scene
                    .characters
                    .get(&0)
                    .map(|ch| ch.body.clone())
                    .unwrap_or_default();
                self.done()
            }
            // (): the lines go; a scaled character stays as it is.
            (PULSE, 1) => {
                let st = &mut self.scene.effects;
                if self.scene.koto.pulse.take() == Some(0) {
                    st.clear(PULSE);
                } else if let Some(id) = driven(st, PULSE).map(|s| s.id) {
                    st.play(vec![Step::Keys(id, Vec::new())]);
                }
                self.done()
            }
            (MOSAIC, 1) => {
                self.mosaic(c.int(0), c.int(1), c.int(2));
                self.effect_wait()
            }
            // (): the character of slot 0 moves up by 600 pixels (0) or
            // down by 100 (1).
            (LIFT, sub @ (0 | 1)) => {
                let by = LIFT_STEPS[sub as usize];
                if let Some(ch) = self.scene.characters.get_mut(&0) {
                    ch.offset.1 += by;
                    let st = &mut self.scene.effects;
                    st.clear(LIFT);
                    let key = Key::new(LIFT_FRAMES).moving((0, -by), (0, 0));
                    let d = driver(st, LIFT, vec![key]);
                    blocking(st, vec![d]);
                }
                self.effect_wait()
            }
            (GLOWS, sub @ (0 | 2)) => {
                let calls = &mut self.scene.koto.glows;
                if sub == 0 {
                    calls.clear();
                }
                calls.push(c.int(0));
                start_glows(&mut self.scene.effects, calls);
                self.done()
            }
            (GLOWS, 1) => {
                self.scene.koto.glows.clear();
                self.scene.effects.clear(GLOWS);
                self.done()
            }
            (PETALS, 0) => {
                let mode = c.int(0) + 1;
                self.scene.koto.petals = Some(mode);
                start_petals(&mut self.scene.effects, mode);
                self.done()
            }
            (PETALS, 2) => {
                if let Some(m) = &mut self.scene.koto.petals {
                    *m = c.int(0) + 1;
                    petal_mode(&mut self.scene.effects, *m);
                }
                self.done()
            }
            (PETALS, 1) => {
                self.scene.koto.petals = None;
                self.scene.effects.clear(PETALS);
                self.done()
            }
            (FLASH, sub @ (0 | 1)) => {
                let (up, down) = FLASH_FRAMES[sub as usize];
                let st = &mut self.scene.effects;
                let s =
                    Sprite::new(st.id(), FLASH, Look::picture(FLASH_PICTURE), LAYER_Z).keys(vec![
                        Key::new(up).show(true).fade(0, 255),
                        Key::new(down).show(false).fade(255, 0),
                    ]);
                blocking(st, vec![s]);
                self.effect_wait()
            }
            _ => None,
        }
    }

    /// `Game.1002` sub 1 (frames, to, from): the picture in blocks. Growing
    /// ones take the picture shown before to black; shrinking ones bring
    /// the new picture in from black. The characters are under it.
    pub(crate) fn mosaic(&mut self, frames: i32, to: i32, from: i32) {
        let out = from < to;
        let old = self.scene.koto.old_background.clone();
        let picture = old
            .filter(|_| out)
            .or_else(|| self.scene.background.clone());
        let st = &mut self.scene.effects;
        st.clear(MOSAIC);
        let black = Look::Fill {
            color: [0, 0, 0, 255],
            w: 1280,
            h: 720,
        };
        let (a, b) = if out { (0, 255) } else { (255, 0) };
        let cover =
            Sprite::new(st.id(), MOSAIC, black.clone(), BLACK_Z)
                .keys(vec![Key::new(frames).show(true).fade(a, b)]);
        let source = picture.map_or(black, |p| Look::picture(&p));
        let id = st.id();
        let u = st.id();
        st.users.insert(
            u,
            User::Mosaic {
                owner: MOSAIC,
                sprite: id,
                from: from as f32,
                to: to as f32,
                frames,
            },
        );
        let look = Look::Mosaic {
            source: Box::new(source),
            block: from.max(1) as u32,
        };
        let blocks =
            Sprite::new(id, MOSAIC, look, LAYER_Z).keys(vec![Key::new(frames).show(true).user(u)]);
        blocking(st, vec![blocks, cover]);
    }

    /// Puts what keeps running up again after a load.
    pub(crate) fn kotonatsu_load(&mut self) {
        let kept = self.scene.koto.clone();
        if let Some(kind) = kept.pulse {
            start_pulse(&mut self.scene.effects, kind);
        }
        if !kept.glows.is_empty() {
            start_glows(&mut self.scene.effects, &kept.glows);
        }
        if let Some(mode) = kept.petals {
            start_petals(&mut self.scene.effects, mode);
        }
        self.libretto_load();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::apeiria::anim::TICK_MS;

    #[test]
    fn glows_add_the_missing_ones_and_replace_the_first() {
        let n = |calls: &[i32]| glows(calls).iter().flatten().count();
        assert_eq!(n(&[0]), 1);
        assert_eq!(n(&[0, 1, 2]), 3);
        assert_eq!(n(&[3]), 3);
        assert_eq!(glows(&[4])[0].unwrap().at, (428, 620));
    }

    #[test]
    fn petals_fall_past_the_screen_and_fade_at_both_ends() {
        let mut rng = 7;
        let mut p = Petal::spawn(&mut rng, 1, 0);
        assert_eq!(p.delay, 0);
        let life = p.life;
        let mut frames = 0;
        let mut most = 0;
        while let Some(at) = p.step() {
            frames += 1;
            most = most.max(p.alpha);
            let ((_, y), scale) = at.unwrap();
            assert!((0..720).contains(&y) && (0.0..=0.25).contains(&scale));
        }
        assert_eq!((frames, most), (life - 1, 128));
    }

    #[test]
    fn a_pulse_reaches_its_size_and_comes_back() {
        let mut st = Stage::default();
        start_pulse(&mut st, 2);
        let scale = |st: &Stage| driven(st, PULSE).unwrap().scale;
        // Over two periods it swells, comes back and swells again.
        let mut widths = Vec::new();
        for _ in 0..4 * (PULSE_FRAMES + PULSE_HOLD) {
            st.advance(TICK_MS);
            widths.push(scale(&st).0);
        }
        let peaks = widths.windows(2).filter(|w| w[0] < 1.05 && w[1] == 1.05);
        assert_eq!(peaks.count(), 2);
        assert!(widths.contains(&1.0));
    }
}

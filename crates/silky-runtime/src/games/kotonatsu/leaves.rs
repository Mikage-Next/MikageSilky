//! The leaves that drift across the title of 言の葉舞い散る夏の風鈴,
//! read from its executable.
//!
//! Forty slots, every fifth one a large leaf (`leafNNl.akb`), the others
//! small ones (`leafNN.akb`), each picture 64 x 64. A tick (16 ms) may
//! start one leaf at the right edge, then moves every leaf left, lets it
//! rise or fall, sways it and turns it.

use crate::assets::Assets;
use crate::canvas::Canvas;
use crate::games::kimaten1::fx::Mt;
use crate::Result;

const TICK_MS: u64 = 16;
const SLOTS: usize = 40;
/// Every fifth slot holds a large leaf.
const LARGE_EVERY: usize = 5;
const PICTURES: u32 = 5;
const SIZE: f32 = 64.0;
/// A leaf starts here and is gone once it reaches `GONE_X`.
const START_X: f32 = 1280.0;
const GONE_X: f32 = -100.0;
/// It starts at a height from `START_Y` over `START_HEIGHT` pixels.
const START_Y: u32 = 120;
const START_HEIGHT: u32 = 480;
/// How far the sway moves a leaf up and down.
const SWAY: f32 = 10.0;
/// The executable's value of pi for the sway.
#[allow(clippy::approx_constant)]
const PI: f64 = 3.141592;
const SEED: u32 = 0x1eaf_0001;

#[derive(Debug, Clone, Copy, Default)]
struct Leaf {
    live: bool,
    large: bool,
    picture: u32,
    /// Top left of the picture before it is turned and scaled about its
    /// middle.
    x: f32,
    y: f32,
    base_y: f32,
    rise: f32,
    /// Degrees; a slot keeps its angle from one leaf to the next.
    angle: f32,
    spin: f32,
    speed: f32,
    scale: f32,
    age: u32,
}

#[derive(Debug, Clone)]
pub struct Leaves {
    rng: Mt,
    slots: Vec<Leaf>,
    /// No leaf starts before this time.
    next: u64,
    /// Time of the last tick.
    at: u64,
}

impl Leaves {
    pub fn new(clock: u64) -> Self {
        let mut rng = Mt::new(SEED);
        let slots = (0..SLOTS)
            .map(|i| Leaf {
                large: i % LARGE_EVERY == LARGE_EVERY - 1,
                picture: rng.below(PICTURES) + 1,
                ..Leaf::default()
            })
            .collect();
        Self {
            rng,
            slots,
            next: 0,
            at: clock,
        }
    }

    /// `n` steps of a hundredth.
    fn hundredths(&mut self, n: u32) -> f32 {
        self.rng.below(n) as f32 / 100.0
    }

    fn spawn(&mut self, i: usize) {
        let y = (START_Y + self.rng.below(START_HEIGHT)) as f32;
        let rise = self.hundredths(1000) - 5.0;
        let spin = self.hundredths(1000) - 5.0;
        let (speed, scale) = if self.slots[i].large {
            (
                18.0 + self.hundredths(100),
                2.5 + self.hundredths(100) / 2.0,
            )
        } else {
            (
                5.0 + self.hundredths(100),
                0.75 + self.hundredths(100) / 2.0,
            )
        };
        let l = &mut self.slots[i];
        *l = Leaf {
            live: true,
            x: START_X,
            y,
            base_y: y,
            rise,
            spin,
            speed,
            scale,
            age: 0,
            ..*l
        };
    }

    /// One tick at time `now`; the next leaf waits up to `interval` ms.
    fn step(&mut self, now: u64, interval: u32) {
        if now >= self.next {
            if let Some(i) = self.slots.iter().position(|l| !l.live) {
                self.spawn(i);
                self.next = now + u64::from(self.rng.below(interval));
            }
        }
        for l in self.slots.iter_mut().filter(|l| l.live) {
            l.base_y += l.rise;
            l.age += 1;
            l.x -= l.speed;
            let sway = ((f64::from(l.age) + 0.5) * PI / 180.0).sin() * f64::from(SWAY);
            l.y = l.base_y + sway.trunc() as f32;
            l.angle = (l.angle + l.spin) % 360.0;
            l.live = l.x > GONE_X;
        }
    }

    /// Runs the ticks up to `clock`. Returns whether any ran.
    pub fn advance(&mut self, clock: u64, interval: u32) -> bool {
        let mut ran = false;
        while self.at + TICK_MS <= clock {
            self.at += TICK_MS;
            self.step(self.at, interval);
            ran = true;
        }
        ran
    }

    pub fn draw(&self, canvas: &mut Canvas, assets: &mut Assets) -> Result<()> {
        for l in self.slots.iter().filter(|l| l.live) {
            let large = if l.large { "l" } else { "" };
            let img = assets.image(&format!("leaf{:02}{large}.akb", l.picture))?;
            let h = SIZE / 2.0 * l.scale;
            let (cx, cy) = (l.x + SIZE / 2.0, l.y + SIZE / 2.0);
            let (s, c) = l.angle.to_radians().sin_cos();
            let at = |dx: f32, dy: f32| [cx + dx * c - dy * s, cy + dx * s + dy * c];
            canvas.draw_sprite(
                Some(&img),
                (0, 0, SIZE as u32, SIZE as u32),
                [at(-h, -h), at(h, -h), at(-h, h)],
                [255; 4],
                false,
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_cross_the_screen_and_leave() {
        let mut l = Leaves::new(0);
        assert!(!l.advance(15, 5));
        assert!(l.advance(16, 5));
        assert_eq!(l.slots.iter().filter(|x| x.live).count(), 1);
        // One leaf a tick at most.
        l.advance(160, 5);
        assert_eq!(l.slots.iter().filter(|x| x.live).count(), 10);
        let first = l.slots[0];
        assert!(!first.large && l.slots[4].large);
        assert!((START_X - 10.0 * first.speed - first.x).abs() < 0.1);
        assert!((5.0..6.0).contains(&first.speed));
        assert!((18.0..19.0).contains(&l.slots[4].speed));
        // With no new ones every leaf is gone in the end.
        l.next = u64::MAX;
        l.advance(6_000, 1000);
        assert!(l.slots.iter().all(|x| !x.live));
    }
}

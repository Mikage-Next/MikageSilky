//! Standing characters sliding in and out of the side slots (`Game.13`),
//! read from the executables of 景の海のアペイリア and 言の葉舞い散る夏の風鈴:
//! a character put into slot 1 comes in from 48 pixels left of its place,
//! one put into slot 2 from 48 pixels right of it, and one that leaves
//! goes the same way back out, all over the frames of the change while it
//! fades. A new picture of a character already in the slot does not slide.

use std::collections::BTreeMap;

use crate::assets::Assets;
use crate::render::{Canvas, Renderer};
use crate::scene::{Character, Scene};
use crate::Result;

/// How far a character comes from or goes, in pixels.
const DISTANCE: i64 = 48;

/// Characters by slot.
type Slots = BTreeMap<i32, Character>;

/// The side a slot's character comes from: -1 left, 1 right, 0 none.
fn side(slot: i32) -> i64 {
    match slot {
        1 => -1,
        2 => 1,
        _ => 0,
    }
}

/// Whether two body pictures show the same character: their names start
/// with the same four letters (`chNN`, `t_XX`).
fn same(a: &str, b: &str) -> bool {
    let id = |s: &str| {
        s.bytes()
            .take(4)
            .map(|c| c.to_ascii_lowercase())
            .collect::<Vec<_>>()
    };
    id(a) == id(b)
}

/// Whether the character of `slot` in `from` is not there in `to`.
fn gone(from: &Slots, to: &Slots, slot: i32) -> bool {
    from.get(&slot)
        .is_some_and(|c| to.get(&slot).is_none_or(|d| !same(&c.body, &d.body)))
}

/// A change of characters under way. Not saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slide {
    /// The characters before the change.
    before: Slots,
    /// Milliseconds gone and the length of the change.
    at: (u32, u32),
}

impl Slide {
    /// The slide from `before` to `now`, when a character comes into or
    /// leaves a side slot.
    pub fn new(before: Slots, now: &Slots) -> Option<Self> {
        [1, 2]
            .into_iter()
            .any(|s| gone(&before, now, s) || gone(now, &before, s))
            .then_some(Self { before, at: (0, 1) })
    }

    pub fn progress(&mut self, elapsed: u32, ms: u32) {
        self.at = (elapsed.min(ms), ms.max(1));
    }

    /// The scene the change starts from and the one it goes to, with the
    /// characters that leave and come moved to where they are now.
    fn ends(&self, scene: &Scene) -> (Scene, Scene) {
        let mut to = scene.clone();
        to.slide = None;
        let mut from = to.clone();
        from.characters = self.before.clone();
        let (t, n) = (self.at.0 as i64, self.at.1 as i64);
        for slot in [1, 2] {
            let far = side(slot) * DISTANCE;
            if gone(&self.before, &scene.characters, slot) {
                if let Some(c) = from.characters.get_mut(&slot) {
                    c.offset.0 += (far * t / n) as i32;
                }
            }
            if gone(&scene.characters, &self.before, slot) {
                if let Some(c) = to.characters.get_mut(&slot) {
                    c.offset.0 += (far - far * t / n) as i32;
                }
            }
        }
        (from, to)
    }
}

impl Renderer {
    /// The scene under the E-mote pictures while characters slide: the
    /// crossfade of the change with the two ends drawn where they are.
    pub(crate) fn render_slide(
        &mut self,
        scene: &Scene,
        slide: &Slide,
        assets: &mut Assets,
    ) -> Result<Canvas> {
        let (from, to) = slide.ends(scene);
        let from = self.render_under(&from, assets)?;
        let to = self.render_under(&to, assets)?;
        let t = slide.at.0 as f32 / slide.at.1 as f32;
        Ok(Canvas::blend(&from, &to, t, None))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(list: &[(i32, &str)]) -> Slots {
        list.iter()
            .map(|&(slot, body)| {
                let c = Character {
                    body: body.into(),
                    face: None,
                    scale: 100,
                    offset: (0, 0),
                    cheeks: None,
                    alpha: 255,
                };
                (slot, c)
            })
            .collect()
    }

    #[test]
    fn only_coming_and_leaving_at_the_sides_slides() {
        let none = chars(&[]);
        assert!(Slide::new(none.clone(), &chars(&[(0, "t_ko01.akb")])).is_none());
        assert!(Slide::new(none.clone(), &chars(&[(1, "t_ko01.akb")])).is_some());
        assert!(Slide::new(chars(&[(2, "t_ko01.akb")]), &none).is_some());
        let before = chars(&[(1, "t_ko01.akb")]);
        assert!(Slide::new(before.clone(), &chars(&[(1, "t_ko02.akb")])).is_none());
        assert!(Slide::new(before, &chars(&[(1, "t_ka01.akb")])).is_some());
    }

    #[test]
    fn comers_end_in_place_and_leavers_start_there() {
        let now = chars(&[(2, "ch01_a.akb")]);
        let mut slide = Slide::new(chars(&[(1, "ch02_a.akb")]), &now).unwrap();
        let scene = Scene {
            characters: now,
            ..Scene::default()
        };
        slide.progress(0, 100);
        let (from, to) = slide.ends(&scene);
        assert_eq!(from.characters[&1].offset.0, 0);
        assert_eq!(to.characters[&2].offset.0, 48);
        slide.progress(50, 100);
        let (from, to) = slide.ends(&scene);
        assert_eq!(from.characters[&1].offset.0, -24);
        assert_eq!(to.characters[&2].offset.0, 24);
        slide.progress(100, 100);
        assert_eq!(slide.ends(&scene).1.characters[&2].offset.0, 0);
    }
}

//! `.vo` files of 景の海のアペイリア: a picture that changes a set time
//! after a voice line starts (`Game.1007(file)`), read from the
//! executable and the files. The layout is older than
//! ふゆから、くるる。's ([`crate::games::fuyukuru::vo`]).
//!
//! A file is a head of three u32: the record count, what the records
//! change and the time in milliseconds from the start of the voice; then
//! that many 792-byte records:
//!
//! - slot (character slot, picture layer or hologram place) and size in
//!   percent (i32 each), then a flag (1: the third name is cheeks);
//! - body, face and cheeks file names (260 bytes each).
//!
//! What changes: 0 the message window portrait, 1 a standing character,
//! 2 the event picture (body) and its difference picture (face) in the
//! slot, 3 Apeiria on the hologram panel.
//!
//! The time counts from the tick the message window starts the line. The
//! window portrait changes at once when the time comes. A standing
//! character and Apeiria cross-fade from the old picture to the new in
//! [`FADE_FRAMES`] ticks; the event picture's new picture comes in over the
//! old one, [`PICTURE_STEP`] opacity a tick. The script never waits. The
//! next message ends a fade that is under way at once, and makes a change
//! whose time has not come yet at once; a window portrait that has not come
//! is dropped instead.

use std::collections::BTreeMap;

use crate::games::fuyukuru::vo::Step;
use crate::scene::{Character, Scene};

/// Ticks of a standing character's or Apeiria's cross-fade.
pub const FADE_FRAMES: u32 = 12;
/// Opacity the event picture's new picture gains a tick (of 255); it is
/// whole on the 12th tick.
pub const PICTURE_STEP: u32 = 22;

const HEAD: usize = 12;
const RECORD: usize = 792;
const NAME: usize = 260;

fn int(bytes: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn name(bytes: &[u8], at: usize) -> Option<String> {
    let bytes = bytes.get(at..at + NAME)?;
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let s = String::from_utf8_lossy(&bytes[..end]).into_owned();
    (!s.is_empty()).then_some(s)
}

/// The changes of a `.vo` file, each with the milliseconds from the start
/// of the voice.
pub fn parse(bytes: &[u8]) -> Vec<(u32, Step)> {
    let (Some(count), Some(kind), Some(ms)) = (int(bytes, 0), int(bytes, 4), int(bytes, 8)) else {
        return Vec::new();
    };
    let at = ms.max(0) as u32;
    let mut out = Vec::new();
    for i in 0..count.clamp(0, 64) as usize {
        let Some(r) = bytes.get(HEAD + i * RECORD..HEAD + (i + 1) * RECORD) else {
            break;
        };
        let (slot, scale, flag) = (int(r, 0).unwrap_or(0), int(r, 4).unwrap_or(100), int(r, 8));
        let (Some(body), face) = (name(r, 12), name(r, 12 + NAME)) else {
            continue;
        };
        let cheeks = name(r, 12 + 2 * NAME).filter(|_| flag == Some(1));
        let step = match kind {
            0 => Step::Portrait { body, face, cheeks },
            1 => Step::Character {
                slot,
                scale,
                body,
                face,
                cheeks,
            },
            2 => Step::Picture {
                background: body,
                slot,
                layer: face,
            },
            3 => Step::Holo {
                place: slot,
                scale,
                body,
                faces: face.into_iter().chain(cheeks).collect(),
            },
            _ => continue,
        };
        out.push((at, step));
    }
    out
}

/// What one part of a change looked like before it, kept while the new
/// picture comes in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    /// A standing character; `old` is none when the slot was empty (the
    /// new one then fades in from nothing).
    Character { slot: i32, old: Option<Character> },
    /// Apeiria's picture on the hologram: body and expressions before.
    Holo { body: String, faces: Vec<String> },
    /// The event picture and its difference pictures before.
    Picture {
        background: Option<String>,
        overlays: BTreeMap<i32, String>,
    },
}

/// The changes of a voice line that are coming in. The scene already holds
/// the new pictures; the renderer draws the old ones under them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fade {
    /// The session time (ms) the change came.
    pub start: u64,
    /// Ticks done, 1 to [`FADE_FRAMES`].
    pub n: u32,
    pub parts: Vec<Part>,
}

impl Fade {
    /// Ticks done at `clock`: the first comes with the time itself.
    fn ticks(start: u64, clock: u64) -> u32 {
        let n = clock.saturating_sub(start) / super::anim::TICK_MS + 1;
        n.min(FADE_FRAMES as u64) as u32
    }

    /// How far the cross-fade of a standing character or Apeiria is, 0 to
    /// 255: a step `n` of 12 of a run from 0 to 255.
    pub fn level(&self) -> u8 {
        (255 * self.n.min(FADE_FRAMES) / FADE_FRAMES) as u8
    }

    /// The new event picture's opacity.
    pub fn picture_alpha(&self) -> u8 {
        (PICTURE_STEP * self.n).min(255) as u8
    }

    /// The old picture the character in `slot` comes from.
    pub fn character(&self, slot: i32) -> Option<&Part> {
        self.parts
            .iter()
            .find(|p| matches!(p, Part::Character { slot: s, .. } if *s == slot))
    }

    /// What the event picture was before.
    pub fn old_picture(&self) -> Option<(&Option<String>, &BTreeMap<i32, String>)> {
        self.parts.iter().find_map(|p| match p {
            Part::Picture {
                background,
                overlays,
            } => Some((background, overlays)),
            _ => None,
        })
    }

    /// The old expression picture of Apeiria on the hologram.
    pub fn holo(&self) -> Option<(&str, &[String])> {
        self.parts.iter().find_map(|p| match p {
            Part::Holo { body, faces } => Some((body.as_str(), faces.as_slice())),
            _ => None,
        })
    }
}

/// The background picture and difference pictures to draw under the
/// characters: while a new event picture comes in, the old ones.
pub fn picture_under(scene: &Scene) -> (&Option<String>, &BTreeMap<i32, String>) {
    match scene.vo_fade.as_ref().and_then(Fade::old_picture) {
        Some(old) => old,
        None => (&scene.background, &scene.overlays),
    }
}

/// Makes the changes of a voice line whose time came at `start`. The scene
/// gets the new pictures at once; what is worth a fade is kept in
/// `scene.vo_fade` for the renderer.
pub fn begin(scene: &mut Scene, steps: Vec<Step>, start: u64) {
    let mut parts = Vec::new();
    for step in steps {
        match &step {
            // The window portrait is built and run to its end in the step.
            Step::Portrait { .. } | Step::Emote(_) => {}
            Step::Character { slot, scale, .. } => {
                let old = scene.characters.get(slot).cloned();
                // A size change moves the sprite as well; not known.
                if old.as_ref().is_none_or(|c| c.scale == *scale) {
                    parts.push(Part::Character { slot: *slot, old });
                }
            }
            Step::Holo { place, scale, .. } => {
                if let Some(h) = scene.holo.as_ref().filter(|h| {
                    h.shown && h.place == *place && h.scale == *scale && !h.body.is_empty()
                }) {
                    parts.push(Part::Holo {
                        body: h.body.clone(),
                        faces: h.faces.clone(),
                    });
                }
            }
            Step::Picture { .. } => parts.push(Part::Picture {
                background: scene.background.clone(),
                overlays: scene.overlays.clone(),
            }),
        }
        step.apply(scene);
    }
    scene.vo_fade = (!parts.is_empty()).then_some(Fade { start, n: 0, parts });
    tick(scene, start);
}

/// Moves the fade to `clock`; true when the picture changed. The fade is
/// gone after its last tick.
pub fn tick(scene: &mut Scene, clock: u64) -> bool {
    let Some(f) = &mut scene.vo_fade else {
        return false;
    };
    let n = Fade::ticks(f.start, clock);
    if n == f.n {
        return false;
    }
    f.n = n;
    if n >= FADE_FRAMES {
        scene.vo_fade = None;
    }
    true
}

/// The next message: a fade under way goes to its end at once, a change
/// whose time has not come is made at once, except a window portrait,
/// which is dropped.
pub fn flush(scene: &mut Scene, pending: Vec<Step>) {
    scene.vo_fade = None;
    for step in pending {
        if !matches!(step, Step::Portrait { .. }) {
            step.apply(scene);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(kind: i32, ms: i32, ints: [i32; 3], names: [&str; 3]) -> Vec<u8> {
        let mut f = Vec::new();
        for v in [1, kind, ms].iter().chain(&ints) {
            f.extend_from_slice(&v.to_le_bytes());
        }
        for n in names {
            let mut b = n.as_bytes().to_vec();
            b.resize(NAME, 0);
            f.extend(b);
        }
        f
    }

    #[test]
    fn event_picture() {
        let f = file(
            2,
            1184,
            [0, 50, 0],
            ["ev0100.akb", "ev0100_h01.akb", "x.akb"],
        );
        assert_eq!(
            parse(&f),
            vec![(
                1184,
                Step::Picture {
                    background: "ev0100.akb".into(),
                    slot: 0,
                    layer: Some("ev0100_h01.akb".into())
                }
            )]
        );
    }

    #[test]
    fn character_with_cheeks() {
        let f = file(
            1,
            1700,
            [2, 80, 1],
            ["ch01_01_00.akb", "ch01_01_00_h04.akb", "c.akb"],
        );
        assert_eq!(
            parse(&f),
            vec![(
                1700,
                Step::Character {
                    slot: 2,
                    scale: 80,
                    body: "ch01_01_00.akb".into(),
                    face: Some("ch01_01_00_h04.akb".into()),
                    cheeks: Some("c.akb".into())
                }
            )]
        );
    }

    fn character(slot: i32, face: &str) -> Step {
        Step::Character {
            slot,
            scale: 80,
            body: "b.akb".into(),
            face: Some(face.into()),
            cheeks: None,
        }
    }

    fn scene_with(face: &str) -> Scene {
        let mut scene = Scene::default();
        character(1, face).apply(&mut scene);
        scene
    }

    #[test]
    fn character_fades_over_twelve_ticks() {
        let mut scene = scene_with("a.akb");
        begin(&mut scene, vec![character(1, "b.akb")], 1000);
        // The first tick comes with the time.
        let f = scene.vo_fade.as_ref().unwrap();
        assert_eq!(f.n, 1);
        assert_eq!(f.level(), 21);
        assert!(matches!(
            f.character(1),
            Some(Part::Character { old: Some(c), .. }) if c.face.as_deref() == Some("a.akb")
        ));
        assert!(!tick(&mut scene, 1015));
        assert!(tick(&mut scene, 1016));
        assert_eq!(scene.vo_fade.as_ref().unwrap().n, 2);
        assert!(tick(&mut scene, 1000 + 11 * 16));
        assert!(scene.vo_fade.is_none());
        assert_eq!(scene.characters[&1].face.as_deref(), Some("b.akb"));
    }

    #[test]
    fn size_change_is_not_faded() {
        let mut scene = scene_with("a.akb");
        let step = Step::Character {
            slot: 1,
            scale: 50,
            body: "b.akb".into(),
            face: None,
            cheeks: None,
        };
        begin(&mut scene, vec![step], 0);
        assert!(scene.vo_fade.is_none());
        assert_eq!(scene.characters[&1].scale, 50);
    }

    #[test]
    fn window_portrait_comes_at_once() {
        let mut scene = Scene::default();
        let step = Step::Portrait {
            body: "p.akb".into(),
            face: None,
            cheeks: None,
        };
        begin(&mut scene, vec![step], 0);
        assert!(scene.vo_fade.is_none());
        assert_eq!(scene.portrait, Some(("p.akb".into(), None)));
    }

    #[test]
    fn event_picture_gains_22_a_tick() {
        let mut scene = Scene::default();
        scene.background = Some("old.akb".into());
        let step = Step::Picture {
            background: "new.akb".into(),
            slot: 0,
            layer: None,
        };
        begin(&mut scene, vec![step], 0);
        let f = scene.vo_fade.as_ref().unwrap();
        assert_eq!(f.picture_alpha(), 22);
        assert_eq!(picture_under(&scene).0.as_deref(), Some("old.akb"));
        tick(&mut scene, 10 * 16);
        assert_eq!(scene.vo_fade.as_ref().unwrap().picture_alpha(), 242);
        tick(&mut scene, 11 * 16);
        assert!(scene.vo_fade.is_none());
        assert_eq!(picture_under(&scene).0.as_deref(), Some("new.akb"));
    }

    #[test]
    fn next_message_flushes() {
        // Under way: gone to its end.
        let mut scene = scene_with("a.akb");
        begin(&mut scene, vec![character(1, "b.akb")], 0);
        flush(&mut scene, Vec::new());
        assert!(scene.vo_fade.is_none());
        assert_eq!(scene.characters[&1].face.as_deref(), Some("b.akb"));
        // Not come yet: made at once, but a window portrait is dropped.
        let mut scene = scene_with("a.akb");
        let portrait = Step::Portrait {
            body: "p.akb".into(),
            face: None,
            cheeks: None,
        };
        flush(&mut scene, vec![character(1, "c.akb")]);
        assert_eq!(scene.characters[&1].face.as_deref(), Some("c.akb"));
        flush(&mut scene, vec![portrait]);
        assert_eq!(scene.portrait, None);
    }

    #[test]
    fn cross_fade_adds_the_parts() {
        use silky_format::akb::Image;
        let px = |v: [u8; 4]| Image {
            width: 1,
            height: 1,
            rgba: v.to_vec(),
        };
        let old = px([200, 100, 0, 255]);
        let new = px([0, 100, 255, 0]);
        // a = 0 keeps the old, a = 255 gives the new, alpha included.
        assert_eq!(
            super::super::render::cross_fade(&old, &new, 0).rgba,
            old.rgba
        );
        assert_eq!(
            super::super::render::cross_fade(&old, &new, 255).rgba,
            new.rgba
        );
        // Half way: floor(200 * 127 / 255) + floor(0 * 128 / 255).
        let mid = super::super::render::cross_fade(&old, &new, 128);
        assert_eq!(mid.rgba, vec![99, 99, 128, 127]);
    }
}

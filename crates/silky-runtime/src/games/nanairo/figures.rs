//! What the standing characters of なないろリンカネーション do besides
//! standing: the order they overlap in (`Game.13.6`), the hops, sways and
//! bows (`13.10` to `13.12`), the slide to another place (`13.8`), and the
//! glow and petals around them (`13.13`, `13.14`, `13.15`).
//!
//! The motions are set up by their calls and run when the scene is
//! committed by `13.2`, which waits until they are over; each frame of
//! 16 ms moves the figure to the next offset of a short table.

use std::collections::{BTreeMap, BTreeSet};

use crate::games::apeiria::anim::{Key, Look, Sprite, Stage, Step};
use crate::games::apeiria::effects::User;

use super::effects::{scaled, Fx};

/// Owner of the glow sprites on the effect stage.
pub(super) const FX: u32 = 13;
/// Glow sprites below this depth are drawn under the standing characters,
/// the others over them.
const UNDER: i32 = 5;
/// The dark layer behind the glow, the glow, and the petals over all.
const Z_SHADE: i32 = 0;
const Z_GLOW: i32 = 1;
const Z_PETALS: i32 = 8;
/// Frames the glow takes to come and to go.
const FADE_FRAMES: i32 = 24;
/// The dark layer: black at three quarters of full strength, the screen
/// big.
const SHADE: [u8; 4] = [0, 0, 0, 0xc0];
const SCREEN: (u32, u32) = (1280, 720);
/// The rule picture the green glow comes in through.
const GLOW_RULE: u32 = 18;
/// Glow of the first kind (green light with sparks) and petals.
const GLOW_PICTURE: &str = "teffect.akb";
const PETALS_PICTURE: &str = "tai-effect.akb";
/// The movie that plays for the petals when movies are on.
pub(super) const PETALS_MOVIE: &str = "HG060002_eff.mov";
/// Frames a new face takes to come in over the picture shown: the blend
/// gains 22 of 255 at each frame, so it is whole at the twelfth.
pub(super) const FACE_FRAMES: i32 = 12;
/// Frames a slide to another place takes.
const SLIDE_FRAMES: i32 = 12;

/// Offsets of the 13.10 hop: up and back down over 12 frames.
const HOP: [i32; 12] = [-40, -60, -70, -75, -77, -78, -77, -75, -70, -60, -40, 0];
/// Offsets of the 13.11 bow: down and back up over 12 frames.
const BOW: [i32; 12] = [13, 26, 39, 52, 65, 78, 65, 52, 39, 26, 13, 0];

/// A motion that starts when the scene is committed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Pending {
    /// 13.10 (0) or 13.11 (1).
    bow: Option<i32>,
    /// 13.12: axis and amount in pixels.
    hop: Option<(i32, i32)>,
    /// 13.8: how far the figure was from where it now stands.
    slide: Option<(i32, i32)>,
}

/// What the figures have been told to do.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Figures {
    /// Side code of a slot set by 13.6; higher is in front.
    sides: BTreeMap<i32, i32>,
    /// Place a slot's figure stands at when it is not its own (13.8).
    places: BTreeMap<i32, i32>,
    #[serde(skip)]
    pending: BTreeMap<i32, Pending>,
    /// Slots whose figure was put (13.0) since the last commit.
    #[serde(skip)]
    placed: BTreeSet<i32>,
}

impl Figures {
    /// Depth of a slot's figure when 13.6 changed it: the side code plus
    /// one, the same scale the default order uses (centre 3, left 2,
    /// right 1).
    pub fn depth(&self, slot: i32) -> Option<i32> {
        self.sides.get(&slot).map(|side| side + 1)
    }

    /// 13.6: the figure in a slot goes to a side code.
    pub fn set_side(&mut self, slot: i32, side: i32) {
        self.sides.insert(slot, side);
    }

    /// The place a slot's figure stands at.
    pub fn place(&self, slot: i32) -> i32 {
        self.places.get(&slot).copied().unwrap_or(slot)
    }

    pub fn set_place(&mut self, slot: i32, place: i32) {
        if place == slot {
            self.places.remove(&slot);
        } else {
            self.places.insert(slot, place);
        }
    }

    /// A new figure stands in the slot, or the old one went: it has its
    /// own order and place again.
    pub fn forget(&mut self, slot: i32) {
        self.sides.remove(&slot);
        self.places.remove(&slot);
        self.pending.remove(&slot);
        self.placed.remove(&slot);
    }

    pub fn forget_all(&mut self) {
        *self = Self::default();
    }

    /// 13.0: a figure was put in the slot; its face comes in with it.
    pub fn placed(&mut self, slot: i32) {
        self.placed.insert(slot);
    }

    /// Frames a face set by 13.5 takes to fade in. A figure that stands
    /// on the screen blends the new face over what it shows for 12
    /// frames, the first face and a changed one alike. A figure put in
    /// the same commit fades in whole with its body, and a figure with no
    /// picture has nothing to fade.
    pub fn face_frames(&self, slot: i32, standing: bool) -> i32 {
        if standing && !self.placed.contains(&slot) {
            FACE_FRAMES
        } else {
            0
        }
    }

    /// 13.10 and 13.11.
    pub fn bow(&mut self, slot: i32, kind: i32) {
        self.pending.entry(slot).or_default().bow = Some(kind);
    }

    /// 13.12.
    pub fn hop(&mut self, slot: i32, axis: i32, amount: i32) {
        self.pending.entry(slot).or_default().hop = Some((axis, amount));
    }

    /// 13.8: the figure now stands `shift` pixels from where it was.
    pub fn slide(&mut self, slot: i32, shift: (i32, i32)) {
        self.pending.entry(slot).or_default().slide = Some(shift);
    }

    /// A commit with the full-screen sprite up: the figures show at once
    /// and their motions stay waiting for a later commit.
    pub fn show_at_once(&mut self) {
        self.placed.clear();
    }

    /// The motions to play now, by slot: an offset for each frame. The
    /// last one is back at rest.
    pub fn start(&mut self) -> Vec<(i32, Vec<(i32, i32)>)> {
        self.placed.clear();
        std::mem::take(&mut self.pending)
            .into_iter()
            .map(|(slot, p)| (slot, steps(&p)))
            .filter(|(_, s)| !s.is_empty())
            .collect()
    }
}

/// Offsets for each frame of a figure's motions. A hop or sway takes over
/// from a bow while it lasts; a slide adds to either.
fn steps(p: &Pending) -> Vec<(i32, i32)> {
    let bow: Vec<(i32, i32)> = match p.bow {
        Some(0) => HOP.iter().map(|&y| (0, y)).collect(),
        Some(_) => BOW.iter().map(|&y| (0, y)).collect(),
        None => Vec::new(),
    };
    let hop: Vec<(i32, i32)> = match p.hop {
        Some((0, t)) if t != 0 => vec![(0, -(t / 2)), (0, -t), (0, -(t / 2)), (0, 0)],
        Some((_, t)) if t != 0 => vec![(-t, 0), (t, 0), (0, 0)],
        _ => Vec::new(),
    };
    let slide: Vec<(i32, i32)> = match p.slide {
        Some((dx, dy)) if (dx, dy) != (0, 0) => (1..=SLIDE_FRAMES)
            .map(|i| {
                // The figure goes from its old place by the part of the way
                // `i` of 12, rounded towards zero, so it is that far from
                // where it ends.
                (dx - dx * i / SLIDE_FRAMES, dy - dy * i / SLIDE_FRAMES)
            })
            .collect(),
        _ => Vec::new(),
    };
    let n = bow.len().max(hop.len()).max(slide.len());
    (0..n)
        .map(|i| {
            let own = hop.get(i).or_else(|| bow.get(i)).copied().unwrap_or((0, 0));
            let s = slide.get(i).copied().unwrap_or((0, 0));
            (own.0 + s.0, own.1 + s.1)
        })
        .collect()
}

/// Whether a sprite lies under the standing characters: the glow, the
/// old screen and the effects of the lowest planes.
pub fn is_under(s: &crate::games::apeiria::anim::Sprite) -> bool {
    (s.owner == FX && s.z < UNDER) || super::effects::is_old_screen(s) || super::effects::is_low(s)
}

/// The glow a figure of this body gets from `13.15`: the green glow (0)
/// for character kind 5, petals (1) for kind 1, nothing for any other.
pub fn glow_kind(body: &str) -> Option<i32> {
    match super::stage::kind(body)? {
        5 => Some(0),
        1 => Some(1),
        _ => None,
    }
}

/// Takes the glow away at once (13.14).
pub fn detach(st: &mut Stage) {
    super::effects::clear(st, FX);
}

/// Starts the glow (13.13 with its second value 1, and 13.15): the screen
/// behind the figures darkens over 24 frames, and a picture comes in for
/// each of `parts`, a kind, a slot and the size of the figure there. Kind
/// 0 is a green glow behind the figure, squeezed to the figure's size,
/// that comes in through a rule picture over the same 24 frames; kind 1 is
/// petals over the whole screen, which fade in over 24 frames of their own
/// and drift down a row a frame for ever (with the movies on, `movie` is
/// their picture and they do not drift).
///
/// The script waits for the darkening and the green glow (24 frames, a
/// click ends it); the petals start when it is over and the script does
/// not wait for them. Returns whether the script waits (the glow of two
/// figures waits only when one of them has the green glow). Not done: the
/// green glow's own scroll, which the original does not show.
pub fn attach(
    st: &mut Stage,
    parts: &[(i32, i32, i32)],
    pair: bool,
    factor: f32,
    movie: Option<&str>,
) -> bool {
    detach(st);
    let mut fx = Fx::new(st, FX);
    let frames = scaled(FADE_FRAMES, factor);
    let shade = fx.sprite(
        0,
        Look::Fill {
            color: SHADE,
            w: SCREEN.0,
            h: SCREEN.1,
        },
        Z_SHADE,
    );
    let mut first = vec![(shade, vec![Key::new(frames).show(true).fade(0, 255)])];
    let mut later = Vec::new();
    let mut green = false;
    for (n, &(kind, slot, size)) in parts.iter().enumerate() {
        match kind {
            0 => {
                let id = fx.sprite(1 + n as u32, Look::picture(GLOW_PICTURE), Z_GLOW);
                if let Some(Step::Add(sprite)) = fx.steps.last_mut() {
                    glow_place(sprite, slot, size, pair);
                }
                first.push((
                    id,
                    vec![Key::new(frames).show(true).wiping(GLOW_RULE, true)],
                ));
                green = true;
            }
            1 => {
                // With the movies on, the petals are the movie's picture
                // (its green is the opacity of white) and do not roll.
                let look = match movie {
                    Some(name) => super::video::video(
                        name,
                        super::video::GREEN_AS_OPACITY,
                        super::video::WHITE,
                    ),
                    None => Look::Roll {
                        source: Box::new(Look::picture(PETALS_PICTURE)),
                        rows: 0,
                    },
                };
                let id = fx.sprite(1 + n as u32, look, Z_PETALS);
                let driver = fx.sprite(8 + n as u32, Look::Nothing, Z_PETALS);
                let u = fx.user(User::Roll {
                    owner: FX,
                    sprite: driver,
                    target: id,
                    down: true,
                });
                later.push((id, vec![Key::new(frames).show(true).fade(0, 255)]));
                later.push((driver, vec![Key::new(1 << 20).show(true).user(u)]));
            }
            _ => {}
        }
    }
    let wait = green || !pair;
    fx.play(first, wait);
    if !later.is_empty() {
        fx.play(later, false);
    }
    fx.run();
    wait
}

/// Where the glow picture lies: its width is the figure's size, kept
/// about the middle of the picture, and it is nudged to the figure's slot.
/// The centre slot's nudge is 80 times the size for the glow of one figure
/// and, for the glow of two (`pair`), 80 to the right at full size and
/// 80 to the left at any other; the right slot's is 376; the left slot's
/// glow is not moved (the picture fills the screen, so it stays in the
/// middle).
fn glow_place(sprite: &mut Sprite, slot: i32, size: i32, pair: bool) {
    let s = size as f32 / 100.0;
    sprite.scale = (s, 1.0);
    sprite.scale_at = (640.0, 360.0);
    sprite.x = match slot {
        0 if pair => {
            if size == 100 {
                80.0
            } else {
                -80.0
            }
        }
        0 => 80.0 * s,
        2 => 376.0,
        _ => 0.0,
    };
}

/// Lets the glow go (13.13 with its third value 1): everything of it
/// fades out over 24 frames. It stays on the stage, hidden, until 13.14.
pub fn release(st: &mut Stage, factor: f32) {
    let mut fx = Fx::new(st, FX);
    let frames = scaled(FADE_FRAMES, factor);
    let ids: Vec<u32> = (0..4).filter_map(|slot| fx.alive(slot)).collect();
    if ids.is_empty() {
        return;
    }
    let keys = ids
        .into_iter()
        .map(|id| {
            let from = fx.alpha(id);
            (id, vec![Key::new(frames).show(false).fade(from, 0)])
        })
        .collect();
    fx.play(keys, false);
    fx.run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::apeiria::anim::TICK_MS;

    #[test]
    fn hop_goes_up_by_halves_and_comes_back() {
        let mut f = Figures::default();
        f.hop(0, 0, 14);
        assert_eq!(
            f.start(),
            vec![(0, vec![(0, -7), (0, -14), (0, -7), (0, 0)])]
        );
        // Nothing is left to start.
        assert!(f.start().is_empty());
    }

    #[test]
    fn sway_goes_left_then_right() {
        let mut f = Figures::default();
        f.hop(2, 1, 14);
        assert_eq!(f.start(), vec![(2, vec![(-14, 0), (14, 0), (0, 0)])]);
    }

    #[test]
    fn a_motion_of_nothing_is_not_started() {
        let mut f = Figures::default();
        f.hop(1, 0, 0);
        assert!(f.start().is_empty());
    }

    #[test]
    fn bow_dips_78_pixels_over_twelve_frames() {
        let mut f = Figures::default();
        f.bow(1, 1);
        let s = &f.start()[0].1;
        assert_eq!(s.len(), 12);
        assert_eq!(s[0], (0, 13));
        assert_eq!(s[5], (0, 78));
        assert_eq!(s[11], (0, 0));
        f.bow(1, 0);
        let s = &f.start()[0].1;
        assert_eq!(s[5], (0, -78));
    }

    #[test]
    fn a_hop_takes_over_from_a_bow_while_it_lasts() {
        let p = Pending {
            bow: Some(1),
            hop: Some((1, 10)),
            slide: None,
        };
        let s = steps(&p);
        assert_eq!(s.len(), 12);
        assert_eq!(&s[..3], &[(-10, 0), (10, 0), (0, 0)]);
        assert_eq!(s[3], (0, 52));
    }

    #[test]
    fn slide_ends_where_the_figure_now_stands() {
        let mut f = Figures::default();
        f.slide(0, (345, 0));
        let s = &f.start()[0].1;
        assert_eq!(s.len(), 12);
        assert_eq!(s[0], (345 - 345 / 12, 0));
        assert_eq!(s[11], (0, 0));
    }

    #[test]
    fn a_face_on_a_standing_figure_fades_over_twelve_frames() {
        let mut f = Figures::default();
        assert_eq!(f.face_frames(0, true), 12);
        assert_eq!(f.face_frames(0, false), 0);
        // A figure put in the same commit comes in whole with its body.
        f.placed(0);
        assert_eq!(f.face_frames(0, true), 0);
        assert_eq!(f.face_frames(1, true), 12);
        f.start();
        assert_eq!(f.face_frames(0, true), 12);
        f.placed(0);
        f.forget(0);
        assert_eq!(f.face_frames(0, true), 12);
    }

    #[test]
    fn a_commit_under_the_full_screen_sprite_keeps_the_motions_waiting() {
        let mut f = Figures::default();
        f.hop(0, 0, 14);
        f.placed(0);
        f.show_at_once();
        // Nothing was started, and the figure is no longer new.
        assert_eq!(f.face_frames(0, true), 12);
        let started = f.start();
        assert_eq!(started.len(), 1);
        assert_eq!(started[0].0, 0);
    }

    #[test]
    fn side_decides_the_depth() {
        let mut f = Figures::default();
        assert_eq!(f.depth(1), None);
        f.set_side(1, 3);
        assert_eq!(f.depth(1), Some(4));
        f.forget(1);
        assert_eq!(f.depth(1), None);
    }

    #[test]
    fn glow_comes_in_under_the_figures_and_petals_over() {
        let mut st = Stage::default();
        attach(&mut st, &[(0, 0, 50)], false, 1.0, None);
        st.settle();
        let under: Vec<_> = st.sprites.iter().filter(|s| is_under(s)).collect();
        assert_eq!(under.len(), 2);
        let glow = st.sprites.iter().find(|s| s.z == Z_GLOW).unwrap();
        assert_eq!(glow.scale, (0.5, 1.0));
        assert_eq!(glow.x, 40.0);
        attach(&mut st, &[(1, 0, 50)], false, 1.0, None);
        st.settle();
        assert_eq!(st.sprites.iter().filter(|s| is_under(s)).count(), 1);
        assert!(st.sprites.iter().any(|s| s.z == Z_PETALS));
        detach(&mut st);
        assert!(st.sprites.is_empty());
    }

    #[test]
    fn the_green_glow_wipes_in_and_the_petals_start_after_it() {
        let mut st = Stage::default();
        let wait = attach(&mut st, &[(1, 1, 100), (0, 2, 100)], true, 1.0, None);
        // The script waits for the shade and the glow (24 frames); the
        // petals are not shown until that is over.
        assert!(wait);
        let ms = st.blocking_ms().unwrap();
        assert!(ms >= 24 * TICK_MS && ms <= 25 * TICK_MS, "{ms}");
        assert!(!st.sprites.iter().any(|s| s.z == Z_PETALS && s.shown));
        st.advance(12 * TICK_MS);
        let glow = st.sprites.iter().find(|s| s.z == Z_GLOW).unwrap();
        // It comes in through rule picture 18, not by fading.
        assert!(matches!(glow.wipe, Some((18, _, _))));
        assert_eq!(glow.alpha, 255);
        st.advance(13 * TICK_MS);
        let glow = st.sprites.iter().find(|s| s.z == Z_GLOW).unwrap();
        assert!(glow.wipe.is_none() && glow.shown);
        // The petals fade in over 24 frames of their own and roll down a
        // row a frame.
        let petals = |st: &Stage| {
            st.sprites
                .iter()
                .find(|s| s.z == Z_PETALS)
                .cloned()
                .unwrap()
        };
        st.advance(12 * TICK_MS);
        let half = petals(&st);
        assert!(half.alpha > 100 && half.alpha < 160, "{}", half.alpha);
        assert!(matches!(half.look, Look::Roll { rows, .. } if rows <= -10));
        st.advance(24 * TICK_MS);
        assert_eq!(petals(&st).alpha, 255);
    }

    #[test]
    fn the_glow_of_two_figures_without_green_does_not_wait() {
        let mut st = Stage::default();
        assert!(!attach(&mut st, &[(1, 1, 100)], true, 1.0, None));
        assert!(attach(&mut st, &[(1, 1, 100)], false, 1.0, None));
    }

    #[test]
    fn the_glow_goes_by_character_kind() {
        assert_eq!(glow_kind("tao11.akb"), Some(0));
        assert_eq!(glow_kind("tai11.akb"), Some(1));
        for other in [
            "tiy11.akb",
            "tki11.akb",
            "tfu11.akb",
            "tko11.akb",
            "taz11.akb",
            "tyu11.akb",
        ] {
            assert_eq!(glow_kind(other), None, "{other}");
        }
        // Only the shade stands when neither figure has a glow.
        let mut st = Stage::default();
        attach(&mut st, &[], true, 1.0, None);
        st.settle();
        assert_eq!(st.sprites.len(), 1);
    }

    #[test]
    fn the_glow_of_two_figures_is_nudged_by_slot() {
        let mut st = Stage::default();
        attach(&mut st, &[(0, 1, 50), (0, 2, 50)], true, 1.0, None);
        let xs: Vec<f32> = st
            .sprites
            .iter()
            .filter(|s| s.z == Z_GLOW)
            .map(|s| s.x)
            .collect();
        // The left slot's glow is not moved.
        assert_eq!(xs, vec![0.0, 376.0]);
        let mut st = Stage::default();
        attach(&mut st, &[(0, 0, 50)], true, 1.0, None);
        assert_eq!(st.sprites.iter().find(|s| s.z == Z_GLOW).unwrap().x, -80.0);
    }

    #[test]
    fn released_glow_fades_to_nothing() {
        let mut st = Stage::default();
        attach(&mut st, &[(0, 2, 50)], false, 1.0, None);
        st.settle();
        st.advance(1000);
        assert!(st.sprites.iter().all(|s| s.alpha == 255 && s.shown));
        release(&mut st, 1.0);
        st.advance(1000);
        assert!(st.sprites.iter().all(|s| s.alpha == 0 && !s.shown));
        assert_eq!(st.sprites.iter().find(|s| s.z == Z_GLOW).unwrap().x, 376.0);
    }
}

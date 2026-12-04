//! The event animator of なないろリンカネーション (`Game.1006`): the moving
//! pictures of the scenes that have a figure over their background.
//!
//! The animator has two picture layers: A, the figure, and B, a second
//! picture over it (the lines, the big turning picture or the beam). Both
//! are made hidden. Each sub changes what they show and starts a timeline
//! of motion; only subs 4, 5, 6 and 20 make the script wait. Frame counts
//! are those of the original (1 frame is 16 ms); the subs that make the
//! script wait are scaled by the effect speed setting, the others run in
//! plain frames.
//!
//! What is approximate is said where it is: the subs that first finish the
//! motion of the one before (1, 11, 2, 3, 8, 18, 20, 30) run it on to its
//! next marker at once here, where the original runs it in real time and
//! the script waits; the time that takes is waited out as a pause.

use silky_vm::Flow;

use super::effects::{clear, looped, scaled, Fx, ANIMATOR, CENTRE, Z_COVER, Z_EFFECT, Z_SECOND};
use crate::games::apeiria::anim::{Key, Look, Sprite, Step};
use crate::games::apeiria::effects::User;
use crate::games::Call;
use crate::host::Runtime;

/// The pictures of the animator. What a fresh animator's layer A shows
/// first.
const FIGURE_A: &str = "HG090201_h01.akb";
/// The figure of subs 2, 3, 7, 12, 13 and 17 and what B shows first.
const FIGURE_B: &str = "HG090202_h01.akb";
/// The figure of subs 8, 18 and 19.
const FIGURE_C: &str = "HG090202_h02.akb";
const LINES: &str = "HG090203.akb";
const BIG: &str = "HG090204.akb";
const BEAM: &str = "HG090205.akb";
const BEAM_FIGURE: &str = "HG090205_h02.akb";

/// Where each layer is remembered.
const A: u32 = 0;
const B: u32 = 1;
/// The layer that only lets time pass.
const WAIT: u32 = 7;
/// The copy of the new picture that subs 5 and 6 bring in.
const COVER: u32 = 8;

/// The rule picture of the wipes (number 18).
pub(super) const RULE: u32 = 18;
/// What the figure's bob moves by, in pixels, and how long a move takes.
const BOB: i32 = 20;
const BOB_FRAMES: i32 = 32;
/// The middle `Game.1006.3` and `.13` scale and turn the figure about.
const SWAY_AT: (f32, f32) = (590.0, 502.0);
/// The rule picture the lines of sub 3 wipe in through.
const LINES_RULE: u32 = 8;

/// The layer in `slot`, put up hidden with `look` if it is not there yet,
/// or given `look` if it is.
fn layer(fx: &mut Fx, slot: u32, look: Look, z: i32) -> u32 {
    match fx.alive(slot) {
        Some(id) => {
            fx.steps.push(Step::Look(id, look));
            id
        }
        None => fx.sprite(slot, look, z),
    }
}

/// Changes a layer, whether it is on the stage already or is still to be
/// put there by this call.
fn edit(fx: &mut Fx, id: u32, f: impl FnOnce(&mut Sprite)) {
    if let Some(s) = fx.st.sprite(id) {
        return f(s);
    }
    for step in fx.steps.iter_mut() {
        if let Step::Add(s) = step {
            if s.id == id {
                return f(s);
            }
        }
    }
}

/// Puts a layer back at the top left, and with `size` at full size.
fn at_rest(fx: &mut Fx, id: u32, size: bool) {
    edit(fx, id, |s| {
        s.x = 0.0;
        s.y = 0.0;
        if size {
            s.scale = (1.0, 1.0);
        }
    });
}

fn set_shown(fx: &mut Fx, id: u32, shown: bool) {
    edit(fx, id, |s| s.shown = shown);
}

/// What nearly every sub does first: the animator is made if it is not
/// there (the two layers, both hidden, A showing the first figure and B
/// the second), or if it is, A put back to the top left and B to the top
/// left at full size (A keeps its size).
fn set_up(fx: &mut Fx) -> (u32, u32) {
    if let (Some(a), Some(b)) = (fx.alive(A), fx.alive(B)) {
        at_rest(fx, a, false);
        at_rest(fx, b, true);
        return (a, b);
    }
    let a = layer(fx, A, Look::picture(FIGURE_A), Z_EFFECT);
    let b = layer(fx, B, Look::picture(FIGURE_B), Z_SECOND);
    (a, b)
}

/// What the subs that finish the motion of the one before do after
/// [`set_up`]: the key lists of A and B go on to their next marker (a key
/// that takes no time) and are cleared. The original lets them run on, the
/// script waiting, or ends them at once when the player clicks; here they
/// are run at once, and the frames they would have taken are waited out
/// before the new motion starts.
fn finish_motion(fx: &mut Fx) {
    let mut frames = 0;
    for slot in [A, B] {
        if let Some(id) = fx.alive(slot) {
            frames = frames.max(fx.st.run_to_marker(id));
        }
    }
    if frames > 0 {
        let id = fx.sprite(WAIT, Look::Nothing, Z_EFFECT);
        set_shown(fx, id, true);
        fx.play(vec![(id, vec![Key::new(frames).show(true)])], true);
        fx.remove(&[id]);
    }
}

/// [`set_up`] and then [`finish_motion`].
fn set_up_finish(fx: &mut Fx) -> (u32, u32) {
    let ids = set_up(fx);
    finish_motion(fx);
    ids
}

/// What a layer shows now (what it is given first, if it is not on the
/// stage yet).
fn current(fx: &mut Fx, id: u32) -> Look {
    let mut look = Look::Nothing;
    edit(fx, id, |s| look = s.look.clone());
    look
}

/// The size a layer has now.
fn size_of(fx: &mut Fx, id: u32) -> (f32, f32) {
    let mut size = (1.0, 1.0);
    edit(fx, id, |s| size = s.scale);
    size
}

/// Stops a layer where it is.
fn stop(fx: &mut Fx, id: u32) {
    fx.steps.push(Step::Keys(id, Vec::new()));
}

/// The bob of the first subs, after their first move: from 20 above the
/// middle `mid` down to it, a marker, 20 below and back, a marker, up to 20
/// above, and round again from the first of these; 32 frames a move.
fn bob(keys: &mut Vec<Key>, mid: i32, factor: f32) {
    let n = looped(BOB_FRAMES, factor);
    let start = keys.len();
    keys.push(Key::new(n).moving((0, mid - BOB), (0, mid)));
    keys.push(Key::marker());
    keys.push(Key::new(n).moving((0, mid), (0, mid + BOB)));
    keys.push(Key::new(n).moving((0, mid + BOB), (0, mid)));
    keys.push(Key::marker());
    keys.push(Key::new(n).moving((0, mid), (0, mid - BOB)));
    keys.push(Key::jump(start));
}

/// The bob of subs 2, 7, 12, 14 and 17, round the place `base`: a marker,
/// down 20 and back, a marker, up 20 and back, a marker, round again from
/// the first marker; 32 frames a move.
fn bob_still(keys: &mut Vec<Key>, base: i32, factor: f32) {
    let n = looped(BOB_FRAMES, factor);
    let start = keys.len();
    keys.push(Key::marker());
    keys.push(Key::new(n).moving((0, base), (0, base + BOB)));
    keys.push(Key::new(n).moving((0, base + BOB), (0, base)));
    keys.push(Key::marker());
    keys.push(Key::new(n).moving((0, base), (0, base - BOB)));
    keys.push(Key::new(n).moving((0, base - BOB), (0, base)));
    keys.push(Key::marker());
    keys.push(Key::jump(start));
}

/// Layer A the way the bob of subs 7, 12, 14 and 17 starts it: full
/// size about the middle of the screen, opaque, shown.
fn bob_a(fx: &mut Fx, a: u32, factor: f32) {
    edit(fx, a, |s| {
        s.scale = (1.0, 1.0);
        s.scale_at = CENTRE;
        s.alpha = 255;
        s.shown = true;
    });
    let mut keys = Vec::new();
    bob_still(&mut keys, 0, factor);
    fx.play_after(vec![(a, keys)], false);
}

/// Sub 0: A comes up at a quarter of its size, fading in while it rises
/// 20 pixels over 64 frames, then bobs for ever. Sub 10 is the bob alone:
/// A is opaque at once and B is left as it is. Both add their keyframes to
/// what A still has.
///
/// The original sets A's size to 0.25 about the middle of the screen
/// (640, 360) and animates no size after; how big that is on screen
/// depends on the picture's own size, which is not checked. It is put on A
/// as read.
fn bobbing(fx: &mut Fx, fade: bool, factor: f32) {
    let (a, b) = set_up(fx);
    edit(fx, a, |s| {
        s.y = 100.0;
        s.scale = (0.25, 0.25);
        s.scale_at = CENTRE;
        s.alpha = if fade { 0 } else { 255 };
        s.shown = true;
    });
    let mut keys = Vec::new();
    if fade {
        // Sub 0 hides B; sub 10 leaves it as it is.
        set_shown(fx, b, false);
        keys.push(
            Key::new(scaled(64, factor))
                .show(true)
                .moving((0, 100), (0, 100 - BOB))
                .fade(0, 255),
        );
    }
    // The bob goes on from 20 above the middle; the first key of sub 10
    // is its first move.
    bob(&mut keys, 100, factor);
    fx.play_after(vec![(a, keys)], false);
}

/// Subs 1 and 11: A pans sideways, fading out and in, 64 frames each way.
///
/// The first round takes A 100 pixels to the left and 20 down while it
/// fades out. Then 19 pairs follow, A coming in from the left (odd pairs)
/// or the right (even pairs) 100 pixels away and 20 up to its place, and
/// leaving to the opposite side, each pair 2 pixels higher than the one
/// before, with the size growing by 0.0005 a step from a quarter. Then, for
/// ever, from the place 50 high: in from the right and out to the left,
/// in from the left and out to the right.
fn pan(fx: &mut Fx, factor: f32) {
    let (a, _) = set_up_finish(fx);
    edit(fx, a, |s| {
        s.y = 100.0;
        s.scale = (0.25, 0.25);
        s.scale_at = CENTRE;
        s.shown = true;
    });
    let n = looped(64, factor);
    let size = |u: i32| 0.25 + 0.0005 * u as f32;
    let grow = |k: Key, from: i32, to: i32| {
        k.scaling((size(from), size(from)), (size(to), size(to)), CENTRE)
    };
    let come = |y: i32, side: i32| {
        Key::new(n)
            .moving((side * 100, y), (0, y - 20))
            .fade(0, 255)
    };
    let go = |y: i32, side: i32| {
        Key::new(n)
            .moving((0, y - 20), (side * 100, y))
            .fade(255, 0)
    };
    let mut keys = vec![grow(
        Key::new(n)
            .show(true)
            .moving((0, 100), (-100, 120))
            .fade(255, 0),
        0,
        2,
    )];
    let mut y = 100;
    for pair in 1..=19 {
        let u = 1 + 5 * pair;
        // Odd pairs come in from the left, even ones from the right.
        let side = if pair % 2 == 1 { -1 } else { 1 };
        keys.push(grow(come(y, side), u - 1, u));
        keys.push(grow(go(y, -side), u, u + 1));
        y -= 2;
    }
    let again = keys.len();
    for (side, _) in [(1, ()), (-1, ())] {
        keys.push(come(50, side));
        keys.push(go(50, -side));
    }
    keys.push(Key::jump(again));
    fx.play(vec![(a, keys)], false);
}

/// Sub 2: A takes the second figure and, over 8 frames, fades in from
/// clear, grows to full size about the middle of the screen and rises to
/// the top left from where it was; then it bobs for ever round the top
/// left. B is not touched.
fn figure_in(fx: &mut Fx) {
    let (a, _) = set_up_finish(fx);
    let size = size_of(fx, a);
    let mut y = 0;
    edit(fx, a, |s| y = s.y as i32);
    fx.steps.push(Step::Look(a, Look::picture(FIGURE_B)));
    let mut keys =
        vec![Key::new(8)
            .fade(0, 255)
            .moving((0, y), (0, 0))
            .scaling(size, (1.0, 1.0), CENTRE)];
    // The bob goes on from the marker after the first key.
    let mut rest = Vec::new();
    bob_still(&mut rest, 0, 1.0);
    for k in rest {
        keys.push(if k.flags & crate::games::apeiria::anim::flag::JUMP != 0 {
            Key::jump(1)
        } else {
            k
        });
    }
    fx.play(vec![(a, keys)], false);
}

/// The four turns of subs 3 and 13: the figure turns 30 degrees one way
/// and back and the other way and back, 12 frames each, about the point
/// (590, 502), for ever from the first turn (`from`).
fn turns(keys: &mut Vec<Key>) {
    let from = keys.len();
    for (a, b) in [(0, 30), (30, 0), (0, -30), (-30, 0)] {
        keys.push(Key::new(12).turning(a, b, SWAY_AT));
    }
    keys.push(Key::jump(from));
}

/// Sub 3: A takes the second figure and B the lines. The lines wipe in
/// through rule picture 8 over 14 frames; at the same time the figure
/// fades in to opaque and grows from the size it has to twice that size
/// about (590, 502), then turns to and fro for ever (see [`turns`]). The
/// script does not wait.
fn sway_in(fx: &mut Fx) {
    let (a, b) = set_up_finish(fx);
    set_shown(fx, b, false);
    fx.steps.push(Step::Look(a, Look::picture(FIGURE_B)));
    fx.steps.push(Step::Look(b, Look::picture(LINES)));
    edit(fx, b, |s| s.alpha = 255);
    let alpha = fx.alpha(a);
    let size = size_of(fx, a);
    let mut keys = vec![Key::new(14)
        .fade(alpha, 255)
        .scaling(size, (2.0, 2.0), SWAY_AT)];
    // The turns go round from the key after the first.
    turns(&mut keys);
    fx.play(
        vec![(b, vec![Key::new(14).wiping(LINES_RULE, true)]), (a, keys)],
        false,
    );
}

/// Sub 13: the same as sub 3 with the end of it at once: the figure is
/// opaque at twice its size about (590, 502), A and B are shown, and the
/// figure turns to and fro for ever. The lines do not wipe in.
fn sway(fx: &mut Fx) {
    let (a, b) = set_up(fx);
    fx.steps.push(Step::Look(a, Look::picture(FIGURE_B)));
    fx.steps.push(Step::Look(b, Look::picture(LINES)));
    edit(fx, a, |s| {
        s.alpha = 255;
        s.scale = (2.0, 2.0);
        s.scale_at = SWAY_AT;
        s.shown = true;
    });
    set_shown(fx, b, true);
    let mut keys = Vec::new();
    turns(&mut keys);
    fx.play_after(vec![(a, keys)], false);
}

/// Sub 4 (it makes the script wait): 12 steps pass with A showing what it
/// showed, its motion going on, and then A takes the picture the script put
/// on the background layer, at once. The original shows no blend in
/// between: a recording of it holds the old picture for the whole wait and
/// switches in one frame.
fn wait_then_switch(fx: &mut Fx, to: &str, factor: f32) {
    let (a, _) = set_up(fx);
    set_shown(fx, a, true);
    let id = fx.sprite(WAIT, Look::Nothing, Z_EFFECT);
    set_shown(fx, id, true);
    fx.play(
        vec![(id, vec![Key::new(scaled(12, factor)).show(true)])],
        true,
    );
    fx.remove(&[id]);
    fx.steps.push(Step::Look(a, Look::picture(to)));
}

/// Sub 14: A takes the background layer's picture at once, and bobs.
fn take(fx: &mut Fx, from: &str, factor: f32) {
    let (a, _) = set_up(fx);
    fx.steps.push(Step::Look(a, Look::picture(from)));
    bob_a(fx, a, factor);
}

/// Subs 5 and 6 (they make the script wait): a copy of the picture the
/// script put on the background layer is made over the animator (and
/// over the figures), and the animator then goes with it.
///
/// Sub 6 shows the copy and wipes it in through rule 18 over 16 frames,
/// over the screen as it stands (the old picture with the animator over
/// it). Sub 5 gives the copy only a fade from clear to opaque and never
/// shows it; the original steps only layers that are shown, so its run
/// ends at the first step and the animator is gone at once, the new
/// picture in its place (the scripts call it between a fade out and a
/// fade in of the screen). The copy then goes into the screen and the
/// animator and the copy are taken away.
fn leave(fx: &mut Fx, wipe: bool, plane: Option<&str>, factor: f32) {
    let mut gone: Vec<u32> = [A, B, WAIT].iter().filter_map(|&s| fx.alive(s)).collect();
    // The old picture stands under the animator while the new one comes.
    let old = fx.st.slots.get(&(super::effects::CROSS, 0)).copied();
    let old = old.filter(|&id| fx.st.sprite(id).is_some());
    let look = plane.map_or(Look::Nothing, Look::picture);
    let cover = fx.sprite(COVER, look, Z_COVER);
    let key = if wipe {
        if let Some(s) = old.and_then(|id| fx.st.sprite(id)) {
            s.shown = true;
        }
        Key::new(scaled(16, factor)).show(true).wiping(RULE, true)
    } else {
        // Shown at no time: one step passes.
        if let Some(Step::Add(s)) = fx.steps.last_mut() {
            s.shown = true;
            s.alpha = 0;
        }
        Key::new(1).fade(0, 0)
    };
    fx.play(vec![(cover, vec![key])], true);
    gone.push(cover);
    gone.extend(old);
    fx.remove(&gone);
}

/// Subs 8 and 18: B takes the big picture (`HG090204.akb`) at two and a
/// half times its size at (-40, 140); over 14 frames it fades in from
/// clear turning once about the middle of the screen, then turns round
/// 14 frames a turn for ever. At once A crossfades over 4 frames from what
/// it shows to the second figure (opaque, shown); B is over A.
fn spin(fx: &mut Fx) {
    let (a, b) = set_up_finish(fx);
    fx.steps.push(Step::Look(b, Look::picture(BIG)));
    edit(fx, b, |s| {
        s.scale = (2.5, 2.5);
        s.scale_at = CENTRE;
        s.x = -40.0;
        s.y = 140.0;
        s.alpha = 255;
    });
    let keys = vec![
        Key::new(14).show(true).fade(0, 255).turning(0, 360, CENTRE),
        Key::new(14).turning(0, 360, CENTRE),
        Key::jump(1),
    ];
    fx.play(vec![(b, keys)], false);
    let from = current(fx, a);
    edit(fx, a, |s| s.alpha = 255);
    let u = fx.user(User::Morph {
        owner: ANIMATOR,
        sprite: a,
    });
    fx.steps.push(Step::Look(
        a,
        Look::Mix {
            from: Box::new(from),
            to: Box::new(Look::picture(FIGURE_C)),
            mix: 0,
        },
    ));
    fx.play(vec![(a, vec![Key::new(4).show(true).user(u)])], false);
}

/// Sub 9: the motion stops, the figure (A) is shown and the big picture
/// (B) is not.
fn freeze(fx: &mut Fx) {
    for slot in [A, B] {
        if let Some(id) = fx.alive(slot) {
            stop(fx, id);
        }
    }
    if let Some(a) = fx.alive(A) {
        set_shown(fx, a, true);
    }
    if let Some(b) = fx.alive(B) {
        set_shown(fx, b, false);
    }
}

/// Sub 19: the motion stops, A takes the third figure and is shown, B is
/// hidden. (No script uses it.)
fn still(fx: &mut Fx) {
    let (a, b) = set_up(fx);
    stop(fx, a);
    stop(fx, b);
    fx.steps.push(Step::Look(a, Look::picture(FIGURE_C)));
    set_shown(fx, a, true);
    set_shown(fx, b, false);
}

/// Subs 20 and 30: the figure of the beam goes onto A at once, and B
/// takes the beam picture, which scrolls up a row a frame for ever, the
/// rows leaving at the top coming back at the bottom. Sub 20 hides A and B
/// first, and B wipes in through rule 18 over 128 frames, which the script
/// waits for (once); sub 30 shows B at once.
fn beam(fx: &mut Fx, hide: bool, factor: f32) {
    let (a, b) = set_up_finish(fx);
    fx.steps.push(Step::Look(a, Look::picture(BEAM_FIGURE)));
    stop(fx, a);
    set_shown(fx, a, !hide);
    let roll = Look::Roll {
        source: Box::new(Look::picture(BEAM)),
        rows: 0,
    };
    fx.steps.push(Step::Look(b, roll));
    edit(fx, b, |s| {
        s.scale = (1.0, 1.0);
        s.alpha = 255;
        s.turn = 0.0;
        s.shown = true;
    });
    let u = fx.user(User::Roll {
        owner: ANIMATOR,
        sprite: b,
        target: b,
        down: false,
    });
    let scroll = vec![Key::new(1 << 20).user(u)];
    if hide {
        set_shown(fx, a, false);
        set_shown(fx, b, false);
        let n = scaled(128, factor);
        let wipe = vec![Key::new(n).show(true).wiping(RULE, true)];
        // The figure comes up as the wipe ends.
        let figure = vec![Key::new(1).wait(n), Key::new(1).show(true)];
        fx.play(vec![(b, wipe), (a, figure)], true);
    }
    fx.play(vec![(b, scroll)], false);
}

/// Carries a sub out on the stage. False for a sub that does nothing.
/// `plane` is the picture the script put on the background layer.
pub fn animate(
    st: &mut crate::games::apeiria::anim::Stage,
    sub: i32,
    factor: f32,
    plane: Option<&str>,
) -> bool {
    let mut fx = Fx::new(st, ANIMATOR);
    // Only the subs the script waits for run at the effect speed.
    let factor = if matches!(sub, 4 | 5 | 6 | 20) {
        factor
    } else {
        1.0
    };
    let background = plane;
    let plane = plane.unwrap_or(FIGURE_C).to_string();
    match sub {
        0 => bobbing(&mut fx, true, factor),
        10 => bobbing(&mut fx, false, factor),
        1 | 11 => pan(&mut fx, factor),
        2 => figure_in(&mut fx),
        3 => sway_in(&mut fx),
        13 => sway(&mut fx),
        4 => wait_then_switch(&mut fx, &plane, factor),
        14 => take(&mut fx, &plane, factor),
        5 => leave(&mut fx, false, background, factor),
        6 => leave(&mut fx, true, background, factor),
        7 | 12 | 17 => {
            let (a, _) = set_up(&mut fx);
            fx.steps.push(Step::Look(a, Look::picture(FIGURE_B)));
            bob_a(&mut fx, a, factor);
        }
        8 | 18 => spin(&mut fx),
        9 => freeze(&mut fx),
        19 => still(&mut fx),
        20 => beam(&mut fx, true, factor),
        30 => beam(&mut fx, false, factor),
        _ => return false,
    }
    fx.run();
    true
}

impl Runtime {
    /// `Game.1006`: the event animator. Sub 100 takes it away, the subs
    /// it does not know do nothing, and with the scenes skipped in the
    /// configuration none does anything.
    pub(crate) fn nanairo_animator(&mut self, c: &Call) -> Option<silky_vm::Result<Flow>> {
        if c.sub == 100 {
            clear(&mut self.scene.effects, ANIMATOR);
            return self.done();
        }
        if self.scene_skip() {
            return self.done();
        }
        let f = self.system.settings.effect_scale();
        let plane = self.scene.layers.get(&super::BACKGROUND_SPRITE).cloned();
        if !animate(&mut self.scene.effects, c.sub, f, plane.as_deref()) {
            return self.done();
        }
        self.nanairo_effect_wait()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::apeiria::anim::{flag, Stage, TICK_MS};

    fn play(st: &mut Stage, frames: u64) {
        st.advance(frames * TICK_MS);
    }

    fn slot(st: &mut Stage, slot: u32) -> crate::games::apeiria::anim::Sprite {
        let id = st.slots[&(ANIMATOR, slot)];
        st.sprite(id).unwrap().clone()
    }

    #[test]
    fn the_first_sub_fades_the_figure_in_and_bobs() {
        let mut st = Stage::default();
        assert!(animate(&mut st, 0, 1.0, None));
        assert_eq!(st.blocking_ms(), Some(0));
        let a = slot(&mut st, A);
        assert_eq!(a.alpha, 0);
        assert_eq!(a.y, 100.0);
        play(&mut st, 64 + 1);
        let a = slot(&mut st, A);
        assert_eq!(a.alpha, 255);
        assert!((80.0..=84.0).contains(&a.y), "{}", a.y);
        // Then between 80 and 120, round 100, for ever.
        let mut ys = Vec::new();
        for _ in 0..400 {
            play(&mut st, 1);
            ys.push(slot(&mut st, A).y as i32);
        }
        assert!(ys.iter().all(|y| (78..=120).contains(y)));
        assert!(ys.iter().any(|&y| y <= 82) && ys.iter().any(|&y| y >= 118));
        // Sub 10 has no fade in.
        let mut st = Stage::default();
        assert!(animate(&mut st, 10, 1.0, None));
        assert_eq!(slot(&mut st, A).alpha, 255);
    }

    #[test]
    fn the_pan_fades_out_and_in_for_ever() {
        let mut st = Stage::default();
        assert!(animate(&mut st, 1, 1.0, None));
        play(&mut st, 33);
        let a = slot(&mut st, A);
        assert!((120..=135).contains(&a.alpha), "{}", a.alpha);
        assert!((-55.0..=-45.0).contains(&a.x), "{}", a.x);
        play(&mut st, 64 * 6);
        assert!(st.sprites.iter().any(|s| s.busy()));
    }

    #[test]
    fn the_wait_then_switch_waits_twelve_frames_and_then_switches_at_once() {
        let mut st = Stage::default();
        animate(&mut st, 7, 1.0, None);
        let old = slot(&mut st, A).look;
        assert!(animate(&mut st, 4, 1.0, Some("HG090202_h02.akb")));
        let wait = st.blocking_ms().unwrap() / TICK_MS;
        assert!((12..=14).contains(&wait), "{wait}");
        // No blend: A shows its old picture until the wait is over, and the
        // bob goes on meanwhile.
        play(&mut st, 6);
        let a = slot(&mut st, A);
        assert_eq!(a.look, old);
        assert!(a.y != 0.0);
        st.settle();
        let a = slot(&mut st, A);
        assert_eq!(a.look, Look::picture("HG090202_h02.akb"));
        assert_eq!(st.blocking_ms(), Some(0));
    }

    #[test]
    fn the_last_pictures_take_the_animator_away_after_16_frames() {
        // Sub 6: a copy of the new picture wipes in over the animator in 16
        // frames, and then all of it goes.
        let mut st = Stage::default();
        st.last_step_ends = true;
        animate(&mut st, 7, 1.0, None);
        let id = st.slots[&(ANIMATOR, A)];
        assert!(animate(&mut st, 6, 1.0, Some("HG090202_h02.akb")));
        let wait = st.blocking_ms().unwrap() / TICK_MS;
        assert!((16..=18).contains(&wait), "{wait}");
        play(&mut st, 8);
        let new = Look::picture("HG090202_h02.akb");
        let cover = st.sprites.iter().find(|s| s.look == new).unwrap().clone();
        assert!(cover.shown && cover.wipe.is_some());
        assert!(cover.z > st.sprite(id).unwrap().z);
        assert!(!super::super::effects::is_low(&cover));
        assert!(super::super::effects::is_low(
            &st.sprite(id).unwrap().clone()
        ));
        st.settle();
        assert!(st.sprites.is_empty());
        assert!(!st.slots.contains_key(&(ANIMATOR, A)));
        // Sub 5 never shows its copy: the animator goes at the first step.
        let mut st = Stage::default();
        st.last_step_ends = true;
        animate(&mut st, 7, 1.0, None);
        assert!(animate(&mut st, 5, 1.0, Some("HG090202_h02.akb")));
        let wait = st.blocking_ms().unwrap() / TICK_MS;
        assert!(wait <= 2, "{wait}");
        st.settle();
        assert!(st.sprites.is_empty());
        assert!(!st.slots.contains_key(&(ANIMATOR, A)));
    }

    #[test]
    fn the_sway_grows_and_turns_the_figure_while_the_lines_wipe_in() {
        let mut st = Stage::default();
        animate(&mut st, 0, 1.0, None);
        animate(&mut st, 9, 1.0, None);
        assert!(animate(&mut st, 3, 1.0, None));
        assert_eq!(st.blocking_ms(), Some(0));
        let (a, lines) = (slot(&mut st, A), slot(&mut st, B));
        assert_eq!(a.look, Look::picture(FIGURE_B));
        assert_eq!(lines.look, Look::picture(LINES));
        assert!(lines.shown);
        play(&mut st, 7);
        assert!(slot(&mut st, B).wipe.is_some());
        let half = slot(&mut st, A);
        assert!(half.scale.0 > 0.9 && half.scale.0 < 1.4, "{:?}", half.scale);
        play(&mut st, 8 + 6);
        let figure = slot(&mut st, A);
        assert!((figure.scale.0 - 2.0).abs() < 1e-4);
        assert_eq!(figure.alpha, 255);
        assert!(slot(&mut st, B).wipe.is_none() && slot(&mut st, B).shown);
        assert!(figure.turn > 5.0 && figure.turn < 25.0, "{}", figure.turn);
        assert_eq!(figure.turn_at, SWAY_AT);
        // The turns go to and fro for ever.
        let mut turns = Vec::new();
        for _ in 0..200 {
            play(&mut st, 1);
            turns.push(slot(&mut st, A).turn);
        }
        assert!(turns.iter().any(|&t| t > 25.0) && turns.iter().any(|&t| t < -25.0));
        // Sub 13 is the end of it at once.
        let mut st = Stage::default();
        assert!(animate(&mut st, 13, 1.0, None));
        let (a, lines) = (slot(&mut st, A), slot(&mut st, B));
        assert_eq!((a.scale, a.alpha, a.shown), ((2.0, 2.0), 255, true));
        assert!(lines.shown && lines.wipe.is_none());
        play(&mut st, 6);
        assert!(slot(&mut st, A).turn > 5.0);
    }

    #[test]
    fn the_second_sub_works_on_the_first_layer_and_the_seventh_takes_a_picture() {
        let mut st = Stage::default();
        animate(&mut st, 0, 1.0, None);
        animate(&mut st, 9, 1.0, None);
        assert!(!slot(&mut st, B).shown);
        assert!(animate(&mut st, 2, 1.0, None));
        assert_eq!(slot(&mut st, A).look, Look::picture(FIGURE_B));
        assert_eq!(slot(&mut st, A).alpha, 0);
        play(&mut st, 8 + 1);
        let a = slot(&mut st, A);
        assert_eq!((a.alpha, a.scale), (255, (1.0, 1.0)));
        assert!((0.0..=1.0).contains(&a.y), "{}", a.y);
        assert!(!slot(&mut st, B).shown);
        // Then it bobs 20 pixels either side of the top left.
        let mut ys = Vec::new();
        for _ in 0..300 {
            play(&mut st, 1);
            ys.push(slot(&mut st, A).y as i32);
        }
        assert!(ys.iter().all(|y| (-20..=20).contains(y)));
        assert!(ys.iter().any(|&y| y >= 19) && ys.iter().any(|&y| y <= -19));
        // Sub 7 takes the second figure into A and leaves B alone.
        let mut st = Stage::default();
        assert!(animate(&mut st, 7, 1.0, None));
        let (a, b) = (slot(&mut st, A), slot(&mut st, B));
        assert_eq!(a.look, Look::picture(FIGURE_B));
        assert!(a.shown && !b.shown);
        assert_eq!(b.look, Look::picture(FIGURE_B));
    }

    #[test]
    fn the_spin_turns_the_big_picture_over_a_figure_that_crossfades_in() {
        let mut st = Stage::default();
        assert!(animate(&mut st, 8, 1.0, None));
        assert_eq!(st.blocking_ms(), Some(0));
        play(&mut st, 2);
        assert!(matches!(slot(&mut st, A).look, Look::Mix { .. }));
        play(&mut st, 40);
        let b = slot(&mut st, B);
        assert_eq!(b.scale, (2.5, 2.5));
        assert_eq!((b.x, b.y), (-40.0, 140.0));
        assert!(b.turn > 0.0 && b.shown);
        let a = slot(&mut st, A);
        assert_eq!(
            (a.look, a.alpha, a.shown),
            (Look::picture(FIGURE_C), 255, true)
        );
        assert!(!st.slots.contains_key(&(ANIMATOR, 2)));
        // Sub 9 stops it and shows only the figure.
        assert!(animate(&mut st, 9, 1.0, None));
        let turn = slot(&mut st, B).turn;
        play(&mut st, 30);
        assert_eq!(slot(&mut st, B).turn, turn);
        assert!(slot(&mut st, A).shown && !slot(&mut st, B).shown);
        // Sub 19 puts the third figure on A.
        assert!(animate(&mut st, 19, 1.0, None));
        assert_eq!(slot(&mut st, A).look, Look::picture(FIGURE_C));
    }

    #[test]
    fn the_beam_waits_once_then_scrolls_and_sub_30_does_not_wait() {
        let mut st = Stage::default();
        animate(&mut st, 7, 1.0, None);
        animate(&mut st, 9, 1.0, None);
        assert!(animate(&mut st, 20, 1.0, None));
        assert!(!slot(&mut st, A).shown);
        let wait = st.blocking_ms().unwrap() / TICK_MS;
        assert!((128..=130).contains(&wait), "{wait}");
        st.settle();
        assert!(slot(&mut st, A).shown);
        assert_eq!(slot(&mut st, A).look, Look::picture(BEAM_FIGURE));
        play(&mut st, 10);
        let rows = |st: &mut Stage| match slot(st, B).look {
            Look::Roll { rows, .. } => rows,
            _ => -1,
        };
        let r = rows(&mut st);
        play(&mut st, 20);
        assert_eq!(rows(&mut st), r + 20);
        let mut st = Stage::default();
        animate(&mut st, 7, 1.0, None);
        animate(&mut st, 9, 1.0, None);
        assert!(animate(&mut st, 30, 1.0, None));
        assert_eq!(st.blocking_ms(), Some(0));
        assert!(slot(&mut st, A).shown && slot(&mut st, B).shown);
    }

    #[test]
    fn a_marker_takes_no_time() {
        use crate::games::apeiria::anim::{Key, Look, Sprite, Step};
        let mut st = Stage::default();
        st.play(vec![
            Step::Add(Sprite::new(1, 0, Look::Nothing, 0)),
            Step::Keys(
                1,
                vec![
                    Key::new(2).show(true).moving((0, 0), (0, 10)),
                    Key::marker(),
                    Key::marker(),
                    Key::new(2).moving((0, 10), (0, 20)),
                ],
            ),
            Step::Start(2, vec![1]),
            Step::Wait(2),
        ]);
        // Two frames and two frames; the markers between them cost nothing.
        assert_eq!(st.blocking_ms(), Some(4 * TICK_MS));
    }

    #[test]
    fn a_sub_that_follows_a_motion_first_runs_it_to_its_marker() {
        let mut st = Stage::default();
        animate(&mut st, 7, 1.0, None);
        play(&mut st, 10);
        assert!(animate(&mut st, 2, 1.0, None));
        // The bob had 22 frames of its move down and 32 back before the
        // marker; the script waits for them, A is at rest, and only then
        // does the new picture come.
        let wait = st.blocking_ms().unwrap() / TICK_MS;
        assert!((53..=57).contains(&wait), "{wait}");
        assert_eq!(slot(&mut st, A).y, 0.0);
        st.settle();
        assert_eq!(slot(&mut st, A).look, Look::picture(FIGURE_B));
    }

    #[test]
    fn the_subs_the_animator_does_not_know_do_nothing() {
        let mut st = Stage::default();
        for sub in [15, 16, 21, 29, 31, 99, 101] {
            assert!(!animate(&mut st, sub, 1.0, None), "{sub}");
        }
        assert!(st.sprites.is_empty());
    }

    fn keys_of(st: &mut Stage) -> Vec<Key> {
        slot(st, A).keys.clone()
    }

    #[test]
    fn sub_10_is_the_bob_alone() {
        let mut st = Stage::default();
        animate(&mut st, 10, 1.0, None);
        let keys = keys_of(&mut st);
        // Six keys of the bob and its jump back to the first key; no
        // 64 frame rise in front of them.
        assert_eq!(keys.len(), 7);
        assert_eq!(keys[0].frames, BOB_FRAMES);
        assert_eq!(keys[6].jump, 0);
        let mut st = Stage::default();
        animate(&mut st, 0, 1.0, None);
        let keys = keys_of(&mut st);
        assert_eq!(keys.len(), 8);
        assert_eq!(keys[0].frames, 64);
        assert_eq!(keys[7].jump, 1);
    }

    #[test]
    fn the_subs_that_add_keys_put_them_after_the_old_ones() {
        let mut st = Stage::default();
        animate(&mut st, 0, 1.0, None);
        let old = keys_of(&mut st);
        play(&mut st, 10);
        for (sub, added) in [(7, 8), (12, 8), (17, 8), (10, 7), (13, 5), (0, 8)] {
            let before = keys_of(&mut st);
            assert!(animate(&mut st, sub, 1.0, None));
            let keys = keys_of(&mut st);
            assert_eq!(keys.len(), before.len() + added, "sub {sub}");
            assert_eq!(keys[..before.len()], before[..], "sub {sub}");
            // The list goes on from its first key.
            assert_eq!(keys[0], old[0]);
        }
    }

    #[test]
    fn appended_jumps_keep_their_numbers_and_land_in_the_old_list() {
        let mut st = Stage::default();
        animate(&mut st, 0, 1.0, None);
        let n = keys_of(&mut st).len();
        animate(&mut st, 7, 1.0, None);
        let keys = keys_of(&mut st);
        // The jump of the bob of sub 7 says 0, not the place its list
        // starts at in the whole list.
        assert_eq!(keys[n + 7].jump, 0);
        assert!(keys[n + 7].flags & flag::JUMP != 0);
        // The old list's own jump is untouched.
        assert_eq!(keys[n - 1].jump, 1);
    }

    #[test]
    fn a_list_that_was_used_up_is_not_added_to() {
        let mut st = Stage::default();
        animate(&mut st, 8, 1.0, None);
        st.settle();
        play(&mut st, 20);
        assert!(!slot(&mut st, A).keys.is_empty());
        animate(&mut st, 7, 1.0, None);
        assert_eq!(keys_of(&mut st).len(), 8);
    }

    #[test]
    fn the_subs_that_finish_the_motion_still_replace_the_keys() {
        for sub in [1, 2, 3, 8] {
            let mut fresh = Stage::default();
            animate(&mut fresh, sub, 1.0, None);
            let alone = keys_of(&mut fresh).len();
            let mut st = Stage::default();
            animate(&mut st, 0, 1.0, None);
            play(&mut st, 10);
            animate(&mut st, sub, 1.0, None);
            st.settle();
            assert_eq!(keys_of(&mut st).len(), alone, "sub {sub}");
        }
    }
}

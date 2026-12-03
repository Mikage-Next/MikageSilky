//! Event pictures, effect pictures and scene movies of なないろリンカネーション
//! (`Game.22` subs 1 and 2, `Game.23`, `Game.1001` to `1006`).
//!
//! The effects are sprites of the shared effect stage
//! ([`crate::games::apeiria::anim`]): a picture, a keyframe list of fades,
//! scalings and turns, and a timeline that steps it once every frame of
//! 1/60 s. A call that makes the script wait gives the sprite a timeline
//! the script waits for; the others leave their timeline running. The
//! times the scripts give are scaled by the effect speed setting (half at
//! the second step, almost nothing at the third).
//!
//! What is approximate is said at each effect: where the original's
//! numbers are not known, the effect keeps the right pictures on screen
//! and uses plain values.

use silky_format::game::Kind;
use silky_vm::Flow;

use super::video::{
    video, video_with, BRIGHTNESS_AS_OPACITY, GREEN_AS_OPACITY, OPAQUE, RED, WHITE,
};
use crate::games::apeiria::anim::{Key, Look, Sprite, Stage, Step, TICK_MS};
use crate::games::Call;
use crate::host::{frames_ms, Pause, Runtime, Transition};

/// Owners on the stage: the command each effect belongs to.
const KIRARA: u32 = 22;
const EVENT: u32 = 1001;
const MOVIE: u32 = 1002;
const OVERLAY: u32 = 1003;
const PULSE: u32 = 1005;
/// The message window fading away (`MesWnd.2(0)`).
const WINDOW: u32 = 2;
pub(super) const ANIMATOR: u32 = 1006;
/// The ending's message overlay (`Game.50`) and the staff roll (`Game.34`).
pub(super) const ENDING: u32 = 50;
pub(super) const STAFF: u32 = 34;

/// Drawing order: the zoomed copy of the screen, the movie's picture, the
/// effect pictures, the second layer of an animator, and the flash.
const Z_ZOOM: i32 = 0;
const Z_MOVIE: i32 = 4;
pub(super) const Z_EFFECT: i32 = 5;
pub(super) const Z_SECOND: i32 = 6;
pub(super) const Z_THIRD: i32 = 7;
pub(super) const Z_FLASH: i32 = 10;

/// The size of the screen.
const SCREEN_W: u32 = 1280;
const SCREEN_H: u32 = 720;

/// The middle of the screen.
pub(super) const CENTRE: (f32, f32) = (640.0, 360.0);

/// The sparkle picture of `Game.22`.
const KIRARA_PICTURE: &str = "kirara.akb";
/// The size `22.1` gives the sparkle picture, and `22.2` starts from.
const KIRARA_SCALE: f32 = 1.2;
/// The picture the event overlay of `Game.1001` lays over the scene.
const EVENT_PICTURE: &str = "HG091010_h05_eff.akb";
/// The picture of `Game.1005`.
const PULSE_PICTURE: &str = "HG080403_eff.akb";

/// Frames of a time the script gave, at the effect speed (a factor, 1, a
/// half, or 0 for instant): never less than one.
pub fn scaled(frames: i32, factor: f32) -> i32 {
    ((frames as f32 * factor).round() as i32).max(1)
}

/// Frames of a time in an effect that goes on for ever: it keeps its own
/// length when the speed is instant, so that it does not flicker.
pub(super) fn looped(frames: i32, factor: f32) -> i32 {
    if factor > 0.0 {
        scaled(frames, factor)
    } else {
        frames.max(1)
    }
}

/// Collects the steps of an effect.
pub(super) struct Fx<'a> {
    pub(super) st: &'a mut Stage,
    pub(super) owner: u32,
    pub(super) steps: Vec<Step>,
}

impl<'a> Fx<'a> {
    pub(super) fn new(st: &'a mut Stage, owner: u32) -> Self {
        Self {
            st,
            owner,
            steps: Vec::new(),
        }
    }

    /// Puts up a sprite, remembered under `slot`.
    pub(super) fn sprite(&mut self, slot: u32, look: Look, z: i32) -> u32 {
        let id = self.st.id();
        self.steps
            .push(Step::Add(Sprite::new(id, self.owner, look, z)));
        self.st.slots.insert((self.owner, slot), id);
        id
    }

    /// The sprite remembered under `slot`, if it is on the stage.
    pub(super) fn alive(&mut self, slot: u32) -> Option<u32> {
        let id = self.st.slots.get(&(self.owner, slot)).copied()?;
        self.st.sprite(id).map(|s| s.id)
    }

    /// Opacity a sprite has now.
    pub(super) fn alpha(&mut self, id: u32) -> u8 {
        self.st.sprite(id).map_or(255, |s| s.alpha)
    }

    /// Gives sprites keyframes and starts a timeline of them; `block`
    /// makes the script wait for it.
    pub(super) fn play(&mut self, sprites: Vec<(u32, Vec<Key>)>, block: bool) {
        let g = self.st.id();
        let ids: Vec<u32> = sprites.iter().map(|(id, _)| *id).collect();
        for (id, keys) in sprites {
            self.steps.push(Step::Keys(id, keys));
        }
        self.steps.push(Step::Start(g, ids));
        if block {
            self.steps.push(Step::Wait(g));
        }
    }

    /// Registers a step of the effect's own that keyframes can run.
    pub(super) fn user(&mut self, u: crate::games::apeiria::effects::User) -> u32 {
        let id = self.st.id();
        self.st.users.insert(id, u);
        id
    }

    pub(super) fn remove(&mut self, ids: &[u32]) {
        self.steps.push(Step::Remove(ids.to_vec()));
        let owner = self.owner;
        self.st
            .slots
            .retain(|(o, _), id| *o != owner || !ids.contains(id));
    }

    pub(super) fn run(self) {
        let steps = self.steps;
        self.st.play(steps);
    }
}

/// Takes an effect's sprites off the stage.
pub fn clear(st: &mut Stage, owner: u32) {
    st.clear(owner);
    st.slots.retain(|(o, _), _| *o != owner);
}

/// Takes every effect of this game off the stage.
pub fn clear_all(st: &mut Stage) {
    for owner in [
        KIRARA,
        EVENT,
        MOVIE,
        OVERLAY,
        PULSE,
        ANIMATOR,
        ENDING,
        STAFF,
        super::calendar::CALENDAR,
        super::figures::FX,
        WINDOW,
    ] {
        clear(st, owner);
    }
}

/// Frames the message window takes to fade away.
const WINDOW_FRAMES: i32 = 12;

/// `MesWnd.2(0)` over a window that is up: it fades out over 12 frames and
/// is then gone; the script waits. The sprite only carries the opacity; the
/// renderer draws the window with it (see [`window_fading`]).
pub fn window_out(st: &mut Stage, factor: f32) {
    clear(st, WINDOW);
    let mut fx = Fx::new(st, WINDOW);
    let id = fx.sprite(0, Look::Nothing, Z_FLASH);
    if let Some(Step::Add(s)) = fx.steps.last_mut() {
        s.alpha = 255;
        s.shown = true;
    }
    let key = Key::new(scaled(WINDOW_FRAMES, factor))
        .show(true)
        .fade(255, 0);
    fx.play(vec![(id, vec![key])], true);
    fx.remove(&[id]);
    fx.run();
}

/// Opacity (of 255) of the message window while it fades away, `None` when
/// it is not fading.
pub fn window_fading(st: &Stage) -> Option<u8> {
    st.sprites
        .iter()
        .find(|s| s.owner == WINDOW && s.shown)
        .map(|s| s.alpha)
}

/// Whether the sparkle picture of `Game.22` is up (shown from `22.1` until
/// `22.2` has played out): the original's full-screen sprite is then
/// visible.
pub fn kirara_up(st: &mut Stage) -> bool {
    let id = st.slots.get(&(KIRARA, 0)).copied();
    id.is_some_and(|id| st.sprite(id).is_some())
}

/// The full-screen sprite is taken down at once (the CG and scene screens
/// do this when they open).
pub fn kirara_down(st: &mut Stage) {
    clear(st, KIRARA);
}

/// `Game.22.0`: the engine's full-screen sprite (the one `22.1` puts the
/// sparkle picture on) goes through a fade in and a fade out of 16
/// frames, which the script waits for. If the sprite is hidden it is
/// first filled white and goes from clear to opaque in one frame; if it
/// is up (the sparkle picture) that part is left out and the picture
/// fades out, 255 to 0. It is hidden at the end.
pub fn veil_flash(st: &mut Stage, factor: f32) {
    let up = kirara_up(st);
    let mut fx = Fx::new(st, KIRARA);
    let id = match fx.alive(0) {
        Some(id) => id,
        None => {
            let look = Look::Fill {
                color: [255, 255, 255, 255],
                w: SCREEN_W,
                h: SCREEN_H,
            };
            fx.sprite(0, look, Z_FLASH)
        }
    };
    let mut keys = Vec::new();
    if !up {
        keys.push(Key::new(1).show(true).fade(0, 255));
    }
    keys.push(Key::new(scaled(16, factor)).fade(255, 0));
    keys.push(Key::new(1).show(false));
    fx.play(vec![(id, keys)], true);
    fx.remove(&[id]);
    fx.run();
}

/// `Game.22.1`: the sparkle picture (a full-screen picture, opaque all
/// over) is put up at once at 1.2 times its size about the middle, fully
/// opaque: the screen shows it until `22.2` has played out.
pub fn kirara_ready(st: &mut Stage) {
    clear(st, KIRARA);
    let mut fx = Fx::new(st, KIRARA);
    fx.sprite(0, Look::picture(KIRARA_PICTURE), Z_FLASH);
    if let Some(Step::Add(s)) = fx.steps.last_mut() {
        s.alpha = 255;
        s.scale = (KIRARA_SCALE, KIRARA_SCALE);
        s.scale_at = CENTRE;
        s.shown = true;
    }
    fx.run();
}

/// `Game.22.2`: over 16 frames the sparkle picture goes from opaque to
/// clear while it shrinks from 1.2 times to its own size about the
/// middle; then it is gone. The script waits.
pub fn kirara_flash(st: &mut Stage, factor: f32) {
    let mut fx = Fx::new(st, KIRARA);
    let id = match fx.alive(0) {
        Some(id) => id,
        None => fx.sprite(0, Look::picture(KIRARA_PICTURE), Z_FLASH),
    };
    let key = Key::new(scaled(16, factor))
        .show(true)
        .fade(255, 0)
        .scaling((KIRARA_SCALE, KIRARA_SCALE), (1.0, 1.0), CENTRE);
    fx.play(vec![(id, vec![key])], true);
    fx.remove(&[id]);
    fx.run();
}

/// `Game.1001.0`: a half clear copy of the screen starts at 1.2 times its
/// size about the middle and shrinks to its own size over 16 frames, after
/// a wait of two frames (the script waits); then the copy is gone.
pub fn event_zoom(st: &mut Stage, factor: f32) {
    clear(st, EVENT);
    let mut fx = Fx::new(st, EVENT);
    let zoom = fx.sprite(0, Look::Screen, Z_ZOOM);
    let keys = vec![Key::new(scaled(16, factor))
        .wait(scaled(2, factor))
        .show(true)
        .fade(128, 128)
        .scaling((1.2, 1.2), (1.0, 1.0), CENTRE)];
    fx.play(vec![(zoom, keys)], true);
    fx.remove(&[zoom]);
    fx.run();
}

/// `Game.1001.1`: the effect picture fades in over 24 frames and stays
/// (the script does not wait). With the movie `movie` playing, its picture
/// comes up as well, its brightness as opacity.
///
/// The original's key list also rolls the picture up a row a frame, but
/// the same roll on the glow does not show in the original's recording, so
/// it is not drawn.
pub fn event_in(st: &mut Stage, movie: Option<&str>, factor: f32) {
    let mut fx = Fx::new(st, EVENT);
    let frames = scaled(24, factor);
    let effect = fx.sprite(1, Look::picture(EVENT_PICTURE), Z_EFFECT);
    let mut keys = vec![(effect, vec![Key::new(frames).show(true).fade(0, 255)])];
    if let Some(name) = movie {
        let second = fx.sprite(2, video(name, GREEN_AS_OPACITY, RED), Z_SECOND);
        keys.push((second, vec![Key::new(frames).show(true).fade(0, 255)]));
    }
    fx.play(keys, false);
    fx.run();
}

/// `Game.1001.2`: over 24 frames the effect fades away (the script waits),
/// and it is gone.
pub fn event_out(st: &mut Stage, factor: f32) {
    let mut fx = Fx::new(st, EVENT);
    let ids: Vec<u32> = [1, 2].iter().filter_map(|&slot| fx.alive(slot)).collect();
    if ids.is_empty() {
        return;
    }
    let frames = scaled(24, factor);
    let fades = ids
        .iter()
        .map(|&id| {
            let from = fx.alpha(id);
            (id, vec![Key::new(frames).show(false).fade(from, 0)])
        })
        .collect();
    fx.play(fades, true);
    fx.remove(&ids);
    fx.run();
}

/// `Game.1002.0` and `1002.3`: the scene movie fades in over `frames`
/// frames and stays (the script waits for the fade). `look` is the movie,
/// or its picture standing in when the movies are off, or nothing.
pub fn movie_begin(st: &mut Stage, look: Look, frames: i32, factor: f32) {
    clear(st, MOVIE);
    let mut fx = Fx::new(st, MOVIE);
    let id = fx.sprite(0, look, Z_MOVIE);
    let key = Key::new(scaled(frames, factor)).show(true).fade(0, 255);
    fx.play(vec![(id, vec![key])], true);
    fx.run();
}

/// `Game.1002.1` and `1002.4`: the movie fades out over `frames` frames
/// and is stopped (the script waits).
pub fn movie_end(st: &mut Stage, frames: i32, factor: f32) {
    fade_away(st, MOVIE, Z_MOVIE, Look::Nothing, frames, factor);
}

/// `Game.1003.0`: the effect picture fades in over `frames` frames (the
/// script waits) and stays. In the original it also keeps itself over the
/// scene's picture with a repeating key, which draws nothing more.
pub fn overlay_begin(st: &mut Stage, name: &str, frames: i32, factor: f32) {
    clear(st, OVERLAY);
    let mut fx = Fx::new(st, OVERLAY);
    let id = fx.sprite(0, Look::picture(name), Z_EFFECT);
    let key = Key::new(scaled(frames, factor)).show(true).fade(0, 255);
    fx.play(vec![(id, vec![key])], true);
    fx.run();
}

/// `Game.1003.1`: the effect picture fades out over `frames` frames (the
/// script waits) and is released.
pub fn overlay_end(st: &mut Stage, frames: i32, factor: f32) {
    fade_away(st, OVERLAY, Z_EFFECT, Look::Nothing, frames, factor);
}

/// Fades the sprite of `owner` from its opacity to nothing, with the
/// script waiting, and takes it off. A missing sprite is made (with
/// `look`) so that the time still passes.
fn fade_away(st: &mut Stage, owner: u32, z: i32, look: Look, frames: i32, factor: f32) {
    let mut fx = Fx::new(st, owner);
    let id = match fx.alive(0) {
        Some(id) => id,
        None => {
            let id = fx.sprite(0, look, z);
            if let Some(Step::Add(s)) = fx.steps.last_mut() {
                s.shown = true;
            }
            id
        }
    };
    let from = fx.alpha(id);
    let key = Key::new(scaled(frames, factor)).show(false).fade(from, 0);
    fx.play(vec![(id, vec![key])], true);
    fx.remove(&[id]);
    fx.run();
}

/// `Game.1005.0`: the effect picture fades in over 64 frames, which the
/// script waits for, and then stays up; it is not a pulse. From the
/// start it scrolls up a row a frame for ever, the rows leaving at the top
/// coming back in at the bottom.
///
/// Not drawn: the new scene picture (layer 6) comes up over the old
/// screen in the same 64 frames; here the picture changes when the script
/// loads it.
pub fn pulse_begin(st: &mut Stage, factor: f32) {
    clear(st, PULSE);
    let mut fx = Fx::new(st, PULSE);
    let roll = Look::Roll {
        source: Box::new(Look::picture(PULSE_PICTURE)),
        rows: 0,
    };
    let id = fx.sprite(0, roll, Z_EFFECT);
    let driver = fx.sprite(1, Look::Nothing, Z_EFFECT);
    let u = fx.user(crate::games::apeiria::effects::User::Roll {
        owner: PULSE,
        sprite: driver,
        target: id,
    });
    // The scroll runs on a timeline of its own, from the start.
    fx.play(
        vec![(driver, vec![Key::new(1 << 20).show(true).user(u)])],
        false,
    );
    fx.play(
        vec![(
            id,
            vec![Key::new(scaled(64, factor)).show(true).fade(0, 255)],
        )],
        true,
    );
    fx.run();
}

/// `Game.1005.1`: the scroll stops where it is and the effect picture
/// fades out over 96 frames, which the script waits for, and is taken
/// away. (The new scene picture comes up over 80 of them; not drawn.)
pub fn pulse_end(st: &mut Stage, factor: f32) {
    let mut fx = Fx::new(st, PULSE);
    if let Some(driver) = fx.alive(1) {
        fx.remove(&[driver]);
    }
    fx.run();
    fade_away(
        st,
        PULSE,
        Z_EFFECT,
        Look::picture(PULSE_PICTURE),
        96,
        factor,
    );
}

impl Runtime {
    /// Carries out the effect commands; `None` for the calls that are not
    /// read far enough to be carried out (they are reported). With the
    /// scenes skipped in the configuration they do nothing.
    pub(crate) fn nanairo_effects(&mut self, c: &Call) -> Option<silky_vm::Result<Flow>> {
        // The clean up calls the library makes before a scene take the
        // effects away.
        let owner = match (c.command, c.sub) {
            (1001, 3) => Some(EVENT),
            (1002, 2) => Some(MOVIE),
            (1003, 2) => Some(OVERLAY),
            (1005, 2) => Some(PULSE),
            (1006, 100) => Some(ANIMATOR),
            _ => None,
        };
        if let Some(owner) = owner {
            clear(&mut self.scene.effects, owner);
            return self.done();
        }
        if c.command == 1006 {
            return self.nanairo_animator(c);
        }
        let known = matches!(
            (c.command, c.sub),
            (22, 0..=2)
                | (23, 0)
                | (1001, 0 | 1 | 2)
                | (1002, 0 | 1 | 3 | 4)
                | (1003, 0 | 1)
                | (1005, 0 | 1)
        );
        if !known {
            return None;
        }
        if self.scene_skip() {
            return self.done();
        }
        let f = self.system.settings.effect_scale();
        let st = &mut self.scene.effects;
        match (c.command, c.sub) {
            (22, 0) => veil_flash(st, f),
            (22, 1) => kirara_ready(st),
            (22, _) => kirara_flash(st, f),
            (23, _) => return self.nanairo_scroll(c),
            (1001, 0) => event_zoom(st, f),
            (1001, 1) => {
                let name = "HG091010_H05.mov";
                let movie = self.movie_playable(name).then_some(name);
                event_in(&mut self.scene.effects, movie, f);
            }
            (1001, _) => event_out(st, f),
            (1002, sub @ (0 | 3)) => {
                // The movie of `.3` supplies only the opacity of an
                // effect, so no picture stands in for it.
                let name = c.str(0).unwrap_or_default();
                let look = if self.movie_playable(&name) {
                    // A scene movie plays once; one with a script that
                    // goes back to its start plays for ever.
                    let again = self.movie_loops(&name);
                    if sub == 0 {
                        self.movie_sound(&name);
                        video_with(&name, OPAQUE, WHITE, again)
                    } else {
                        video_with(&name, BRIGHTNESS_AS_OPACITY, WHITE, again)
                    }
                } else {
                    let stem = name.rsplit_once('.').map_or(name.as_str(), |n| n.0);
                    let still = format!("{stem}.akb");
                    if sub == 0 && self.assets.exists(Kind::Layer, &still) {
                        Look::picture(&still)
                    } else {
                        Look::Nothing
                    }
                };
                movie_begin(&mut self.scene.effects, look, c.int(1), f);
            }
            (1002, _) => {
                self.movie_sound_stop();
                movie_end(&mut self.scene.effects, c.int(0), f);
            }
            (1003, 0) => overlay_begin(st, &c.str(0)?, c.int(1), f),
            (1003, _) => overlay_end(st, c.int(0), f),
            (1005, 0) => pulse_begin(st, f),
            (1005, 1) => pulse_end(st, f),
            (1005, _) => clear(st, PULSE),
            _ => return None,
        }
        self.nanairo_effect_wait()
    }

    /// `MesWnd.2(0)`: with the message window up it fades away over 12
    /// frames and the script waits; with the scenes skipped, or no window
    /// up, nothing happens. The text is gone at once.
    pub(crate) fn nanairo_window_out(&mut self) -> Option<silky_vm::Result<Flow>> {
        let up = self.scene.text.is_some();
        self.scene.text = None;
        self.scene.speaker = None;
        self.scene.speaker_name = None;
        self.scene.speaker_hero = false;
        if !up || self.scene_skip() {
            return self.done();
        }
        let f = self.system.settings.effect_scale();
        window_out(&mut self.scene.effects, f);
        self.nanairo_effect_wait()
    }

    /// Waits for the timelines the script has to wait for.
    pub(super) fn nanairo_effect_wait(&mut self) -> Option<silky_vm::Result<Flow>> {
        match self.scene.effects.blocking_ms() {
            Some(ms) if ms > 0 => {
                let ms = frames_ms((ms / TICK_MS) as i32);
                self.wait_for(Pause::Transition(Transition {
                    ms,
                    rule: None,
                    spin: None,
                    live: true,
                }))
            }
            _ => self.done(),
        }
    }

    /// `Game.23.0(from, to, _)`: the picture in sprite 2, wider than the
    /// screen, moves sideways one pixel a frame from window position `from`
    /// to `to` (a quarter of the steps at the second effect speed, none at
    /// the third); the script waits.
    ///
    /// The original moves from the first position to the second, a pixel a
    /// step (the larger of the two distances in steps), and puts the window
    /// at the second one at the end. Which of the script's numbers are the
    /// two positions' sideways parts is read from the one call the notes
    /// have (0 and 820 with a 2100 pixel wide picture, so the window moves
    /// right); a call that moves the window up or down is not known.
    fn nanairo_scroll(&mut self, c: &Call) -> Option<silky_vm::Result<Flow>> {
        let layer = super::BACKGROUND_SPRITE;
        let Some(name) = self.scene.layers.get(&layer).cloned() else {
            return self.done();
        };
        let width = self.assets.image(&name).map_or(0, |i| i.width as i32);
        let most = (width - 1280).max(0);
        let (from, to) = (c.int(0).clamp(0, most), c.int(1).clamp(0, most));
        let steps = scroll_steps(from, to, self.system.settings.effect_speed);
        // The window ends at the end; the wait shows it on its way.
        self.scene.layer_view.insert(layer, (to, 0));
        if steps == 0 {
            return self.done();
        }
        let mut pan = crate::games::doukyuusei::pan::Pan {
            layer,
            from: (from, 0),
            to: (to, 0),
            steps,
            delay_ms: frames_ms(1) as i32,
            frame: 0,
        };
        let ms = pan.total_ms();
        pan.progress(0, ms);
        self.scene.pan = Some(pan);
        self.wait_for(Pause::Transition(Transition {
            ms,
            rule: None,
            spin: None,
            live: true,
        }))
    }
}

/// Steps of the scroll: one pixel each, a quarter as many at the second
/// effect speed, none (the picture is just moved) at the third.
fn scroll_steps(from: i32, to: i32, speed: u8) -> i32 {
    let distance = (to - from).abs();
    match speed {
        0 => distance,
        1 => distance / 4,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays the stage `frames` frames.
    fn play(st: &mut Stage, frames: u64) {
        st.advance(frames * TICK_MS);
    }

    #[test]
    fn times_follow_the_effect_speed() {
        assert_eq!(scaled(16, 1.0), 16);
        assert_eq!(scaled(16, 0.5), 8);
        assert_eq!(scaled(16, 0.0), 1);
        assert_eq!(looped(24, 0.0), 24);
        assert_eq!(looped(24, 0.5), 12);
    }

    #[test]
    fn the_message_window_fades_out_over_twelve_frames() {
        let mut st = Stage::default();
        assert_eq!(window_fading(&st), None);
        window_out(&mut st, 1.0);
        // The script waits the 12 frames and a little over.
        let wait = st.blocking_ms().unwrap();
        assert!(wait >= 12 * TICK_MS && wait <= 14 * TICK_MS, "{wait}");
        assert_eq!(window_fading(&st), Some(255));
        play(&mut st, 6);
        let half = window_fading(&st).unwrap();
        assert!((120..=135).contains(&half), "{half}");
        play(&mut st, 20);
        // Gone at the end.
        assert_eq!(window_fading(&st), None);
        assert!(st.sprites.is_empty());
    }

    #[test]
    fn the_message_window_fade_is_one_frame_at_the_third_speed() {
        let mut st = Stage::default();
        window_out(&mut st, 0.0);
        let wait = st.blocking_ms().unwrap();
        assert!(wait <= 3 * TICK_MS, "{wait}");
    }

    #[test]
    fn the_sparkle_flashes_out_while_it_shrinks() {
        let mut st = Stage::default();
        assert!(!kirara_up(&mut st));
        kirara_ready(&mut st);
        assert_eq!(st.sprites.len(), 1);
        assert!(st.sprites[0].shown);
        // Put up opaque at 1.2 times, and that is what the commits see.
        assert_eq!(st.sprites[0].alpha, 255);
        assert!((st.sprites[0].scale.0 - 1.2).abs() < 0.001);
        assert!(kirara_up(&mut st));
        kirara_flash(&mut st, 1.0);
        // The script waits the 16 frames and a little over.
        let wait = st.blocking_ms().unwrap();
        assert!(wait >= 16 * TICK_MS && wait <= 18 * TICK_MS, "{wait}");
        assert_eq!(st.sprites[0].alpha, 255);
        play(&mut st, 8);
        let s = &st.sprites[0];
        assert!((125..=135).contains(&s.alpha), "{}", s.alpha);
        assert!((s.scale.0 - 1.1).abs() < 0.02, "{:?}", s.scale);
        assert_eq!(s.scale_at, CENTRE);
        play(&mut st, 20);
        // Gone at the end: the veil is down again.
        assert!(st.sprites.is_empty());
        assert!(!kirara_up(&mut st));
    }

    #[test]
    fn the_event_copy_shrinks_and_the_effect_fades_in_and_out() {
        let mut st = Stage::default();
        event_zoom(&mut st, 1.0);
        let wait = st.blocking_ms().unwrap();
        assert!(wait >= 16 * TICK_MS && wait <= 20 * TICK_MS, "{wait}");
        // Halfway through the 16 frames the copy is 1.1 times as big and
        // half clear.
        play(&mut st, 2 + 8);
        let zoom = st.sprites.iter().find(|s| s.look == Look::Screen).unwrap();
        assert!((zoom.scale.0 - 1.1).abs() < 0.03, "{:?}", zoom.scale);
        assert_eq!(zoom.alpha, 128);
        st.settle();
        // The copy is gone at the end.
        assert!(st.sprites.is_empty());
        // The effect picture fades in over 24 frames, which nobody waits for.
        event_in(&mut st, None, 1.0);
        assert_eq!(st.blocking_ms(), Some(0));
        play(&mut st, 12);
        assert!((120..=135).contains(&st.sprites[0].alpha));
        play(&mut st, 500);
        assert_eq!(st.sprites.len(), 1);
        assert_eq!(st.sprites[0].alpha, 255);
        // The end takes 24 frames and leaves nothing.
        event_out(&mut st, 1.0);
        let wait = st.blocking_ms().unwrap();
        assert!(wait >= 24 * TICK_MS && wait <= 26 * TICK_MS, "{wait}");
        st.settle();
        assert!(st.sprites.is_empty());
    }

    #[test]
    fn a_movie_without_a_picture_only_takes_time() {
        let mut st = Stage::default();
        movie_begin(&mut st, Look::Nothing, 100, 1.0);
        let wait = st.blocking_ms().unwrap();
        assert!(wait >= 100 * TICK_MS && wait <= 102 * TICK_MS, "{wait}");
        st.settle();
        assert_eq!(st.sprites[0].alpha, 255);
        // Faded out at half the speed: 50 frames.
        movie_end(&mut st, 100, 0.5);
        let wait = st.blocking_ms().unwrap();
        assert!(wait >= 50 * TICK_MS && wait <= 52 * TICK_MS, "{wait}");
        st.settle();
        assert!(st.sprites.is_empty());
        // An end without a start still waits.
        movie_end(&mut st, 16, 1.0);
        assert!(st.blocking_ms().unwrap() >= 16 * TICK_MS);
    }

    #[test]
    fn the_effect_picture_fades_in_and_out() {
        let mut st = Stage::default();
        overlay_begin(&mut st, "HG091013_eff.akb", 80, 1.0);
        assert!(st.blocking_ms().unwrap() >= 80 * TICK_MS);
        play(&mut st, 40);
        assert!((120..=135).contains(&st.sprites[0].alpha));
        st.settle();
        assert_eq!(st.sprites[0].alpha, 255);
        overlay_end(&mut st, 80, 1.0);
        play(&mut st, 40);
        assert!((120..=135).contains(&st.sprites[0].alpha));
        st.settle();
        assert!(st.sprites.is_empty());
    }

    #[test]
    fn the_effect_picture_comes_up_and_goes_away() {
        let mut st = Stage::default();
        pulse_begin(&mut st, 1.0);
        let wait = st.blocking_ms().unwrap() / TICK_MS;
        assert!((62..=68).contains(&wait), "{wait}");
        play(&mut st, 70);
        assert_eq!(st.blocking_ms(), Some(0));
        play(&mut st, 1000);
        let picture = |st: &Stage| {
            st.sprites
                .iter()
                .find_map(|s| match s.look {
                    Look::Roll { rows, .. } => Some((rows, s.alpha)),
                    _ => None,
                })
                .unwrap()
        };
        // It scrolls a row a frame, for ever.
        let (rows, alpha) = picture(&st);
        assert_eq!(alpha, 255);
        play(&mut st, 10);
        assert_eq!(picture(&st).0, rows + 10);
        pulse_end(&mut st, 1.0);
        let wait = st.blocking_ms().unwrap() / TICK_MS;
        assert!((94..=100).contains(&wait), "{wait}");
        let (stopped, _) = picture(&st);
        play(&mut st, 10);
        assert_eq!(picture(&st).0, stopped);
        st.settle();
        assert!(st.sprites.is_empty());
    }

    #[test]
    fn the_white_flash_comes_up_in_a_frame_and_fades_in_sixteen() {
        let mut st = Stage::default();
        veil_flash(&mut st, 1.0);
        let wait = st.blocking_ms().unwrap() / TICK_MS;
        assert!((17..=19).contains(&wait), "{wait}");
        play(&mut st, 2);
        let alpha = st.sprites[0].alpha;
        assert!(alpha >= 200, "{alpha}");
        play(&mut st, 8);
        let alpha = st.sprites[0].alpha;
        assert!((80..=150).contains(&alpha), "{alpha}");
        st.settle();
        assert!(st.sprites.is_empty());
        // With the sparkle picture up there is no white and no rise.
        kirara_ready(&mut st);
        veil_flash(&mut st, 1.0);
        play(&mut st, 8);
        assert!(matches!(&st.sprites[0].look, Look::Picture { .. }));
        assert!((100..=160).contains(&st.sprites[0].alpha));
        st.settle();
        assert!(!kirara_up(&mut st));
    }

    #[test]
    fn the_scroll_moves_a_pixel_a_frame() {
        assert_eq!(scroll_steps(0, 820, 0), 820);
        assert_eq!(scroll_steps(0, 820, 1), 205);
        assert_eq!(scroll_steps(0, 820, 2), 0);
        assert_eq!(scroll_steps(820, 0, 0), 820);
    }
}

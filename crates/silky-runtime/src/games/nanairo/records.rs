//! What the scripts of なないろリンカネーション remember about the scene in
//! the engine's `Save` class, and what a load puts up again from it.
//!
//! The original's save holds no graphics state. The scripts write small
//! records into the store as the scene is built: a record is a run of the
//! script's `H` variables under a kind and a slot (`Save.4`), a kind is
//! deleted when the scene it belonged to ends (`Save.5`, `Save.6`). On a
//! load the library's start-of-scene routine reads the records back into
//! `H` (`Save.2`) and gives the commands the script itself used, with the
//! values the records hold.
//!
//! The save here is the interpreter's state at a message together with the
//! scene (background, figures, picture layers). What it cannot hold is the
//! running effects, which live on the effect stage: after a load the same
//! records bring them back.

use silky_vm::{Flow, Value, Vm};

use crate::games::Call;
use crate::host::{FollowUp, Pause, Runtime};

/// Kinds of record the routine reads back, as the scripts number them.
pub mod kind {
    /// The screen cover: slot 0 is black, slot 1 white. A load puts the
    /// cover up in that colour at once, and it stays up.
    pub const COVER: i32 = 5;
    /// A picture in the background (`Game.14(10)`).
    pub const BACKGROUND: i32 = 0;
    /// A glow: `H0` the slot, `H1` the kind of glow.
    pub const GLOW: i32 = 16;
    /// The glow of two figures: `H0` and `H1` the slots.
    pub const GLOW_TWO: i32 = 18;
    /// The event animator: `H0` the sub command to run again (the one the
    /// script ran, plus 10; `H1` the picture for 14).
    pub const ANIMATOR: i32 = 15;
    /// The scene movie of `Game.1002`: `H0` the sub command, `H1` the name.
    pub const MOVIE: i32 = 20;
    /// The effect picture of `Game.1003`: `H0` the name.
    pub const OVERLAY: i32 = 19;
    /// The effect picture of `Game.1001`: `H0` the sub command.
    pub const EVENT: i32 = 21;
    /// The picture of `Game.1005`.
    pub const PULSE: i32 = 17;
    /// A moving background: `H0` the movie, `H1` 0, `H2` the picture that
    /// stands in for it.
    pub const BACKGROUND_MOVIE: i32 = 14;
    /// The ambient sound on effect channel 2: `H0` the file name.
    pub const EFFECT_LOOP: i32 = 3;
}

/// The records of the store: a run of values for each kind and slot.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Records {
    #[serde(with = "as_list")]
    runs: std::collections::BTreeMap<(i32, i32), Vec<Value>>,
}

/// The map is written as a list, as a key of two numbers cannot be a key
/// in the save's text form.
mod as_list {
    use super::Value;
    use std::collections::BTreeMap;

    type Runs = BTreeMap<(i32, i32), Vec<Value>>;

    pub fn serialize<S: serde::Serializer>(runs: &Runs, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(runs.iter().map(|(k, v)| (k, v)))
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Runs, D::Error> {
        let list: Vec<((i32, i32), Vec<Value>)> = serde::Deserialize::deserialize(d)?;
        Ok(list.into_iter().collect())
    }
}

/// A key is two 16 bit halves, the kind over the slot.
fn key(kind: i32, slot: i32) -> (i32, i32) {
    (kind & 0xffff, slot & 0xffff)
}

impl Records {
    /// `Save.4`: records `values` under the kind and slot, replacing what
    /// was there.
    pub fn put(&mut self, kind: i32, slot: i32, values: Vec<Value>) {
        self.runs.insert(key(kind, slot), values);
    }

    /// The record of a kind and slot.
    pub fn get(&self, kind: i32, slot: i32) -> Option<&[Value]> {
        self.runs.get(&key(kind, slot)).map(Vec::as_slice)
    }

    /// `Save.5`: deletes one record.
    pub fn delete(&mut self, kind: i32, slot: i32) {
        self.runs.remove(&key(kind, slot));
    }

    /// `Save.6`: deletes the records of a kind, every slot.
    pub fn delete_kind(&mut self, kind: i32) {
        self.runs.retain(|&(k, _), _| k != kind & 0xffff);
    }

    /// Value `i` of a record, if it holds one.
    fn value(&self, kind: i32, slot: i32, i: usize) -> Option<&Value> {
        self.get(kind, slot).and_then(|r| r.get(i))
    }

    fn int(&self, kind: i32, slot: i32, i: usize) -> Option<i32> {
        self.value(kind, slot, i).map(Value::int)
    }

    fn name(&self, kind: i32, slot: i32, i: usize) -> Option<String> {
        self.value(kind, slot, i)
            .and_then(Value::as_str)
            .map(str::to_string)
    }
}

/// What the routine does to bring the running effects back, in its order.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Rebuild {
    /// A `Game` command, with the values the record gave it.
    Game(i32, i32, Vec<Value>),
    /// The moving background `Movie.1` starts.
    BackgroundMovie(String, String),
    /// `Sprite.1(name, 2)`: a picture into the background layer.
    Picture(String),
    /// `Effect.1(2, name)`: the ambient sound starts again from its start.
    Effect(String),
}

fn ints(v: &[i32]) -> Vec<Value> {
    v.iter().map(|&i| Value::Int(i)).collect()
}

/// The commands the library routine gives for the effects the records
/// hold. The effects it takes away first are not listed.
///
/// The commands are the script's own; the glow's second value is 0 where
/// the script gives 1, and it still fades in (a recording of a load
/// shows it), the effect pictures and the movie have no fade time.
pub(super) fn plan(records: &Records, movies_on: bool) -> Vec<Rebuild> {
    use kind::*;
    let mut steps = Vec::new();
    // The glow of a figure (slots 0 to 2), then the glow of two figures.
    // `13.13(kind, fade, release, slot)`.
    for slot in 0..3 {
        if let Some(h0) = records.int(GLOW, slot, 0) {
            let h1 = records.int(GLOW, slot, 1).unwrap_or(0);
            steps.push(Rebuild::Game(13, 13, ints(&[h1, 0, 0, h0])));
        }
    }
    if records.get(GLOW_TWO, 0).is_some() {
        let h0 = records.int(GLOW_TWO, 0, 0).unwrap_or(0);
        let h1 = records.int(GLOW_TWO, 0, 1).unwrap_or(0);
        steps.push(Rebuild::Game(13, 15, ints(&[0, 0, h1, h0])));
    }
    // The event animator runs again at the sub command the record names;
    // 14 takes the picture of the record as the background layer first.
    if let Some(sub) = records.int(ANIMATOR, 0, 0) {
        if sub == 14 {
            if let Some(name) = records.name(ANIMATOR, 0, 1) {
                steps.push(Rebuild::Picture(name));
            }
        }
        steps.push(Rebuild::Game(1006, sub, Vec::new()));
    }
    // `Game.1002(sub, frames, name)`, with no frames.
    if records.get(MOVIE, 0).is_some() {
        let sub = records.int(MOVIE, 0, 0).unwrap_or(0);
        let name = records.name(MOVIE, 0, 1).unwrap_or_default();
        steps.push(Rebuild::Game(
            1002,
            sub,
            vec![Value::Str(name), Value::Int(0)],
        ));
    }
    // `Game.1003.0(name, frames)`, with no frames.
    if let Some(name) = records.name(OVERLAY, 0, 0) {
        steps.push(Rebuild::Game(
            1003,
            0,
            vec![Value::Str(name), Value::Int(0)],
        ));
    }
    // `Game.1001(sub)`.
    if let Some(sub) = records.int(EVENT, 0, 0) {
        steps.push(Rebuild::Game(1001, sub, Vec::new()));
    }
    // `Game.1005.3`: the picture and its endless scroll made again.
    if records.get(PULSE, 0).is_some() {
        steps.push(Rebuild::Game(1005, 3, Vec::new()));
    }
    // A moving background: the movie when the movies are on, else the
    // picture that stands in for it.
    if records.get(BACKGROUND_MOVIE, 0).is_some() {
        let movie = records.name(BACKGROUND_MOVIE, 0, 0).unwrap_or_default();
        let picture = records.name(BACKGROUND_MOVIE, 0, 2).unwrap_or_default();
        if movies_on {
            steps.push(Rebuild::BackgroundMovie(movie, picture));
        } else {
            steps.push(Rebuild::Picture(picture.clone()));
            steps.push(Rebuild::Game(14, 10, vec![Value::Str(picture)]));
            steps.push(Rebuild::Game(14, 6, Vec::new()));
        }
    }
    // The ambient sound of effect channel 2 starts again. (The music comes
    // back with the scene's own list of tracks, from their start, as the
    // routine's call of the music function does.)
    if let Some(name) = records.name(EFFECT_LOOP, 0, 0) {
        steps.push(Rebuild::Effect(name));
    }
    steps
}

/// Frames each cover fade takes on a load with no cover record.
const LOAD_FADE_FRAMES: i32 = 16;

/// How a load covers the screen while it brings the scene back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LoadCover {
    /// The cover record's colour is up at once, and stays up for the script
    /// to take down.
    Kept(u32),
    /// The screen fades to black, the rebuild runs under it and the screen
    /// fades back out to the scene.
    Fade,
    /// No fades (the scene skip setting): the scene shows at once.
    Cut,
}

/// The cover of a load. A cover record (kind 5) is the colour it is put up
/// in; with none the screen fades, unless the scene skip setting is on.
pub(super) fn load_cover(records: &Records, scene_skip: bool) -> LoadCover {
    if records.get(kind::COVER, 0).is_some() {
        LoadCover::Kept(0x00_0000)
    } else if records.get(kind::COVER, 1).is_some() {
        LoadCover::Kept(0xff_ffff)
    } else if scene_skip {
        LoadCover::Cut
    } else {
        LoadCover::Fade
    }
}

/// The steps of a load with no cover record, each after the one before:
/// the fade in, the rebuild under the cover, the fade out, and the message
/// shows again. The scripts do not run in between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LoadStep {
    /// The screen fades to black over [`LOAD_FADE_FRAMES`].
    FadeIn,
    /// The screen is cut to black in one frame (the restart at the end of
    /// a scene skip, in place of [`LoadStep::FadeIn`]).
    Cut,
    /// The rebuild runs under the cover, which is then taken off.
    Rebuild,
    /// The scene fades in from the cover over [`LOAD_FADE_FRAMES`].
    FadeOut,
    /// The message the save was made at is shown.
    Message,
}

impl LoadStep {
    /// The step that follows this one, if any.
    pub(crate) fn next(self) -> Option<LoadStep> {
        match self {
            LoadStep::FadeIn | LoadStep::Cut => Some(LoadStep::Rebuild),
            LoadStep::Rebuild => Some(LoadStep::FadeOut),
            LoadStep::FadeOut => Some(LoadStep::Message),
            LoadStep::Message => None,
        }
    }
}

impl Runtime {
    /// Starts the cover of a load (see [`load_cover`]). A cover record is
    /// put up and the scene rebuilt under it at once. Otherwise the fades
    /// are left to [`Runtime::nanairo_load_step`], which runs before the
    /// message shows; the scene shows at once when the fades are skipped.
    pub(crate) fn nanairo_load(&mut self, vm: &mut Vm) {
        match load_cover(&self.scene.records, self.scene_skip()) {
            LoadCover::Kept(colour) => {
                self.scene.cover = Some(colour);
                self.nanairo_rebuild(vm);
            }
            LoadCover::Cut => self.nanairo_rebuild(vm),
            LoadCover::Fade => self.then = Some(FollowUp::NanairoLoad(LoadStep::FadeIn)),
        }
    }

    /// The game starts again from where the script stands, as the end of
    /// a scene skip does (the program saves there and loads the save at
    /// once): the sounds stop, the music starts again from its beginning
    /// and the scene is put up again from the records under the load's
    /// cover, which is cut to black in one frame; then the message or the
    /// selection shows again, or the script goes on. With the fades the
    /// steps are left as follow-ups ([`Runtime::load_running`]).
    pub(crate) fn nanairo_restart(&mut self, vm: &mut Vm) {
        self.stop_sound();
        for (ch, file) in self.scene.music.clone() {
            let _ = self.play(
                crate::audio::Bus::Music,
                silky_format::game::Kind::Music,
                ch,
                &file,
            );
        }
        self.nanairo_load(vm);
        if matches!(self.then, Some(FollowUp::NanairoLoad(LoadStep::FadeIn))) {
            self.then = Some(FollowUp::NanairoLoad(LoadStep::Cut));
        }
    }

    /// [`Runtime::nanairo_restart`] from a script command: the first step
    /// runs at once.
    pub(crate) fn nanairo_restart_here(&mut self, vm: &mut Vm) -> Flow {
        self.nanairo_restart(vm);
        match self.then.take() {
            Some(FollowUp::NanairoLoad(step)) => self.nanairo_load_step(vm, step),
            other => {
                self.then = other;
                Flow::Continue
            }
        }
    }

    /// One step of a load with no cover record, run as a follow-up. The
    /// step after it is set first; the fades use the screen's own cover
    /// and transition, at the effect speed, as `Screen.0` and `Screen.1` do.
    pub(crate) fn nanairo_load_step(&mut self, vm: &mut Vm, step: LoadStep) -> Flow {
        let flow = match step {
            LoadStep::FadeIn => {
                self.scene.cover = Some(0x00_0000);
                self.transition(LOAD_FADE_FRAMES, None)
            }
            LoadStep::Cut => {
                self.scene.cover = Some(0x00_0000);
                self.transition(1, None)
            }
            LoadStep::Rebuild => {
                self.nanairo_rebuild(vm);
                self.scene.cover = None;
                Flow::Continue
            }
            LoadStep::FadeOut => self.transition(LOAD_FADE_FRAMES, None),
            // A restart at a selection shows the selection again.
            LoadStep::Message if !self.choices.is_empty() => {
                self.pause = Some(Pause::Choice);
                Flow::Yield
            }
            // A load made between two messages (the end of a scene skip
            // at the end of a day) has no message to show: the script
            // goes on.
            LoadStep::Message if self.scene.text.is_none() => Flow::Continue,
            LoadStep::Message => {
                self.pause = Some(Pause::Text {
                    index: self.last_text.unwrap_or(0),
                });
                Flow::Yield
            }
        };
        if let Some(next) = step.next() {
            self.then = Some(FollowUp::NanairoLoad(next));
        }
        flow
    }
}

/// The `H` index `base + i`, if it is one (not below 0).
fn h_index(base: i32, i: i32) -> Option<usize> {
    usize::try_from(base.checked_add(i)?).ok()
}

impl Runtime {
    /// The `Save` class: the records the scripts write and the routine
    /// reads. `args` are the values before the sub command, the last pushed
    /// first.
    /// `None` for what is not a record call.
    ///
    /// - `4(count, kind, slot)` on `H` from a base: records `count`
    ///   values of `H` from the base under the kind and slot.
    /// - `2(base, kind, slot)`: loads the record into `H` from the base
    ///   and returns 1, or returns 0 when there is none.
    /// - `5(kind, slot)` deletes a record, `6(kind)` the records of a kind.
    pub(crate) fn nanairo_save(
        &mut self,
        vm: &mut Vm,
        sub: i32,
        args: &[Value],
    ) -> Option<Option<i32>> {
        let n = |i: usize| args.get(i).map(Value::int).unwrap_or(0);
        match (sub, args.len()) {
            // Pushed as base, count, kind, slot.
            (4, 4) => {
                let (slot, kind, count, base) = (n(0), n(1), n(2), n(3));
                let run = (0..count.max(0))
                    .map(|i| h_index(base, i).map_or_else(Value::default, |at| vm.var_h(at)))
                    .collect();
                self.scene.records.put(kind, slot, run);
                Some(None)
            }
            // Pushed as slot, kind, base.
            (2, 3) => {
                let (slot, kind, base) = (n(0), n(1), n(2));
                let Some(run) = self.scene.records.get(kind, slot) else {
                    return Some(Some(0));
                };
                for (i, v) in run.iter().enumerate() {
                    if let Some(at) = h_index(base, i as i32) {
                        vm.set_h(at, v.clone());
                    }
                }
                Some(Some(1))
            }
            (5, 2) => {
                self.scene.records.delete(n(1), n(0));
                Some(None)
            }
            (6, 1) => {
                self.scene.records.delete_kind(n(0));
                Some(None)
            }
            _ => None,
        }
    }

    /// After a load: the running effects are taken off the stage and the
    /// ones the records name are made again, as the start-of-scene
    /// routine does (see the module notes). The routine's first calls end
    /// the animator, the pulse picture, the scene movie and the glow;
    /// the event and effect pictures and the moving background are only
    /// ever made by it, so they are taken away here too.
    pub(crate) fn nanairo_rebuild(&mut self, vm: &mut Vm) {
        for call in [
            (1006, 100),
            (1005, 2),
            (1002, 2),
            (1001, 3),
            (1003, 2),
            (13, 14),
        ] {
            let c = Call {
                command: call.0,
                sub: call.1,
                args: Vec::new(),
            };
            let _ = self.nanairo_game(vm, &c);
        }
        super::video::background_end(&mut self.scene.effects);
        let steps = plan(&self.scene.records, self.movies_on());
        for step in steps {
            match step {
                Rebuild::Game(command, sub, args) => {
                    let c = Call { command, sub, args };
                    let _ = self.nanairo_game(vm, &c);
                }
                Rebuild::BackgroundMovie(movie, picture) => {
                    if !self.nanairo_background_movie(&movie) {
                        // The picture of the same name stands in for it
                        // when the movie cannot play.
                        let still = format!(
                            "{}.akb",
                            movie.rsplit_once('.').map_or(movie.as_str(), |n| n.0)
                        );
                        if self.assets.exists(silky_format::game::Kind::Layer, &still) {
                            self.scene.background = Some(still);
                        }
                        let _ = picture;
                    }
                }
                Rebuild::Picture(name) => {
                    self.scene.layers.insert(super::BACKGROUND_SPRITE, name);
                }
                Rebuild::Effect(name) => {
                    let _ = self.play(
                        crate::audio::Bus::Effect,
                        silky_format::game::Kind::Effect,
                        2,
                        &name,
                    );
                }
            }
            // Nothing the routine starts holds the script back: what it
            // would wait for has run to its end.
            self.pause = None;
            self.scene.effects.settle();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_never_reaches_below_h_0() {
        assert_eq!(h_index(10, 2), Some(12));
        assert_eq!(h_index(-1, 0), None);
        assert_eq!(h_index(-2, 3), Some(1));
        assert_eq!(h_index(i32::MAX, 1), None);
    }

    fn h(vals: &[Value]) -> Vec<Value> {
        vals.to_vec()
    }

    #[test]
    fn records_are_put_replaced_and_deleted() {
        let mut r = Records::default();
        r.put(16, 0, h(&[Value::Int(0), Value::Int(1)]));
        r.put(16, 0, h(&[Value::Int(0), Value::Int(0)]));
        assert_eq!(r.int(16, 0, 1), Some(0));
        r.put(15, 0, h(&[Value::Int(10)]));
        r.put(15, 1, h(&[Value::Int(11)]));
        r.delete(15, 1);
        assert!(r.get(15, 1).is_none() && r.get(15, 0).is_some());
        r.put(15, 1, h(&[Value::Int(11)]));
        r.delete_kind(15);
        assert!(r.get(15, 0).is_none() && r.get(15, 1).is_none());
        assert!(r.get(16, 0).is_some());
    }

    #[test]
    fn a_key_is_two_halves_of_sixteen_bits() {
        let mut r = Records::default();
        r.put(0x10001, 5, vec![Value::Int(7)]);
        assert_eq!(r.int(1, 5, 0), Some(7));
    }

    #[test]
    fn records_survive_serde() {
        let mut r = Records::default();
        r.put(14, 0, h(&[Value::Str("a.mov".into()), Value::Int(0)]));
        let j = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<Records>(&j).unwrap(), r);
    }

    #[test]
    fn a_glow_comes_back_by_the_same_command_and_fades_in_again() {
        let mut r = Records::default();
        r.put(16, 0, h(&[Value::Int(0), Value::Int(1)]));
        let p = plan(&r, true);
        // The script's own call is (kind, 1, 0, slot).
        assert_eq!(p[0], Rebuild::Game(13, 13, ints(&[1, 0, 0, 0])));
        assert_eq!(p.len(), 1);
    }

    #[test]
    fn the_glow_of_two_figures_names_both_slots() {
        let mut r = Records::default();
        r.put(18, 0, h(&[Value::Int(1), Value::Int(2)]));
        assert_eq!(
            plan(&r, true)[0],
            Rebuild::Game(13, 15, ints(&[0, 0, 2, 1]))
        );
    }

    #[test]
    fn the_animator_comes_back_at_its_stored_sub() {
        let mut r = Records::default();
        r.put(15, 0, h(&[Value::Int(12)]));
        assert_eq!(plan(&r, true), vec![Rebuild::Game(1006, 12, vec![])]);
        // 14 puts its picture into the background layer first.
        r.put(
            15,
            0,
            h(&[Value::Int(14), Value::Str("HG090202_h02.akb".into())]),
        );
        assert_eq!(
            plan(&r, true),
            vec![
                Rebuild::Picture("HG090202_h02.akb".into()),
                Rebuild::Game(1006, 14, vec![])
            ]
        );
    }

    #[test]
    fn pictures_and_movies_come_back_with_no_fade_time() {
        let mut r = Records::default();
        r.put(
            20,
            0,
            h(&[Value::Int(3), Value::Str("HG011701.mov".into())]),
        );
        r.put(19, 0, h(&[Value::Str("HG091013_eff.akb".into())]));
        r.put(21, 0, h(&[Value::Int(1)]));
        r.put(17, 0, h(&[Value::Int(0)]));
        let p = plan(&r, true);
        assert_eq!(
            p,
            vec![
                Rebuild::Game(
                    1002,
                    3,
                    vec![Value::Str("HG011701.mov".into()), Value::Int(0)]
                ),
                Rebuild::Game(
                    1003,
                    0,
                    vec![Value::Str("HG091013_eff.akb".into()), Value::Int(0)]
                ),
                Rebuild::Game(1001, 1, vec![]),
                Rebuild::Game(1005, 3, vec![]),
            ]
        );
    }

    #[test]
    fn a_moving_background_falls_back_to_its_picture_with_movies_off() {
        let mut r = Records::default();
        r.put(
            14,
            0,
            h(&[
                Value::Str("HG040002_h01.mov".into()),
                Value::Int(0),
                Value::Str("HG040002_h01_mv.akb".into()),
            ]),
        );
        assert_eq!(
            plan(&r, true),
            vec![Rebuild::BackgroundMovie(
                "HG040002_h01.mov".into(),
                "HG040002_h01_mv.akb".into()
            )]
        );
        let off = plan(&r, false);
        assert_eq!(off[0], Rebuild::Picture("HG040002_h01_mv.akb".into()));
        assert_eq!(off.len(), 3);
    }

    #[test]
    fn nothing_recorded_brings_nothing_back() {
        assert!(plan(&Records::default(), true).is_empty());
    }

    /// The steps a load takes after its first one, in order.
    fn steps_from(first: LoadStep) -> Vec<LoadStep> {
        let mut out = vec![first];
        while let Some(next) = out.last().copied().and_then(LoadStep::next) {
            out.push(next);
        }
        out
    }

    #[test]
    fn a_load_with_no_cover_record_fades_in_rebuilds_and_fades_out() {
        let r = Records::default();
        assert_eq!(load_cover(&r, false), LoadCover::Fade);
        assert_eq!(
            steps_from(LoadStep::FadeIn),
            vec![
                LoadStep::FadeIn,
                LoadStep::Rebuild,
                LoadStep::FadeOut,
                LoadStep::Message
            ]
        );
        assert_eq!(LOAD_FADE_FRAMES, 16);
    }

    #[test]
    fn with_scene_skip_a_load_with_no_cover_record_shows_at_once() {
        assert_eq!(load_cover(&Records::default(), true), LoadCover::Cut);
    }

    #[test]
    fn a_black_cover_record_is_up_at_once_and_stays() {
        let mut r = Records::default();
        r.put(kind::COVER, 0, Vec::new());
        assert_eq!(load_cover(&r, false), LoadCover::Kept(0x00_0000));
        assert_eq!(load_cover(&r, true), LoadCover::Kept(0x00_0000));
    }

    #[test]
    fn a_white_cover_record_is_up_at_once_and_stays() {
        let mut r = Records::default();
        r.put(kind::COVER, 1, Vec::new());
        assert_eq!(load_cover(&r, false), LoadCover::Kept(0xff_ffff));
        assert_eq!(load_cover(&r, true), LoadCover::Kept(0xff_ffff));
    }

    /// A session of the game at its first message, or `None` without the
    /// game folder (`SILKY_NANAIRO`).
    fn session_at_a_message() -> Option<crate::session::Session> {
        let folder = std::env::var("SILKY_NANAIRO").ok()?;
        let game = silky_format::game::Game::open(&folder).unwrap();
        let config = crate::host::Config {
            language: crate::assets::Language::Japanese,
            ..Default::default()
        };
        let mut s = crate::session::Session::new(game, config, None, "start.mes").unwrap();
        for _ in 0..10_000 {
            match s.state {
                crate::session::State::Title => {
                    let new_game = crate::ui::title::NEW_GAME;
                    s.press(crate::ui::Button::Title(new_game)).unwrap()
                }
                crate::session::State::Text if !s.log.is_empty() => break,
                crate::session::State::Text => s.proceed().unwrap(),
                _ => {}
            }
            s.tick(100).unwrap();
        }
        assert!(!s.log.is_empty());
        Some(s)
    }

    /// A load with no cover record, through a session of the game: the
    /// screen fades to black over 16 frames, the rebuild runs under the
    /// cover, the scene fades back in over 16 frames, and the message shows.
    #[test]
    fn a_load_fades_out_and_back_in_through_a_session() {
        let Some(mut s) = session_at_a_message() else {
            return;
        };
        assert_eq!(load_cover(&s.rt.scene.records, false), LoadCover::Fade);
        let state = s.rt.save_state(&s.vm);
        s.restore(state).unwrap();
        assert_eq!(s.state, crate::session::State::Busy);
        assert_eq!(s.rt.scene.cover, Some(0x00_0000));
        let mut ms = 0;
        while s.state == crate::session::State::Busy && ms < 5_000 {
            s.tick(10).unwrap();
            ms += 10;
        }
        assert_eq!(s.state, crate::session::State::Text);
        assert!(s.rt.scene.cover.is_none());
        assert!(!s.rt.load_running() && !s.log.is_empty());
        let scale = s.rt.system.settings.effect_scale();
        let two_fades = 2.0 * crate::host::frames_ms(LOAD_FADE_FRAMES) as f32 * scale;
        assert!(
            (ms as f32 - two_fades).abs() <= 40.0,
            "{ms} ms for two fades of {two_fades} ms"
        );
    }

    /// A cover record, black or white: the cover is up when the load
    /// returns, at once and with no fade, and stays up while time passes.
    #[test]
    fn a_cover_record_stays_up_through_a_session_load() {
        let Some(mut s) = session_at_a_message() else {
            return;
        };
        for (slot, colour) in [(0, 0x00_0000), (1, 0xff_ffff)] {
            s.rt.scene.records.put(kind::COVER, slot, Vec::new());
            let state = s.rt.save_state(&s.vm);
            s.restore(state).unwrap();
            assert_eq!(s.state, crate::session::State::Text);
            assert_eq!(s.rt.scene.cover, Some(colour));
            s.tick(1_000).unwrap();
            assert_eq!(s.rt.scene.cover, Some(colour));
            s.rt.scene.records.delete(kind::COVER, slot);
        }
    }

    #[test]
    fn a_deleted_cover_record_no_longer_covers_a_load() {
        let mut r = Records::default();
        r.put(kind::COVER, 1, Vec::new());
        r.delete(kind::COVER, 1);
        assert_eq!(load_cover(&r, false), LoadCover::Fade);
    }
}

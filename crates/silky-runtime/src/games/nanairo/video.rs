//! Movies of なないろリンカネーション laid over the picture: scene movies,
//! effect movies and the moving background.
//!
//! The scripts name a descriptor (`HG070502.mov`) in the movie archive; it
//! holds the name of the stream (`HG070502.vsd`), an MPEG-1 picture of
//! 1280 by 720 pixels with MP2 sound. A movie plays on the stage as a
//! sprite whose picture follows the stage's clock. A layer movie that plays
//! for ever is timed by its own sound instead, as the original's movies are
//! (the picture shown is the one for the sound's position), and its sound
//! starts again with its picture at each loop.

use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

use crate::assets::Assets;
use crate::audio::{Bus, Mixer, Pcm};
use crate::games::apeiria::anim::{Look, Sprite, Stage, Step};
use crate::host::Runtime;
use silky_format::game::Kind;

use super::effects::{clear, Fx, STAFF_SCREEN, Z_OLD};

/// Owner on the stage of the moving background of `Movie.1`.
pub(super) const BACKGROUND: u32 = 2301;
/// Drawing order of the moving background: under the standing figures.
const Z_BACKGROUND: i32 = -1;

/// How a movie's picture reaches the screen.
pub(super) const OPAQUE: u8 = 0;
pub(super) const GREEN_AS_OPACITY: u8 = 1;
pub(super) const BRIGHTNESS_AS_OPACITY: u8 = 2;
/// The plain colours of the movies that give only the opacity.
pub(super) const WHITE: [u8; 3] = [255; 3];
pub(super) const RED: [u8; 3] = [255, 0, 0];

/// The name of the stream a descriptor points to: after a 4 byte
/// version, a zero padded name. Without a descriptor (a stream named
/// directly) the script's name with the extension of a stream.
fn stream_name(descriptor: &[u8], script_name: &str) -> String {
    let named = descriptor
        .get(4..)
        .and_then(|rest| rest.split(|&b| b == 0).next())
        .filter(|n| n.len() > 4 && n.is_ascii())
        .and_then(|n| String::from_utf8(n.to_vec()).ok());
    named.unwrap_or_else(|| {
        let stem = script_name
            .rsplit_once('.')
            .map_or(script_name, |(stem, _)| stem);
        format!("{stem}.vsd")
    })
}

/// Entries of a descriptor's script: a table of ten offsets follows the
/// stream's name (at 0x20c a count of ten, from 0x212 the offsets), each
/// entry 0x114 bytes starting with its type.
const SCRIPT_TABLE: usize = 0x212;
const SCRIPT_ENTRY: usize = 0x114;
/// The entry type that sends the movie back to its start.
const REPEAT: i32 = 4;

/// Whether the movie plays over and over: only when its descriptor's
/// script has an entry that goes back to the start. A scene movie has an
/// empty script and plays once.
pub(super) fn loops(descriptor: &[u8]) -> bool {
    let word = |at: usize| {
        descriptor
            .get(at..at + 4)
            .map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let (Some(first), Some(end)) = (word(SCRIPT_TABLE), word(SCRIPT_TABLE + 4)) else {
        return false;
    };
    let (first, end) = (first.max(0) as usize, end.max(0) as usize);
    (first..end.min(descriptor.len()))
        .step_by(SCRIPT_ENTRY)
        .any(|at| word(at) == Some(REPEAT))
}

/// The MPEG stream of the movie a script names.
pub fn stream(assets: &Assets, script_name: &str) -> Option<Vec<u8>> {
    let descriptor = assets.read(Kind::Movie, script_name).unwrap_or_default();
    let file = assets
        .read(Kind::Movie, &stream_name(&descriptor, script_name))
        .ok()?;
    crate::movie::mpeg_stream(&file).ok()
}

/// Whether a sprite is the moving background (drawn under the figures).
pub fn is_background(s: &Sprite) -> bool {
    s.owner == BACKGROUND
}

/// Puts the moving background up: the movie plays over the whole screen
/// at once, until the background changes: for ever, or once and then its last
/// picture stays.
pub fn background_begin(st: &mut Stage, name: &str, looped: bool) {
    clear(st, BACKGROUND);
    let mut fx = Fx::new(st, BACKGROUND);
    let id = fx.sprite(0, video_with(name, OPAQUE, WHITE, looped), Z_BACKGROUND);
    if let Some(Step::Add(s)) = fx.steps.last_mut() {
        s.shown = true;
    }
    fx.run();
    st.until_background.push(id);
}

/// Whether a moving background is up.
pub fn background_up(st: &Stage) -> bool {
    st.sprites.iter().any(is_background)
}

/// `Movie.2`: the moving background is closed and the stage's picture
/// shows again.
pub fn background_end(st: &mut Stage) {
    clear(st, BACKGROUND);
}

/// Name the last picture of a full-screen movie is kept under among the
/// pictures (it is not a file of the archives).
pub(crate) const LAST_FRAME: &str = "movie_last_frame.akb";

/// A full-screen movie (`Movie.3`) is over: the screen keeps its last
/// picture, at once and with no fade, under the figures, until something
/// is copied onto the screen (as what the staff roll leaves there; the
/// picture is kept as [`LAST_FRAME`]). The script decides how long: the
/// extras screen waits for a click after the ending movies.
pub fn leave_screen(st: &mut Stage) {
    clear(st, STAFF_SCREEN);
    let mut fx = Fx::new(st, STAFF_SCREEN);
    fx.sprite(0, Look::picture(LAST_FRAME), Z_OLD);
    if let Some(Step::Add(s)) = fx.steps.last_mut() {
        s.shown = true;
    }
    fx.run();
}

/// A looping movie sprite's look.
pub(super) fn video(name: &str, mode: u8, colour: [u8; 3]) -> Look {
    video_with(name, mode, colour, true)
}

/// A movie sprite's look, looping or playing once.
pub(super) fn video_with(name: &str, mode: u8, colour: [u8; 3], looped: bool) -> Look {
    Look::Video {
        name: name.to_string(),
        mode,
        colour,
        looped,
    }
}

/// Channel (of the second effect class) of the first layer movie's sound;
/// each movie sprite has the channel of its number.
const LAYER_CHANNEL: i32 = 1000;

/// Where the sound of a layer movie stands.
enum Sound {
    /// Being decoded in the background.
    Decoding(Receiver<Option<Arc<Pcm>>>),
    /// Decoded; it plays from the start again whenever it ends.
    Ready(Arc<Pcm>),
    /// The clip has no sound to time it by: the stage's clock is used.
    Silent,
}

struct Clip {
    name: String,
    sound: Sound,
}

/// The sound that gives the time of each layer movie on the stage.
#[derive(Default)]
pub(crate) struct LayerAudio {
    clips: BTreeMap<u32, Clip>,
}

impl LayerAudio {
    /// Sets the clock of every looping movie sprite of the stage to the
    /// position of its sound (in ms), starting the sound with the movie and
    /// again each time it ends, which is when the picture starts again too
    /// (its clock goes back to 0). While the sound is still being decoded
    /// the movie holds at its first picture; a movie without sound keeps no
    /// clock and follows the stage's. `decode` gives what decodes the sound
    /// of a named movie.
    pub(crate) fn follow(
        &mut self,
        mixer: &Mixer,
        st: &mut Stage,
        mut decode: impl FnMut(&str) -> Box<dyn FnOnce() -> Option<Arc<Pcm>> + Send>,
    ) {
        if !mixer.enabled() {
            return;
        }
        let wanted: Vec<(u32, String)> = st
            .sprites
            .iter()
            .filter_map(|s| match &s.look {
                Look::Video {
                    name, looped: true, ..
                } => Some((s.id, name.clone())),
                _ => None,
            })
            .collect();
        let gone: Vec<u32> = self
            .clips
            .iter()
            .filter(|(id, c)| !wanted.iter().any(|(w, n)| w == *id && *n == c.name))
            .map(|(id, _)| *id)
            .collect();
        for id in gone {
            self.clips.remove(&id);
            mixer.stop(Bus::HEffect, sound_channel(id));
            st.movie_clock.remove(&id);
        }
        for (id, name) in wanted {
            let clip = self.clips.entry(id).or_insert_with(|| {
                let job = decode(&name);
                let (tx, rx) = channel();
                std::thread::spawn(move || {
                    let _ = tx.send(job());
                });
                st.movie_clock.insert(id, 0.0);
                Clip {
                    name,
                    sound: Sound::Decoding(rx),
                }
            });
            let ch = sound_channel(id);
            if let Sound::Decoding(rx) = &clip.sound {
                match rx.try_recv() {
                    Ok(Some(pcm)) if !pcm.frames.is_empty() => {
                        mixer.play(Bus::HEffect, ch, pcm.clone(), false);
                        clip.sound = Sound::Ready(pcm);
                        st.movie_clock.insert(id, 0.0);
                    }
                    Err(TryRecvError::Empty) => {}
                    _ => clip.sound = Sound::Silent,
                }
            }
            match &clip.sound {
                Sound::Ready(pcm) => match mixer.position(Bus::HEffect, ch) {
                    Some((pos, _)) => {
                        st.movie_clock.insert(id, pos * 1000.0);
                    }
                    None => {
                        mixer.play(Bus::HEffect, ch, pcm.clone(), false);
                        st.movie_clock.insert(id, 0.0);
                    }
                },
                Sound::Silent => {
                    st.movie_clock.remove(&id);
                }
                Sound::Decoding(_) => {}
            }
        }
    }
}

fn sound_channel(id: u32) -> i32 {
    LAYER_CHANNEL + id as i32
}

impl Runtime {
    /// Times the layer movies by their sound (see [`LayerAudio`]).
    pub(crate) fn nanairo_movie_clocks(&mut self) {
        use silky_format::game::Title;
        // The films of 景の海のアペイリア have no sound.
        if !matches!(self.assets.game().title, Title::Nanairo | Title::Fuyukuru) {
            return;
        }
        let assets = &self.assets;
        let mixer = &self.config.audio;
        self.layer_audio
            .follow(mixer, &mut self.scene.effects, |name| {
                let stream = stream(assets, name).map(Arc::new);
                Box::new(move || {
                    let pcm = crate::movie::decode_audio(stream?).ok()?;
                    Some(Arc::new(pcm))
                })
            });
    }

    /// Whether the configuration has the movies on (`/Config/Movie/Play`,
    /// on unless a script or the settings turned it off).
    pub(crate) fn movies_on(&self) -> bool {
        self.xml.get("/Config/Movie/Play").copied().unwrap_or(1) != 0
    }

    /// Whether the movie a script names plays over and over (see [`loops`]).
    pub(crate) fn movie_loops(&self, name: &str) -> bool {
        loops(&self.assets.read(Kind::Movie, name).unwrap_or_default())
    }

    /// Whether the movie a script names can be played.
    pub(crate) fn movie_playable(&self, name: &str) -> bool {
        self.movies_on() && stream(&self.assets, name).is_some()
    }

    /// The moving background of `Movie.1`; false when the movie is not
    /// played (movies off or not in the archive) and the picture stands.
    pub(crate) fn nanairo_background_movie(&mut self, name: &str) -> bool {
        if !self.movie_playable(name) {
            return false;
        }
        // The movie takes the place of the picture the scene had put up,
        // as the still of the script's other branch does.
        self.scene.layers.remove(&super::stage::OVERLAY_SPRITE);
        background_begin(&mut self.scene.effects, name, true);
        true
    }

    /// The same for `Movie.0` and `Movie.1` of 景の海のアペイリア, whose
    /// descriptors say which movies play over and over.
    pub(crate) fn apeiria_background_movie(&mut self, name: &str) -> bool {
        if !self.movie_playable(name) {
            return false;
        }
        let looped = self.movie_loops(name);
        background_begin(&mut self.scene.effects, name, looped);
        true
    }

    /// The stream of the movie a script names.
    pub(crate) fn movie_stream_name(&self, name: &str) -> String {
        let descriptor = self.assets.read(Kind::Movie, name).unwrap_or_default();
        stream_name(&descriptor, name)
    }

    /// Starts the sound of a scene movie.
    pub(crate) fn movie_sound(&mut self, name: &str) {
        if let Some(stream) = stream(&self.assets, name) {
            self.start_movie_sound(Arc::new(stream));
        }
    }

    /// Stops the sound of a scene movie.
    pub(crate) fn movie_sound_stop(&mut self) {
        self.audio
            .stop(crate::audio::Bus::Music, crate::host::MOVIE_AUDIO);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_descriptor_names_its_stream() {
        let mut d = vec![2, 0, 0, 0];
        d.extend_from_slice(b"HG030603.vsd");
        d.resize(64, 0);
        assert_eq!(stream_name(&d, "HG030603.mov"), "HG030603.vsd");
    }

    #[test]
    fn without_a_descriptor_the_stream_has_the_scripts_name() {
        assert_eq!(stream_name(&[], "BG020002.mov"), "BG020002.vsd");
        assert_eq!(stream_name(&[2, 0, 0, 0, 0, 0], "A.mov"), "A.vsd");
    }

    /// A descriptor with a script of three entries (play, back to the
    /// start, end), as the layer movies have, or with none.
    #[test]
    fn only_a_script_with_a_repeat_loops() {
        let mut d = vec![0u8; 570];
        d[0x20c] = 10;
        d[0x212..0x216].copy_from_slice(&570i32.to_le_bytes());
        d[0x216..0x21a].copy_from_slice(&(570 + 3 * 0x114i32).to_le_bytes());
        assert!(!loops(&d));
        for kind in [0, 4, 3] {
            let mut e = vec![0u8; 0x114];
            e[..4].copy_from_slice(&(kind as i32).to_le_bytes());
            d.extend(e);
        }
        assert!(loops(&d));
        d[570 + 0x114] = 3;
        assert!(!loops(&d));
        assert!(!loops(&[]));
    }

    #[test]
    fn the_background_movie_goes_with_the_background() {
        let mut st = Stage::default();
        background_begin(&mut st, "BG020002.mov", true);
        let s = st.sprites.iter().find(|s| is_background(s)).unwrap();
        assert!(s.shown);
        assert!(matches!(&s.look, Look::Video { looped: true, .. }));
        st.background_changed();
        assert!(!st.sprites.iter().any(is_background));
    }

    #[test]
    fn a_full_screen_movie_leaves_its_last_picture_until_the_screen_is_copied_over() {
        let mut st = Stage::default();
        leave_screen(&mut st);
        let held = |st: &Stage| {
            st.sprites
                .iter()
                .filter(|s| {
                    s.shown
                        && s.alpha == 255
                        && super::super::figures::is_under(s)
                        && matches!(&s.look, Look::Picture { name, .. } if name == LAST_FRAME)
                })
                .count()
        };
        // Up at once, with no fade, under the figures.
        assert_eq!(held(&st), 1);
        st.settle();
        assert_eq!(held(&st), 1);
        // The script's clearing of its effects keeps it; a second movie
        // puts its own in its place.
        super::super::effects::clear_effects(&mut st);
        leave_screen(&mut st);
        assert_eq!(st.sprites.len(), 1);
        // A copy onto the screen takes it away, as does the title.
        super::super::effects::screen_copied(&mut st);
        assert!(st.sprites.is_empty());
        leave_screen(&mut st);
        super::super::effects::clear_all(&mut st);
        assert!(st.sprites.is_empty());
    }

    /// A movie that has run out still holds its last picture, which is
    /// what the screen keeps.
    #[test]
    fn a_movie_that_ran_out_holds_its_last_picture() {
        let mut m = clip();
        let first = m.rgba.clone();
        m.seek_forward(1.0e9);
        assert!(m.ended);
        assert_eq!(m.rgba.len(), first.len());
        assert!(m.rgba.chunks_exact(4).all(|p| p[3] == 255));
        assert!(m.rgba.chunks_exact(4).any(|p| p[1] > 128));
    }

    fn clip() -> crate::movie::Movie {
        let bytes = include_bytes!("../../../testdata/green32.mpg").to_vec();
        crate::movie::Movie::open(Arc::new(bytes)).unwrap()
    }

    #[test]
    fn modes_turn_a_picture_into_opacity() {
        use crate::games::apeiria::effects::video_picture;
        let m = clip();
        let opaque = video_picture(&m, OPAQUE, WHITE);
        assert_eq!(opaque.rgba[3], 255);
        let green = video_picture(&m, GREEN_AS_OPACITY, RED);
        assert_eq!(green.rgba[..3], [255, 0, 0]);
        assert_eq!(green.rgba[3], m.rgba[1]);
        let luma = video_picture(&m, BRIGHTNESS_AS_OPACITY, WHITE);
        assert_eq!(luma.rgba[..3], [0xff, 0xc8, 0xb0]);
        assert!(luma.rgba[3] > 0 && luma.rgba[3] < 255);
    }

    #[test]
    fn a_movie_on_the_stage_keeps_the_screen_changing() {
        let mut st = Stage::default();
        assert!(!st.advance(16));
        background_begin(&mut st, "BG020002.mov", true);
        assert!(st.advance(16));
        assert_eq!(st.video_ms, 16);
        st.clear(BACKGROUND);
        assert!(!st.advance(16));
    }

    /// A movie's pictures, and how long it plays: (frames, ms of the
    /// last one).
    fn length() -> (u32, f64) {
        let mut m = clip();
        let mut n = 1;
        let mut ms = 0.0;
        while !m.ended && ms < 60_000.0 {
            ms += 1.0;
            if m.seek_forward(ms) {
                n += 1;
            }
        }
        (n, ms)
    }

    fn playing() -> (crate::games::apeiria::effects::Playing, Arc<Vec<u8>>) {
        let stream = Arc::new(include_bytes!("../../../testdata/green32.mpg").to_vec());
        let movie = crate::movie::Movie::open(stream.clone()).unwrap();
        let image = crate::games::apeiria::effects::video_picture(&movie, OPAQUE, WHITE);
        let p = crate::games::apeiria::effects::Playing {
            name: "a.mov".into(),
            movie,
            origin: 0,
            last: 0.0,
            image,
        };
        (p, stream)
    }

    /// The picture is the one for the sound's position, whatever the
    /// stage's clock says; a clock that goes back starts the movie again.
    #[test]
    fn the_picture_follows_the_clock_it_is_given() {
        use crate::games::apeiria::effects::follow_movie;
        let (n, end) = length();
        let (mut p, stream) = playing();
        // The stage's clock is far ahead but the sound is at the start.
        assert_eq!(
            follow_movie(&mut p, Some(0.0), 1_000_000, true, &stream),
            Some(false)
        );
        assert!(!p.movie.ended);
        let mut shown = 1;
        let mut t = 0.0;
        while t < end {
            t += 1.0;
            if follow_movie(&mut p, Some(t), 0, true, &stream) == Some(true) {
                shown += 1;
            }
        }
        assert_eq!(shown, n);
        // The sound starts over: so does the picture, to its first frame.
        assert_eq!(
            follow_movie(&mut p, Some(0.0), 0, true, &stream),
            Some(true)
        );
        assert!(!p.movie.ended);
        assert_eq!(p.last, 0.0);
        // Without a clock the stage's time counts from the start.
        let (mut q, stream) = playing();
        assert_eq!(follow_movie(&mut q, None, 0, true, &stream), Some(false));
    }

    fn silence(ms: u32) -> Arc<Pcm> {
        Arc::new(Pcm {
            rate: 1000,
            frames: vec![[0.0, 0.0]; ms as usize],
            loop_frames: None,
        })
    }

    fn wait_for(mut done: impl FnMut() -> bool) {
        for _ in 0..500 {
            if done() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("timed out");
    }

    fn layer_stage() -> Stage {
        let mut st = Stage::default();
        background_begin(&mut st, "BG.mov", true);
        st
    }

    /// The movie's clock is the position of its sound, holds while the
    /// sound is decoded, and goes back to 0 with the sound at each loop.
    #[test]
    fn the_sound_gives_the_clock_and_restarts_with_the_picture() {
        let mixer = Mixer::new(1000);
        let mut st = layer_stage();
        let id = st.sprites[0].id;
        let mut audio = LayerAudio::default();
        let mut tick = |st: &mut Stage, audio: &mut LayerAudio| {
            audio.follow(&mixer, st, |_| Box::new(|| Some(silence(100))));
        };
        tick(&mut st, &mut audio);
        assert_eq!(st.movie_clock.get(&id), Some(&0.0));
        // Decoded: the sound plays and the clock is its position.
        wait_for(|| {
            tick(&mut st, &mut audio);
            mixer.is_playing(Bus::HEffect, sound_channel(id))
        });
        let mut out = vec![0f32; 2 * 40];
        mixer.fill(&mut out, 2);
        tick(&mut st, &mut audio);
        let t = st.movie_clock[&id];
        assert!((t - 40.0).abs() < 2.0, "{t}");
        // The sound ends: it starts again, and the clock goes back.
        let mut out = vec![0f32; 2 * 80];
        mixer.fill(&mut out, 2);
        tick(&mut st, &mut audio);
        assert!(mixer.is_playing(Bus::HEffect, sound_channel(id)));
        assert_eq!(st.movie_clock[&id], 0.0);
        mixer.fill(&mut vec![0f32; 2 * 10], 2);
        tick(&mut st, &mut audio);
        assert!(st.movie_clock[&id] > 0.0 && st.movie_clock[&id] < 20.0);
        // The movie goes: its sound and clock go with it.
        st.clear(BACKGROUND);
        tick(&mut st, &mut audio);
        assert!(!mixer.is_playing(Bus::HEffect, sound_channel(id)));
        assert!(st.movie_clock.is_empty());
    }

    /// A clip with no sound is timed by the stage's clock.
    #[test]
    fn a_movie_without_sound_keeps_the_stage_clock() {
        let mixer = Mixer::new(1000);
        let mut st = layer_stage();
        let id = st.sprites[0].id;
        let mut audio = LayerAudio::default();
        for _ in 0..500 {
            audio.follow(&mixer, &mut st, |_| Box::new(|| None));
            if !st.movie_clock.contains_key(&id) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(!st.movie_clock.contains_key(&id));
        assert!(!mixer.is_playing(Bus::HEffect, sound_channel(id)));
    }

    /// Other games, and headless runs, have no clocks.
    #[test]
    fn a_disabled_mixer_leaves_the_stage_clock() {
        let mut st = layer_stage();
        let mut audio = LayerAudio::default();
        audio.follow(&Mixer::disabled(), &mut st, |_| Box::new(|| None));
        assert!(st.movie_clock.is_empty());
    }
}

use std::collections::{BTreeMap, HashMap};

use silky_format::game::{Kind, Title};
use silky_format::map::MapFile;
use silky_vm::native::{self, script, GAME, SCRIPT};
use silky_vm::{Flow, Host, Value, Vm};

use std::sync::Arc;

use crate::assets::{Assets, Language};
use crate::audio::{Bus, Mixer, Pcm};
use crate::scene::Scene;

const MUSIC: i32 = 15;
const EFFECT: i32 = 16;
const VOICE: i32 = 18;
const SHAKE: i32 = 3;
const SPRITE: i32 = 19;
const ANIME: i32 = 13;
pub(crate) const SCREEN: i32 = 20;
const UI: i32 = 26;
const MOVIE: i32 = 23;
const WAIT: i32 = 28;
const HEFFECT: i32 = 17;
/// Volume of the `HEffect` channels. The executable reads it from
/// `/Config/HEffect/Volume` (default 90), which no screen of the game sets;
/// the engine scales it by the master volume.
const HEFFECT_VOLUME: f32 = 0.9;
/// The amplitude gain of a bus volume `v` and master volume `m` (both 0..1)
/// as casablanca.exe sets it: an
/// attenuation of `-5000 + 5000 * v * m` in 1/100 dB (cut to an integer,
/// as DirectSound takes it), so a gain of `10^(att / 2000)`.
fn db_gain(v: f32, m: f32) -> f32 {
    let att = -5000 - (v * -5000.0 * m) as i32;
    10f32.powf(att as f32 / 2000.0)
}
const MESWND: i32 = 2;
const MOUSE: i32 = 12;
const FLAG: i32 = 14;
const SAVE: i32 = 27;
const BACKLOG: i32 = 22;
const XML: i32 = 25;

/// Screen calls (class 20). Times are in frames of 1/60 s (provisional).
pub(crate) mod screen {
    /// `(time, colour)`: fade out to a colour.
    pub const FADE_OUT: i32 = 0;
    /// `(time)`: fade in from the colour.
    pub const FADE_IN: i32 = 1;
    /// `(time, rule, colour)`: fade out through a rule mask.
    pub const RULE_OUT: i32 = 2;
    /// `(time, rule)`: fade in through a rule mask.
    pub const RULE_IN: i32 = 3;
    /// `()`: whether the screen is faded out; returns 1 or 0.
    pub const COVERED: i32 = 4;
}

/// Interface calls (class 26).
mod ui_call {
    /// `(milliseconds)`: wait; a click ends it early.
    pub const WAIT: i32 = 0;
    /// `(input)`: one frame passes; returns 1 if the input happened
    /// (256 is a click; the others are not known yet and return 0).
    pub const POLL: i32 = 1;
}

/// Wait.0 `(flag, milliseconds)` of なないろリンカネーション: how long the script waits.
fn nanairo_wait_ms(sub: i32, args: &[Value]) -> Option<u32> {
    match (sub, args) {
        (0, [Value::Int(_), Value::Int(ms)]) => Some((*ms).max(0) as u32),
        _ => None,
    }
}

/// Frames of 1/60 s to milliseconds.
pub(crate) fn frames_ms(frames: i32) -> u32 {
    frames.max(0) as u32 * 1000 / 60
}

/// Sound calls, the same for the music, effect and voice classes.
mod sound {
    /// `(count)`: number of channels.
    pub const CHANNELS: i32 = 0;
    /// `(channel, file)`: play; music loops.
    pub const PLAY: i32 = 1;
    /// `(channel)`: stop.
    pub const STOP: i32 = 2;
    /// `(channel, file)` on the voice class: play a voice line.
    pub const VOICE_PLAY: i32 = 5;
    /// `(channel)`: whether the channel still plays; returns 1 or 0.
    pub const PLAYING: i32 = 7;
    /// `(channel, time)`: fade out and stop. Time is taken as 1/60 s
    /// units (provisional: `music_fade` passes 60).
    pub const FADE_OUT: i32 = 3;
}

/// What a save file holds besides its header.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SaveState {
    pub vm: silky_vm::Snapshot,
    pub scene: Scene,
    /// Name of the `.map` table in use.
    pub text_table: Option<String>,
    pub last_text: Option<usize>,
    /// 同級生 Remake: what built the walking map that was up.
    #[serde(default)]
    pub town: Option<crate::games::doukyuusei::town::TownLog>,
    /// 同級生 Remake: saved while the walk input waited.
    #[serde(default)]
    pub at_panel: bool,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub language: Language,
    /// Title menu result for frontends that do not show the menu (the
    /// headless runner): 1 start, 5 quit, 257 CG mode, 258 scene mode,
    /// 259 music mode.
    pub title_choice: i32,
    /// Sound output ([`Mixer::new`] in a frontend that plays sound).
    pub audio: Mixer,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: Language::English,
            title_choice: 1,
            audio: Mixer::disabled(),
        }
    }
}

/// Why the runtime asked the interpreter to stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pause {
    /// A message line is shown; the original waits for a click here.
    Text { index: usize },
    /// The title menu is up; answer with [`Runtime::answer_title`].
    Title,
    /// A selection is up ([`Runtime::choices`]); answer with
    /// [`Runtime::answer_choice`].
    Choice,
    /// The scene changed with a transition, or the script waits; the
    /// frontend shows it for this long, then runs the scripts again.
    Transition(Transition),
    /// The script polls input once per frame ([`Runtime::clicked`]).
    Frame,
    /// An extras screen is up (game commands 30, 31, 32); answer with
    /// [`Runtime::answer_extras`].
    Extras(Extras),
    /// A movie plays (`Movie.2`); the frontend shows it, then runs the
    /// scripts again.
    Movie,
    /// きまぐれテンプテーション2's action menu is up ([`Runtime::actions`]);
    /// answer with [`Runtime::answer_action`].
    Actions,
    /// きまぐれテンプテーション2's map is up ([`Runtime::map`]); answer
    /// with [`Runtime::answer_action`].
    Map,
    /// A screen of 同級生 Remake is up ([`Runtime::panel`]); answer
    /// with [`Runtime::answer_action`].
    Panel,
    /// A screen of きまぐれテンプテーション is up ([`Runtime::k1`]); answer
    /// with [`Runtime::answer_action`], or [`Runtime::close_k1`] when it
    /// returns nothing.
    Kimaten1,
    /// きまぐれテンプテーション2's costume screen from アンネの部屋
    /// (`Game.51`, with its mode); answer with [`Runtime::answer_action`].
    Costume(i32),
    /// きまぐれテンプテーション2's H mode (`Game.49`, see
    /// [`crate::games::kimaten2::hmode`]); the scripts go on when it ends.
    HMode,
    /// A script asks to quit (なないろリンカネーション, `Game.3`): the
    /// frontend asks the player, ends the game on yes and runs the scripts
    /// again on no.
    Quit,
}

/// A button of きまぐれテンプテーション2's action menu (`Game.42`).
///
/// The script puts up to seven buttons in byte variables 0..7 before the
/// call: 0 for none, else the icon (1 着替える .. 11 解除する) plus 50
/// for a grey tick or 100 for a pink one (done). The call returns the
/// variable's number plus one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionButton {
    pub result: i32,
    pub icon: u32,
    /// 0 none, 1 grey tick, 2 pink tick.
    pub tick: u32,
}

/// The three extras screens of the title menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extras {
    Gallery,
    Scenes,
    Music,
}

/// How the last scene change is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transition {
    pub ms: u32,
    /// Rule mask number (`NN.bin`), or `None` for a crossfade.
    pub rule: Option<u32>,
    /// The picture turns and scales during the change.
    pub spin: Option<Spin>,
    /// The screen changes by itself meanwhile (effects play): it is
    /// drawn as it stands, not mixed from the one before.
    pub live: bool,
}

/// ふゆから、くるる。's future flash (`CFutureAnime`): over `frames`, the
/// picture shrinks to nothing while it turns, a turn every 16 frames
/// (`grow` false); or grows back from nothing while its turns slow down,
/// every 16, 32, 64 and then 128 frames, the other way round when
/// `reverse`. It turns about the middle of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spin {
    pub grow: bool,
    pub reverse: bool,
    pub frames: i32,
}

impl Spin {
    /// Scale and angle in degrees (clockwise) at frame `f`.
    pub fn at(&self, f: i32) -> (f32, f32) {
        let t = (f as f32 / self.frames.max(1) as f32).clamp(0.0, 1.0);
        if !self.grow {
            return (1.0 - t, 360.0 - (f % 16) as f32 * 22.5);
        }
        let period = match f {
            ..32 => 16,
            ..64 => 32,
            ..128 => 64,
            _ => 128,
        };
        let turn = (f % period) as f32 * 360.0 / period as f32;
        (t, if self.reverse { turn } else { 360.0 - turn })
    }
}

/// A character jolt: offsets, one for each step of `step_ms`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jolt {
    pub steps: Vec<(i32, i32)>,
    pub step_ms: u64,
}

/// Mixer channel of movie sound.
pub(crate) const MOVIE_AUDIO: i32 = 99;

pub struct Runtime {
    pub assets: Assets,
    pub scene: Scene,
    pub config: Config,
    pub(crate) text_table: Option<(String, MapFile)>,
    /// 同級生 Remake: the name a script gave its text table (`Game.24`, sub
    /// 2), without language and extension; kept until the next one.
    pub(crate) table_stem: Option<String>,
    /// なないろリンカネーション: the sound that times the layer movies.
    pub(crate) layer_audio: crate::games::nanairo::video::LayerAudio,
    /// The hero's name entered on the name screen (同級生 Remake).
    /// Set when a callback yields.
    pub pause: Option<Pause>,
    /// The `.ax` file of the `Anime` class (see [`crate::anime`]).
    pub(crate) ax: crate::anime::Loaded,
    /// Engine calls not carried out yet, by name, with counts.
    pub unhandled: BTreeMap<String, u64>,
    /// Sound files the scripts asked for that are not in the game.
    pub missing_sounds: std::collections::BTreeSet<String>,
    /// Engine calls carried out.
    pub handled: u64,
    /// Position of the last text line shown in its table.
    pub(crate) last_text: Option<usize>,
    /// Number of options whose bodies ran before the next selection.
    pub(crate) option_count: usize,
    /// The option number N of each option (the value pushed before it),
    /// in list order.
    pub(crate) option_numbers: Vec<i32>,
    /// Shown status of each option of the selection that is up (同級生
    /// Remake only; empty otherwise).
    pub choice_status: Vec<crate::games::doukyuusei::select::Status>,
    /// Labels of the selection that is up.
    pub choices: Vec<String>,
    /// Set by the frontend when the player clicked; read by input polls.
    pub clicked: bool,
    /// きまぐれテンプテーション: the mouse's wheel counter, read by
    /// `Mouse.4` and set by `Mouse.5`.
    pub wheel: crate::games::kimaten1::commands::Wheel,
    /// Set by the frontend when the player cancelled (secondary click,
    /// Escape) while the script polls the input; read by the poll for 257.
    pub cancelled: bool,
    /// Longest time of the character changes since they were last
    /// applied (game command 13).
    pub(crate) character_time: i32,
    /// 景の海のアペイリア: the white picture a character comes or goes in,
    /// by slot, for the next `Game.13` sub 2.
    pub(crate) character_flash: Option<(i32, crate::scene::Character)>,
    /// 景の海のアペイリア: the characters as they were before the changes
    /// that wait to be applied.
    pub(crate) characters_before: Option<std::collections::BTreeMap<i32, crate::scene::Character>>,
    /// 言の葉舞い散る夏の風鈴: the texts of `Game.40`, read from the program.
    pub(crate) kotonatsu_books: Option<std::sync::Arc<Vec<Vec<(String, String)>>>>,
    /// Sound output; disabled unless the frontend plays sound.
    pub audio: Mixer,
    /// Voice file of the current message, for the backlog.
    pub voice: Option<String>,
    /// Mouth track of the voice playing (きまぐれテンプテーション2, command
    /// 40 sub 16): `face_talk` values, 60 a second, and the milliseconds
    /// played.
    pub lip: Option<(Vec<f32>, f32)>,
    /// The last mouth track, for the voice loop.
    pub(crate) lip_track: Option<Vec<f32>>,
    /// Settings and what was seen, kept across saves.
    pub system: crate::system::SystemData,
    /// Set when the system data changed and should be stored.
    pub system_changed: bool,
    /// Whether the current message was read before.
    pub read_before: bool,
    /// Movie file set up by `Movie.0`, played by `Movie.2`.
    pub movie: Option<String>,
    /// A movie was set up that is not played here (a moving background
    /// of `Movie.1`, or a game's own movie command); the next `Movie.3`
    /// answers 1 for it, as the original does after playing it.
    pub(crate) movie_unplayed: bool,
    /// The movie set up is a clothes-change movie of 景の海のアペイリア
    /// (`Game.999`): it plays on a layer, `Movie.3` waits for its end and
    /// a click does not cut it short.
    pub(crate) movie_layer: bool,
    /// Character jolts (command 13, sub 7) for the frontend to play: slot
    /// and four offsets.
    pub jolts: Vec<(i32, Jolt)>,
    /// Text of the next message (Japanese builds put it in the script and
    /// pass it to `BackLog.3` before `MesWnd.3` shows it).
    pub(crate) pending_text: Option<String>,
    /// 景の海のアペイリア: cell size and line distance it was given with.
    pending_cell: Option<(i32, i32)>,
    /// Script of the current message, for its read key (the text is shown
    /// from a library function, so the VM is in `liblary.lib` by then).
    pub(crate) message_script: String,
    /// Buttons of the action menu that is up.
    pub actions: Vec<ActionButton>,
    /// The map that is up.
    pub map: Option<crate::games::kimaten2::map::Map>,
    /// The screen of 同級生 Remake that is up.
    pub panel: Option<crate::games::doukyuusei::Panel>,
    /// The game's own mouse pointer of 同級生 Remake (`Game.27`, the hover
    /// of the room's hot spots).
    pub cursor: crate::games::doukyuusei::cursor::Cursor,
    /// The screen of きまぐれテンプテーション that is up.
    pub k1: Option<crate::games::kimaten1::Screen>,
    /// The notices of きまぐれテンプテーション (`Game.44`): strips over the
    /// scene that the script does not wait for.
    pub k1_notices: crate::games::kimaten1::Notices,
    /// きまぐれテンプテーション: the title menu opens on its extras page
    /// (the script's argument of `Game.110`).
    pub k1_title_extras: bool,
    /// きまぐれテンプテーション: the pause being started blinks the notebook
    /// button of the message window (`Game.10` sub 15).
    pub k1_blink: bool,
    /// バタフライシーカー: the wait that begins blinks the bar's title icon.
    pub bs_blink: bool,
    /// きまぐれテンプテーション: the pause being started is a wait that
    /// Enter, Ctrl or a click ends at once (`Game.1000`).
    pub k1_keywait: bool,
    /// きまぐれテンプテーション: the pause being started is a blocking
    /// animation or effect wait, which neither skip mode nor a click ends
    /// (`Game.1000`'s wait is cut short by its keys only).
    pub k1_hold: bool,
    /// The bar's jump button of きまぐれテンプテーション and
    /// きまぐれテンプテーション2 is running, which the original treats as
    /// its scene skip setting being on (the scripts read it too).
    pub jump_scene_skip: bool,
    /// なないろリンカネーション: a script command ended the scene skip
    /// and the skip of all text (the frontend clears its own flags), and
    /// how.
    pub(crate) nanairo_skip_end: Option<crate::games::nanairo::toolbar::SkipEnd>,
    /// きまぐれテンプテーション: a line that starts with Ctrl held or skip
    /// on plays no voice (the file is still set).
    pub k1_no_voice: bool,
    /// きまぐれテンプテーション2: a scene start marker (`Game.10` sub 4)
    /// ended the jump; the session stops skipping.
    pub jump_stopped: bool,
    /// The colour covering the screen when 同級生 Remake's name entry
    /// opened: the page shows the background, and the cover comes back
    /// when it is done.
    pub cover_under_name: Option<u32>,
    /// 同級生 Remake: the walking map loaded (`Game.20`).
    pub town: Option<crate::games::doukyuusei::town::Town>,
    /// Sprite animations (class 19, subs 16 to 28).
    pub(crate) sprites: crate::sprite::Sprites,
    /// Second step of an effect, after the transition that started it.
    pub(crate) then: Option<FollowUp>,
    /// Pictures of the `.vo` timeline still to come, with their time
    /// from now in milliseconds (ふゆから、くるる。, command 1007), for the
    /// frontend to show.
    pub vo_steps: Vec<(u32, crate::games::fuyukuru::vo::Step)>,
    /// 景の海のアペイリア: the script ended the voice line's picture change
    /// (command 1007, sub 1); the session drops what is waiting.
    pub(crate) vo_cancel: bool,
    /// Size of the screen quake to start (command 993, sub 2).
    pub(crate) quake_mode: i32,
    /// The staff roll (景の海のアペイリア ～カサブランカの騎士～,
    /// なないろリンカネーション) is on and takes no cancel (bit 11 of global
    /// 55 was clear).
    pub(crate) roll_locked: bool,
    /// A click or the skip mode ended the staff roll before its end.
    pub(crate) roll_cut: bool,
    /// Music set up by `Music.5`, by channel, for `Music.4` to start.
    pub(crate) queued_music: BTreeMap<i32, String>,
    /// Set by the game's auto save point (ふゆから、くるる。, command 14);
    /// the frontend saves at the next message.
    pub auto_save: bool,
    /// What 景の海のアペイリア's `Game.12` has put up, for its CG mode.
    pub(crate) cg_track: crate::games::apeiria::omake::CgTrack,
    /// Values the scripts wrote to the original's XML configuration
    /// (`Xml.1`); the rest read as the configuration the games ship.
    pub(crate) xml: HashMap<String, i32>,
}

/// Second step of a two-step effect.
#[derive(Debug, Clone, Copy)]
pub(crate) enum FollowUp {
    /// Take the flash picture away through a rule mask.
    EndFlash { frames: i32, rule: u32 },
    /// Back to normal size, over `frames`.
    EndZoom { frames: i32 },
    /// "pic_flush": from the enlarged screen to white for a frame.
    FlushWhite,
    /// 缶詰少女ノ終末世界: the screen stays white.
    KanosekaWhite,
    /// "pic_flush": from white back to the scene over `frames`.
    FlushEnd { frames: i32 },
    /// 同級生 Remake: the intro's colour picture goes into the
    /// background and the intro is over.
    EndIntro,
    /// 景の海のアペイリア: the mail forward screen takes input once it has
    /// faded in.
    MailChoice,
    /// なないろリンカネーション: the staff roll is over (or was cut short
    /// this many ms in), and its music stops.
    EndStaff(u64),
    /// 景の海のアペイリア ～カサブランカの騎士～: the staff roll is over.
    EndRoll,
    /// 景の海のアペイリア: the message window has faded away.
    ApeiriaWindowGone,
    /// 景の海のアペイリア: the message window has faded back in; the
    /// message it came back for shows.
    ApeiriaWindowIn,
    /// なないろリンカネーション: a load with no cover record brings the
    /// scene back one step at a time (`games::nanairo::records`).
    NanairoLoad(crate::games::nanairo::records::LoadStep),
}

pub(crate) fn host_error(msg: impl Into<String>) -> silky_vm::Error {
    silky_vm::Error::Host(msg.into())
}

impl Runtime {
    pub fn new(mut assets: Assets, config: Config) -> Self {
        assets.set_language(config.language);
        let audio = config.audio.clone();
        let title = assets.game().title;
        let system = crate::system::SystemData::for_title(title);
        Self {
            assets,
            scene: Scene::default(),
            config,
            text_table: None,
            table_stem: None,
            layer_audio: Default::default(),
            pause: None,
            ax: None,
            unhandled: BTreeMap::new(),
            missing_sounds: Default::default(),
            handled: 0,
            last_text: None,
            option_count: 0,
            option_numbers: Vec::new(),
            choice_status: Vec::new(),
            choices: Vec::new(),
            clicked: false,
            wheel: Default::default(),
            cancelled: false,
            character_time: 0,
            character_flash: None,
            characters_before: None,
            kotonatsu_books: None,
            jolts: Vec::new(),
            audio,
            voice: None,
            lip: None,
            lip_track: None,
            system,
            system_changed: false,
            read_before: false,
            movie: None,
            movie_unplayed: false,
            movie_layer: false,
            pending_text: None,
            pending_cell: None,
            message_script: String::new(),
            actions: Vec::new(),
            map: None,
            panel: None,
            cursor: Default::default(),
            k1: None,
            k1_notices: Default::default(),
            k1_title_extras: false,
            k1_blink: false,
            bs_blink: false,
            k1_keywait: false,
            k1_hold: false,
            jump_scene_skip: false,
            nanairo_skip_end: None,
            k1_no_voice: false,
            jump_stopped: false,
            cover_under_name: None,
            town: None,
            sprites: Default::default(),
            then: None,
            vo_steps: Vec::new(),
            vo_cancel: false,
            quake_mode: 0,
            roll_locked: false,
            roll_cut: false,
            queued_music: BTreeMap::new(),
            auto_save: false,
            cg_track: crate::games::apeiria::omake::CgTrack::new(
                crate::games::apeiria::omake::tables(title),
            ),
            xml: HashMap::new(),
        }
    }

    /// Runs the second step of an effect if one is due: changes the scene
    /// and sets [`Runtime::pause`] to its transition (or leaves it empty
    /// when effects are turned off). False if none is due.
    pub fn follow_up(&mut self, vm: &mut Vm) -> bool {
        let Some(step) = self.then.take() else {
            return false;
        };
        let flow = match step {
            FollowUp::EndFlash { frames, rule } => {
                self.scene.flash = None;
                self.transition(frames, Some(rule))
            }
            FollowUp::EndZoom { frames } => {
                self.scene.zoom = None;
                self.transition(frames, None)
            }
            FollowUp::FlushWhite => {
                self.scene.zoom = None;
                self.scene.cover = Some(0xff_ffff);
                self.then = Some(FollowUp::FlushEnd { frames: 16 });
                self.transition(1, None)
            }
            FollowUp::KanosekaWhite => {
                self.kanoseka_white();
                Flow::Continue
            }
            FollowUp::FlushEnd { frames } => {
                self.scene.cover = None;
                self.transition(frames, None)
            }
            FollowUp::EndIntro => {
                self.end_intro();
                Flow::Continue
            }
            FollowUp::MailChoice => {
                self.pause = Some(Pause::Choice);
                Flow::Yield
            }
            FollowUp::ApeiriaWindowGone => {
                self.apeiria_window_gone();
                Flow::Continue
            }
            FollowUp::ApeiriaWindowIn => match self.apeiria_window_back() {
                Some((text, index)) => self.show_message(vm, text, index),
                None => Flow::Continue,
            },
            FollowUp::EndRoll => {
                self.roll_locked = false;
                self.scene.ending = None;
                self.scene.kano_ending = None;
                // The staff roll answers once it is over.
                vm.push(std::mem::take(&mut self.roll_cut) as i32);
                Flow::Continue
            }
            FollowUp::EndStaff(ms) => self.nanairo_staff_end(ms),
            FollowUp::NanairoLoad(step) => self.nanairo_load_step(vm, step),
        };
        if matches!(flow, Flow::Continue) {
            self.pause = None;
        }
        true
    }

    /// Shows a message and waits for the player (`MesWnd.3`).
    fn show_message(&mut self, vm: &mut Vm, text: String, index: usize) -> Flow {
        self.scene.text = Some(text);
        self.scene.text_cell = self.pending_cell.take();
        if self.message_script.is_empty() {
            self.message_script = vm.script_name().unwrap_or("").to_ascii_lowercase();
        }
        let key = format!("{}:{index}", self.message_script);
        self.read_before = !self.system.read.insert(key);
        self.system_changed |= !self.read_before;
        self.pause = Some(Pause::Text { index });
        vm.push(0);
        Flow::Yield
    }

    /// The value the scripts wrote to the original's configuration at
    /// `path`, or `default` when none did.
    pub(crate) fn config_value(&self, path: &str, default: i32) -> i32 {
        self.xml.get(path).copied().unwrap_or(default)
    }

    /// Whether the staff roll is running.
    pub fn rolling(&self) -> bool {
        matches!(self.then, Some(FollowUp::EndRoll | FollowUp::EndStaff(_)))
    }

    /// Whether a load is still bringing its scene back (the fades before
    /// the message shows); the scripts do not run until it is done.
    pub(crate) fn load_running(&self) -> bool {
        matches!(self.then, Some(FollowUp::NanairoLoad(_)))
    }

    /// Notes that a cancel key or the secondary click cut the staff roll short.
    /// `at` is how far into the roll it was cut, in ms.
    pub(crate) fn cut_roll(&mut self, at: u32) {
        match &mut self.then {
            Some(FollowUp::EndRoll) => self.roll_cut = true,
            Some(FollowUp::EndStaff(ms)) => *ms = at as u64,
            _ => {}
        }
    }

    /// Presets a value of the original's XML configuration, as if a script
    /// had written it (`Xml.1`): what `Xml.0` returns for `path` after this.
    pub fn set_xml(&mut self, path: &str, value: i32) {
        self.xml.insert(path.to_string(), value);
    }

    /// The original's scene skip setting (`/Config/SceneSkip`), off unless
    /// a script wrote it.
    pub(crate) fn scene_skip(&self) -> bool {
        scene_skip_on(&self.xml, self.jump_scene_skip)
    }

    /// Whether a script wrote the scene skip setting on, which is all the
    /// executable of バタフライシーカー looks at.
    pub(crate) fn scene_skip_setting(&self) -> bool {
        scene_skip_set(&self.xml)
    }

    /// Sets a configuration value.
    pub(crate) fn xml_set(&mut self, path: &str, value: i32) {
        self.xml.insert(path.to_string(), value);
    }

    /// Script the current message is in (lowercase).
    pub fn message_script(&self) -> &str {
        &self.message_script
    }

    /// Starts the game at its first script (`start.mes`).
    pub fn boot(&self, vm: &mut Vm, start: &str) -> crate::Result<()> {
        vm.jump_script(start, self.assets.script(start)?);
        Ok(())
    }

    /// Notes that the option bodies of a list are about to run (see
    /// [`Vm::run_all_options`]); the selection call that follows shows
    /// one option per number, the values pushed before the options.
    ///
    /// Options can come in several runs before one selection, when the
    /// script tests a flag before each (先輩が私の妄想にドージンする
    /// hides the routes already taken so); the runs add up.
    pub fn begin_options(&mut self, numbers: &[i32]) {
        if self.option_count == 0 {
            self.option_numbers.clear();
        }
        self.option_numbers.extend_from_slice(numbers);
        self.option_count = self.option_numbers.len();
    }

    /// Whether runs of options were taken for a selection that has not
    /// come yet, so that the next run adds to them.
    pub fn options_pending(&self) -> bool {
        self.option_count > 0
    }

    /// Returns the option picked (from 0) to the script; call after
    /// [`Pause::Choice`].
    pub fn answer_choice(&mut self, vm: &mut Vm, index: usize) {
        self.choices.clear();
        self.choice_status.clear();
        // The options are used up: the next run of options starts a new
        // list.
        self.option_count = 0;
        // 同級生 Remake's selection takes its status plate down again.
        self.scene.plate = false;
        // The search select screen answers as a player who knows the
        // answer would.
        if self.search_select_up() {
            self.answer_search_select(vm);
            return;
        }
        if self.fill_blank_up() {
            self.answer_fill_blank(vm);
            return;
        }
        if self.case_allocation_up() {
            self.answer_case_allocation(vm);
            return;
        }
        // The notebook returns nothing: a player looked and closed it.
        if self.notebook_up() {
            self.close_notebook();
            return;
        }
        // The mail forward screen answers with the mail picked.
        if let Some(ms) = self.scene.mail_select.as_mut().filter(|m| m.shown) {
            let result = ms.answer(index);
            ms.shown = false;
            vm.push(result);
            return;
        }
        let result = self.option_result(index);
        vm.push(result);
    }

    /// What a selection returns for its option at `index` (from 0).
    pub fn option_result(&self, index: usize) -> i32 {
        // 先輩が私の妄想にドージンする, きまぐれテンプテーション,
        // バタフライシーカー and 同級生 Remake: the result is the option's own number plus
        // one, so the scripts tell the options apart when some are hidden.
        // Elsewhere the numbers run 0, 1, 2... and the place in the list is
        // used.
        if matches!(
            self.assets.game().title,
            silky_format::game::Title::Doujin
                | silky_format::game::Title::Kimaten1
                | silky_format::game::Title::ButterflySeeker
                | silky_format::game::Title::ChaosNightmare
                | silky_format::game::Title::Doukyuusei
        ) {
            if let Some(&n) = self.option_numbers.get(index) {
                return n + 1;
            }
        }
        index as i32 + 1
    }

    /// A left click at (`x`, `y`) game pixels on the mail forward screen,
    /// through its area file. Returns whether the click was taken; when it
    /// ends the screen the mail picked goes back to the script.
    pub fn mail_select_click(&mut self, vm: &mut Vm, x: i32, y: i32) -> bool {
        use crate::games::apeiria::mail_select::AREAS;
        let Some(ms) = self.scene.mail_select.as_mut().filter(|m| m.shown) else {
            return false;
        };
        let areas = crate::screens::area_file(&self.assets, AREAS);
        let result = ms.click_at(&areas, x, y);
        if let Some(result) = result {
            ms.shown = false;
            self.choices.clear();
            self.choice_status.clear();
            self.scene.plate = false;
            vm.push(result);
        }
        true
    }

    /// The pointer moved to (`x`, `y`) game pixels over the mail forward
    /// screen; whether the look of the screen changed.
    pub fn mail_select_hover(&mut self, x: i32, y: i32) -> bool {
        use crate::games::apeiria::mail_select::AREAS;
        let Some(ms) = self.scene.mail_select.as_mut().filter(|m| m.shown) else {
            return false;
        };
        let areas = crate::screens::area_file(&self.assets, AREAS);
        ms.hover_at(&areas, x, y)
    }

    /// Game state for a save file: interpreter, scene and text table. Take
    /// it while a message is shown ([`Pause::Text`]).
    pub fn save_state(&self, vm: &Vm) -> SaveState {
        SaveState {
            vm: vm.snapshot(),
            scene: self.scene.clone(),
            text_table: self.text_table.as_ref().map(|t| t.0.clone()),
            last_text: self.last_text,
            town: self
                .town
                .as_ref()
                .filter(|_| self.scene.town.is_some())
                .map(|t| {
                    let mut log = t.log.clone();
                    log.picture = t.picture.clone();
                    log.over = t.over.clone();
                    log.sheets = t.sheets.clone();
                    log
                }),
            at_panel: matches!(self.panel, Some(crate::games::doukyuusei::Panel::Town)),
        }
    }

    /// Puts back a state from [`Runtime::save_state`]. The game goes on
    /// from the message that was shown.
    pub fn load_state(&mut self, vm: &mut Vm, state: SaveState) -> crate::Result<()> {
        let assets = &self.assets;
        vm.restore_snapshot(state.vm, &mut |name| {
            assets
                .script(name)
                .map_err(|e| silky_vm::Error::Host(e.to_string()))
        })
        .map_err(|e| crate::Error::Invalid(e.to_string()))?;
        self.table_stem = state
            .text_table
            .as_deref()
            .and_then(crate::games::doukyuusei::table_stem_of);
        self.text_table = match state.text_table {
            Some(name) => {
                let map = MapFile::parse(&self.assets.data(&name)?)?;
                Some((name, map))
            }
            None => None,
        };
        self.scene = state.scene;
        self.last_text = state.last_text;
        // The map is built again from what the scripts set up, as the
        // original's load does; the view is drawn from the byte variables
        // as they are now.
        self.town = match &state.town {
            Some(log) => Some(crate::games::doukyuusei::town::Town::replay(
                log,
                &mut self.assets,
                vm,
            )?),
            None => None,
        };
        self.refresh_town(&vm.bytes);
        self.panel = state
            .at_panel
            .then_some(crate::games::doukyuusei::Panel::Town);
        if state.at_panel {
            // What the replay writes into the flag word of a map load.
            let g = vm.var_g(55).int();
            vm.set_g(55, (g & !0x400 & !0x4000) | 0x4 | 0x8);
        }
        self.stop_sound();
        for (ch, file) in self.scene.music.clone() {
            self.play(Bus::Music, Kind::Music, ch, &file)?;
        }
        if self.assets.game().title == Title::Nanairo {
            self.nanairo_load(vm);
        }
        if self.assets.game().title == Title::Kotonatsu {
            self.kotonatsu_load();
        }
        if self.assets.game().title == Title::Kanoseka {
            self.kanoseka_load();
        }
        self.pause = None;
        self.option_count = 0;
        self.character_flash = None;
        self.characters_before = None;
        self.choices.clear();
        self.choice_status.clear();
        Ok(())
    }

    /// Stops all sound.
    pub fn stop_sound(&mut self) {
        for bus in [Bus::Music, Bus::Effect, Bus::HEffect, Bus::Voice] {
            self.audio.stop_bus(bus);
        }
    }

    /// Clears the scene and script state for a fresh start.
    pub fn reset(&mut self) {
        self.stop_sound();
        self.scene = Scene::default();
        self.text_table = None;
        self.table_stem = None;
        self.town = None;
        self.panel = None;
        self.pause = None;
        self.last_text = None;
        self.option_count = 0;
        self.choices.clear();
        self.choice_status.clear();
        self.character_time = 0;
        self.character_flash = None;
        self.characters_before = None;
        self.lip = None;
        self.jolts.clear();
        self.clicked = false;
        self.cancelled = false;
    }

    /// Returns the result of an extras screen to the script: -1 to leave,
    /// or the scene to replay.
    pub fn answer_extras(&mut self, vm: &mut Vm, result: i32) {
        vm.push(result);
    }

    /// Whether a movie answers if it was cut short (`Movie.3` of
    /// 景の海のアペイリア, 言の葉舞い散る夏の風鈴 and 同級生 Remake: 0 when it ran to its end).
    pub fn movie_answers_skip(&self) -> bool {
        use silky_format::game::Title;
        matches!(
            self.assets.game().title,
            Title::Apeiria | Title::Kotonatsu | Title::Kanoseka | Title::Doukyuusei
        )
    }

    /// Returns from a movie: `played` is false if it could not be shown.
    /// The scripts show the movie's still picture (and after the ending,
    /// the end card) when the result is 1.
    pub fn answer_movie(&mut self, vm: &mut Vm, played: bool) {
        self.audio.stop(Bus::Music, MOVIE_AUDIO);
        vm.push(played as i32);
    }

    /// Opens the movie set up with `Movie.0` and starts its sound.
    pub fn open_movie(&mut self) -> crate::Result<crate::movie::Movie> {
        let name = self
            .movie
            .clone()
            .ok_or_else(|| crate::Error::Invalid("no movie set up".into()))?;
        let game = self.assets.game();
        let file = match self.assets.read(Kind::Movie, &name) {
            Ok(file) => file,
            Err(e) if game.title == Title::Doujin => {
                crate::games::doujin::movie_file(game, &name).ok_or(e)?
            }
            Err(e) => return Err(e),
        };
        let stream = Arc::new(crate::movie::movie_stream(file)?);
        let movie = crate::movie::Movie::open(stream.clone())?;
        if self.audio.enabled() {
            self.audio
                .play_later(Bus::Music, MOVIE_AUDIO, false, 1.0, move || {
                    crate::movie::decode_audio(stream).map(Arc::new)
                });
        }
        Ok(movie)
    }

    /// Starts the sound of a movie stream apart from the movie player.
    pub(crate) fn start_movie_sound(&mut self, stream: Arc<Vec<u8>>) {
        if self.audio.enabled() {
            self.audio
                .play_later(Bus::Music, MOVIE_AUDIO, false, 1.0, move || {
                    crate::movie::decode_audio(stream).map(Arc::new)
                });
        }
    }

    /// Position of the movie sound in ms, while it plays; `Some(None)`
    /// while it still decodes.
    pub fn movie_clock(&self) -> Option<Option<f64>> {
        match self.audio.position(Bus::Music, MOVIE_AUDIO) {
            Some((pos, _)) => Some(Some(pos * 1000.0)),
            None if self.audio.is_playing(Bus::Music, MOVIE_AUDIO) => Some(None),
            None => None,
        }
    }

    /// Whether the program maps volumes the way casablanca.exe does (and
    /// apeiria.exe, nanairo.exe, kotonatsu.exe and kanoseka.exe, which have the same engine code):
    /// through a DirectSound attenuation in dB, see [`db_gain`].
    fn db_volumes(&self) -> bool {
        let game = self.assets.game();
        game.engine.build.is_some_and(|b| {
            b.exe.eq_ignore_ascii_case("casablanca.exe")
                || b.exe.eq_ignore_ascii_case("apeiria.exe")
                || b.exe.eq_ignore_ascii_case("nanairo.exe")
                || b.exe.eq_ignore_ascii_case("kotonatsu.exe")
                || b.exe.eq_ignore_ascii_case("kanoseka.exe")
        })
    }

    /// Applies the volume settings to the mixer.
    pub fn apply_volumes(&self) {
        let st = &self.system.settings;
        let master = if st.master_on { st.master } else { 0.0 };
        let db = self.db_volumes();
        let v = |on: bool, x: f32| match (on, db) {
            (false, _) => 0.0,
            (true, true) => db_gain(x, master),
            (true, false) => x * master,
        };
        self.audio.set_volume(Bus::Music, v(st.music_on, st.music));
        self.audio
            .set_volume(Bus::Effect, v(st.effects_on, st.effects));
        let heffect = if self.assets.game().title == silky_format::game::Title::Nanairo {
            crate::games::nanairo::heffect_gain(crate::games::nanairo::HEFFECT_DEFAULT)
        } else if crate::games::apeiria::system::Tables::of(self.assets.game().title).is_some() {
            v(st.heffects_on, st.heffects)
        } else {
            v(true, HEFFECT_VOLUME)
        };
        self.audio.set_volume(Bus::HEffect, heffect);
        self.audio.set_volume(Bus::Voice, v(st.voice_on, st.voice));
    }

    /// Plays a music track from the music room, looping.
    pub fn play_music(&mut self, file: &str) -> crate::Result<()> {
        self.audio.stop_bus(Bus::Music);
        self.play(Bus::Music, Kind::Music, 0, file)
    }

    /// Whether a music track is heard.
    pub fn music_playing(&self) -> bool {
        self.audio.is_playing(Bus::Music, 0)
    }

    /// Whether a sample of the sound page is still heard on the effect
    /// channels.
    pub fn sample_playing(&self, scene_se: bool) -> bool {
        let bus = if scene_se { Bus::HEffect } else { Bus::Effect };
        self.audio.is_playing(bus, 0)
    }

    /// Plays a sample of the scene SE channel.
    pub fn play_scene_se(&mut self, file: &str) -> crate::Result<()> {
        self.play(Bus::HEffect, Kind::Effect, 0, file)
    }

    /// Plays a track once (the music mode).
    pub fn play_music_once(&mut self, file: &str) -> crate::Result<()> {
        self.audio.stop_bus(Bus::Music);
        // なないろリンカネーション has no loop flag in its play call: a
        // file loops exactly when its own `smpl` chunk says so.
        let own_loop = self.assets.game().title == silky_format::game::Title::Nanairo
            && self
                .assets
                .read(Kind::Music, file)
                .ok()
                .and_then(|d| silky_format::wav::parse(&d).ok())
                .is_some_and(|w| w.loop_frames.is_some());
        self.play_with(Bus::Music, Kind::Music, 0, file, own_loop)
    }

    pub fn stop_music(&mut self) {
        self.audio.stop_bus(Bus::Music);
    }

    /// Re-reads the current message in the configured language.
    pub fn set_language(&mut self, vm: &Vm, language: Language) {
        self.config.language = language;
        // Japanese builds: scripts loaded from now on use the translation
        // folder (or not); the message shown stays as it is.
        self.assets.set_language(language);
        if self.assets.game().title == silky_format::game::Title::Doukyuusei {
            self.doukyuusei_relanguage(vm);
            return;
        }
        let section = language.map_section();
        if let (Some(index), Some((_, map))) = (self.last_text, &self.text_table) {
            if self.scene.text.is_some() {
                if let Some(t) = map.line(section, index) {
                    self.scene.text = Some(t.to_string());
                }
            }
        }
    }

    /// Plays a voice line again (backlog), cutting the one playing.
    pub fn replay_voice(&mut self, file: &str) -> crate::Result<()> {
        self.audio.stop_bus(Bus::Voice);
        self.play(Bus::Voice, Kind::Voice, 0, file)
    }

    /// Plays the mouth track of the voice again from its start.
    pub fn restart_lip(&mut self) {
        if let Some((_, played)) = &mut self.lip {
            *played = 0.0;
        } else if let Some(track) = self.lip_track.clone() {
            self.lip = Some((track, 0.0));
        }
    }

    /// Plays a sound effect.
    pub fn play_sound(&mut self, file: &str) -> crate::Result<()> {
        self.play(Bus::Effect, Kind::Effect, 0, file)
    }

    /// Stops the voice.
    pub fn stop_sound_voice(&mut self) {
        self.audio.stop_bus(Bus::Voice);
    }

    /// Whether a voice line is playing.
    pub fn voice_playing(&self) -> bool {
        self.audio.is_playing(Bus::Voice, 0)
    }

    /// Counts a player action the runtime does not carry out yet.
    pub fn note_unhandled(&mut self, what: String) {
        *self.unhandled.entry(what).or_default() += 1;
    }

    /// Returns the title menu result to the script; call after
    /// [`Pause::Title`], before running the interpreter again.
    pub fn answer_title(&mut self, vm: &mut Vm, result: i32) {
        vm.push(result);
    }

    /// The name entry is done: keeps the name in the raw area and goes
    /// on without a result.
    pub fn finish_name(&mut self, vm: &mut Vm, name: &str) {
        self.panel = None;
        if let Some(c) = self.cover_under_name.take() {
            self.scene.cover = Some(c);
        }
        Self::store_hero_name(vm, name);
    }

    /// Answers the action menu or the map with a button's result.
    pub fn answer_action(&mut self, vm: &mut Vm, result: i32) {
        self.actions.clear();
        self.map = None;
        self.k1 = None;
        // 同級生 Remake's room takes its status plate down; the walking
        // maps leave it up.
        if let Some(crate::games::doukyuusei::Panel::Room(r)) = self.panel.take() {
            if !r.is_plain() {
                self.scene.plate = false;
            }
        }
        vm.push(result);
    }

    /// Closes a screen of きまぐれテンプテーション whose call returns
    /// nothing.
    pub fn close_k1(&mut self) {
        self.k1 = None;
    }

    /// Sprite calls of ふゆから、くるる。 besides loading the title
    /// picture (see [`crate::sprite`]). `None` for calls it does not know.
    pub(crate) fn sprite(&mut self, vm: &mut Vm, sub: i32, args: &[Value]) -> Option<Flow> {
        use crate::sprite::{Call, Effect};
        let n = |i: usize| args.get(i).map(Value::int).unwrap_or(0);
        match (sub, args.len()) {
            // Set up at the start: create (0), clear (2), order (13).
            (0, 5) | (2, 1) | (13, 2) => return Some(Flow::Continue),
            // (x, y, sprite): moves a sprite. The 2017 scripts only put
            // sprite 6, the copy of the screen a shake moves, back at
            // (0, 0); the runtime shakes the whole frame instead.
            (13, 3) => return Some(Flow::Continue),
            // (sprite): hide (10), show (11). Hiding sprite 6 takes the
            // dimming away.
            (10, 1) => {
                if n(0) == 6 {
                    self.scene.dim = None;
                }
                return Some(Flow::Continue);
            }
            (11, 1) => return Some(Flow::Continue),
            // 先輩が私の妄想にドージンする: (source, y, x, target, height,
            // width, target y, target x) lays the help picture over the
            // copy of the screen that the following crossfade fades away,
            // so the picture shows at once.
            (5, 8) if self.assets.game().title == Title::Doujin => {
                self.scene.cut_next_fade = true;
                return Some(Flow::Continue);
            }
            // 景の海のアペイリア: a fill of the whole screen (sprite 0),
            // made before each attack, blanks the background picture.
            (6, 7)
                if self.assets.game().title.is_apeiria()
                    && [n(2), n(3), n(4), n(5), n(6)] == [0, 720, 1280, 0, 0] =>
            {
                self.scene.blank_background(n(1) as u32 & 0xff_ffff);
            }
            // Copy between sprites, at every picture change: the new
            // picture is drawn over sprite 6, which ends a dimming.
            (3, 9) => {
                self.scene.dim = None;
                // 景の海のアペイリア: the screen (sprite 0) is set aside in
                // sprite 7 around an attack and copied back after it.
                if self.assets.game().title.is_apeiria() {
                    match (n(1), n(4)) {
                        (0, 7) => self.scene.set_screen_aside(),
                        (7, 0) => self.scene.put_screen_back(),
                        _ => {}
                    }
                }
                if self.assets.game().title == Title::Nanairo {
                    let a: Vec<i32> = args.iter().map(Value::int).collect();
                    crate::games::nanairo::stage::copied(&mut self.scene, &a);
                }
                // 同級生 Remake: the window of a layer's picture copied
                // onto the screen (sprite 0) sets what the layer shows.
                // Values: flag, source, source y, source x, target, height,
                // width, target y, target x.
                if self.assets.game().title == silky_format::game::Title::Doukyuusei
                    && n(4) == 0
                    && (n(7), n(8)) == (0, 0)
                    && self.scene.layers.contains_key(&n(1))
                {
                    match (n(3), n(2)) {
                        (0, 0) => self.scene.layer_view.remove(&n(1)),
                        view => self.scene.layer_view.insert(n(1), view),
                    };
                }
                return Some(Flow::Continue);
            }
            _ => {}
        }
        match self.sprites.call(sub, args)? {
            Call::Done => Some(Flow::Continue),
            Call::Value(v) => {
                vm.push(v);
                Some(Flow::Continue)
            }
            Call::Run(effects) => {
                let mut flow = Flow::Continue;
                for e in effects {
                    flow = match e {
                        Effect::Wipe { frames, rule } => self.transition(frames, Some(rule)),
                        Effect::Dim {
                            frames,
                            color,
                            opacity,
                        } => {
                            self.scene.dim = Some((color, opacity));
                            self.transition(frames, None)
                        }
                    };
                }
                Some(flow)
            }
        }
    }

    /// The `.ax` file loaded, read again after a saved game is loaded.
    pub(crate) fn ax(&mut self) -> crate::Result<Option<Arc<silky_format::ax::Ax>>> {
        let Some(file) = self.scene.anime.file.clone() else {
            return Ok(None);
        };
        if let Some((name, ax)) = &self.ax {
            if *name == file {
                return Ok(Some(ax.clone()));
            }
        }
        let ax = Arc::new(silky_format::ax::Ax::parse(&self.assets.data(&file)?)?);
        self.ax = Some((file, ax.clone()));
        Ok(Some(ax))
    }

    /// One call of the `Anime` class; false if not known.
    fn anime_call(&mut self, sub: i32, args: &[Value]) -> crate::Result<bool> {
        if sub == 0 {
            let Some(file) = args.last().and_then(Value::as_str) else {
                return Ok(false);
            };
            self.scene.anime.load(file);
            self.ax()?;
            return Ok(true);
        }
        let ax = self.ax()?;
        Ok(self.scene.anime.call(ax.as_deref(), sub, args))
    }

    /// Steps the `Anime` programs `frames` frames; true if a cell was
    /// drawn.
    pub fn tick_anime(&mut self, frames: u32) -> bool {
        if frames == 0 || !self.scene.anime.active() {
            return false;
        }
        match self.ax() {
            Ok(Some(ax)) => self.scene.anime.tick(&ax, frames),
            _ => false,
        }
    }

    pub(crate) fn skip(&mut self, name: String, vm: &mut Vm, class: i32, sub: i32) {
        *self.unhandled.entry(name).or_default() += 1;
        if native::returns_value(
            self.assets.game().title,
            &self.assets.game().engine,
            class,
            sub,
        ) {
            vm.push(0);
        }
    }

    /// Pauses for a transition of `frames`, or goes on at once.
    pub(crate) fn transition(&mut self, frames: i32, rule: Option<u32>) -> Flow {
        if self.assets.game().title == Title::Kimaten1 {
            crate::games::kimaten1::effects::applied(
                &mut self.scene.effects,
                self.scene.background.as_deref(),
            );
        }
        let scale = self.system.settings.effect_scale();
        let ms = (frames_ms(frames) as f32 * scale) as u32;
        self.pause_for(ms, rule)
    }

    /// Pauses for `ms` milliseconds of transition, or goes on at once.
    pub(crate) fn pause_for(&mut self, ms: u32, rule: Option<u32>) -> Flow {
        if ms == 0 {
            return Flow::Continue;
        }
        self.pause = Some(Pause::Transition(Transition {
            ms,
            rule,
            spin: None,
            live: false,
        }));
        Flow::Yield
    }

    /// Screen, interface and shake calls. `None` for calls it does not
    /// know.
    pub(crate) fn screen(
        &mut self,
        vm: &mut Vm,
        class: i32,
        sub: i32,
        args: &[Value],
    ) -> Option<Flow> {
        let n = |i: usize| args.get(i).map(Value::int).unwrap_or(0);
        let rule = |i: usize| Some(n(i).max(0) as u32);
        let colour = |v: i32| v as u32 & 0xff_ffff;
        if self.assets.game().title == Title::Kimaten1 {
            if let Some(flow) = self.k1_screen(class, sub, args) {
                return Some(flow);
            }
        }
        // なないろリンカネーション: a fade takes at least one frame (the
        // scripts pass 0 for a cut, which shows one frame of the colour).
        let fade = |frames: i32| {
            if self.assets.game().title == Title::Nanairo {
                frames.max(1)
            } else {
                frames
            }
        };
        Some(match (class, sub, args.len()) {
            (SCREEN, screen::FADE_OUT, 2) => {
                self.scene.cover = Some(colour(n(1)));
                self.transition(fade(n(0)), None)
            }
            (SCREEN, screen::FADE_IN, 1) => {
                self.scene.cover = None;
                self.transition(fade(n(0)), None)
            }
            (SCREEN, screen::RULE_OUT, 3) => {
                self.scene.cover = Some(colour(n(2)));
                self.transition(n(0), rule(1))
            }
            (SCREEN, screen::RULE_IN, 2) => {
                if self.scene.cover.take().is_none() {
                    return Some(Flow::Continue);
                }
                self.transition(n(0), rule(1))
            }
            (SCREEN, screen::COVERED, 0) => {
                vm.push(self.scene.cover.is_some() as i32);
                Flow::Continue
            }
            (UI, ui_call::WAIT, 1) => {
                let ms = n(0).max(0) as u32;
                if ms > 0 {
                    // きまぐれテンプテーション: skip and clicks do not end it.
                    self.k1_hold = self.assets.game().title == Title::Kimaten1;
                    self.pause = Some(Pause::Transition(Transition {
                        ms,
                        rule: None,
                        spin: None,
                        live: false,
                    }));
                    Flow::Yield
                } else {
                    Flow::Continue
                }
            }
            (UI, ui_call::POLL, 1) => {
                let hit = match n(0) {
                    256 => std::mem::take(&mut self.clicked),
                    257 => std::mem::take(&mut self.cancelled),
                    _ => false,
                };
                vm.push(hit as i32);
                self.pause = Some(Pause::Frame);
                Flow::Yield
            }
            // (dx, dy): shift the screen; 0 starts and 2 ends a shake.
            (SHAKE, 1, 2) => {
                self.scene.shake = (n(0), n(1));
                Flow::Continue
            }
            (SHAKE, 0 | 2, 0) => {
                self.scene.shake = (0, 0);
                Flow::Continue
            }
            _ => return None,
        })
    }

    /// Starts a sound, decoded on another thread. Music loops.
    pub(crate) fn play(&mut self, bus: Bus, kind: Kind, ch: i32, file: &str) -> crate::Result<()> {
        self.play_with(bus, kind, ch, file, bus == Bus::Music)
    }

    fn play_with(
        &mut self,
        bus: Bus,
        kind: Kind,
        ch: i32,
        file: &str,
        looping: bool,
    ) -> crate::Result<()> {
        if !self.audio.enabled() {
            return Ok(());
        }
        // The family's sliders go by character, and a chorus line leaves
        // out the characters who are off.
        let family = crate::games::apeiria::system::Tables::of(self.assets.game().title)
            .filter(|_| bus == Bus::Voice);
        let chorus;
        let file = match family {
            Some(t) => {
                let on = |i: usize| self.system.settings.voice_group_on[i];
                match t.chorus(file, on) {
                    Some(c) => {
                        // Without the file for those left, the whole
                        // chorus plays.
                        chorus = match self.assets.read(kind, &c) {
                            Ok(_) => c,
                            Err(_) => file.to_string(),
                        };
                        chorus.as_str()
                    }
                    None => return Ok(()),
                }
            }
            None => file,
        };
        let key = file.to_ascii_lowercase();
        // Some sounds the scripts play are not in the archives (in
        // きまぐれテンプテーション2 `ses_007_03a.wav` in A01.mes); the
        // original plays nothing then and goes on.
        let data = match self.assets.read(kind, file) {
            Err(crate::Error::Missing(_)) => {
                self.missing_sounds.insert(key);
                return Ok(());
            }
            r => r?,
        };
        let gain = match bus {
            Bus::Voice => {
                let st = &self.system.settings;
                let group = match self.assets.game().title {
                    silky_format::game::Title::Kimaten2 => {
                        crate::system::Settings::voice_group_of_kimaten2(file)
                    }
                    silky_format::game::Title::Doukyuusei => {
                        crate::system::Settings::voice_group_of_doukyuusei(file)
                    }
                    _ => crate::system::Settings::voice_group_of(file),
                };
                let group = match family {
                    Some(t) => t.voice_of(file),
                    None => Some(group),
                };
                match group {
                    Some(g) if st.voice_group_on[g] => st.voice_group[g],
                    Some(_) => 0.0,
                    None => 1.0,
                }
            }
            _ => 1.0,
        };
        self.audio.play_later(bus, ch, looping, gain, move || {
            Ok(Arc::new(if key.ends_with(".ogg") {
                Pcm::from_ogg(&data)?
            } else {
                Pcm::from_wav(&data)?
            }))
        });
        Ok(())
    }

    /// Music, effect and voice calls. Returns false for calls it does not
    /// know.
    pub(crate) fn sound(
        &mut self,
        vm: &mut Vm,
        class: i32,
        sub: i32,
        args: &[Value],
    ) -> silky_vm::Result<bool> {
        let (bus, kind) = match class {
            MUSIC => (Bus::Music, Kind::Music),
            EFFECT => (Bus::Effect, Kind::Effect),
            HEFFECT => (Bus::HEffect, Kind::Effect),
            _ => (Bus::Voice, Kind::Voice),
        };
        // HEffect is a second set of effect channels (景の海のアペイリア
        // plays its sound loops there), with its own volume.
        let ch = args.first().map(Value::int).unwrap_or(0);
        match (sub, args) {
            (sound::CHANNELS, [_]) => {}
            (sound::VOICE_PLAY, [_, Value::Str(file)]) if bus == Bus::Voice => {
                self.voice = Some(file.clone());
                if !self.k1_no_voice {
                    self.play(bus, kind, ch, file)?;
                }
            }
            (sound::PLAY, [_, Value::Str(file)]) => {
                if bus == Bus::Music {
                    self.scene.music.insert(ch, file.clone());
                    if self.system.music.insert(file.to_ascii_lowercase()) {
                        self.system_changed = true;
                    }
                }
                self.play(bus, kind, ch, file)?;
            }
            (sound::STOP, [_]) => {
                self.audio.stop(bus, ch);
                if bus == Bus::Music {
                    self.scene.music.remove(&ch);
                }
            }
            (sound::FADE_OUT, [_, t]) => {
                self.audio
                    .fade_out(bus, ch, (t.int().max(0) as u32) * 1000 / 60);
                if bus == Bus::Music {
                    self.scene.music.remove(&ch);
                }
            }
            // (channel, file): music to start with the next `Music.4`.
            (5, [_, Value::Str(file)]) if bus == Bus::Music => {
                self.queued_music.insert(ch, file.clone());
            }
            // (channel, time): start the queued music, fading it in over
            // the time in frames.
            (4, [_, t]) if bus == Bus::Music => {
                if let Some(file) = self.queued_music.remove(&ch) {
                    self.scene.music.insert(ch, file.clone());
                    if self.system.music.insert(file.to_ascii_lowercase()) {
                        self.system_changed = true;
                    }
                    self.play(bus, kind, ch, &file)?;
                    self.audio.fade_in(bus, ch, frames_ms(t.int()));
                }
            }
            // Scripts poll this once a frame to wait for a sound to end.
            (sound::PLAYING, [_]) => vm.push(self.audio.is_playing(bus, ch) as i32),
            _ => return Ok(false),
        }
        Ok(true)
    }
}

impl Host for Runtime {
    fn native(&mut self, vm: &mut Vm, class: i32) -> silky_vm::Result<Flow> {
        match class {
            SCRIPT => {
                let sub = vm.pop_int()?;
                let file = vm.pop_str()?;
                let s = self.assets.script(&file)?;
                match sub {
                    script::JUMP => vm.jump_script(&file, s),
                    script::CALL | script::LIBRARY => vm.call_script(&file, s),
                    _ => return Err(host_error(format!("Script.{sub}"))),
                }
                self.handled += 1;
                Ok(Flow::Continue)
            }
            GAME => self.game(vm),
            _ => {
                let mut args = vm.pop_statement();
                let sub = match args.pop() {
                    Some(Value::Int(s)) => s,
                    _ => -1,
                };
                // Sprite.1 (layer, image): the title screen picture. In
                // the 2024 build it loads the title's button sheet, which
                // the title screen draws in cells itself. The sprite and
                // flag calls below follow the build's profile.
                let title = self.assets.game().title;
                let engine = self.assets.game().engine.profile;
                let base = engine.sprites_and_flags;
                // 同級生 Remake: the Anime class, and the picture its
                // cells come from (sprite 5).
                if title == Title::Doukyuusei {
                    if class == ANIME {
                        match self.anime_call(sub, &args) {
                            Ok(true) => {
                                self.handled += 1;
                                return Ok(Flow::Continue);
                            }
                            Ok(false) => {}
                            Err(e) => return Err(host_error(e.to_string())),
                        }
                    }
                    if class == SPRITE && sub == 1 && args.len() == 2 {
                        if args[0].int() == crate::anime::SHEET_SPRITE {
                            self.scene.anime.sheet = args[1].as_str().map(str::to_string);
                            self.handled += 1;
                            return Ok(Flow::Continue);
                        }
                    }
                }
                if class == SPRITE && sub == 1 && args.len() == 2 && base {
                    let layer = args[0].int();
                    // The 2017 build creates sprite 5 hidden and 2048
                    // pixels square: a store for button sheets
                    // (title_p.akb), which its screens draw in cells.
                    // なないろリンカネーション: sprite 3 holds the sheet the
                    // calendar (Game.39) and the ending overlay (Game.50)
                    // draw their cells from; it never shows itself.
                    let store =
                        title == Title::Nanairo && layer == crate::games::nanairo::SHEET_STORE;
                    if engine.sheet_store == Some(layer) || store {
                        if title == Title::Kanoseka {
                            self.scene.kano.store = args[1].as_str().map(str::to_string);
                        }
                        self.handled += 1;
                        return Ok(Flow::Continue);
                    }
                    if title == Title::Nanairo && layer == crate::games::nanairo::BACKGROUND_SPRITE
                    {
                        // A new background takes the moving one away.
                        self.scene.effects.background_changed();
                        if let Some(new) = args[1].as_str() {
                            let old = self.scene.layers.get(&layer);
                            crate::games::nanairo::effects::screen_replaced(
                                &mut self.scene.effects,
                                old.map(String::as_str),
                                new,
                            );
                        }
                    }
                    match args[1].as_str() {
                        Some(name) if !name.is_empty() => {
                            self.scene.layers.insert(layer, name.to_string());
                        }
                        _ => {
                            self.scene.layers.remove(&layer);
                        }
                    }
                    self.scene.layer_view.remove(&layer);
                    self.handled += 1;
                    return Ok(Flow::Continue);
                }
                if class == SPRITE && base {
                    if let Some(flow) = self.sprite(vm, sub, &args) {
                        self.handled += 1;
                        return Ok(flow);
                    }
                }
                if matches!(class, SCREEN | UI | SHAKE) {
                    if let Some(flow) = self.screen(vm, class, sub, &args) {
                        self.handled += 1;
                        return Ok(flow);
                    }
                }
                // Japanese builds: the message text arrives as BackLog.3
                // (text), and MesWnd.3 (message, 0) shows it and waits;
                // its result 0 means "go on".
                // A name the script keeps in a string variable comes as a
                // string of its own between the pieces of text.
                // One message of 景の海のアペイリア has its text left on
                // the stack through a BackLog.2 for the BackLog.3 after it.
                // The scripts of that game keep the cell size and line
                // distance in globals 30 and 31 and make both smaller while
                // they give a message of four lines.
                if class == BACKLOG
                    && matches!(sub, 2 | 3)
                    && title.is_apeiria()
                    && args.iter().any(|a| matches!(a, Value::Str(_)))
                {
                    let cell = (vm.var_g(30).int(), vm.var_g(31).int());
                    self.pending_cell = (cell.0 > 0 && cell.1 > 0).then_some(cell);
                }
                if class == BACKLOG && sub == 2 {
                    if let Some(text) = args.iter().filter_map(Value::as_str).next_back() {
                        self.pending_text = Some(text.to_string());
                    }
                }
                if class == BACKLOG && sub == 3 {
                    // Without text: the end of the entry's voice mark.
                    if args.is_empty() && engine.backlog_voice_end {
                        self.handled += 1;
                        return Ok(Flow::Continue);
                    }
                    if !args.is_empty() && args.iter().all(|a| matches!(a, Value::Str(_))) {
                        let text: String = args.iter().filter_map(Value::as_str).collect();
                        self.pending_text = Some(text);
                        self.handled += 1;
                        return Ok(Flow::Continue);
                    }
                }
                // 先輩が私の妄想にドージンする passes the text itself:
                // MesWnd.3 (text, -1, 1).
                if class == MESWND && sub == 3 && self.pending_text.is_none() {
                    if let Some(Value::Str(_)) = args.first() {
                        self.pending_text = args.first().and_then(Value::as_str).map(String::from);
                    }
                }
                if class == MESWND && sub == 3 {
                    if let Some(text) = self.pending_text.take() {
                        // 同級生 Remake gives no index: its text call keeps
                        // the line id.
                        let index = match args.first() {
                            Some(Value::Str(_)) | None => self.last_text.unwrap_or(0),
                            Some(v) => v.int().max(0) as usize,
                        };
                        self.handled += 1;
                        // 景の海のアペイリア: the window first comes back
                        // if it was taken away.
                        if matches!(title, Title::Apeiria | Title::Kotonatsu | Title::Kanoseka) {
                            if let Some(r) = self.apeiria_window_in(Some((&text, index))) {
                                return r;
                            }
                        }
                        return Ok(self.show_message(vm, text, index));
                    }
                }
                // MesWnd.2(0) takes the message window away (before scene
                // changes and movies); the next message brings it back.
                // MesWnd.2(1) shows it, which the next message does anyway.
                if class == MESWND && sub == 2 {
                    if let [Value::Int(on)] = args.as_slice() {
                        // なないろリンカネーション: the window fades away
                        // over 12 frames and the script waits.
                        if *on == 0 && title == Title::Nanairo {
                            if let Some(r) = self.nanairo_window_out() {
                                return r;
                            }
                        }
                        if *on == 0
                            && matches!(title, Title::Apeiria | Title::Kotonatsu | Title::Kanoseka)
                        {
                            if let Some(r) = self.apeiria_window_out() {
                                return r;
                            }
                        }
                        if *on == 1
                            && matches!(title, Title::Apeiria | Title::Kotonatsu | Title::Kanoseka)
                        {
                            if let Some(r) = self.apeiria_window_in(None) {
                                return r;
                            }
                        }
                        if *on == 0 {
                            self.scene.text = None;
                            self.scene.speaker = None;
                            self.scene.speaker_name = None;
                            self.scene.speaker_hero = false;
                        }
                        self.handled += 1;
                        return Ok(Flow::Continue);
                    }
                }
                // 2017 and 2021 builds: Movie.0 (file) sets up a movie,
                // Movie.3 plays it and returns whether it played, Movie.2
                // closes it and returns nothing (the 2017 scripts also
                // call it after each scene change). Close takes no
                // arguments: a value left on the stack by an earlier call
                // whose result the script never popped (Movie.3's) comes
                // along, and is ignored.
                if class == MOVIE && engine.movie_2_closes {
                    let movie_args: &[Value] =
                        if sub == 2 && args.iter().all(|v| matches!(v, Value::Int(_))) {
                            &[]
                        } else {
                            &args
                        };
                    match (sub, movie_args) {
                        (0, [Value::Str(name)]) => {
                            self.movie = Some(name.clone());
                            // It plays from here on, in the background; the
                            // scripts of some scenes go on without Movie.3.
                            if self.assets.game().title.is_apeiria() {
                                self.apeiria_background_movie(name);
                            }
                        }
                        // Movie.1(_, file): a moving background, played
                        // when the configuration has movies on. Not decoded
                        // yet: its first frame, the picture of the same
                        // name, stands in.
                        (1, [_, Value::Str(name)])
                            if self.assets.game().title == Title::Nanairo
                                && self.nanairo_background_movie(name) =>
                        {
                            self.movie_unplayed = true;
                        }
                        // Movie.3 may wait for one that plays once.
                        (1, [_, Value::Str(name)])
                            if self.assets.game().title.is_apeiria()
                                && self.apeiria_background_movie(name) =>
                        {
                            self.movie =
                                (!self.movie_loops(name)).then(|| self.movie_stream_name(name));
                            self.movie_unplayed = true;
                        }
                        (1, [_, Value::Str(name)]) => {
                            let still = format!(
                                "{}.akb",
                                name.rsplit_once('.').map_or(name.as_str(), |n| n.0)
                            );
                            if self.assets.exists(silky_format::game::Kind::Layer, &still) {
                                self.scene.background = Some(still);
                            }
                            self.movie_unplayed = true;
                        }
                        (2, []) => {
                            self.movie = None;
                            // The moving background stops with the close.
                            crate::games::nanairo::video::background_end(&mut self.scene.effects);
                        }
                        (3, []) if self.movie.is_some() => {
                            if self.assets.game().title.is_apeiria() {
                                crate::games::nanairo::video::background_end(
                                    &mut self.scene.effects,
                                );
                            }
                            self.handled += 1;
                            self.pause = Some(Pause::Movie);
                            return Ok(Flow::Yield);
                        }
                        (3, []) => vm.push(std::mem::take(&mut self.movie_unplayed) as i32),
                        _ => {}
                    }
                    if matches!((sub, movie_args.len()), (0, 1) | (1, 2) | (2, 0) | (3, 0)) {
                        self.handled += 1;
                        return Ok(Flow::Continue);
                    }
                }
                if class == MOVIE {
                    match (sub, args.as_slice()) {
                        // (1, name): a moving background of
                        // ふゆから、くるる。, over and over with its sound,
                        // until the close.
                        (0, [Value::Int(1), Value::Str(name)])
                            if title == Title::Fuyukuru && self.movie_playable(name) =>
                        {
                            crate::games::nanairo::video::background_begin(
                                &mut self.scene.effects,
                                name,
                                true,
                            );
                            self.handled += 1;
                            return Ok(Flow::Continue);
                        }
                        // (0, name): set up a movie.
                        (0, [_, Value::Str(name)]) => {
                            self.movie = Some(name.clone());
                            self.handled += 1;
                            return Ok(Flow::Continue);
                        }
                        // Play it; returns 1 once played (see
                        // [`Runtime::answer_movie`]).
                        (2, []) => {
                            self.handled += 1;
                            if self.movie.is_some() {
                                self.pause = Some(Pause::Movie);
                                return Ok(Flow::Yield);
                            }
                            vm.push(0);
                            return Ok(Flow::Continue);
                        }
                        // Close.
                        (1, []) => {
                            self.movie = None;
                            crate::games::nanairo::video::background_end(&mut self.scene.effects);
                            self.handled += 1;
                            return Ok(Flow::Continue);
                        }
                        _ => {}
                    }
                }
                // Xml.0(_, path) reads the original's configuration file,
                // Xml.1(value, path) writes it. The configuration the
                // three games ship has movies on (`/Config/Movie/Play` 1)
                // and auto read, scene skip and the one-line message off.
                if class == XML {
                    if let Some(Value::Str(path)) = args.last() {
                        match sub {
                            0 => {
                                let value = if path == "/Config/SceneSkip" && self.jump_scene_skip {
                                    1
                                } else {
                                    self.xml
                                        .get(path)
                                        .copied()
                                        .unwrap_or((path == "/Config/Movie/Play") as i32)
                                };
                                vm.push(value);
                            }
                            1 => {
                                let value = args.first().map(Value::int).unwrap_or(0);
                                self.xml.insert(path.clone(), value);
                            }
                            _ => {}
                        }
                        if matches!(sub, 0 | 1) {
                            self.handled += 1;
                            return Ok(Flow::Continue);
                        }
                    }
                }
                // バタフライシーカー: a line's text is on the stack when the
                // script stops the music before showing it (`Music.2`); the
                // executable keeps the text apart, so it stays for the next
                // `MesWnd.3`.
                if title.is_butterfly()
                    && class == MUSIC
                    && sub == sound::STOP
                    && args.len() > 1
                    && args[..args.len() - 1]
                        .iter()
                        .all(|a| matches!(a, Value::Str(_)))
                {
                    let text: String = args.iter().filter_map(Value::as_str).collect();
                    self.pending_text = Some(text);
                    args = vec![args[args.len() - 1].clone()];
                }
                if matches!(class, MUSIC | EFFECT | VOICE)
                    || (class == HEFFECT && engine.heffect_sounds)
                {
                    if self.sound(vm, class, sub, &args)? {
                        self.handled += 1;
                        return Ok(Flow::Continue);
                    }
                }
                if base && class == FLAG {
                    if let Some(changed) = crate::flag::call(&mut self.system.flags, vm, sub, &args)
                    {
                        self.system_changed |= changed;
                        self.handled += 1;
                        return Ok(Flow::Continue);
                    }
                }
                if class == SAVE && title.is_butterfly() {
                    if let Some(r) = self.scene.store.records_call(vm, sub, &args) {
                        if let Some(v) = r {
                            vm.push(v);
                        }
                        self.handled += 1;
                        return Ok(Flow::Continue);
                    }
                }
                if class == SAVE && title == Title::Nanairo {
                    if let Some(r) = self.nanairo_save(vm, sub, &args) {
                        if let Some(v) = r {
                            vm.push(v);
                        }
                        self.handled += 1;
                        return Ok(Flow::Continue);
                    }
                }
                if class == SAVE
                    && (matches!(
                        title,
                        Title::Fuyukuru | Title::Kimaten1 | Title::Nanairo | Title::Doujin
                    ) || title.is_apeiria())
                {
                    if let Some(r) = self.scene.store.call(sub, &args) {
                        if let Some(v) = r {
                            vm.push(v);
                        }
                        self.handled += 1;
                        return Ok(Flow::Continue);
                    }
                }
                // なないろリンカネーション: Wait.0(flag, milliseconds) waits that
                // long. A click or skip does not cut it short; the scripts
                // always pass 0 for the flag.
                if title == Title::Nanairo && class == WAIT {
                    if let Some(ms) = nanairo_wait_ms(sub, &args) {
                        self.handled += 1;
                        if ms == 0 {
                            return Ok(Flow::Continue);
                        }
                        self.pause = Some(Pause::Transition(Transition {
                            ms,
                            rule: None,
                            spin: None,
                            live: true,
                        }));
                        return Ok(Flow::Yield);
                    }
                }
                // バタフライシーカー: Select.0(-1) clears the option list
                // before a script registers a new one (read from how the
                // scripts use it, not from the executable).
                if title.is_butterfly() && class == native::SELECT && sub == 0 {
                    vm.option_labels.clear();
                    self.option_count = 0;
                    self.option_numbers.clear();
                    self.handled += 1;
                    return Ok(Flow::Continue);
                }
                let no_op = match title {
                    Title::Fuyukuru => crate::games::fuyukuru::commands::nothing_to_do(class, sub),
                    Title::Apeiria | Title::Casablanca | Title::Kotonatsu | Title::Kanoseka => {
                        crate::games::apeiria::commands::nothing_to_do(class, sub)
                    }
                    Title::Kimaten1 => crate::games::kimaten1::commands::nothing_to_do(class, sub),
                    Title::Nanairo => crate::games::nanairo::commands::nothing_to_do(class, sub),
                    Title::Doujin => crate::games::doujin::commands::nothing_to_do(class, sub),
                    Title::ButterflySeeker | Title::ChaosNightmare => {
                        crate::games::butterflyseeker::commands::nothing_to_do(class, sub)
                    }
                    // Select.0(-1): the engine readies the layers its
                    // selection bars are drawn on.
                    Title::Doukyuusei => class == native::SELECT && sub == 0,
                    _ => false,
                };
                if no_op {
                    if native::returns_value(title, &self.assets.game().engine, class, sub) {
                        vm.push(0);
                    }
                    self.handled += 1;
                    return Ok(Flow::Continue);
                }
                // (): whether the player clicked, polled once a frame while
                // a voice plays.
                if base && class == MOUSE && sub == 4 && args.is_empty() {
                    if title == Title::Kimaten1 {
                        // The device's wheel counter; a click ends the
                        // script's wait through its own input poll.
                        vm.push(self.wheel.get());
                    } else {
                        vm.push(std::mem::take(&mut self.clicked) as i32);
                    }
                    self.pause = Some(Pause::Frame);
                    self.handled += 1;
                    return Ok(Flow::Yield);
                }
                // (mode): readies the pointer for the click poll above;
                // a click from before it does not count.
                if base && class == MOUSE && sub == 5 && args.len() == 1 {
                    if title == Title::Kimaten1 {
                        // Sets the wheel counter (the scripts pass 0).
                        self.wheel.set(args[0].int());
                    } else {
                        self.clicked = false;
                    }
                    self.handled += 1;
                    return Ok(Flow::Continue);
                }
                // Select.2(): the engine's own selection, over the options
                // whose bodies left their labels; returns the option
                // picked, from 1.
                if class == native::SELECT && sub == 2 && args.is_empty() {
                    self.choices = std::mem::take(&mut vm.option_labels);
                    self.choice_status.clear();
                    if title == Title::Doukyuusei {
                        self.choices = self.doukyuusei_options(vm);
                        self.choice_status = self.doukyuusei_status(vm);
                        self.scene.plate = true;
                    }
                    self.option_count = 0;
                    self.pause = Some(Pause::Choice);
                    self.handled += 1;
                    return Ok(Flow::Yield);
                }
                let name = native::class_name(class).unwrap_or("?");
                self.skip(format!("{name}.{sub}"), vm, class, sub);
                Ok(Flow::Continue)
            }
        }
    }

    /// Start of a message: the speaker is set again for each line.
    fn message(&mut self, vm: &mut Vm, _number: u32) -> silky_vm::Result<Flow> {
        self.message_script = vm.script_name().unwrap_or("").to_ascii_lowercase();
        self.scene.speaker = None;
        self.scene.speaker_name = None;
        self.scene.speaker_hero = false;
        self.voice = None;
        self.lip_track = None;
        // A new message cuts the voice of the last one, unless the player
        // turned that off.
        if self.system.settings.cut_voice {
            self.audio.stop_bus(Bus::Voice);
        }
        Ok(Flow::Continue)
    }
}

/// きまぐれテンプテーション's screen fades do nothing with scene skip on,
/// for a fade out of a screen that is covered already, or for a fade in of
/// one that is not.
pub(crate) fn k1_fade_skipped(scene_skip: bool, out: bool, covered: bool) -> bool {
    scene_skip || out == covered
}

/// Whether the scene skip setting is on: written by a script, or held on
/// by a running jump.
fn scene_skip_on(values: &HashMap<String, i32>, jump: bool) -> bool {
    jump || scene_skip_set(values)
}

/// Whether the configuration values hold the scene skip setting on.
fn scene_skip_set(values: &HashMap<String, i32>) -> bool {
    values.get("/Config/SceneSkip") == Some(&1)
}

#[cfg(test)]
mod scene_skip_tests {
    use super::*;

    #[test]
    fn screen_fades_do_nothing_when_skipped_or_pointless() {
        assert!(k1_fade_skipped(true, true, false));
        assert!(k1_fade_skipped(true, false, true));
        assert!(!k1_fade_skipped(false, true, false));
        assert!(k1_fade_skipped(false, true, true));
        assert!(!k1_fade_skipped(false, false, true));
        assert!(k1_fade_skipped(false, false, false));
    }

    #[test]
    fn scene_skip_is_off_until_written() {
        let mut values = HashMap::new();
        assert!(!scene_skip_set(&values));
        values.insert("/Config/SceneSkip".to_string(), 1);
        assert!(scene_skip_set(&values));
        values.insert("/Config/SceneSkip".to_string(), 0);
        assert!(!scene_skip_set(&values));
    }

    #[test]
    fn a_running_jump_turns_scene_skip_on() {
        let values = HashMap::new();
        assert!(!scene_skip_on(&values, false));
        assert!(scene_skip_on(&values, true));
    }
}

#[cfg(test)]
mod nanairo_wait_tests {
    use super::*;

    #[test]
    fn wait_takes_flag_then_milliseconds() {
        assert_eq!(
            nanairo_wait_ms(0, &[Value::Int(0), Value::Int(400)]),
            Some(400)
        );
        assert_eq!(
            nanairo_wait_ms(0, &[Value::Int(0), Value::Int(-5)]),
            Some(0)
        );
        assert_eq!(nanairo_wait_ms(0, &[Value::Int(400)]), None);
        assert_eq!(nanairo_wait_ms(1, &[Value::Int(0), Value::Int(400)]), None);
    }
}

#[cfg(test)]
mod db_volume_tests {
    use super::*;

    #[test]
    fn volumes_map_through_attenuation_in_db() {
        assert!((db_gain(1.0, 1.0) - 1.0).abs() < 1e-6);
        // 90 of 100: -500 (1/100 dB), the HEffect default.
        assert!((db_gain(HEFFECT_VOLUME, 1.0) - 0.5623).abs() < 1e-3);
        // 0: -5000, which is -50 dB, not silence.
        assert!((db_gain(0.0, 1.0) - 0.003_162).abs() < 1e-5);
        assert!((db_gain(1.0, 0.0) - 0.003_162).abs() < 1e-5);
        // 70 of 100 times 50 of 100: -5000 + 1750 = -3250.
        assert!((db_gain(0.7, 0.5) - 10f32.powf(-1.625)).abs() < 1e-4);
    }
}

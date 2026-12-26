//! Data kept across saves: the player's settings and what has been seen
//! (pictures for the gallery and scene replays, music for the music room,
//! read lines for "skip read text only"). Stored as `system.json` in the
//! save folder.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::assets::Language;
use crate::flag::FlagFile;
use crate::{Error, Result};

/// What a right click does (system settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum RightClick {
    #[default]
    HideWindow,
    Settings,
    Skip,
    Auto,
    Load,
    Save,
}

/// Number of character voice groups in the sound settings: nine named
/// characters (voice files `va*`..`vi*`) and everyone else.
pub const VOICE_GROUPS: usize = 10;

/// Voice groups kept in the settings: the most a game has (同級生 Remake's
/// fourteen characters and everyone else).
pub const VOICE_GROUP_SLOTS: usize = 15;

/// Reads a list of voice groups of any length (older settings kept ten),
/// filling the rest with `fill`.
fn groups<'de, D, T>(d: D, fill: T) -> std::result::Result<[T; VOICE_GROUP_SLOTS], D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de> + Copy,
{
    let v: Vec<T> = serde::Deserialize::deserialize(d)?;
    let mut out = [fill; VOICE_GROUP_SLOTS];
    for (o, x) in out.iter_mut().zip(v) {
        *o = x;
    }
    Ok(out)
}

fn groups_on<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<[bool; VOICE_GROUP_SLOTS], D::Error> {
    groups(d, true)
}

fn groups_volume<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<[f32; VOICE_GROUP_SLOTS], D::Error> {
    groups(d, 1.0)
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Text appears letter by letter (else all at once).
    pub typewriter: bool,
    /// Text speed, 0..1 (1 fastest).
    pub text_speed: f32,
    /// Short pause after punctuation.
    pub punctuation_pause: bool,
    pub auto_save_at_choices: bool,
    pub tooltips: bool,
    /// Skip only text read before.
    pub skip_read_only: bool,
    pub skip_speed: f32,
    pub keep_skip_after_choices: bool,
    pub auto_speed: f32,
    pub keep_auto_after_choices: bool,
    /// Message window tint and opacity, 0..1.
    pub window_color: [f32; 3],
    pub window_opacity: f32,
    /// The message window stays in place. なないろリンカネーション's window
    /// can be dragged when it is off (`/Config/MesWnd/IsMove`); for the
    /// other games it is kept for the settings screen.
    pub fixed_window: bool,
    /// なないろリンカネーション: the message window's top once it was
    /// dragged (`/Config/MesWnd/Pos`).
    pub window_top: Option<i32>,
    /// きまぐれテンプテーション2's bar pin (`/Config/MenuLock/Enable`): the
    /// buttons stay up; else they slide away while the pointer is above
    /// them.
    pub menu_lock: bool,
    /// Screen effect speed: 0 normal, 1 fast, 2 off.
    pub effect_speed: u8,
    /// Ask before: title, quit, scene select, backlog jump, save, load,
    /// overwrite, delete, delete all (in the order of the dialog
    /// questions, see [`crate::screens::question`]).
    pub confirm: [bool; 9],
    pub right_click: RightClick,
    pub language: Option<Language>,
    pub master_on: bool,
    pub master: f32,
    pub music_on: bool,
    pub music: f32,
    pub effects_on: bool,
    pub effects: f32,
    pub voice_on: bool,
    pub voice: f32,
    /// SE of certain scenes: a channel of its own in 景の海のアペイリア's
    /// family.
    pub heffects_on: bool,
    pub heffects: f32,
    /// The family's settings pages open on the sound page, the one left
    /// last.
    pub sound_page: bool,
    /// The family's backlog opens as the window over the game picture.
    pub window_log: bool,
    /// The window backlog plays a voice again and again.
    pub log_voice_loop: bool,
    /// The window backlog plays the voice of each message it shows.
    pub log_voice_auto: bool,
    #[serde(deserialize_with = "groups_on")]
    pub voice_group_on: [bool; VOICE_GROUP_SLOTS],
    #[serde(deserialize_with = "groups_volume")]
    pub voice_group: [f32; VOICE_GROUP_SLOTS],
    /// A click cuts the voice of the message.
    pub cut_voice: bool,
    /// Animated E-mote characters (きまぐれテンプテーション2); kept for the
    /// settings screen, E-mote is not drawn yet.
    pub emote_animation: bool,
    /// 同級生 Remake: classic rather than easy mode; kept for the settings
    /// screen.
    pub classic_mode: bool,
    /// 同級生 Remake: walking speed on the maps (slow, normal, fast); kept
    /// for the settings screen.
    pub map_speed: u8,
    /// 同級生 Remake: ask before jumping to an event of the flag list.
    pub confirm_event: bool,
    /// なないろリンカネーション: the voice of a message plays again each
    /// time it ends (`/Config/Voice/Loop`, the window's voice loop button).
    pub voice_loop: bool,
    /// きまぐれテンプテーション: the window bar is unfolded
    /// (`/Config/MesWnd/WndOpen`); the window takes it up when it opens.
    pub bar_open: bool,
    /// きまぐれテンプテーション: the window was full screen when it last
    /// changed (`/Screen/Status` 2); the game starts so.
    pub full_screen: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            typewriter: true,
            text_speed: 0.7,
            punctuation_pause: false,
            auto_save_at_choices: true,
            tooltips: true,
            skip_read_only: true,
            skip_speed: 0.8,
            keep_skip_after_choices: false,
            auto_speed: 0.5,
            keep_auto_after_choices: false,
            window_color: [0.0, 0.0, 0.0],
            window_opacity: 0.5,
            fixed_window: false,
            window_top: None,
            menu_lock: true,
            effect_speed: 0,
            confirm: [true; 9],
            right_click: RightClick::HideWindow,
            language: None,
            master_on: true,
            master: 1.0,
            music_on: true,
            music: 0.7,
            effects_on: true,
            effects: 0.8,
            voice_on: true,
            voice: 1.0,
            heffects_on: true,
            heffects: 0.9,
            sound_page: false,
            window_log: false,
            log_voice_loop: false,
            log_voice_auto: true,
            voice_group_on: [true; VOICE_GROUP_SLOTS],
            voice_group: [1.0; VOICE_GROUP_SLOTS],
            cut_voice: true,
            emote_animation: true,
            classic_mode: false,
            map_speed: 1,
            confirm_event: true,
            voice_loop: false,
            bar_open: true,
            full_screen: false,
        }
    }
}

impl Settings {
    /// Defaults of a game: 景の海のアペイリア's own configuration starts
    /// the window dark blue (red 0, green 25, blue 46 of 100) and 30 %
    /// transparent; the programs of the other games start it 40 %
    /// transparent (`/Config/MesWnd/Alpha` reads 40 when not set).
    pub fn for_title(title: silky_format::game::Title) -> Self {
        let mut s = Self::default();
        if let Some(t) = crate::games::apeiria::system::Tables::of(title) {
            t.defaults(&mut s);
        } else if title.is_apeiria() {
            s.window_color = [0.0, 0.25, 0.46];
            s.window_opacity = 0.7;
        } else if title == silky_format::game::Title::Doukyuusei {
            // The message band's own opacity (161 of 255) and the other
            // defaults of its settings screen, as a new install shows them
            // under Wine.
            s.window_opacity = 161.0 / 255.0;
            s.text_speed = 0.8;
            s.punctuation_pause = true;
            s.keep_auto_after_choices = true;
            s.keep_skip_after_choices = true;
            s.fixed_window = true;
            s.music = 0.55;
            s.effects = 0.7;
            s.cut_voice = false;
        } else if title == silky_format::game::Title::Doujin {
            // The program's own defaults for the message window: text speed
            // 50 of 100 and the pause after stop marks on (auto speed is
            // 50 of 100 too, as everywhere).
            s.window_opacity = 0.6;
            s.text_speed = 0.5;
            s.punctuation_pause = true;
        } else if title == silky_format::game::Title::Nanairo {
            // なないろリンカネーション's own configuration: the colour and
            // transparency of a new install, each of 268.
            use crate::games::nanairo::window::{ALPHA, COLOUR, SCALE};
            s.window_color = COLOUR.map(|c| c as f32 / SCALE as f32);
            s.window_opacity = (SCALE - ALPHA) as f32 / SCALE as f32;
            // The music volume of a new install is 200 on a bar of 267.
            s.music = 200.0 / 267.0;
            // The effect volume starts at the bar's end (267 of 267).
            s.effects = 1.0;
            // Skip and auto stay on through a selection unless switched
            // off (`/Config/SkipContinue/Enable` and
            // `/Config/AutoContinue/Enable` read 1 when not set).
            s.keep_skip_after_choices = true;
            s.keep_auto_after_choices = true;
            // The message window is fixed (`/Config/MesWnd/IsMove` is 0 in
            // a new install's configuration) and the balloons of the
            // window buttons are on (`/Config/MesHelp/Enable` reads 1 when
            // not set).
            s.fixed_window = true;
            s.tooltips = true;
        } else {
            s.window_opacity = 0.6;
        }
        if title == silky_format::game::Title::Kanoseka {
            // 缶詰少女ノ終末世界's own defaults: a black window half
            // transparent that stays in place, text speed 50 of 100 and
            // the pause after stop marks.
            s.window_color = [0.0; 3];
            s.window_opacity = 0.5;
            s.text_speed = 0.5;
            s.punctuation_pause = true;
            s.fixed_window = true;
            s.tooltips = true;
        }
        s
    }

    /// Milliseconds per character of text.
    pub fn char_ms(&self) -> u64 {
        (5.0 + (1.0 - self.text_speed.clamp(0.0, 1.0)) * 75.0) as u64
    }

    /// Skip mode: time per message.
    pub fn skip_ms(&self) -> u64 {
        (20.0 + (1.0 - self.skip_speed.clamp(0.0, 1.0)) * 200.0) as u64
    }

    /// Auto mode: how long a message stays, counted from when it comes up
    /// (from the executable): 500 ms, plus `(1 - speed) * 250` ms for each
    /// two bytes of its Shift-JIS text after the first.
    pub fn auto_ms(&self, text: &str) -> u64 {
        let per = ((1.0 - self.auto_speed.clamp(0.0, 1.0)) * 250.0).round() as u64;
        let bytes: u64 = text
            .chars()
            .filter(|&c| c != '\n')
            .map(|c| if c.is_ascii() { 1 } else { 2 })
            .sum();
        500 + bytes.saturating_sub(1) / 2 * per
    }

    /// Factor on transition times.
    pub fn effect_scale(&self) -> f32 {
        match self.effect_speed {
            0 => 1.0,
            1 => 0.5,
            _ => 0.0,
        }
    }

    /// Voice group of a voice file: `va0001.ogg` is group 0, `vi..` 8,
    /// anything else 9.
    pub fn voice_group_of(file: &str) -> usize {
        let b = file.as_bytes();
        match (
            b.first().map(u8::to_ascii_lowercase),
            b.get(1).map(u8::to_ascii_lowercase),
        ) {
            (Some(b'v'), Some(c @ b'a'..=b'i')) => (c - b'a') as usize,
            _ => VOICE_GROUPS - 1,
        }
    }

    /// Voice group in 同級生 Remake: the first letter names the speaker.
    /// The sound page's fourteen characters have the letters of their
    /// sample voices (`v9998.ogg` and on, listed in the executable in page
    /// order); every other letter is the last group.
    pub fn voice_group_of_doukyuusei(file: &str) -> usize {
        const LETTERS: &[u8] = b"vlpmqtgneuojcd";
        file.as_bytes()
            .first()
            .and_then(|c| LETTERS.iter().position(|l| *l == c.to_ascii_lowercase()))
            .unwrap_or(VOICE_GROUP_SLOTS - 1)
    }

    /// Voice group in きまぐれテンプテーション2 (`k2a0001.ogg`): the third
    /// letter names the speaker. Groups follow the sound page: アンネリーゼ,
    /// コハル, 美代, 千代, みりあ, 花音, 晶, キルト, others. Letters matched to
    /// names by the speaker shown after each voice in a trace.
    pub fn voice_group_of_kimaten2(file: &str) -> usize {
        match file.as_bytes().get(2).map(u8::to_ascii_lowercase) {
            Some(b'a') => 0,
            Some(b'b') => 1,
            Some(b'c') => 2,
            Some(b'd') => 3,
            Some(b'f') => 4,
            Some(b'g') => 5,
            Some(b'h') => 6,
            Some(b'e') => 7,
            _ => 8,
        }
    }
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SystemData {
    pub settings: Settings,
    /// Pictures shown in the story (lower case, with extension).
    pub seen: BTreeSet<String>,
    /// Music played in the story (lower case).
    pub music: BTreeSet<String>,
    /// Lines read, as `table:index`.
    pub read: BTreeSet<String>,
    /// Byte variables kept across games, the ranges of
    /// [`crate::ui::Layout::global_bytes`] one after another
    /// (きまぐれテンプテーション2: notebook and collection copies, clear
    /// flags; 同級生 Remake: ending, album, memory reel and music flags).
    pub global_bytes: Vec<u8>,
    /// Flag files by number (ふゆから、くるる。, see [`crate::flag`]).
    pub flags: BTreeMap<i32, FlagFile>,
    /// きまぐれテンプテーション: the slot of the latest save, made by the
    /// player or the quick save (not the auto save); the title's continue
    /// loads it. Deleting that slot clears it.
    pub latest_save: Option<String>,
}

/// First byte variable kept outside a game (きまぐれテンプテーション2).
pub const GLOBAL_BYTES: usize = 1000;

impl SystemData {
    fn path(dir: &Path) -> PathBuf {
        dir.join("system.json")
    }

    /// Defaults for a game.
    pub fn for_title(title: silky_format::game::Title) -> Self {
        Self {
            settings: Settings::for_title(title),
            ..Self::default()
        }
    }

    /// Reads `system.json` from a save folder; the game's defaults if there
    /// is none.
    pub fn load(dir: &Path, title: silky_format::game::Title) -> Self {
        std::fs::read(Self::path(dir))
            .ok()
            .and_then(|d| serde_json::from_slice(&d).ok())
            .unwrap_or_else(|| Self::for_title(title))
    }

    pub fn store(&self, dir: &Path) -> Result<()> {
        std::fs::create_dir_all(dir)
            .map_err(|e| Error::Invalid(format!("{}: {e}", dir.display())))?;
        let path = Self::path(dir);
        let tmp = path.with_extension("tmp");
        let json = serde_json::to_vec(self).map_err(|e| Error::Invalid(e.to_string()))?;
        std::fs::write(&tmp, json)
            .map_err(|e| Error::Invalid(format!("{}: {e}", tmp.display())))?;
        std::fs::rename(&tmp, &path).map_err(|e| Error::Invalid(format!("{}: {e}", path.display())))
    }

    /// Whether every layer of a gallery picture was seen.
    pub fn seen_all(&self, layers: &[&str]) -> bool {
        layers.iter().all(|l| {
            self.seen
                .contains(&format!("{}.akb", l.to_ascii_lowercase()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nanairo_music_volume_starts_at_200_of_267() {
        let s = Settings::for_title(silky_format::game::Title::Nanairo);
        assert_eq!((s.music * 267.0).round() as i32, 200);
        assert_eq!(s.effects, 1.0);
    }

    #[test]
    fn voice_groups() {
        assert_eq!(Settings::voice_group_of("va0001.ogg"), 0);
        assert_eq!(Settings::voice_group_of("VI0040.ogg"), 8);
        assert_eq!(Settings::voice_group_of("vk0145a.ogg"), 9);
        assert_eq!(Settings::voice_group_of_kimaten2("K2E0001.OGG"), 7);
        assert_eq!(Settings::voice_group_of_kimaten2("k2x0001.ogg"), 8);
        assert_eq!(Settings::voice_group_of_doukyuusei("V0029.OGG"), 0);
        assert_eq!(Settings::voice_group_of_doukyuusei("d9998.ogg"), 13);
        assert_eq!(Settings::voice_group_of_doukyuusei("X0001.ogg"), 14);
        assert_eq!(Settings::voice_group_of_doukyuusei("i9998.ogg"), 14);
    }

    #[test]
    fn settings_round_trip() {
        let s = SystemData::default();
        let j = serde_json::to_string(&s).unwrap();
        let back: SystemData = serde_json::from_str(&j).unwrap();
        assert_eq!(back.settings, s.settings);
    }
}

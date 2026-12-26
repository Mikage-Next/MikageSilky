//! The system screens of 缶詰少女ノ終末世界: settings, sound, backlog, save
//! and load, with one bar of buttons along the bottom, the confirmations and
//! the save note. They run on the state of
//! [`apeiria`](crate::games::apeiria::system)'s screens (saves, settings,
//! voices and the note's text are its code); the layout is this game's own.
//!
//! Every page is a full screen: the background `system_base`, the page's
//! foreground art with all the labels (`*_cover`), the controls, the bar and
//! the help line. A black strip 11 pixels high lies over the top.

mod backlog;
mod config;
pub(crate) mod dialog;
mod menu;
mod saveload;
mod session;
mod sound;

use crate::games::apeiria::system::tables::{Layout, Voice};
use crate::games::apeiria::system::{LogScreen, Page, Tables};
use crate::screens::Action;
use crate::ui::Button;

/// What only these pages keep, beside the family's page state.
pub(crate) struct State {
    /// The backlog's place and the voice heard there.
    pub log: LogScreen,
    /// Opened from the title, and no control under the pointer yet: the
    /// help line then holds a text left from the title's buttons.
    pub title_help: bool,
    /// Pointer's height less the save list's thumb, while it is dragged.
    pub anchor: i32,
    /// The page that was up before this one.
    pub from: Page,
    /// What is asked once the pages are gone (title, quit).
    pub after: Option<Action>,
    /// The control last clicked. It looks pressed until the pointer leaves
    /// it, and under a dialog, whose own buttons then have the pointer.
    pub clicked: Option<Button>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            log: LogScreen::new(false, false, 0),
            title_help: false,
            anchor: 0,
            from: Page::Config,
            after: None,
            clicked: None,
        }
    }
}

macro_rules! voice {
    ($letter:expr, $name:expr, $sample:expr, $volume:expr) => {
        Voice {
            letters: $letter,
            name: $name,
            sample: $sample,
            volume: $volume,
            male: false,
        }
    };
}

/// What the shared code asks of the game: voices, samples and defaults. The
/// sliders go in the order of the voice files' letters a, c, b, d, e, f; a
/// file of no slider follows the voice volume alone.
pub static TABLES: Tables = Tables {
    title: silky_format::game::Title::Kanoseka,
    voices: &[
        voice!(b"a", "更紗　サリ", "ka_a9999.ogg", 85),
        voice!(b"c", "八乙女　華江", "ka_c9999.ogg", 85),
        voice!(b"b", "辻花　咲", "ka_b9999.ogg", 88),
        voice!(b"d", "烏森　亜実花", "ka_d9999.ogg", 85),
        voice!(b"e", "ツバキ", "ka_e9999.ogg", 88),
        voice!(b"f", "嶽山　照男", "ka_f9999.ogg", 100),
    ],
    // BGM (a file the game does not ship), all voices, SE; no H-scene SE
    // slider.
    samples: ["OP_Inst.wav", "ka_y9999.ogg", "seg_001.wav", ""],
    window: [0, 0, 0],
    alpha: 50,
    music: 75,
    hidden_voice: None,
    layout: Layout::Bar,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_files_go_to_their_sliders() {
        assert_eq!(TABLES.voice_of("ka_a0001.ogg"), Some(0));
        assert_eq!(TABLES.voice_of("KA_B0001.OGG"), Some(2));
        assert_eq!(TABLES.voice_of("ka_c0001.ogg"), Some(1));
        assert_eq!(TABLES.voice_of("ka_f0001.ogg"), Some(5));
        assert_eq!(TABLES.voice_of("ka_y9999.ogg"), None);
        assert_eq!(
            TABLES.chorus("ka_x0001_abc.ogg", |i| i != 2).as_deref(),
            Some("ka_x0001_ac.ogg")
        );
    }
}

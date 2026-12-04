//! The button bar of なないろリンカネーション's message window: what each
//! button does, when it is greyed or shown pressed, its sound, and the
//! keys of the message window. Read from the executable.
//!
//! The program's ids (the ids of `mes.area`): 0 save, 1 load, 2 quick save,
//! 3 quick load, 4 voice loop, 5 hide, 6 auto, 7 skip read text, 8 skip all
//! text, 9 scene skip, 10 title, 11 backlog, 12 settings.
//!
//! Skip read text is the `/Config/OneMes` setting ([`Ui::skip`]); skip all
//! text is the window's force flag, on until a second press, a click on
//! the text, a cancel (right click, Escape, Delete, keypad 0), a wheel turn
//! or a selection. Each new message (and each selection) marks the skip of
//! read text as running when `/Config/OneMes` is on; while it runs over
//! read text most buttons are greyed. The scene skip sets the force flag
//! and `/Config/SceneSkip`, covers the screen with `SkipBG.akb` and ends at
//! unread text, at a selection, at the end of the day (`Game.26`) or when
//! a script starts the window again (`Game.27`). At the first three the
//! program saves the game where it stands and loads that save at once
//! (see [`SkipEnd::Restart`]).

use crate::games::apeiria::keys::Arrow;
use crate::screens::Action;
use crate::session::{Session, State};
use crate::system::RightClick;
use crate::ui::{bar, Button, Ui};
use crate::Result;

/// The scene skip's picture over the whole screen (it says that the
/// game is skipping).
pub const SKIP_PICTURE: &str = "skipbg.akb";
/// The configuration value the scene skip sets; the scripts read it.
pub const SCENE_SKIP_PATH: &str = "/Config/SceneSkip";
/// The OK sound, the quick save's and the quick load's sounds, from
/// `effect.arc`. The program reads the OK sound's file from
/// `/Config/Sound/OK` with this as its default; nothing in the game ever
/// writes that value (no script, no screen of the settings, and the
/// configuration the game writes has none), so it is always this file.
pub const OK_SOUND: &str = "ses_001.wav";
pub const QUICK_SAVE_SOUND: &str = "ses_003.wav";
pub const QUICK_LOAD_SOUND: &str = "ses_004.wav";
/// The sound channel the window's sounds play on.
pub const SOUND_CHANNEL: i32 = 3;
/// Variable H 69: a scene of the extras is replayed (1 from the scene
/// list; the scripts set no other value).
const REPLAY_VAR: usize = 69;
/// Variable G 55: bit 4 enables the return to the title and bit 8 the
/// settings in the window menu; the scene skip clears both.
const MENU_VAR: usize = 55;
/// Where the left arrow puts the pointer from the first button of a row.
pub const LEFT_OUT: (i32, i32) = (1049, 653);
/// The bit of G 55 that enables the settings in the window menu.
const MENU_SETTINGS: i32 = 0x8;

/// How a script command ended the scene skip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipEnd {
    /// The skip stops and the game goes on as it stands (`Game.27`).
    Stop,
    /// The program saves the game where it stands to a slot of its own
    /// and loads it at once, so the script starts again from that point
    /// with the scene put up again from the save (`Game.26`, unread text,
    /// a selection). Skip read text and auto are off afterwards; the
    /// backlog keeps the lines the skip passed over.
    Restart,
}

/// The program's button ids.
pub mod id {
    pub const SAVE: i32 = 0;
    pub const LOAD: i32 = 1;
    pub const QUICK_SAVE: i32 = 2;
    pub const QUICK_LOAD: i32 = 3;
    pub const VOICE_LOOP: i32 = 4;
    pub const HIDE: i32 = 5;
    pub const AUTO: i32 = 6;
    pub const SKIP: i32 = 7;
    pub const SKIP_ALL: i32 = 8;
    pub const SCENE_SKIP: i32 = 9;
    pub const TITLE: i32 = 10;
    pub const BACKLOG: i32 = 11;
    pub const SETTINGS: i32 = 12;
}

/// What the bar is drawn from, besides the shared [`Ui`] flags.
#[derive(Debug, Clone, Default)]
pub struct BarState {
    /// Skip all text (the force flag) is on.
    pub skip_all: bool,
    /// The skip of read text runs (set from `/Config/OneMes` at each
    /// message and by the right-click skip).
    pub right_skip: bool,
    /// The scene skip runs: its picture covers the screen.
    pub scene_skip: bool,
    /// `/Config/SceneSkip` as it stands (shown on button 9 at a selection).
    pub scene_skip_set: bool,
    /// Variable H 69.
    pub replay: i32,
    /// The message shown was read before.
    pub read: bool,
    /// A selection is up.
    pub at_selection: bool,
    /// The button whose balloon was put away by a press, until the
    /// pointer leaves it.
    pub tip_off: Option<i32>,
    /// How far the message window was dragged from its place (up is
    /// negative).
    pub shift: i32,
    /// A drag of the message window under way.
    pub drag: Option<super::drag::Drag>,
    /// The window menu's state.
    pub menu: super::menu::MenuState,
    /// The window settings panel, while it is open.
    pub panel: Option<super::panel::Panel>,
}

/// The shared bar id of a program id.
pub fn bar_id(id: i32) -> i32 {
    match id {
        id::SAVE => bar::SAVE,
        id::LOAD => bar::LOAD,
        id::QUICK_SAVE => bar::QUICK_SAVE,
        id::QUICK_LOAD => bar::QUICK_LOAD,
        id::VOICE_LOOP => bar::LOOP_VOICE,
        id::HIDE => bar::HIDE,
        id::AUTO => bar::AUTO,
        id::SKIP => bar::SKIP,
        id::SKIP_ALL => bar::SKIP_ALL,
        id::SCENE_SKIP => bar::SCENE_SKIP,
        id::TITLE => bar::TITLE,
        id::BACKLOG => bar::BACKLOG,
        _ => bar::CONFIG,
    }
}

/// The program id of a shared bar id.
pub fn program_id(bar_id: i32) -> Option<i32> {
    (0..=12).find(|&i| self::bar_id(i) == bar_id)
}

/// Whether a button is greyed: it shows its disabled row, takes no hover,
/// and a press on it is a click on the text.
pub fn greyed(ui: &Ui, i: i32) -> bool {
    let n = &ui.nanairo;
    // Skip all text greys every other button (not at a selection).
    if n.skip_all && !n.at_selection && i != id::SKIP_ALL {
        return true;
    }
    // The skip of read text running over read text greys all but skip
    // and settings.
    if n.right_skip && n.read && !matches!(i, id::SKIP | id::SETTINGS) {
        return true;
    }
    let replay = n.replay != 0;
    match i {
        id::SAVE | id::QUICK_SAVE => replay,
        id::LOAD => !ui.has_saves || replay,
        id::QUICK_LOAD => !ui.has_quick || replay,
        id::BACKLOG => !ui.has_log,
        id::SCENE_SKIP => replay || !n.read || n.skip_all || n.right_skip,
        _ => false,
    }
}

/// Whether a button shows pressed for a mode that is on.
pub fn shown_on(ui: &Ui, i: i32) -> bool {
    let n = &ui.nanairo;
    match i {
        id::SKIP => ui.skip || (n.right_skip && n.read),
        id::AUTO => ui.auto,
        id::VOICE_LOOP => ui.loop_voice,
        id::SKIP_ALL => n.skip_all,
        id::SCENE_SKIP => n.at_selection && n.scene_skip_set,
        _ => false,
    }
}

/// The sound a press plays.
pub fn sound(i: i32) -> Option<&'static str> {
    match i {
        id::SAVE | id::LOAD | id::HIDE | id::TITLE | id::BACKLOG | id::SETTINGS => Some(OK_SOUND),
        id::QUICK_SAVE => Some(QUICK_SAVE_SOUND),
        id::QUICK_LOAD => Some(QUICK_LOAD_SOUND),
        _ => None,
    }
}

/// Where an arrow key moves the pointer from the button under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    /// To the middle of a button.
    To(i32),
    /// To a point of the screen.
    Point(i32, i32),
}

/// The arrow keys on the message window: the pointer moves from button to
/// button; with no button under it every arrow goes to a first button.
pub fn arrow(at: Option<i32>, key: Arrow) -> Option<Move> {
    use Move::*;
    let Some(at) = at else {
        return Some(To(match key {
            Arrow::Up | Arrow::Down => id::QUICK_SAVE,
            Arrow::Left => id::HIDE,
            Arrow::Right => id::SAVE,
        }));
    };
    let to = match key {
        Arrow::Up => match at {
            6 => 3,
            7 | 8 => 4,
            9 => 5,
            10 => 7,
            11 => 8,
            12 => 9,
            _ => return None,
        },
        Arrow::Down => match at {
            0..=3 => 6,
            4 => 8,
            5 => 9,
            6 | 7 => 10,
            8 => 11,
            9 => 12,
            _ => return None,
        },
        Arrow::Left => match at {
            0 | 6 | 10 => return Some(Point(LEFT_OUT.0, LEFT_OUT.1)),
            _ => at - 1,
        },
        Arrow::Right => match at {
            5 | 9 | 12 => return None,
            _ => at + 1,
        },
    };
    Some(To(to))
}

impl Session {
    /// The game is なないろリンカネーション.
    pub(crate) fn is_nanairo(&self) -> bool {
        self.rt.assets.game().title == silky_format::game::Title::Nanairo
    }

    /// The message window takes the keys: a message waits with nothing
    /// over it.
    fn nanairo_window_up(&self) -> bool {
        self.is_nanairo()
            && self.state == State::Text
            && self.dialog.is_none()
            && self.screen.is_none()
            && self.veil.is_none()
            && self.ui.title.is_none()
            && !self.nanairo_mode_up()
    }

    fn nanairo_sound(&mut self, file: &str) {
        let _ = self.rt.play(
            crate::audio::Bus::Effect,
            silky_format::game::Kind::Effect,
            SOUND_CHANNEL,
            file,
        );
    }

    /// Brings the bar's state up to date; returns whether it changed.
    pub(crate) fn nanairo_sync_bar(&mut self) -> bool {
        if !self.is_nanairo() {
            return false;
        }
        let before = (
            self.ui.nanairo.clone(),
            self.ui.loop_voice,
            self.ui.has_saves,
        );
        let n = &mut self.ui.nanairo;
        n.replay = self.vm.var_h(REPLAY_VAR).int();
        n.read = self.rt.read_before;
        n.at_selection = self.state == State::Choice;
        n.scene_skip_set = self.rt.config_value(SCENE_SKIP_PATH, 0) == 1;
        n.shift = super::drag::shift(&self.rt.system.settings);
        self.renderer.nanairo_shift = n.shift;
        if let Some(b) = self.layout.nanairo_bar() {
            b.set_shift(n.shift);
        }
        self.ui.loop_voice = self.rt.system.settings.voice_loop;
        let after = (
            self.ui.nanairo.clone(),
            self.ui.loop_voice,
            self.ui.has_saves,
        );
        format!("{before:?}") != format!("{after:?}")
    }

    /// After the scripts ran to a wait: a script's end of the skips, a
    /// new message, a selection.
    pub(crate) fn nanairo_after_run(&mut self) -> Result<()> {
        if !self.is_nanairo() {
            return Ok(());
        }
        let mut restart = false;
        if let Some(end) = self.rt.nanairo_skip_end.take() {
            self.ui.nanairo.skip_all = false;
            self.ui.nanairo.scene_skip = false;
            if end == SkipEnd::Restart {
                // The script already went on from the restart (the scene
                // comes back under the load's cover).
                self.nanairo_restarted();
            }
        }
        let scene_skip_set = self.rt.config_value(SCENE_SKIP_PATH, 0) == 1;
        match self.state {
            State::Text => {
                // The skip of read text runs from each message on while
                // it is set.
                self.ui.nanairo.right_skip = self.ui.skip;
                // Unread text ends the scene skip.
                restart = scene_skip_set && !self.rt.read_before;
            }
            State::Choice => {
                // A selection ends the scene skip.
                restart = scene_skip_set;
                // Skip all stays on through the selection only with the
                // keep-skip setting.
                let keep = self.rt.system.settings.keep_skip_after_choices;
                self.ui.nanairo.skip_all &= keep;
                self.ui.nanairo.right_skip = self.ui.skip;
            }
            State::Title => {
                self.ui.nanairo.skip_all = false;
                self.ui.nanairo.scene_skip = false;
                self.ui.nanairo.right_skip = false;
            }
            _ => {}
        }
        if restart {
            self.nanairo_scene_skip_restart()?;
        }
        self.nanairo_sync_bar();
        Ok(())
    }

    /// The end of a scene skip at unread text or at a selection: the skip
    /// ends and the game is saved where it stands and loaded again at once
    /// ([`SkipEnd::Restart`]). The screen is cut to black and the scene
    /// fades back in from the records with the window gone; then the
    /// message shows again, or the selection with the window empty.
    fn nanairo_scene_skip_restart(&mut self) -> Result<()> {
        self.nanairo_end_scene_skip();
        self.nanairo_restarted();
        let at_selection = self.state == State::Choice;
        if at_selection {
            self.rt.scene.text = None;
            self.rt.scene.speaker_name = None;
            self.ui.choices.clear();
        }
        self.rt.nanairo_restart(&mut self.vm);
        if !self.rt.load_running() {
            return Ok(());
        }
        // The load's last step shows the message again, and logs it.
        if !at_selection && self.log.pop().is_some() {
            self.logged = self.logged.saturating_sub(1);
        }
        self.run()
    }

    /// What every restart at the end of a scene skip does to the window:
    /// skip read text and auto are off, and a hidden window shows. The
    /// backlog keeps the lines the skip passed over.
    fn nanairo_restarted(&mut self) {
        self.ui.skip = false;
        self.ui.auto = false;
        self.ui.window_hidden = false;
        self.ui.nanairo.right_skip = false;
        self.base = None;
        self.frame = None;
    }

    /// No auto save is written when a selection comes up in a replay of
    /// the extras (H 69), or while the scene skip is set: the skip ends
    /// there and the program starts again from the selection, which then
    /// writes it.
    pub(crate) fn nanairo_no_auto_save_at_choice(&self) -> bool {
        self.is_nanairo()
            && (self.vm.var_h(REPLAY_VAR).int() != 0
                || self.rt.config_value(SCENE_SKIP_PATH, 0) == 1)
    }

    /// Yes in the box of the cancel in a replay marked 2 in H 69
    /// ([`Action::ReplayEnd`]): the settings in the window menu are
    /// enabled. The program would then start the script its table names
    /// for this case, and the table names none, so the message waits on.
    pub(crate) fn nanairo_replay_end(&mut self) {
        let g = self.vm.var_g(MENU_VAR).int();
        self.vm.set_g(MENU_VAR, g | MENU_SETTINGS);
        self.frame = None;
    }

    /// A selection was answered: with the scene skip set (button 9 at the
    /// selection) the scene skip starts.
    pub(crate) fn nanairo_choice_made(&mut self) {
        if self.is_nanairo() && self.rt.config_value(SCENE_SKIP_PATH, 0) == 1 {
            self.nanairo_start_scene_skip();
        }
    }

    fn nanairo_start_scene_skip(&mut self) {
        self.ui.nanairo.skip_all = true;
        self.ui.nanairo.scene_skip = true;
        self.rt.xml_set(SCENE_SKIP_PATH, 1);
        let g = self.vm.var_g(MENU_VAR).int();
        self.vm.set_g(MENU_VAR, g & !0xc);
        self.base = None;
        self.frame = None;
    }

    fn nanairo_end_scene_skip(&mut self) {
        self.ui.nanairo.skip_all = false;
        self.ui.nanairo.scene_skip = false;
        self.rt.xml_set(SCENE_SKIP_PATH, 0);
        self.base = None;
        self.frame = None;
    }

    /// Ends skip all text (and a scene skip, which runs on it).
    fn nanairo_end_skip_all(&mut self) {
        if self.ui.nanairo.scene_skip {
            self.nanairo_end_scene_skip();
        }
        self.ui.nanairo.skip_all = false;
        self.frame = None;
    }

    /// Turns the skip of read text off.
    fn nanairo_end_skip(&mut self) {
        self.ui.skip = false;
        self.ui.nanairo.right_skip = false;
        self.frame = None;
    }

    /// A press of a window button (by its shared id). A greyed button
    /// does nothing here.
    pub(crate) fn nanairo_press_bar(&mut self, bar_id: i32) -> Result<()> {
        let Some(i) = program_id(bar_id) else {
            return Ok(());
        };
        if greyed(&self.ui, i) {
            return Ok(());
        }
        // A press puts the balloon away.
        self.ui.nanairo.tip_off = Some(i);
        if let Some(file) = sound(i) {
            self.nanairo_sound(file);
        }
        use crate::games::doukyuusei::room::Sys;
        match i {
            id::SAVE => self.room_system(Sys::Save),
            id::LOAD => self.room_system(Sys::Load),
            id::QUICK_SAVE => self.save(crate::save::QUICK)?,
            id::QUICK_LOAD => {
                // The quick load turns the skip of read text off.
                self.nanairo_end_skip();
                self.load(crate::save::QUICK)?;
            }
            id::VOICE_LOOP => {
                let st = &mut self.rt.system.settings;
                st.voice_loop = !st.voice_loop;
                self.ui.loop_voice = st.voice_loop;
                self.flush_system();
            }
            id::HIDE => {
                self.ui.window_hidden = true;
                self.base = None;
            }
            id::AUTO => {
                self.ui.auto = !self.ui.auto;
                self.shown_ms = 0;
            }
            id::SKIP => {
                self.ui.skip = !self.ui.skip;
                self.ui.nanairo.right_skip = false;
            }
            id::SKIP_ALL => {
                if self.ui.nanairo.skip_all {
                    self.nanairo_end_skip_all();
                } else {
                    self.ui.nanairo.skip_all = true;
                }
            }
            id::SCENE_SKIP if self.state == State::Choice => {
                let on = self.rt.config_value(SCENE_SKIP_PATH, 0) == 1;
                self.rt.xml_set(SCENE_SKIP_PATH, (!on) as i32);
            }
            id::SCENE_SKIP => self.nanairo_start_scene_skip(),
            id::TITLE => self.ask(Action::Title)?,
            id::BACKLOG => self.room_system(Sys::Backlog),
            _ => self.room_system(Sys::Settings),
        }
        self.nanairo_sync_bar();
        self.frame = None;
        Ok(())
    }

    /// A click on the text (also Enter off the buttons and the wheel
    /// turned down): skip all text ends, or the skip of read text while it
    /// runs over read text, and the message goes on.
    pub(crate) fn nanairo_text_click(&mut self) -> Result<()> {
        if self.ui.window_hidden {
            self.ui.window_hidden = false;
            self.base = None;
            self.frame = None;
            return Ok(());
        }
        if self.ui.nanairo.skip_all {
            self.nanairo_end_skip_all();
        } else if self.ui.nanairo.right_skip && self.rt.read_before {
            self.nanairo_end_skip();
        }
        self.advance()
    }

    /// The cancel of the message window (right click, Escape, Delete,
    /// keypad 0). Returns whether the message window took it.
    pub(crate) fn nanairo_cancel(&mut self) -> Result<bool> {
        if !self.nanairo_window_up() {
            return Ok(false);
        }
        self.frame = None;
        // A running skip stops first.
        if self.ui.nanairo.skip_all {
            self.nanairo_end_skip_all();
            return Ok(true);
        }
        if self.ui.nanairo.right_skip && self.rt.read_before {
            self.nanairo_end_skip();
            return Ok(true);
        }
        if self.ui.window_hidden {
            self.ui.window_hidden = false;
            self.base = None;
            return Ok(true);
        }
        // In a replay from the scene list: the question about going back
        // to it. The program has a second case, 2, with a box of its own
        // (the question of the load, no script to go to); the scripts
        // never set it.
        match self.vm.var_h(REPLAY_VAR).int() {
            0 => {}
            1 => {
                self.ask(Action::ReplayReturn)?;
                return Ok(true);
            }
            2 => {
                self.ask(Action::ReplayEnd)?;
                return Ok(true);
            }
            v => {
                self.rt.note_unhandled(format!("cancel in replay {v}"));
                return Ok(true);
            }
        }
        use crate::games::doukyuusei::room::Sys;
        match self.rt.system.settings.right_click {
            RightClick::HideWindow => {
                self.ui.window_hidden = true;
                self.base = None;
            }
            RightClick::Settings => self.room_system(Sys::Settings),
            RightClick::Skip => {
                if self.ui.skip {
                    self.nanairo_end_skip();
                } else {
                    // The skip starts and the message goes on at once.
                    self.ui.skip = true;
                    self.ui.nanairo.right_skip = true;
                    self.advance()?;
                }
            }
            RightClick::Auto => {
                self.ui.auto = !self.ui.auto;
                self.shown_ms = 0;
            }
            // Load and save fall back to the settings when they cannot
            // be used.
            RightClick::Load if self.ui.has_saves => self.room_system(Sys::Load),
            RightClick::Save if self.ui.nanairo.replay == 0 => self.room_system(Sys::Save),
            RightClick::Load | RightClick::Save => self.room_system(Sys::Settings),
        }
        Ok(true)
    }

    /// Enter and keypad Enter on the message window: a press of the
    /// button under the pointer, else a click on the text. Returns whether
    /// the message window took it.
    pub(crate) fn nanairo_enter(&mut self) -> Result<bool> {
        if !self.nanairo_window_up() {
            return Ok(false);
        }
        match self.ui.hover {
            Some(b @ Button::Bar(_)) => self.press(b)?,
            _ => self.nanairo_text_click()?,
        }
        Ok(true)
    }

    /// Backspace on the message window: shows a hidden window, else opens
    /// the backlog (not while skip all text runs). Returns whether the
    /// message window took it.
    pub(crate) fn nanairo_backspace(&mut self) -> bool {
        if !self.nanairo_window_up() {
            return false;
        }
        if self.ui.window_hidden {
            self.ui.window_hidden = false;
            self.base = None;
            self.frame = None;
        } else if !self.ui.nanairo.skip_all && self.ui.has_log {
            self.room_system(crate::games::doukyuusei::room::Sys::Backlog);
        }
        true
    }

    /// The wheel on the message window: a turn ends skip all text; up
    /// opens the backlog, down is a click on the text. Returns whether the
    /// message window took it.
    pub(crate) fn nanairo_wheel(&mut self, up: bool) -> Result<bool> {
        if !self.nanairo_window_up() {
            return Ok(false);
        }
        if !up {
            self.nanairo_text_click()?;
        } else if self.ui.nanairo.skip_all {
            self.nanairo_end_skip_all();
        } else {
            self.room_system(crate::games::doukyuusei::room::Sys::Backlog);
        }
        Ok(true)
    }

    /// The space bar: nothing on this game's message window. Returns
    /// whether it was taken.
    pub(crate) fn nanairo_space(&self) -> bool {
        self.is_nanairo() && self.dialog.is_none() && self.screen.is_none()
    }

    /// The arrow keys on the message window: where the pointer goes
    /// (`Some(None)` when it stays). `None` when the window is not up.
    pub(crate) fn nanairo_arrow(&mut self, key: Arrow) -> Option<Option<(i32, i32)>> {
        if !self.nanairo_window_up() || self.ui.window_hidden {
            return None;
        }
        let at = match self.ui.hover {
            Some(Button::Bar(b)) => program_id(b),
            _ => None,
        };
        let to = match arrow(at, key) {
            Some(Move::To(i)) => self.layout.nanairo_bar().and_then(|b| b.middle(i)),
            Some(Move::Point(x, y)) => Some((x, y)),
            None => None,
        };
        if let Some((x, y)) = to {
            self.pointer_move(x, y);
            self.frame = None;
        }
        Some(to)
    }

    /// The skip of all text and the scene skip make the messages go on.
    pub(crate) fn nanairo_forced(&self) -> bool {
        self.ui.nanairo.skip_all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use silky_vm::Flow;

    fn ui() -> Ui {
        Ui {
            has_saves: true,
            has_quick: true,
            has_log: true,
            nanairo: BarState {
                read: true,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn greyed_ids(ui: &Ui) -> Vec<i32> {
        (0..=12).filter(|&i| greyed(ui, i)).collect()
    }

    #[test]
    fn ids_map_both_ways() {
        for i in 0..=12 {
            assert_eq!(program_id(bar_id(i)), Some(i));
        }
        assert_eq!(bar_id(id::SKIP_ALL), bar::SKIP_ALL);
        assert_eq!(bar_id(id::SCENE_SKIP), bar::SCENE_SKIP);
        assert_eq!(program_id(bar::PREVIOUS_CHOICE), None);
        assert_eq!(program_id(bar::NEXT_CHOICE), None);
    }

    #[test]
    fn nothing_greyed_on_read_text_with_saves() {
        assert!(greyed_ids(&ui()).is_empty());
    }

    #[test]
    fn skip_all_greys_every_other_button_but_not_at_a_selection() {
        let mut u = ui();
        u.nanairo.skip_all = true;
        let all_but_8: Vec<i32> = (0..=12).filter(|&i| i != 8).collect();
        assert_eq!(greyed_ids(&u), all_but_8);
        assert!(shown_on(&u, id::SKIP_ALL));
        u.nanairo.at_selection = true;
        // Only scene skip stays greyed, by its own rule.
        assert_eq!(greyed_ids(&u), vec![9]);
    }

    #[test]
    fn running_skip_of_read_text_greys_eleven_and_shows_skip_pressed() {
        let mut u = ui();
        u.nanairo.right_skip = true;
        assert_eq!(greyed_ids(&u), vec![0, 1, 2, 3, 4, 5, 6, 8, 9, 10, 11]);
        assert!(shown_on(&u, id::SKIP));
        // On unread text the rule is off (scene skip is still greyed).
        u.nanairo.read = false;
        assert_eq!(greyed_ids(&u), vec![9]);
    }

    #[test]
    fn per_button_greying() {
        let mut u = ui();
        u.nanairo.replay = 1;
        assert_eq!(greyed_ids(&u), vec![0, 1, 2, 3, 9]);
        let mut u = ui();
        u.has_saves = false;
        u.has_quick = false;
        assert_eq!(greyed_ids(&u), vec![1, 3]);
        let mut u = ui();
        u.has_quick = false;
        assert_eq!(greyed_ids(&u), vec![3]);
        let mut u = ui();
        u.has_log = false;
        assert_eq!(greyed_ids(&u), vec![11]);
        let mut u = ui();
        u.nanairo.read = false;
        assert_eq!(greyed_ids(&u), vec![9]);
    }

    #[test]
    fn auto_skip_and_loop_show_pressed_on_their_own() {
        let mut u = ui();
        u.auto = true;
        assert!(shown_on(&u, id::AUTO) && !shown_on(&u, id::SKIP));
        u.skip = true;
        assert!(shown_on(&u, id::AUTO) && shown_on(&u, id::SKIP));
        u.loop_voice = true;
        assert!(shown_on(&u, id::VOICE_LOOP));
        // Scene skip shows the setting only at a selection.
        u.nanairo.scene_skip_set = true;
        assert!(!shown_on(&u, id::SCENE_SKIP));
        u.nanairo.at_selection = true;
        assert!(shown_on(&u, id::SCENE_SKIP));
    }

    #[test]
    fn sounds() {
        for i in [0, 1, 5, 10, 11, 12] {
            assert_eq!(sound(i), Some("ses_001.wav"));
        }
        assert_eq!(sound(2), Some("ses_003.wav"));
        assert_eq!(sound(3), Some("ses_004.wav"));
        for i in [4, 6, 7, 8, 9] {
            assert_eq!(sound(i), None);
        }
    }

    #[test]
    fn arrows() {
        use Arrow::*;
        use Move::*;
        assert_eq!(arrow(None, Up), Some(To(2)));
        assert_eq!(arrow(None, Down), Some(To(2)));
        assert_eq!(arrow(None, Left), Some(To(5)));
        assert_eq!(arrow(None, Right), Some(To(0)));
        let up = [(6, 3), (7, 4), (8, 4), (9, 5), (10, 7), (11, 8), (12, 9)];
        for (from, to) in up {
            assert_eq!(arrow(Some(from), Up), Some(To(to)));
        }
        for from in 0..=5 {
            assert_eq!(arrow(Some(from), Up), None);
        }
        let down = [
            (0, 6),
            (1, 6),
            (2, 6),
            (3, 6),
            (4, 8),
            (5, 9),
            (6, 10),
            (7, 10),
            (8, 11),
            (9, 12),
        ];
        for (from, to) in down {
            assert_eq!(arrow(Some(from), Down), Some(To(to)));
        }
        for from in 10..=12 {
            assert_eq!(arrow(Some(from), Down), None);
        }
        for from in [0, 6, 10] {
            assert_eq!(arrow(Some(from), Left), Some(Point(1049, 653)));
        }
        assert_eq!(arrow(Some(3), Left), Some(To(2)));
        assert_eq!(arrow(Some(11), Left), Some(To(10)));
        for from in [5, 9, 12] {
            assert_eq!(arrow(Some(from), Right), None);
        }
        assert_eq!(arrow(Some(4), Right), Some(To(5)));
        assert_eq!(arrow(Some(6), Right), Some(To(7)));
    }

    #[test]
    fn defaults_keep_skip_and_auto_through_selections_and_loop_off() {
        let st = crate::system::Settings::for_title(silky_format::game::Title::Nanairo);
        assert!(st.keep_skip_after_choices && st.keep_auto_after_choices);
        assert!(!st.voice_loop);
    }

    /// A session of the game at its first message, or `None` without the
    /// game folder (`SILKY_NANAIRO`).
    fn session() -> Option<(Session, std::path::PathBuf)> {
        let folder = std::env::var("SILKY_NANAIRO").ok()?;
        let game = silky_format::game::Game::open(&folder).unwrap();
        let config = crate::host::Config {
            language: crate::assets::Language::Japanese,
            ..Default::default()
        };
        let mut s = Session::new(game, config, None, "start.mes").unwrap();
        let dir = std::env::temp_dir().join(format!(
            "silky-nanairo-bar-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        s.set_saves(crate::save::Saves::new(&dir));
        for _ in 0..10_000 {
            match s.state {
                State::Title => s.press(Button::Title(crate::ui::title::NEW_GAME)).unwrap(),
                State::Text if !s.log.is_empty() => break,
                State::Text => s.proceed().unwrap(),
                _ => {}
            }
            s.tick(100).unwrap();
        }
        assert!(!s.log.is_empty());
        s.tick(1).unwrap();
        Some((s, dir))
    }

    /// The middle of a button on the screen.
    fn middle(s: &Session, i: i32) -> (i32, i32) {
        s.layout.nanairo_bar().unwrap().middle(i).unwrap()
    }

    fn click(s: &mut Session, (x, y): (i32, i32)) {
        s.pointer_move(x, y);
        s.pointer_down(x, y).unwrap();
        s.pointer_up(x, y).unwrap();
    }

    #[test]
    fn auto_and_skip_read_do_not_turn_each_other_off() {
        let Some((mut s, _)) = session() else { return };
        s.press(Button::Bar(bar::AUTO)).unwrap();
        s.press(Button::Bar(bar::SKIP)).unwrap();
        assert!(s.ui.auto && s.ui.skip);
        s.press(Button::Bar(bar::AUTO)).unwrap();
        assert!(!s.ui.auto && s.ui.skip);
    }

    #[test]
    fn skip_all_runs_through_unread_text_and_ends_on_a_click() {
        let Some((mut s, _)) = session() else { return };
        s.press(Button::Bar(bar::SKIP_ALL)).unwrap();
        assert!(s.ui.nanairo.skip_all);
        // Every other button is greyed: none is under the pointer.
        let (x, y) = middle(&s, id::AUTO);
        assert_eq!(s.hit(x, y), None);
        let before = s.logged;
        for _ in 0..50 {
            s.tick(100).unwrap();
        }
        assert!(s.logged > before + 2, "skip all did not go on");
        assert!(s.ui.nanairo.skip_all);
        // A click on the text ends it and goes on.
        s.pointer_up(400, 650).unwrap();
        assert!(!s.ui.nanairo.skip_all);
        // A second press ends it too.
        s.press(Button::Bar(bar::SKIP_ALL)).unwrap();
        s.press(Button::Bar(bar::SKIP_ALL)).unwrap();
        assert!(!s.ui.nanairo.skip_all);
    }

    #[test]
    fn skip_all_ends_on_a_cancel_and_a_wheel_turn() {
        let Some((mut s, _)) = session() else { return };
        s.press(Button::Bar(bar::SKIP_ALL)).unwrap();
        s.escape().unwrap();
        assert!(!s.ui.nanairo.skip_all && !s.ui.window_hidden);
        s.press(Button::Bar(bar::SKIP_ALL)).unwrap();
        s.secondary_click().unwrap();
        assert!(!s.ui.nanairo.skip_all && !s.ui.window_hidden);
        s.press(Button::Bar(bar::SKIP_ALL)).unwrap();
        let logged = s.logged;
        s.wheel(false).unwrap();
        assert!(!s.ui.nanairo.skip_all);
        // Down is a click: the text goes on (or comes up whole).
        assert!(s.logged > logged || s.shown_chars.is_none());
        s.press(Button::Bar(bar::SKIP_ALL)).unwrap();
        s.wheel(true).unwrap();
        assert!(!s.ui.nanairo.skip_all && s.screen.is_none());
    }

    #[test]
    fn cancel_keys_do_the_right_click_action() {
        let Some((mut s, _)) = session() else { return };
        for key in 0..3 {
            match key {
                0 => s.escape().unwrap(),
                1 => s.delete_key().unwrap(),
                _ => s.numpad0().unwrap(),
            }
            assert!(s.ui.window_hidden, "key {key} did not hide the window");
            s.escape().unwrap();
            assert!(!s.ui.window_hidden);
        }
        // A click brings the hidden window back without going on.
        s.press(Button::Bar(bar::HIDE)).unwrap();
        let logged = s.logged;
        s.pointer_up(400, 300).unwrap();
        assert!(!s.ui.window_hidden && s.logged == logged);
    }

    #[test]
    fn the_skip_of_read_text_greys_the_bar_and_a_cancel_stops_it() {
        let Some((mut s, _)) = session() else { return };
        s.rt.read_before = true;
        s.press(Button::Bar(bar::SKIP)).unwrap();
        s.nanairo_after_run().unwrap();
        assert!(s.ui.nanairo.right_skip);
        assert!(greyed(&s.ui, id::SAVE) && !greyed(&s.ui, id::SKIP));
        // The scene skip is greyed and its press does nothing.
        assert!(greyed(&s.ui, id::SCENE_SKIP));
        s.press(Button::Bar(bar::SCENE_SKIP)).unwrap();
        assert!(!s.ui.nanairo.scene_skip && !s.ui.nanairo.skip_all);
        s.escape().unwrap();
        assert!(!s.ui.skip && !s.ui.nanairo.right_skip && !s.ui.window_hidden);
    }

    #[test]
    fn a_greyed_button_is_a_click_on_the_text() {
        let Some((mut s, _)) = session() else { return };
        assert!(!s.ui.has_quick);
        let at = middle(&s, id::QUICK_LOAD);
        assert_eq!(s.hit(at.0, at.1), None);
        let (logged, chars) = (s.logged, s.shown_chars);
        click(&mut s, at);
        assert!(s.logged > logged || s.shown_chars != chars);
    }

    #[test]
    fn quick_saves_stack_and_quick_load_turns_skip_off() {
        let Some((mut s, dir)) = session() else {
            return;
        };
        s.press(Button::Bar(bar::QUICK_SAVE)).unwrap();
        assert!(s.ui.has_quick && !greyed(&s.ui, id::QUICK_LOAD));
        s.press(Button::Bar(bar::QUICK_SAVE)).unwrap();
        let saves = crate::save::Saves::new(&dir);
        let quick = saves.list_kind(crate::save::Kind::Quick);
        assert_eq!(quick.len(), 2, "{quick:?}");
        assert!(quick.contains(&"quick".to_string()) && quick.contains(&"quick02".to_string()));
        s.ui.skip = true;
        s.press(Button::Bar(bar::QUICK_LOAD)).unwrap();
        assert!(!s.ui.skip);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn voice_loop_is_kept_in_the_settings() {
        let Some((mut s, _)) = session() else { return };
        s.press(Button::Bar(bar::LOOP_VOICE)).unwrap();
        assert!(s.ui.loop_voice && s.rt.system.settings.voice_loop);
        s.tick(1).unwrap();
        assert!(s.ui.loop_voice);
        s.press(Button::Bar(bar::LOOP_VOICE)).unwrap();
        assert!(!s.ui.loop_voice && !s.rt.system.settings.voice_loop);
    }

    #[test]
    fn scene_skip_covers_the_screen_and_ends_with_the_window_start() {
        let Some((mut s, _)) = session() else { return };
        // Greyed on unread text.
        s.rt.read_before = false;
        s.nanairo_sync_bar();
        assert!(greyed(&s.ui, id::SCENE_SKIP));
        s.rt.read_before = true;
        s.nanairo_sync_bar();
        s.vm.set_g(MENU_VAR, 0xf);
        s.press(Button::Bar(bar::SCENE_SKIP)).unwrap();
        assert!(s.ui.nanairo.scene_skip && s.ui.nanairo.skip_all);
        assert_eq!(s.rt.config_value(SCENE_SKIP_PATH, 0), 1);
        assert_eq!(s.vm.var_g(MENU_VAR).int(), 0x3);
        let skip = s.rt.assets.image(SKIP_PICTURE).unwrap();
        let f = s.frame().unwrap().rasterize();
        let at = ((360 * f.width + 640) * 4) as usize;
        let want = ((360 * skip.width + 640) * 4) as usize;
        assert_eq!(f.rgba[at..at + 3], skip.rgba[want..want + 3]);
        // The window's start ends it.
        let c = crate::games::Call {
            command: 27,
            sub: 0,
            args: Vec::new(),
        };
        let _ = s.rt.nanairo_game(&mut s.vm, &c);
        s.nanairo_after_run().unwrap();
        assert!(!s.ui.nanairo.scene_skip && !s.ui.nanairo.skip_all);
        assert_eq!(s.rt.config_value(SCENE_SKIP_PATH, 0), 0);
    }

    /// Starts the scene skip on read text.
    fn start_scene_skip(s: &mut Session) {
        s.rt.read_before = true;
        s.nanairo_sync_bar();
        s.press(Button::Bar(bar::SCENE_SKIP)).unwrap();
        assert!(s.ui.nanairo.scene_skip);
    }

    /// Runs the session until no load or transition is running.
    fn settle(s: &mut Session) {
        for _ in 0..200 {
            if matches!(s.state, State::Text | State::Choice) && !s.rt.load_running() {
                break;
            }
            s.tick(50).unwrap();
        }
    }

    #[test]
    fn scene_skip_end_at_unread_text_loads_the_game_where_it_stands() {
        let Some((mut s, dir)) = session() else {
            return;
        };
        s.press(Button::Bar(bar::QUICK_SAVE)).unwrap();
        s.ui.auto = true;
        start_scene_skip(&mut s);
        let text = s.rt.scene.text.clone();
        assert!(text.is_some());
        let logged = s.log.len();
        // The message is unread: the skip ends, and the game is saved and
        // loaded again at once: the screen is cut to black and the scene
        // comes back.
        s.rt.read_before = false;
        s.nanairo_after_run().unwrap();
        assert!(!s.ui.nanairo.scene_skip && !s.ui.nanairo.skip_all);
        assert_eq!(s.rt.config_value(SCENE_SKIP_PATH, 0), 0);
        assert!(s.rt.load_running(), "no load after the scene skip");
        assert_eq!(s.rt.scene.cover, Some(0));
        settle(&mut s);
        assert_eq!(s.state, State::Text);
        assert_eq!(s.rt.scene.text, text);
        // Auto is off; the quick save stays; the backlog keeps its lines
        // and holds the message once.
        assert!(!s.ui.auto && !s.ui.skip && s.ui.has_quick);
        assert_eq!(s.log.len(), logged);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scene_skip_end_at_a_selection_lands_on_the_selection() {
        let Some((mut s, dir)) = session() else {
            return;
        };
        s.ui.auto = true;
        start_scene_skip(&mut s);
        let logged = s.log.len();
        // A selection comes up while the skip is set: no auto save then.
        let options = vec!["a".to_string(), "b".to_string()];
        s.rt.choices = options.clone();
        s.ui.choices = options.clone();
        s.state = State::Choice;
        assert!(s.nanairo_no_auto_save_at_choice());
        s.nanairo_after_run().unwrap();
        assert!(!s.ui.nanairo.scene_skip);
        assert_eq!(s.rt.config_value(SCENE_SKIP_PATH, 0), 0);
        assert!(s.rt.load_running() && s.ui.choices.is_empty());
        settle(&mut s);
        // The selection itself comes back, with the window empty.
        assert_eq!(s.state, State::Choice);
        assert_eq!(s.ui.choices, options);
        assert!(s.rt.scene.text.is_none());
        assert!(!s.ui.auto && !s.ui.skip);
        assert_eq!(s.log.len(), logged);
        // Landing on it wrote the auto save.
        let saves = crate::save::Saves::new(&dir);
        assert_eq!(saves.list_kind(crate::save::Kind::Auto).len(), 1);
        assert!(!s.nanairo_no_auto_save_at_choice());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scene_skip_end_at_the_end_of_a_day_loads_and_goes_on() {
        let Some((mut s, _)) = session() else { return };
        start_scene_skip(&mut s);
        let c = crate::games::Call {
            command: 26,
            sub: 0,
            args: Vec::new(),
        };
        let flow = s.rt.nanairo_game(&mut s.vm, &c).unwrap().unwrap();
        // The load's cover comes up before the script goes on.
        assert!(matches!(flow, Flow::Yield), "{flow:?}");
        assert!(s.rt.load_running());
        assert_eq!(s.rt.config_value(SCENE_SKIP_PATH, 0), 0);
        s.nanairo_after_run().unwrap();
        assert!(!s.ui.nanairo.scene_skip && !s.ui.nanairo.skip_all);
        assert!(!s.ui.auto && !s.ui.skip && !s.log.is_empty());
        // With no message to show, the load's last step lets the script
        // go on.
        assert!(s.rt.scene.text.is_none());
        let flow =
            s.rt.nanairo_load_step(&mut s.vm, crate::games::nanairo::records::LoadStep::Message);
        assert!(matches!(flow, Flow::Continue));
        // Without a scene skip the end of a day goes on at once.
        s.rt.then = None;
        let flow = s.rt.nanairo_game(&mut s.vm, &c).unwrap().unwrap();
        assert!(matches!(flow, Flow::Continue));
        assert!(!s.rt.load_running());
    }

    #[test]
    fn the_cancel_in_a_replay_marked_two_asks_the_load_question() {
        let Some((mut s, _)) = session() else { return };
        s.rt.system.settings.confirm[crate::screens::question::LOAD] = true;
        s.vm.set_h(REPLAY_VAR, 2);
        s.vm.set_g(MENU_VAR, 0);
        s.escape().unwrap();
        let action = s.dialog.as_ref().map(|d| d.action.clone());
        assert_eq!(action, Some(Action::ReplayEnd));
        assert_eq!(
            super::super::dialog::question_row(&Action::ReplayEnd),
            Some(0)
        );
        // Yes enables the settings in the window menu; the message stays.
        let text = s.rt.scene.text.clone();
        let yes = (0..720)
            .step_by(4)
            .flat_map(|y| (0..1280).step_by(4).map(move |x| (x, y)))
            .find(|&(x, y)| s.hit(x, y) == Some(Button::Dialog(crate::screens::dialog_ids::YES)))
            .expect("no yes button");
        click(&mut s, yes);
        assert!(s.dialog.is_none());
        assert_eq!(s.vm.var_g(MENU_VAR).int() & MENU_SETTINGS, MENU_SETTINGS);
        assert_eq!(s.state, State::Text);
        assert_eq!(s.rt.scene.text, text);
    }

    #[test]
    fn scene_skip_at_a_selection_toggles_the_setting() {
        let Some((mut s, _)) = session() else { return };
        s.rt.read_before = true;
        s.state = State::Choice;
        s.nanairo_sync_bar();
        s.press(Button::Bar(bar::SCENE_SKIP)).unwrap();
        assert!(!s.ui.nanairo.scene_skip);
        assert!(shown_on(&s.ui, id::SCENE_SKIP));
        s.press(Button::Bar(bar::SCENE_SKIP)).unwrap();
        assert!(!shown_on(&s.ui, id::SCENE_SKIP));
        // Set again: the answer starts the scene skip.
        s.press(Button::Bar(bar::SCENE_SKIP)).unwrap();
        s.nanairo_choice_made();
        assert!(s.ui.nanairo.scene_skip);
    }

    #[test]
    fn keys_move_the_pointer_and_press_buttons() {
        let Some((mut s, _)) = session() else { return };
        s.ui.hover = None;
        let to = s.arrow(Arrow::Right).unwrap();
        assert_eq!(to, Some((866, 555)));
        assert_eq!(s.ui.hover, Some(Button::Bar(bar::SAVE)));
        assert_eq!(s.arrow(Arrow::Right).unwrap(), Some((945, 555)));
        // Load is greyed with no save: the pointer is on no button, so
        // down goes to quick save, and down again to auto; Enter presses
        // it.
        assert_eq!(s.ui.hover, None);
        assert_eq!(s.arrow(Arrow::Down).unwrap(), Some((1024, 555)));
        assert_eq!(s.arrow(Arrow::Down).unwrap(), Some(middle(&s, id::AUTO)));
        s.enter().unwrap();
        assert!(s.ui.auto);
        // Left from auto: out of the bar.
        assert_eq!(s.arrow(Arrow::Left).unwrap(), Some(LEFT_OUT));
        assert_eq!(s.ui.hover, None);
        // Space does nothing; Enter off the buttons goes on.
        let (logged, chars) = (s.logged, s.shown_chars);
        s.space().unwrap();
        assert!(s.logged == logged && s.shown_chars == chars);
        s.ui.auto = false;
        s.enter().unwrap();
        assert!(s.logged > logged || s.shown_chars != chars);
    }

    #[test]
    fn backspace_opens_the_backlog() {
        let Some((mut s, _)) = session() else { return };
        assert!(s.ui.has_log);
        s.backspace_key().unwrap();
        for _ in 0..100 {
            if s.screen.is_some() {
                break;
            }
            s.tick(16).unwrap();
        }
        assert!(matches!(s.screen, Some(crate::screens::Screen::Backlog(_))));
    }
}

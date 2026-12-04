//! なないろリンカネーション's window menu, its keys and the window's close
//! box, as the program has them.
//!
//! The menu is the program's menu resource 105 (see [`super::program`]):
//! four entries, the quit and title commands, the display modes and the
//! window settings, the skip, auto and fixed-window switches, and the
//! settings screen. Each command has a rule for when it is greyed or
//! checked, read when the menu opens. The quit, title and settings
//! commands only leave a request, which the game takes up when the scene
//! lets it; the others act at once.
//!
//! The window's close button and the quit key ask the same quit question
//! as the quit command. While a box is up they do nothing.
//!
//! The platform part (the native menu, the window's display mode and size)
//! is the player's: it asks [`Session::nanairo_menu_item`] for each
//! command's state, sends the chosen commands to
//! [`Session::nanairo_menu_command`] and carries out what
//! [`Session::nanairo_take_requests`] hands back.

use super::program::{MenuEntry, Program};
use crate::screens::Action;
use crate::session::{Session, State};
use crate::Result;

/// The program's command numbers.
pub mod command {
    pub const QUIT: u16 = 40001;
    pub const TITLE: u16 = 40002;
    /// Display mode 3: the window is minimised.
    pub const MINIMISE: u16 = 40003;
    /// Display mode 2: full screen.
    pub const FULL_SCREEN: u16 = 40004;
    /// Display mode 1: the window at its own size.
    pub const WINDOWED: u16 = 40005;
    pub const WINDOW_SETTINGS: u16 = 40006;
    pub const SKIP: u16 = 40007;
    pub const AUTO: u16 = 40008;
    pub const SETTINGS: u16 = 40009;
    /// The full screen switch of the key table (not in the menu): windowed
    /// to full screen and back.
    pub const SWITCH: u16 = 40011;
    pub const FIXED_WINDOW: u16 = 40026;
}

/// Variable G 55: bit 4 enables the title command, bit 8 the settings.
const MENU_VAR: usize = 55;

/// The window's display mode (the program numbers them 1, 2 and 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Display {
    /// 1: a window with the menu bar.
    #[default]
    Windowed,
    /// 2: the picture over the whole screen, with no menu bar.
    FullScreen,
    /// 3: minimised.
    Minimised,
}

/// What a menu command shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemState {
    pub enabled: bool,
    pub checked: bool,
}

/// What the player is to do with its window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Display(Display),
    /// The window's inner size in the windowed mode.
    WindowSize(u32, u32),
}

/// Requests left by commands until the scene lets the game take them up.
mod pending {
    pub const QUIT: u8 = 1;
    pub const SETTINGS: u8 = 2;
    pub const TITLE: u8 = 4;
}

/// The menu's part of the message window state.
#[derive(Debug, Clone, Default)]
pub struct MenuState {
    pub display: Display,
    /// The mode to go back to when the minimised window is shown again.
    pub before_minimised: Display,
    pending: u8,
    requests: Vec<Request>,
    /// The window's inner size and the largest the screen takes, as the
    /// player reports them.
    pub window_size: (u32, u32),
    pub largest: (u32, u32),
}

/// The menu of a program without a menu resource: the same entries and
/// commands, with no labels.
fn bare_menu() -> Vec<MenuEntry> {
    use command::*;
    let item = |id| MenuEntry::Item {
        id,
        label: String::new(),
    };
    let popup = |items| MenuEntry::Popup {
        label: String::new(),
        items,
    };
    vec![
        popup(vec![item(QUIT), item(TITLE)]),
        popup(vec![
            item(MINIMISE),
            item(FULL_SCREEN),
            item(WINDOWED),
            MenuEntry::Separator,
            item(WINDOW_SETTINGS),
        ]),
        popup(vec![
            item(SKIP),
            item(AUTO),
            MenuEntry::Separator,
            item(FIXED_WINDOW),
        ]),
        item(SETTINGS),
    ]
}

/// The command that switches to a display mode.
pub fn display_command(d: Display) -> u16 {
    match d {
        Display::Windowed => command::WINDOWED,
        Display::FullScreen => command::FULL_SCREEN,
        Display::Minimised => command::MINIMISE,
    }
}

/// Whether a command shows a check mark at times.
pub fn checkable(id: u16) -> bool {
    use command::*;
    matches!(
        id,
        MINIMISE | FULL_SCREEN | WINDOWED | SKIP | AUTO | FIXED_WINDOW
    )
}

impl Session {
    /// The program read from the game folder (なないろリンカネーション only).
    pub fn nanairo_program(&self) -> Option<&Program> {
        self.layout.nanairo_bar().map(|b| b.program())
    }

    /// The window title: the program's (string 101), else the game's name.
    /// `None` for other games.
    pub fn nanairo_window_title(&self) -> Option<String> {
        self.nanairo_program().map(|p| p.window_title())
    }

    /// The window menu: the program's, else the same commands without
    /// labels. `None` for other games, which have no menu.
    pub fn nanairo_menu(&self) -> Option<Vec<MenuEntry>> {
        let p = self.nanairo_program()?;
        Some(p.menu.clone().unwrap_or_else(bare_menu))
    }

    /// The command of a key in the program's key table (Windows virtual
    /// key code and modifiers).
    pub fn nanairo_key_command(&self, key: u16, alt: bool, ctrl: bool, shift: bool) -> Option<u16> {
        self.nanairo_program()?
            .command_of_key(key, alt, ctrl, shift)
    }

    /// A box is up: the quit question, the title question or any other.
    fn nanairo_box_up(&self) -> bool {
        self.dialog.is_some() || self.ui.nanairo.panel.is_some()
    }

    /// Whether a command is greyed and checked now.
    pub fn nanairo_menu_item(&self, id: u16) -> ItemState {
        use command::*;
        let g = self.vm.var_g(MENU_VAR).int();
        let m = &self.ui.nanairo.menu;
        let (enabled, checked) = match id {
            QUIT => (!self.nanairo_box_up(), false),
            TITLE => (g & 4 != 0, false),
            MINIMISE => (true, m.display == Display::Minimised),
            FULL_SCREEN => (true, m.display == Display::FullScreen),
            WINDOWED => (true, m.display == Display::Windowed),
            WINDOW_SETTINGS => (self.ui.nanairo.panel.is_none(), false),
            SKIP => (true, self.ui.skip),
            AUTO => (true, self.ui.auto),
            FIXED_WINDOW => (true, self.rt.system.settings.fixed_window),
            SETTINGS => (g & 8 != 0, false),
            _ => (false, false),
        };
        ItemState { enabled, checked }
    }

    /// A menu command (or a key of the key table). A greyed command does
    /// nothing.
    pub fn nanairo_menu_command(&mut self, id: u16) -> Result<()> {
        use command::*;
        if !self.is_nanairo() {
            return Ok(());
        }
        if id != SWITCH && !self.nanairo_menu_item(id).enabled {
            return Ok(());
        }
        self.frame = None;
        match id {
            QUIT => self.ui.nanairo.menu.pending |= pending::QUIT,
            TITLE => self.ui.nanairo.menu.pending |= pending::TITLE,
            SETTINGS => self.ui.nanairo.menu.pending |= pending::SETTINGS,
            MINIMISE => self.nanairo_set_display(Display::Minimised),
            FULL_SCREEN => self.nanairo_set_display(Display::FullScreen),
            WINDOWED => self.nanairo_set_display(Display::Windowed),
            SWITCH => match self.ui.nanairo.menu.display {
                Display::Windowed => self.nanairo_set_display(Display::FullScreen),
                Display::FullScreen => self.nanairo_set_display(Display::Windowed),
                Display::Minimised => {}
            },
            WINDOW_SETTINGS => self.nanairo_open_panel(),
            SKIP => {
                // The skip of read text, as the window button.
                self.ui.skip = !self.ui.skip;
                self.ui.nanairo.right_skip = false;
            }
            AUTO => {
                self.ui.auto = !self.ui.auto;
                self.shown_ms = 0;
            }
            FIXED_WINDOW => {
                let st = &mut self.rt.system.settings;
                st.fixed_window = !st.fixed_window;
                self.flush_system();
            }
            _ => {}
        }
        self.nanairo_menu_tick()?;
        self.nanairo_sync_bar();
        Ok(())
    }

    /// Switches the display mode; the player is asked to follow.
    fn nanairo_set_display(&mut self, d: Display) {
        let m = &mut self.ui.nanairo.menu;
        if d == Display::Minimised && m.display != Display::Minimised {
            m.before_minimised = m.display;
        }
        m.display = d;
        m.requests.push(Request::Display(d));
    }

    /// The player's window changed by itself (shown again after being
    /// minimised, or full screen left by the system).
    pub fn nanairo_display_changed(&mut self, d: Display) {
        self.ui.nanairo.menu.display = d;
    }

    /// The mode the window goes back to when it is shown again.
    pub fn nanairo_display(&self) -> (Display, Display) {
        let m = &self.ui.nanairo.menu;
        (m.display, m.before_minimised)
    }

    /// The player's window size and the largest one the screen takes (for
    /// the window settings).
    pub fn nanairo_set_window_size(&mut self, current: (u32, u32), largest: (u32, u32)) {
        let m = &mut self.ui.nanairo.menu;
        m.window_size = current;
        m.largest = largest;
    }

    /// What the player is to do with its window.
    pub fn nanairo_take_requests(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.ui.nanairo.menu.requests)
    }

    pub(crate) fn nanairo_push_request(&mut self, r: Request) {
        self.ui.nanairo.menu.requests.push(r);
    }

    /// Takes up the requests the scene lets the game take: the quit
    /// question when no box is up, the title question and the settings
    /// screen while a message or a selection waits with nothing over it.
    pub(crate) fn nanairo_menu_tick(&mut self) -> Result<()> {
        if !self.is_nanairo() || self.ui.nanairo.menu.pending == 0 {
            return Ok(());
        }
        let free = self.dialog.is_none() && self.ui.nanairo.panel.is_none();
        let p = self.ui.nanairo.menu.pending;
        if p & pending::QUIT != 0 && free {
            self.ui.nanairo.menu.pending &= !pending::QUIT;
            self.ask(Action::Quit)?;
            return Ok(());
        }
        let scene = free
            && self.screen.is_none()
            && self.veil.is_none()
            && matches!(self.state, State::Text | State::Choice);
        if p & pending::TITLE != 0 && scene {
            self.ui.nanairo.menu.pending &= !pending::TITLE;
            self.ask(Action::Title)?;
        } else if p & pending::SETTINGS != 0 && scene {
            self.ui.nanairo.menu.pending &= !pending::SETTINGS;
            self.room_system(crate::games::doukyuusei::room::Sys::Settings);
        }
        Ok(())
    }

    /// The window's close button (and the system's close key). For this
    /// game it asks the quit question, and does nothing while a box is up;
    /// other games close at once. Returns whether the player is to close
    /// now.
    pub fn close_requested(&mut self) -> Result<bool> {
        if !self.is_nanairo() {
            return Ok(true);
        }
        if self.nanairo_box_up() {
            return Ok(false);
        }
        self.ui.nanairo.menu.pending |= pending::QUIT;
        self.nanairo_menu_tick()?;
        Ok(self.state == State::Ended)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Button;

    /// A session at the first message, or `None` without the game folder.
    fn session() -> Option<Session> {
        let folder = std::env::var("SILKY_NANAIRO").ok()?;
        let game = silky_format::game::Game::open(&folder).unwrap();
        let config = crate::host::Config {
            language: crate::assets::Language::Japanese,
            ..Default::default()
        };
        let mut s = Session::new(game, config, None, "start.mes").unwrap();
        for _ in 0..10_000 {
            match s.state {
                State::Title => s.press(Button::Title(crate::ui::title::NEW_GAME)).unwrap(),
                State::Text if !s.log.is_empty() => break,
                State::Text => s.proceed().unwrap(),
                _ => {}
            }
            s.tick(100).unwrap();
        }
        s.tick(1).unwrap();
        Some(s)
    }

    /// Clicks a button of the box that is up.
    fn answer(s: &mut Session, id: i32) {
        let want = Some(Button::Dialog(id));
        let at = (0..720)
            .step_by(4)
            .flat_map(|y| (0..1280).step_by(4).map(move |x| (x, y)))
            .find(|&(x, y)| s.hit(x, y) == want)
            .expect("box button");
        s.pointer_move(at.0, at.1);
        s.pointer_down(at.0, at.1).unwrap();
        s.pointer_up(at.0, at.1).unwrap();
    }

    #[test]
    fn bare_menu_has_every_command() {
        let p = Program {
            menu: Some(bare_menu()),
            ..Default::default()
        };
        for id in [
            40001, 40002, 40003, 40004, 40005, 40006, 40007, 40008, 40026, 40009,
        ] {
            assert_eq!(p.label(id), Some(""), "{id}");
        }
        assert!(checkable(command::FIXED_WINDOW) && !checkable(command::QUIT));
    }

    #[test]
    fn grey_and_check_rules() {
        let Some(mut s) = session() else { return };
        use command::*;
        s.vm.set_g(MENU_VAR, 0);
        assert!(!s.nanairo_menu_item(TITLE).enabled);
        assert!(!s.nanairo_menu_item(SETTINGS).enabled);
        s.vm.set_g(MENU_VAR, 4);
        assert!(s.nanairo_menu_item(TITLE).enabled);
        assert!(!s.nanairo_menu_item(SETTINGS).enabled);
        s.vm.set_g(MENU_VAR, 8);
        assert!(!s.nanairo_menu_item(TITLE).enabled);
        assert!(s.nanairo_menu_item(SETTINGS).enabled);
        // One display mode is checked.
        assert!(s.nanairo_menu_item(WINDOWED).checked);
        assert!(!s.nanairo_menu_item(FULL_SCREEN).checked);
        // The fixed window is checked in a new install.
        assert!(s.nanairo_menu_item(FIXED_WINDOW).checked);
        // Skip and auto follow the switches.
        assert!(!s.nanairo_menu_item(SKIP).checked);
        s.nanairo_menu_command(SKIP).unwrap();
        assert!(s.ui.skip && s.nanairo_menu_item(SKIP).checked);
        s.nanairo_menu_command(AUTO).unwrap();
        assert!(s.ui.auto && s.ui.skip && s.nanairo_menu_item(AUTO).checked);
        s.nanairo_menu_command(SKIP).unwrap();
        s.nanairo_menu_command(AUTO).unwrap();
        assert!(!s.ui.skip && !s.ui.auto);
        // A box greys quit.
        assert!(s.nanairo_menu_item(QUIT).enabled);
        s.ask(Action::Title).unwrap();
        assert!(!s.nanairo_menu_item(QUIT).enabled);
    }

    #[test]
    fn display_modes_and_the_switch_key() {
        let Some(mut s) = session() else { return };
        use command::*;
        assert_eq!(
            s.nanairo_key_command(0x0d, true, false, false),
            Some(SWITCH)
        );
        s.nanairo_menu_command(SWITCH).unwrap();
        assert!(s.nanairo_menu_item(FULL_SCREEN).checked);
        s.nanairo_menu_command(SWITCH).unwrap();
        assert!(s.nanairo_menu_item(WINDOWED).checked);
        s.nanairo_menu_command(MINIMISE).unwrap();
        assert!(s.nanairo_menu_item(MINIMISE).checked);
        // Minimised, the switch does nothing.
        s.nanairo_menu_command(SWITCH).unwrap();
        assert_eq!(
            s.nanairo_take_requests(),
            vec![
                Request::Display(Display::FullScreen),
                Request::Display(Display::Windowed),
                Request::Display(Display::Minimised),
            ]
        );
        assert_eq!(s.nanairo_display(), (Display::Minimised, Display::Windowed));
        s.nanairo_display_changed(Display::Windowed);
        assert!(s.nanairo_menu_item(WINDOWED).checked);
    }

    #[test]
    fn quit_asks_and_the_close_box_does_nothing_while_a_box_is_up() {
        let Some(mut s) = session() else { return };
        // The close button asks the quit question.
        assert!(!s.close_requested().unwrap());
        assert_eq!(
            s.dialog.as_ref().map(|d| d.action.clone()),
            Some(Action::Quit)
        );
        // Again while it is up: nothing.
        assert!(!s.close_requested().unwrap());
        // No: the game goes on.
        answer(&mut s, crate::screens::dialog_ids::NO);
        assert!(s.dialog.is_none() && s.state != State::Ended);
        // The quit key is the quit command; yes ends the game.
        assert_eq!(
            s.nanairo_key_command(0x73, true, false, false),
            Some(command::QUIT)
        );
        s.nanairo_menu_command(command::QUIT).unwrap();
        assert_eq!(
            s.dialog.as_ref().map(|d| d.action.clone()),
            Some(Action::Quit)
        );
        answer(&mut s, crate::screens::dialog_ids::YES);
        assert_eq!(s.state, State::Ended);
    }

    #[test]
    fn title_box_blocks_the_close_and_title_waits_for_the_scene() {
        let Some(mut s) = session() else { return };
        s.vm.set_g(MENU_VAR, 0xc);
        s.nanairo_menu_command(command::TITLE).unwrap();
        assert_eq!(
            s.dialog.as_ref().map(|d| d.action.clone()),
            Some(Action::Title)
        );
        assert!(!s.close_requested().unwrap());
        assert_eq!(
            s.dialog.as_ref().map(|d| d.action.clone()),
            Some(Action::Title)
        );
        answer(&mut s, crate::screens::dialog_ids::NO);
        assert!(s.dialog.is_none());
        // The settings command opens the settings screen.
        s.nanairo_menu_command(command::SETTINGS).unwrap();
        for _ in 0..100 {
            if s.screen.is_some() {
                break;
            }
            s.tick(16).unwrap();
        }
        assert!(s.screen.is_some());
    }

    #[test]
    fn fixed_window_is_kept_in_the_settings() {
        let Some(mut s) = session() else { return };
        s.nanairo_menu_command(command::FIXED_WINDOW).unwrap();
        assert!(!s.rt.system.settings.fixed_window);
        assert!(!s.nanairo_menu_item(command::FIXED_WINDOW).checked);
    }
}

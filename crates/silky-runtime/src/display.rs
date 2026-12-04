//! The window's display mode (windowed, full screen, minimised), for the
//! games whose program sets it: なないろリンカネーション from its window
//! menu and keys, きまぐれテンプテーション from the mode kept from the last
//! run.
//!
//! The game keeps the mode it asked for; the player carries out what
//! [`Session::take_window_requests`] hands back and reports a change the
//! system made with [`Session::display_changed`].

use crate::session::Session;

/// The window's display mode (the programs number them 1, 2 and 3).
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

/// What the player is to do with its window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Display(Display),
    /// The window's inner size in the windowed mode.
    WindowSize(u32, u32),
}

impl Session {
    /// What the player is to do with its window.
    pub fn take_window_requests(&mut self) -> Vec<Request> {
        if self.is_nanairo() {
            return self.nanairo_take_requests();
        }
        self.k1_take_window_requests()
    }

    /// The display mode the game is in, and the one to go back to when
    /// the minimised window is shown again.
    pub fn display(&self) -> (Display, Display) {
        if self.is_nanairo() {
            return self.nanairo_display();
        }
        (self.k1_display(), Display::Windowed)
    }

    /// The player's window changed by itself (shown again after being
    /// minimised, or full screen left or entered by the system).
    pub fn display_changed(&mut self, d: Display) {
        if self.is_nanairo() {
            return self.nanairo_display_changed(d);
        }
        self.k1_display_changed(d);
    }
}

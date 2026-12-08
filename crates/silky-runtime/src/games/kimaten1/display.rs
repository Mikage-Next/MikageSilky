//! きまぐれテンプテーション: full screen or a window.
//!
//! The program keeps the window's mode in `/Screen/Status` (1 windowed,
//! 2 full screen, 3 minimised), written whenever the mode changes. At
//! start-up it goes full screen when the kept value is 2 and stays in a
//! window otherwise (minimised included). The game's settings screen has
//! no choice for it; the program changes it from its window menu and
//! Alt+Enter, which our player does not have, so here only the system's
//! own full screen switch changes it.

use crate::display::{Display, Request};
use crate::session::Session;

/// The mode the game is in and what the player is still to do.
#[derive(Debug, Clone, Default)]
pub struct DisplayState {
    mode: Display,
    requests: Vec<Request>,
}

/// The mode the game starts in, from the kept full screen flag.
pub fn start_mode(full_screen: bool) -> Display {
    if full_screen {
        Display::FullScreen
    } else {
        Display::Windowed
    }
}

impl Session {
    /// The settings were read: the window goes full screen if it was so
    /// when it last changed.
    pub(crate) fn k1_display_start(&mut self) {
        if !self.layout.is_kimaten1() {
            return;
        }
        let d = start_mode(self.rt.system.settings.full_screen);
        self.k1_display.requests.clear();
        if d != Display::Windowed {
            self.k1_display.requests.push(Request::Display(d));
        }
    }

    /// What the player is to do with its window; the mode is the asked
    /// one from now on.
    pub(crate) fn k1_take_window_requests(&mut self) -> Vec<Request> {
        let out = std::mem::take(&mut self.k1_display.requests);
        for r in &out {
            if let Request::Display(d) = r {
                self.k1_display.mode = *d;
            }
        }
        out
    }

    pub(crate) fn k1_display(&self) -> Display {
        self.k1_display.mode
    }

    /// The window changed by itself: the new mode is kept for the next
    /// run (only full screen counts there).
    pub(crate) fn k1_display_changed(&mut self, d: Display) {
        if !self.layout.is_kimaten1() {
            return;
        }
        self.k1_display.mode = d;
        let full = d == Display::FullScreen;
        let st = &mut self.rt.system.settings;
        if st.full_screen != full {
            st.full_screen = full;
            self.rt.system_changed = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_full_screen_is_taken_up_at_start() {
        assert_eq!(start_mode(true), Display::FullScreen);
        assert_eq!(start_mode(false), Display::Windowed);
    }
}

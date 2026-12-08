//! なないろリンカネーション: the session's parts that only this game uses.

use crate::session::Session;

impl Session {
    /// One of the game's own CG, scene or music screens is up with
    /// nothing over it.
    pub(crate) fn nanairo_mode_up(&self) -> bool {
        self.dialog.is_none()
            && self.screen.is_none()
            && self.veil.is_none()
            && self.ui.k1.as_ref().is_some_and(|s| s.is_nanairo_mode())
    }

    /// While the message window fades away: how opaque its parts are (the
    /// window buttons fade with the band and the face window).
    pub(crate) fn nanairo_window_fade(&self) -> Option<f32> {
        super::effects::window_fading(&self.rt.scene.effects).map(|a| a as f32 / 255.0)
    }

    /// Ctrl is held down and the scripts allow it (bit 0x4000 of global
    /// 55 turns it off). While it is, the text of a message is drawn at
    /// once, its voice is not started, a hidden window shows again, and
    /// the message goes on as soon as it waits, the way it does while all
    /// text is skipped: the original tests the key on every pass of the
    /// message's wait and answers it like a click, with no wait for the
    /// voice, the auto speed or a time of its own.
    pub(crate) fn nanairo_ctrl(&self) -> bool {
        self.ctrl_held
            && self.rt.assets.game().title == silky_format::game::Title::Nanairo
            && self.vm.var_g(55).int() & super::keys::NO_CTRL == 0
    }

    /// Held Ctrl at a message whose window is hidden: the window shows.
    pub(crate) fn nanairo_ctrl_shows_window(&mut self) {
        if self.ui.window_hidden && self.nanairo_ctrl() {
            self.ui.window_hidden = false;
            self.base = None;
            self.frame = None;
        }
    }

    /// A full-screen movie ended, by running out or by a click: its last
    /// picture stays on the screen as it is, with no fade, until something
    /// is copied onto the screen (see [`super::video::leave_screen`]).
    pub(crate) fn nanairo_movie_ended(&mut self, movie: &crate::movie::Movie) {
        if self.rt.assets.game().title != silky_format::game::Title::Nanairo {
            return;
        }
        let image = silky_format::akb::Image {
            width: movie.width,
            height: movie.height,
            rgba: movie.rgba.clone(),
        };
        self.rt
            .assets
            .keep_image(super::video::LAST_FRAME, std::sync::Arc::new(image));
        super::video::leave_screen(&mut self.rt.scene.effects);
        self.base = None;
        self.frame = None;
    }
}

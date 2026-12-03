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
}

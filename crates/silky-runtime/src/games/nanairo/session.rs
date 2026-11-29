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
}

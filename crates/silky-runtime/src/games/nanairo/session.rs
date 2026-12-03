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

    /// While Ctrl is held a message goes on by itself once its text is up
    /// and [`super::keys::CTRL_ADVANCE_MS`] have passed.
    pub(crate) fn nanairo_ctrl_advance_ms(&self) -> Option<u64> {
        let nanairo = self.rt.assets.game().title == silky_format::game::Title::Nanairo;
        (self.ctrl_held && nanairo).then(|| self.reveal_ms().max(super::keys::CTRL_ADVANCE_MS))
    }
}

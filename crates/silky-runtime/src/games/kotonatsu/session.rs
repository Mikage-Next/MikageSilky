//! 言の葉舞い散る夏の風鈴: the session's parts that only this game uses.

use silky_format::game::Title as Game;

use super::title::{self, Title};
use crate::games::apeiria::keys::Arrow;
use crate::session::Session;
use crate::ui::title::EXTRAS;

impl Session {
    /// The script put the title menu up.
    pub(crate) fn koto_title_opened(&mut self) {
        if self.rt.assets.game().title != Game::Kotonatsu {
            return;
        }
        let vm = &self.vm;
        self.ui.koto = Some(Title::new(
            self.ui.clock,
            self.rt.k1_title_extras,
            |i| vm.var_b(i),
            &self.rt.assets,
        ));
        self.ui.hover = None;
    }

    /// Whether this game's title menu is what takes input.
    pub(crate) fn koto_title_up(&self) -> bool {
        self.ui.title.is_some()
            && self.ui.koto.is_some()
            && self.screen.is_none()
            && self.dialog.is_none()
    }

    /// The leaves drift and the menu moves; once it stands still the
    /// button under the pointer lights.
    pub(crate) fn koto_title_tick(&mut self, before: u64) {
        if self.ui.title.is_none() {
            return;
        }
        let clock = self.ui.clock;
        let Some(k) = &mut self.ui.koto else {
            return;
        };
        if k.revealed(clock) {
            self.vm.set_var_b(title::GRADUATION_SHOWN, 1);
        }
        let moved = k.advance(clock);
        let settled = k.busy(before) && !k.busy(clock);
        if moved || k.busy(before) {
            self.frame = None;
        }
        if settled && self.koto_title_up() {
            let (x, y) = self.ui.pointer;
            self.pointer_move(x, y);
        }
    }

    /// A click on a title button. Returns whether that was all of it: a
    /// greyed button does nothing, おまけ opens or closes its list; the rest
    /// go on as in the other games.
    pub(crate) fn koto_title_press(&mut self, entry: usize) -> bool {
        let Some(k) = &self.ui.koto else {
            return false;
        };
        if !k.enabled(&self.ui, entry) {
            return true;
        }
        // A missing sound only leaves the click silent.
        let _ = self.rt.play_sound(title::OK_SOUND);
        if entry != EXTRAS {
            return false;
        }
        if let Some(k) = &mut self.ui.koto {
            k.toggle(self.ui.clock);
        }
        self.ui.hover = None;
        self.frame = None;
        true
    }

    /// The secondary click or Escape: closes the list of extras. Returns
    /// whether the menu took it.
    pub(crate) fn koto_title_cancel(&mut self) -> bool {
        if !self.koto_title_up() {
            return false;
        }
        let clock = self.ui.clock;
        let Some(k) = &mut self.ui.koto else {
            return false;
        };
        if k.busy(clock) {
            return true;
        }
        if !k.list_open(clock) {
            return false;
        }
        k.toggle(clock);
        let _ = self.rt.play_sound(title::CANCEL_SOUND);
        self.ui.hover = None;
        self.frame = None;
        true
    }

    /// A cancel leaves the extras.
    pub(crate) fn koto_left_extras(&mut self) {
        let _ = self.rt.play_sound(title::CANCEL_SOUND);
        if let Some(k) = &mut self.ui.koto {
            k.scene_page = 0;
        }
    }

    /// An arrow key on the title: the new place of the pointer.
    #[allow(clippy::option_option)]
    pub(crate) fn koto_title_arrow(&mut self, key: Arrow) -> Option<Option<(i32, i32)>> {
        if !self.koto_title_up() {
            return None;
        }
        let to = self.ui.koto.as_ref()?.arrow(&self.ui, key);
        if let Some((x, y)) = to {
            self.pointer_move(x, y);
        }
        Some(to)
    }
}

//! 缶詰少女ノ終末世界: the session's parts that only this game uses.

use silky_format::game::Title as Game;

use super::title::{self, Title};
use crate::games::apeiria::keys::Arrow;
use crate::session::Session;
use crate::ui::title::{BACK, EXTRAS};

impl Session {
    /// The script put the title menu up.
    pub(crate) fn kano_title_opened(&mut self) {
        if self.rt.assets.game().title != Game::Kanoseka {
            return;
        }
        self.ui.kano = Some(Title::new(self.ui.clock, self.rt.k1_title_extras));
        self.ui.hover = None;
    }

    /// Whether this game's title menu is what takes input.
    pub(crate) fn kano_title_up(&self) -> bool {
        self.ui.title.is_some()
            && self.ui.kano.is_some()
            && self.screen.is_none()
            && self.dialog.is_none()
    }

    /// The rows drop and fall.
    pub(crate) fn kano_title_tick(&mut self) {
        if self.ui.title.is_none() {
            return;
        }
        let clock = self.ui.clock;
        if self.ui.kano.as_mut().is_some_and(|k| k.advance(clock)) {
            self.frame = None;
        }
    }

    /// Changes rows. The menu looks where the pointer is by itself: what of
    /// the new row lies under it lights up without the pointer moving.
    fn kano_toggle(&mut self, pressed: bool) {
        let clock = self.ui.clock;
        if let Some(k) = &mut self.ui.kano {
            k.toggle(clock, pressed);
        }
        let (x, y) = self.ui.pointer;
        self.ui.hover = self.hit(x, y);
        self.frame = None;
    }

    /// A click on a title button. Returns whether that was all of it: a
    /// greyed button does nothing, おまけ and 戻る change rows; the rest go on
    /// as in the other games.
    pub(crate) fn kano_title_press(&mut self, entry: usize) -> bool {
        if self.ui.kano.is_none() {
            return false;
        }
        // A missing sound only leaves the click silent.
        let _ = self.rt.play_sound(title::OK_SOUND);
        if entry != EXTRAS && entry != BACK {
            return false;
        }
        self.kano_toggle(entry == BACK);
        true
    }

    /// The secondary click or Escape: back from the extras to the main row.
    /// Returns whether the menu took it.
    pub(crate) fn kano_title_cancel(&mut self) -> bool {
        if !self.kano_title_up() || !self.ui.kano.as_ref().is_some_and(Title::extras) {
            return false;
        }
        let _ = self.rt.play_sound(title::CANCEL_SOUND);
        self.kano_toggle(false);
        true
    }

    /// The page the scene mode comes back to.
    pub(crate) fn kano_scene_page(&mut self, page: usize) {
        if let Some(k) = &mut self.ui.kano {
            k.scene_page = page;
        }
    }

    /// An arrow key on the title: the new place of the pointer.
    #[allow(clippy::option_option)]
    pub(crate) fn kano_title_arrow(&mut self, key: Arrow) -> Option<Option<(i32, i32)>> {
        if !self.kano_title_up() {
            return None;
        }
        let to = self.ui.kano.as_ref()?.arrow(&self.ui, key);
        if let Some((x, y)) = to {
            self.pointer_move(x, y);
        }
        Some(to)
    }
}

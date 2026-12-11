//! きまぐれテンプテーション: the session's parts that only this game uses.

use crate::games::apeiria::REPLAY_VAR;
use crate::games::kimaten1::replay::{self, ReplayConfirm};
use crate::session::{Session, State};

use crate::ui::{bar, Button};
use crate::Result;

/// The variable of a second lock on saving and loading (H 70). No script
/// writes it, so it stays 0.
pub(crate) const LOCK_VAR: usize = 70;

impl Session {
    /// A right click on a screen that goes by the right-click setting:
    /// buttons put away come back first; during a replay nothing else
    /// happens; then the setting decides.
    pub(crate) fn k1_right_click(&mut self) -> Result<()> {
        use crate::games::kimaten1::Click;
        let mode = self.rt.k1_system_mode();
        let Some(s) = self.ui.k1_menu.as_mut().or(self.ui.k1.as_mut()) else {
            return Ok(());
        };
        if s.hidden() || mode == 0 {
            // The screen hides its buttons, or brings them back.
            let click = s.cancel();
            return self.k1_answer(click);
        }
        // The screens of a replay ignore it; the message asks (see
        // `k1_replay_ask`).
        if self.ui.k1_replay {
            return Ok(());
        }
        let bar_click = |id| Click::Bar(id);
        match mode {
            1 => {
                self.press(Button::Bar(bar::AUTO))?;
                let on = self.ui.auto as i32;
                self.rt.xml_set("/Config/AutoRead", on);
            }
            2 => self.k1_answer(bar_click(bar::CONFIG))?,
            3 => self.k1_read_skip_flip(),
            4 if self.ui.has_saves => self.k1_answer(bar_click(bar::LOAD))?,
            4 => self.k1_answer(bar_click(bar::CONFIG))?,
            5 => self.k1_answer(bar_click(bar::SAVE))?,
            _ => {}
        }
        Ok(())
    }

    /// A right click or Escape at the message of a scene replay asks
    /// whether to return to the scene list (a hook for the message wait's
    /// right click). Read skip, auto read, skipping or a hidden window is
    /// dealt with first, and asks nothing. Returns whether it was taken.
    /// With the question turned off by its tick box, the replay ends at
    /// once.
    pub(crate) fn k1_replay_ask(&mut self) -> Result<bool> {
        if !self.layout.is_kimaten1()
            || self.state != State::Text
            || self.dialog.is_some()
            || self.screen.is_some()
            || self.ui.k1_menu.is_some()
            || self.vm.var_h(REPLAY_VAR).int() != 1
        {
            return Ok(false);
        }
        // Read skip, auto read or skipping goes off first, or a hidden
        // window comes back, and nothing is asked then.
        if self.k1_modes_off() {
            self.frame = None;
            return Ok(true);
        }
        if self.ui.window_hidden {
            self.ui.window_hidden = false;
            self.frame = None;
            self.base = None;
            return Ok(true);
        }
        let asked = self.rt.k1_dialog_asked(replay::DIALOG);
        if !asked {
            self.leave_replay()?;
            return Ok(true);
        }
        let areas = self
            .rt
            .assets
            .data("DIALOG.AREA")
            .ok()
            .and_then(|d| silky_format::area::parse(&d).ok())
            .unwrap_or_default();
        self.ui.k1_menu = Some(crate::games::kimaten1::Screen::ReplayConfirm(
            ReplayConfirm::new(areas, asked),
        ));
        self.ui.k1_under_since = self.ui.k1_since;
        self.ui.k1_since = self.ui.clock;
        self.ui.hover = None;
        self.frame = None;
        Ok(true)
    }

    /// Whether one of the selection screens (action, area, extra, item,
    /// map) is up with no system screen over it.
    pub(crate) fn k1_selection_up(&self) -> bool {
        use crate::games::kimaten1::Screen as K1;
        self.ui.k1_menu.is_none()
            && matches!(
                self.ui.k1,
                Some(K1::Action(_) | K1::Area(_) | K1::Ex(_) | K1::Item(_) | K1::Map(_))
            )
    }

    /// Whether the replay question is up.
    pub(crate) fn k1_replay_up(&self) -> bool {
        matches!(
            self.ui.k1_menu,
            Some(crate::games::kimaten1::Screen::ReplayConfirm(_))
        )
    }

    /// Draws the replay question over the finished frame, if it is up.
    pub(crate) fn k1_draw_over(&mut self, frame: &mut crate::render::Canvas) -> Result<()> {
        let Some(s @ crate::games::kimaten1::Screen::ReplayConfirm(_)) = &self.ui.k1_menu else {
            return Ok(());
        };
        let id = |b: Option<Button>| match b {
            Some(Button::Kimaten1(id)) => Some(id),
            _ => None,
        };
        let look = crate::games::kimaten1::Look {
            hover: id(self.ui.hover),
            pressed: id(self.ui.pressed),
            ms: self.ui.clock.saturating_sub(self.ui.k1_since),
            text: self.renderer.text(),
        };
        s.draw(frame, &mut self.rt.assets, &look)
    }

    /// Opens the notebook as a system screen over what is up (the message,
    /// or the screen the script waits on). Closing it returns there.
    pub(crate) fn open_k1_notebook(&mut self) {
        use crate::games::kimaten1::notebook::{Notebook, BOOK_FIRST, BOOK_VARS};
        if self.ui.k1_menu.is_some() {
            return;
        }
        let vars = (BOOK_FIRST..BOOK_FIRST + BOOK_VARS)
            .map(|i| self.vm.var_b(i))
            .collect();
        let book = Notebook::new(&self.rt.assets, vars)
            .map(|n| n.from_bar(self.ui.notebook, !self.ui.has_log, !self.ui.has_saves));
        if let Ok(n) = book {
            self.ui.k1_menu = Some(crate::games::kimaten1::Screen::Notebook(n));
            self.ui.k1_under_since = self.ui.k1_since;
            self.ui.k1_since = self.ui.clock;
            self.ui.hover = None;
            self.base = None;
            self.frame = None;
        }
    }

    /// Greys the system buttons of the screens that are up by what the
    /// engine knows now; true when a button changed.
    pub(crate) fn k1_grey_bars(&mut self) -> bool {
        let facts = crate::games::kimaten1::BarFacts {
            replay: self.ui.k1_replay,
            locked: self.ui.k1_locked,
            log: !self.log.is_empty(),
            saves: self.ui.has_saves,
            quick: self.ui.has_quick,
            notebook: self.ui.notebook,
        };
        let mut changed = false;
        for s in [self.ui.k1.as_mut(), self.ui.k1_menu.as_mut()]
            .into_iter()
            .flatten()
        {
            changed |= s.set_bar(&facts);
        }
        changed
    }

    /// Puts up the screen of きまぐれテンプテーション (or one of the game
    /// modes of なないろリンカネーション) the runtime has ready.
    pub(crate) fn show_k1(&mut self) {
        self.ui.k1 = self.rt.k1.take();
        self.k1_grey_bars();
        self.ui.k1_menu = None;
        self.ui.k1_since = self.ui.clock;
        self.ui.hover = None;
        self.ui.waiting = false;
        self.ui.skip = false;
        self.ui.auto = false;
        self.skip_to_choice = false;
        self.state = State::Choice;
        self.base = None;
    }

    /// Carries out what a press on a screen of きまぐれテンプテーション did:
    /// its sound, the bytes it changed, and its answer to the script.
    pub(crate) fn k1_answer(&mut self, click: crate::games::kimaten1::Click) -> Result<()> {
        use crate::games::kimaten1::Click;
        // A system screen over the script's own takes the press; what it
        // closes with is never an answer to the script.
        if let Some(s) = &mut self.ui.k1_menu {
            let is_book = matches!(s, crate::games::kimaten1::Screen::Notebook(_));
            // The replay question keeps its tick box in the settings as
            // soon as it is pressed.
            let replay_asked = match s {
                crate::games::kimaten1::Screen::ReplayConfirm(d) => Some(d.asked()),
                _ => None,
            };
            let sound = s.take_sound();
            let voice = s.take_voice();
            for (i, v) in s.take_bytes() {
                self.vm.set_var_b(i, v);
            }
            if let Some(file) = sound {
                let _ = self.rt.play_sound(&file);
            }
            self.k1_voice(voice);
            self.frame = None;
            if let Some(asked) = replay_asked {
                self.rt.k1_set_dialog_asked(replay::DIALOG, asked);
                if click == Click::Result(replay::ANSWER_YES) {
                    self.ui.k1_menu = None;
                    self.ui.k1_since = self.ui.k1_under_since;
                    self.ui.hover = None;
                    self.base = None;
                    return self.leave_replay();
                }
            }
            match click {
                Click::Close | Click::Result(_) => {
                    self.ui.k1_menu = None;
                    self.ui.k1_since = self.ui.k1_under_since;
                    self.ui.hover = None;
                    self.base = None;
                }
                Click::Bar(id) => {
                    // The notebook's own menu buttons leave it first.
                    if is_book {
                        self.ui.k1_menu = None;
                        self.ui.k1_since = self.ui.k1_under_since;
                        self.ui.hover = None;
                        self.base = None;
                    }
                    self.press(crate::ui::Button::Bar(id))?
                }
                Click::None => {}
            }
            return Ok(());
        }
        let Some(s) = &mut self.ui.k1 else {
            return Ok(());
        };
        let sound = s.take_sound();
        let voice = s.take_voice();
        for (i, v) in s.take_bytes() {
            self.vm.set_var_b(i, v);
        }
        for (i, v) in s.take_globals() {
            self.vm.set_g(i, v);
        }
        // The viewer keeps its model in the scene, and gives it back.
        if matches!(click, Click::Result(_) | Click::Close) {
            s.leave_scene(&mut self.rt.scene);
            self.base = None;
        } else if s.sync_scene(&mut self.rt.scene) {
            self.base = None;
        }
        let (music, volume) = (s.take_music(), s.take_volume());
        match music {
            Some(crate::games::kimaten1::omake::Music::Play(file)) => {
                let _ = self.rt.play_music_once(&file);
            }
            Some(crate::games::kimaten1::omake::Music::Stop) => {
                self.rt.stop_music();
                if self.ui.k1.as_ref().is_some_and(|k| k.is_nanairo_mode()) {
                    self.rt.nanairo_mode_bgm();
                }
            }
            None => {}
        }
        if let Some(v) = volume {
            let old = self.rt.system.settings.clone();
            self.rt.system.settings.music = v;
            self.settings_changed(old);
        }
        if let Some(file) = sound {
            let _ = self.rt.play_sound(&file);
        }
        self.k1_voice(voice);
        self.frame = None;
        match click {
            Click::None => {}
            Click::Bar(id) => self.press(crate::ui::Button::Bar(id))?,
            Click::Result(r) => {
                // The game's own mode screens hand over to each other inside
                // one call; the script sees only the last answer.
                use crate::games::kimaten1::Screen as K;
                use crate::games::nanairo::mode::{self, Mode, Next};
                let from = match &self.ui.k1 {
                    Some(K::NanairoMusic(_)) => Some(Mode::Music),
                    Some(K::NanairoCg(_)) => Some(Mode::Cg),
                    Some(K::NanairoScene(_)) => Some(Mode::Scene),
                    _ => None,
                };
                let page = match &self.ui.k1 {
                    Some(K::NanairoScene(s)) => s.page(),
                    _ => 0,
                };
                let next = from.map(|m| mode::next(m, r));
                if let (Some(m), Some(n)) = (from, next) {
                    self.rt.nanairo_mode_left(&mut self.vm, m, page, n);
                }
                self.ui.k1 = None;
                self.ui.hover = None;
                self.base = None;
                let mut r = r;
                match next {
                    Some(Next::Go(m)) => {
                        self.rt.nanairo_open_mode(&mut self.vm, m);
                        self.show_k1();
                        return Ok(());
                    }
                    Some(Next::Leave(v)) => r = v,
                    None => {}
                }
                self.rt.answer_action(&mut self.vm, r);
                self.run()?;
            }
            Click::Close => {
                self.ui.k1 = None;
                self.ui.hover = None;
                self.base = None;
                self.rt.close_k1();
                self.run()?;
            }
        }
        Ok(())
    }

    /// Plays or stops the voice line a screen asked for (the notebook's
    /// recording).
    pub(crate) fn k1_voice(&mut self, voice: Option<crate::games::kimaten1::notebook::Voice>) {
        use crate::games::kimaten1::notebook::Voice;
        match voice {
            Some(Voice::Play(file)) => {
                let _ = self.rt.replay_voice(file);
            }
            Some(Voice::Stop) => self.rt.stop_sound_voice(),
            None => {}
        }
    }

    /// The notebook or collection; from the title menu it shows what is
    /// kept outside a game.
    /// きまぐれテンプテーション: the 捜査手帳 button of the extras page.
    /// HOOK for the notebook screen, which is built apart from the title
    /// menu: open it here.
    pub(crate) fn kimaten1_notebook_hook(&mut self) {
        use crate::games::kimaten1::notebook::{Notebook, BOOK_FIRST, EXTRAS_BASE, EXTRAS_VARS};
        // The title menu's copy keeps its bytes 1000 higher; closing it
        // leaves the extras page as it was.
        let vars = (BOOK_FIRST..BOOK_FIRST + EXTRAS_VARS)
            .map(|i| self.vm.var_b(EXTRAS_BASE + i))
            .collect();
        if let Ok(n) = Notebook::new_extras(&self.rt.assets, vars) {
            self.ui.k1_menu = Some(crate::games::kimaten1::Screen::Notebook(n));
            self.ui.k1_since = self.ui.clock;
            self.ui.hover = None;
            self.base = None;
            self.frame = None;
        }
    }

    /// Arrow keys on the notebook of きまぐれテンプテーション: `Some` when
    /// one is up (the pointer moves to the element the key leads to, if
    /// there is one).
    pub(crate) fn k1_arrow(
        &mut self,
        key: crate::games::apeiria::keys::Arrow,
    ) -> Option<Option<(i32, i32)>> {
        if self.dialog.is_some() || self.screen.is_some() || self.veil.is_some() {
            return None;
        }
        // The title's own keys put the pointer on its buttons.
        if let (true, Some(extras), None, None) = (
            self.layout.is_kimaten1(),
            self.ui.title,
            &self.ui.k1_menu,
            &self.ui.k1,
        ) {
            let at = match self.ui.hover {
                Some(Button::Title(e)) => Some(e),
                _ => None,
            };
            let to = crate::games::kimaten1::title::arrow(extras, at, key);
            if let Some((x, y)) = to {
                self.pointer_move(x, y);
            }
            return Some(to);
        }
        let screen = self.ui.k1_menu.as_ref().or(self.ui.k1.as_ref())?;
        // The game's own CG, scene and music screens move the pointer too.
        if screen.is_nanairo_mode() {
            let at = match self.ui.hover {
                Some(Button::Kimaten1(id)) => Some(id),
                _ => None,
            };
            let to = screen.nanairo_arrow(at, key);
            if let Some((x, y)) = to {
                self.pointer_move(x, y);
            }
            return Some(to);
        }
        let book = screen.notebook()?;
        // A fade in or out takes no key either.
        if screen.blocks_input(self.ui.clock.saturating_sub(self.ui.k1_since)) {
            return Some(None);
        }
        let at = match self.ui.hover {
            Some(Button::Kimaten1(id)) => Some(id),
            _ => None,
        };
        let to = book.arrow(at, key).and_then(|id| book.centre(id));
        if let Some((x, y)) = to {
            self.pointer_move(x, y);
        }
        Some(to)
    }

    /// The read skip button: turns read skip on (unfolding the bar) or
    /// off. Read skip is a mode: at unread text it waits, lit, and goes
    /// on at the next line read before.
    pub(crate) fn k1_read_skip_press(&mut self) {
        let on = self.ui.k1_read_wait || (self.ui.skip && !self.ui.skip_all);
        self.ui.k1_read_wait = false;
        self.ui.skip_all = false;
        self.skip_to_choice = false;
        self.ui.auto = false;
        self.ui.skip = !on;
        if !on && self.ui.ring_closed {
            self.ui.ring_closed = false;
            self.ui.k1_fold = Some((true, self.ui.clock));
        }
    }

    /// Read skip reached unread text: it stops there but stays on.
    pub(crate) fn k1_read_skip_waits(&mut self) {
        self.ui.k1_read_wait =
            self.layout.is_kimaten1() && !self.ui.skip_all && !self.skip_to_choice;
    }

    /// Read skip that waits goes on at a line read before. A selection
    /// ends it unless skipping is kept after choices.
    fn k1_read_skip_goes_on(&mut self) {
        if !self.ui.k1_read_wait {
            return;
        }
        let at_choice = !self.ui.choices.is_empty() || self.ui.k1.is_some();
        if self.state == State::Title {
            // The title and its extras leave the mode as it is.
        } else if at_choice && !self.rt.system.settings.keep_skip_after_choices {
            self.ui.k1_read_wait = false;
        } else if self.state == State::Text && self.rt.read_before && !self.ui.skip {
            self.ui.k1_read_wait = false;
            self.ui.skip = true;
        }
    }

    /// A right click at a message first turns off read skip, auto read or
    /// skipping, if one is on, and does nothing else.
    pub(crate) fn k1_modes_off(&mut self) -> bool {
        if !self.layout.is_kimaten1() || !(self.ui.skip || self.ui.auto || self.ui.k1_read_wait) {
            return false;
        }
        self.ui.k1_read_wait = false;
        self.ui.skip = false;
        self.ui.skip_all = false;
        self.skip_to_choice = false;
        self.ui.auto = false;
        true
    }

    /// F1 (a key of the game's menu bar) turns auto read on or off, with
    /// no sound.
    pub(crate) fn k1_f1(&mut self) {
        if !self.layout.is_kimaten1() || self.ui.title.is_some() {
            return;
        }
        self.ui.auto = !self.ui.auto;
        self.ui.skip = false;
        self.ui.k1_read_wait = false;
        self.shown_ms = 0;
        self.frame = None;
    }

    /// The sound of a press on the message window's bar or on the title,
    /// before the press is carried out. The screens of the game play
    /// their own.
    pub(crate) fn k1_press_sound(&mut self, b: Button) {
        if !self.layout.is_kimaten1() {
            return;
        }
        let file = match b {
            // A running jump takes no press on skip all (the jump goes on).
            Button::Bar(crate::ui::bar::SKIP_ALL) if self.ui.skip && self.skip_to_choice => return,
            Button::Bar(action) => crate::games::kimaten1::window::press_sound(action),
            Button::Title(_) => crate::games::kimaten1::chrome::OK_SOUND,
            _ => return,
        };
        let _ = self.rt.play_sound(file);
    }

    /// The settings just opened: they show the page they were last left
    /// on, or `page` (true: the sound page) when given.
    pub(crate) fn k1_settings_opened(&mut self, page: Option<bool>) {
        if !self.layout.is_kimaten1() {
            return;
        }
        let sound = page.unwrap_or_else(|| self.rt.k1_top_page_sound());
        if let Some(crate::screens::Screen::Settings(s)) = &mut self.screen {
            s.page = if sound {
                crate::menus::Page::Sound
            } else {
                crate::menus::Page::System
            };
        }
        self.rt.k1_set_top_page(sound);
    }

    /// The settings or sound button of a screen's bar: the settings open
    /// on that page.
    pub(crate) fn k1_open_settings(&mut self, sound: bool) {
        self.open_system(crate::games::doukyuusei::room::Sys::Settings);
        self.k1_settings_opened(Some(sound));
    }

    /// The settings turned to another page; it is the one they open on
    /// next time.
    pub(crate) fn k1_keep_settings_page(&mut self, sound: bool) {
        if self.layout.is_kimaten1() {
            self.rt.k1_set_top_page(sound);
        }
    }

    /// Works out the state of the window bar's buttons from what the
    /// engine knows now; true when one changed.
    pub(crate) fn k1_refresh_bar(&mut self) -> bool {
        use crate::games::kimaten1::window::{cells, Facts};
        self.k1_read_skip_goes_on();
        self.k1_keep_read_skip();
        let jumping = self.skip_to_choice;
        let f = Facts {
            skipping: self.ui.skip && (self.ui.skip_all || jumping),
            read_skip: (self.ui.skip && !self.ui.skip_all && !jumping) || self.ui.k1_read_wait,
            read: self.rt.read_before,
            choice: !self.ui.choices.is_empty(),
            replay: self.ui.k1_replay,
            no_jump: self.vm.var_h(68).int() != 0,
            log: !self.log.is_empty(),
            saves: self.ui.has_saves,
            quick: self.ui.has_quick,
            notebook: self.ui.notebook,
            auto: self.ui.auto,
            loop_voice: self.ui.loop_voice,
        };
        let c = Some(cells(&f));
        std::mem::replace(&mut self.ui.k1_bar, c) != c
    }

    /// Read skip turned on or off by the right-click setting: as its
    /// button, but the bar stays as it is (folded or not).
    pub(crate) fn k1_read_skip_flip(&mut self) {
        let (closed, fold) = (self.ui.ring_closed, self.ui.k1_fold);
        self.k1_read_skip_press();
        self.ui.ring_closed = closed;
        self.ui.k1_fold = fold;
    }

    /// The fold button was pressed: the bar's state is kept
    /// (`/Config/MesWnd/WndOpen`). Unfolding by turning read skip or skip
    /// all on is not kept.
    pub(crate) fn k1_bar_folded(&mut self) {
        if self.layout.is_kimaten1() {
            self.k1_keep_bar_open(!self.ui.ring_closed);
        }
    }

    fn k1_keep_bar_open(&mut self, open: bool) {
        self.rt.xml_set("/Config/MesWnd/WndOpen", open as i32);
        let st = &mut self.rt.system.settings;
        if st.bar_open != open {
            st.bar_open = open;
            self.rt.system_changed = true;
        }
    }

    /// Read skip is `/Config/OneMes`. The value is kept in the file, but
    /// neither a new start nor a load takes it up. The title leaves it as
    /// it is.
    fn k1_keep_read_skip(&mut self) {
        if self.state == State::Title {
            return;
        }
        let on =
            (self.ui.skip && !self.ui.skip_all && !self.skip_to_choice) || self.ui.k1_read_wait;
        self.rt.xml_set("/Config/OneMes", on as i32);
    }

    /// The window opens with the bar folded or not, as kept.
    pub(crate) fn k1_take_kept(&mut self) {
        if !self.layout.is_kimaten1() {
            return;
        }
        self.ui.ring_closed = !self.rt.system.settings.bar_open;
        self.k1_sync_continue();
    }

    /// The save folder was set and the settings read.
    pub(crate) fn k1_saves_set(&mut self) {
        self.k1_take_kept();
        self.k1_display_start();
    }

    /// A save was made in `slot`: a manual or quick save becomes the
    /// latest one, which the title's continue loads.
    pub(crate) fn k1_saved(&mut self, slot: &str) {
        use crate::save::Kind;
        if !self.layout.is_kimaten1() || matches!(Kind::of(slot), Some((Kind::Auto, _)) | None) {
            return;
        }
        self.rt.system.latest_save = Some(slot.to_string());
        self.rt.system_changed = true;
        self.k1_sync_continue();
    }

    /// A save was deleted (`None`: all of them). Deleting the latest one
    /// leaves continue with nothing to load.
    pub(crate) fn k1_save_deleted(&mut self, slot: Option<&str>) {
        if !self.layout.is_kimaten1() {
            return;
        }
        let latest = &mut self.rt.system.latest_save;
        if latest.is_some() && (slot.is_none() || latest.as_deref() == slot) {
            *latest = None;
            self.rt.system_changed = true;
        }
        self.k1_sync_continue();
    }

    /// The slot the title's continue loads, if there is a latest save.
    /// A record whose file is gone (removed outside the game) is passed
    /// over, so continue takes the newest save left.
    pub(crate) fn k1_latest_slot(&self) -> Option<String> {
        if !self.layout.is_kimaten1() {
            return None;
        }
        let slot = self.rt.system.latest_save.clone()?;
        let saves = self.saves.as_ref()?;
        saves.list().contains(&slot).then_some(slot)
    }

    /// Continue is lit by the record of the latest save, not by any save.
    pub(crate) fn k1_sync_continue(&mut self) {
        if !self.layout.is_kimaten1() {
            return;
        }
        let id = crate::ui::title::CONTINUE;
        let locked = &mut self.ui.locked_titles;
        locked.retain(|&t| t != id);
        if self.rt.system.latest_save.is_none() {
            locked.push(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::display::{Display, Request};
    use crate::session::Session;
    use crate::ui::title::CONTINUE;

    /// A session of the game, or `None` without the game folder
    /// (`SILKY_KIMATEN1`).
    fn session() -> Option<Session> {
        let folder = std::env::var("SILKY_KIMATEN1").ok()?;
        let game = silky_format::game::Game::open(&folder).unwrap();
        let config = crate::host::Config {
            language: crate::assets::Language::Japanese,
            ..Default::default()
        };
        Some(Session::new(game, config, None, "start.mes").unwrap())
    }

    #[test]
    fn continue_follows_the_latest_save_record() {
        let Some(mut s) = session() else { return };
        s.rt.system.latest_save = None;
        s.k1_sync_continue();
        assert!(s.ui.locked_titles.contains(&CONTINUE));
        s.k1_saved("save003");
        assert!(!s.ui.locked_titles.contains(&CONTINUE));
        assert_eq!(s.k1_latest_slot().as_deref(), Some("save003"));
        // The auto save does not count; the quick save does.
        s.k1_saved("auto01");
        assert_eq!(s.k1_latest_slot().as_deref(), Some("save003"));
        s.k1_saved("quick");
        assert_eq!(s.k1_latest_slot().as_deref(), Some("quick"));
        // Deleting another slot leaves it; deleting that one clears it.
        s.k1_save_deleted(Some("save003"));
        assert!(!s.ui.locked_titles.contains(&CONTINUE));
        s.k1_save_deleted(Some("quick"));
        assert!(s.ui.locked_titles.contains(&CONTINUE));
        assert_eq!(s.k1_latest_slot(), None);
        s.k1_saved("save001");
        s.k1_save_deleted(None);
        assert_eq!(s.k1_latest_slot(), None);
    }

    #[test]
    fn the_fold_is_kept_and_read_skip_is_not_taken_up() {
        let Some(mut s) = session() else { return };
        s.rt.system.settings.bar_open = false;
        s.k1_take_kept();
        assert!(s.ui.ring_closed && !s.ui.k1_read_wait && !s.ui.skip);
        // The fold button keeps the bar's state.
        s.ui.ring_closed = false;
        s.k1_bar_folded();
        assert!(s.rt.system.settings.bar_open);
        // The right-click setting's read skip leaves the bar folded.
        s.ui.ring_closed = true;
        s.rt.system.settings.bar_open = false;
        s.k1_read_skip_flip();
        assert!(s.ui.skip && s.ui.ring_closed && !s.rt.system.settings.bar_open);
        s.k1_read_skip_flip();
        assert!(!s.ui.skip && s.ui.ring_closed);
    }

    #[test]
    fn skip_all_leaves_a_running_jump_alone() {
        let Some(mut s) = session() else { return };
        s.ui.skip = true;
        s.skip_to_choice = true;
        s.press(crate::ui::Button::Bar(crate::ui::bar::SKIP_ALL))
            .unwrap();
        assert!(s.ui.skip && s.skip_to_choice && !s.ui.skip_all);
    }

    #[test]
    fn full_screen_is_kept_from_one_run_to_the_next() {
        let Some(mut s) = session() else { return };
        s.rt.system.settings.full_screen = true;
        s.k1_display_start();
        assert_eq!(
            s.take_window_requests(),
            vec![Request::Display(Display::FullScreen)]
        );
        assert_eq!(s.display().0, Display::FullScreen);
        s.display_changed(Display::Windowed);
        assert!(!s.rt.system.settings.full_screen);
        s.k1_display_start();
        assert!(s.take_window_requests().is_empty());
    }
}

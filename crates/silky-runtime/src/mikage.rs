// SPDX-License-Identifier: GPL-3.0-or-later
//! Fork-only helpers for the C interface of `mikage-silky`: the commands an
//! app's button bar sends (auto, skip, quick save, backlog, ...) and what it
//! needs to know to enable them. Kept in a file of its own so upstream's
//! files stay untouched.

use silky_format::game::Title;

use crate::games::doukyuusei::room;
use crate::save;
use crate::screens::Mode;
use crate::session::{Session, State};
use crate::ui::{bar, Button};
use crate::Result;

/// What a host's controls show: the modes that are on and the commands that
/// would do something now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HostControls {
    pub auto_on: bool,
    pub skip_on: bool,
    pub can_auto: bool,
    pub can_skip: bool,
    pub can_quick_save: bool,
    pub can_quick_load: bool,
    pub can_backlog: bool,
    pub can_save: bool,
    pub can_load: bool,
    /// The game uses the arrow keys (a walking map, a focus on dialogs, the
    /// extras screens).
    pub wants_arrows: bool,
    /// A screen takes typed text (the name entry).
    pub wants_text: bool,
}

impl Session {
    /// No screen, dialog, fade or slide is over the game.
    fn host_clear(&self) -> bool {
        self.screen.is_none()
            && self.dialog.is_none()
            && self.veil.is_none()
            && self.hmode.is_none()
            && !self.menu_sliding()
    }

    /// A message is shown and nothing is over it.
    fn host_in_text(&self) -> bool {
        self.state() == State::Text && self.host_clear()
    }

    /// 同級生 Remake's room and map screens count as a place to save at.
    fn host_at_panel(&self) -> bool {
        self.douk_system.is_some() && self.state() == State::Choice
    }

    /// Quick save: only on a message, with nothing over it and a save folder.
    /// Returns whether it saved.
    pub fn host_quick_save(&mut self) -> Result<bool> {
        if !self.host_in_text() || self.saves.is_none() {
            return Ok(false);
        }
        self.save(save::QUICK)?;
        Ok(true)
    }

    /// Quick load, when a quick save exists. Returns whether it loaded.
    pub fn host_quick_load(&mut self) -> Result<bool> {
        if !self.host_can_quick_load() {
            return Ok(false);
        }
        self.load(save::QUICK)?;
        Ok(true)
    }

    fn host_can_quick_load(&self) -> bool {
        // The slot's file, not `ui.has_quick`: loading a save resets that flag.
        self.saves
            .as_ref()
            .is_some_and(|s| s.dir().join(format!("{}.json", save::QUICK)).is_file())
            && self.host_clear()
            && matches!(self.state(), State::Text | State::Choice | State::Title)
    }

    fn host_can_save(&self) -> bool {
        self.host_clear()
            && (self.host_in_text() || self.host_at_panel())
            && self.can_open(room::Sys::Save)
    }

    fn host_can_load(&self) -> bool {
        self.host_clear()
            && self.saves.is_some()
            && self.ui.has_saves
            && (matches!(self.state(), State::Text | State::Title) || self.host_at_panel())
    }

    fn host_can_backlog(&self) -> bool {
        self.host_clear()
            && (self.host_in_text() || self.host_at_panel())
            && self.can_open(room::Sys::Backlog)
    }

    /// Opens the save (`load` false) or load screen when it may open now.
    /// Returns whether a screen is up afterwards (or on its way: 同級生
    /// Remake fades its screens in).
    pub fn host_open_save(&mut self, load: bool) -> bool {
        let allowed = if load {
            self.host_can_load()
        } else {
            self.host_can_save()
        };
        if !allowed {
            return false;
        }
        self.open_save_load(if load { Mode::Load } else { Mode::Save });
        self.screen.is_some() || self.ui.screen_fx.is_some()
    }

    /// Opens the backlog when there is something in it. Returns whether it
    /// is up.
    pub fn host_open_backlog(&mut self) -> bool {
        if !self.host_can_backlog() {
            return false;
        }
        self.open_backlog();
        self.screen.is_some() || self.ui.screen_fx.is_some()
    }

    /// The auto button of the message bar. Returns whether it was pressed.
    pub fn host_toggle_auto(&mut self) -> bool {
        self.host_in_text() && self.press(Button::Bar(bar::AUTO)).is_ok()
    }

    /// The skip button of the message bar (read text only). While a skip
    /// runs, of read or of all text, it stops that one, also between two
    /// messages. Returns whether it did something.
    pub fn host_toggle_skip(&mut self) -> bool {
        let all = self.host_skips_all();
        if all || self.ui.skip {
            if !self.host_clear() || !matches!(self.state(), State::Text | State::Busy) {
                return false;
            }
        } else if !self.host_in_text() {
            return false;
        }
        let id = if all { bar::SKIP_ALL } else { bar::SKIP };
        self.press(Button::Bar(id)).is_ok()
    }

    /// Skip of all text runs (not the jump to the next selection).
    fn host_skips_all(&self) -> bool {
        self.ui.nanairo.skip_all || (self.ui.skip && self.ui.skip_all && !self.skip_to_choice)
    }

    pub fn host_controls(&self) -> HostControls {
        let title = self.rt.assets.game().title;
        let text = self.host_in_text();
        HostControls {
            auto_on: self.ui.auto,
            skip_on: self.ui.skip || self.ui.nanairo.skip_all,
            can_auto: text,
            can_skip: text,
            can_quick_save: text && self.saves.is_some(),
            can_quick_load: self.host_can_quick_load(),
            can_backlog: self.host_can_backlog(),
            can_save: self.host_can_save(),
            can_load: self.host_can_load(),
            wants_arrows: title.is_apeiria()
                || matches!(title, Title::Doukyuusei | Title::Kimaten1),
            wants_text: self.wants_text(),
        }
    }
}

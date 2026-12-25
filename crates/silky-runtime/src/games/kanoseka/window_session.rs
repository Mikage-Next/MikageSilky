//! What the player does with 缶詰少女ノ終末世界's message window: folding
//! the row of buttons, dragging the window when it is not fixed, the sounds
//! of the buttons and the arrow keys.

use silky_format::game::Title;

use super::window::{Window, TOP};
use crate::games::apeiria::keys::Arrow;
use crate::session::{Session, State};
use crate::ui::{bar, Button};

/// The system sounds of the window's buttons: any button, the one that
/// hides the window, quick save and quick load.
fn press_sound(id: i32) -> &'static str {
    match id {
        bar::HIDE => "ses_002.wav",
        bar::QUICK_SAVE => "ses_003.wav",
        bar::QUICK_LOAD => "ses_004.wav",
        _ => "ses_001.wav",
    }
}

impl Session {
    fn kanoseka(&self) -> bool {
        self.rt.assets.game().title == Title::Kanoseka
    }

    /// Auto mode is a setting here (`/Config/AutoRead`) that only its
    /// button turns off: a click on the message goes on and leaves it on.
    pub(crate) fn kanoseka_click_keeps_auto(&self) -> bool {
        self.kanoseka()
    }

    /// Takes up the window settings: where it stands and whether its row
    /// is folded. A running skip has the row out. Returns whether the row
    /// is on its way.
    pub(crate) fn kanoseka_window_sync(&mut self) -> bool {
        if !self.kanoseka() {
            return false;
        }
        let st = &self.rt.system.settings;
        let shift = st.window_top.map_or(0, |top| (top - TOP).min(0));
        let closed = !st.bar_open;
        let folded = closed && !(self.ui.skip && !self.skip_to_choice);
        if !self.ui.window.on {
            // The window opens as it was left.
            self.ui.window.on = true;
            self.ui.window.folded = folded;
        }
        self.ui.ring_closed = closed;
        self.ui.window.fold(folded, self.ui.clock);
        self.ui.window.shift = shift;
        if self
            .ui
            .window
            .quiet
            .is_some_and(|id| self.ui.hover != Some(Button::Bar(id)))
        {
            self.ui.window.quiet = None;
        }
        self.renderer.kanoseka_shift = shift;
        self.ui.window.folding(self.ui.clock)
    }

    /// The last button folds the row away or brings it back
    /// (`/Config/MesWnd/WndOpen`).
    pub(crate) fn kanoseka_toggle_row(&mut self) -> bool {
        if !self.kanoseka() {
            return false;
        }
        self.rt.system.settings.bar_open ^= true;
        self.kanoseka_window_sync();
        self.flush_system();
        true
    }

    pub(crate) fn kanoseka_press_sound(&mut self, b: Button) {
        if let (true, Button::Bar(id)) = (self.kanoseka(), b) {
            let _ = self.rt.play_sound(press_sound(id));
            self.ui.window.quiet = Some(id);
            self.frame = None;
        }
    }

    /// A press on the window away from its buttons may drag it, when it
    /// is not fixed (`/Config/MesWnd/IsMove`).
    pub(crate) fn kanoseka_drag_start(&mut self, x: i32, y: i32) {
        if !self.kanoseka()
            || self.rt.system.settings.fixed_window
            || self.ui.window_hidden
            || self.screen.is_some()
            || self.dialog.is_some()
            || self.state != State::Text
        {
            return;
        }
        let on = self
            .layout
            .window_row()
            .is_some_and(|r| r.on_window(&self.ui, x, y));
        if on {
            self.ui.window.drag = Some((y, self.ui.window.shift, false));
        }
    }

    /// The pointer moved during such a press. Returns whether the window
    /// is being dragged.
    pub(crate) fn kanoseka_drag(&mut self, y: i32) -> bool {
        let Some((press_y, from, moved)) = self.ui.window.drag else {
            return false;
        };
        let shift = Window::dragged(press_y, from, y);
        if shift != self.ui.window.shift {
            self.ui.window.drag = Some((press_y, from, true));
            self.rt.system.settings.window_top = Some(TOP + shift);
            self.kanoseka_window_sync();
            self.base = None;
            self.frame = None;
            return true;
        }
        moved
    }

    /// The press ends. Returns whether it dragged the window (it is no
    /// click then).
    pub(crate) fn kanoseka_drag_end(&mut self) -> bool {
        let moved = self.ui.window.drag.take().is_some_and(|d| d.2);
        if moved {
            self.flush_system();
        }
        moved
    }

    /// An arrow key on a waiting message: the pointer goes to another
    /// button of the window, or to the window.
    pub(crate) fn kanoseka_arrow(&mut self, key: Arrow) -> Option<(i32, i32)> {
        if !self.kanoseka()
            || self.state != State::Text
            || self.screen.is_some()
            || self.dialog.is_some()
            || self.ui.window_hidden
        {
            return None;
        }
        let (x, y) = self.layout.window_row()?.arrow(&self.ui, key);
        self.pointer_move(x, y);
        Some((x, y))
    }
}

//! The message window of なないろリンカネーション can be dragged up and
//! down when it is not fixed (`/Config/MesWnd/IsMove`, the window menu's
//! fixed-window switch, off in the menu means movable).
//!
//! A press outside the buttons starts a drag; while the button is held
//! the window follows the pointer up and down, between the top of the
//! screen and its own place (521). It stays where it is let go, and
//! fixing it again leaves it there (`/Config/MesWnd/Pos`). A release at
//! the height of the press is a click on the text as usual; any other
//! release only ends the drag.

use super::window::TOP;
use crate::session::Session;
use crate::system::Settings;
use crate::ui::Button;
use crate::Result;

/// A drag under way: the height the button went down at and where the
/// pointer was last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Drag {
    pub start_y: i32,
    pub last_y: i32,
}

/// How far the window is from its own place, from the settings.
pub fn shift(st: &Settings) -> i32 {
    st.window_top.map_or(0, |t| t.clamp(0, TOP) - TOP)
}

/// The window's top after the pointer moved `dy`: between the top of the
/// screen and its own place.
pub fn moved(top: i32, dy: i32) -> i32 {
    (top + dy).clamp(0, TOP)
}

impl Session {
    /// The primary button went down. Returns whether the press is taken
    /// here (by the window settings panel).
    pub(crate) fn nanairo_pointer_down(&mut self, x: i32, y: i32) -> Result<bool> {
        if !self.is_nanairo() {
            return Ok(false);
        }
        if self.ui.nanairo.panel.is_some() {
            self.nanairo_panel_down(x, y);
            return Ok(true);
        }
        let movable = !self.rt.system.settings.fixed_window;
        if movable
            && self.nanairo_text_up()
            && !self.ui.window_hidden
            && !matches!(self.hit(x, y), Some(Button::Bar(_)))
        {
            self.ui.nanairo.drag = Some(Drag {
                start_y: y,
                last_y: y,
            });
        }
        Ok(false)
    }

    /// The pointer moved: a drag moves the window; the balloon a press put
    /// away comes back once the pointer leaves the button. Returns whether
    /// the move is taken here.
    pub(crate) fn nanairo_pointer_move(&mut self, x: i32, y: i32) -> bool {
        if !self.is_nanairo() {
            return false;
        }
        if self.ui.nanairo.panel.is_some() {
            self.nanairo_panel_move(x, y);
            return true;
        }
        if let Some(off) = self.ui.nanairo.tip_off {
            if self.hit(x, y) != Some(Button::Bar(super::toolbar::bar_id(off))) {
                self.ui.nanairo.tip_off = None;
            }
        }
        let Some(mut d) = self.ui.nanairo.drag else {
            return false;
        };
        let dy = y - d.last_y;
        d.last_y = y;
        self.ui.nanairo.drag = Some(d);
        if dy != 0 {
            let top = TOP + self.ui.nanairo.shift;
            self.rt.system.settings.window_top = Some(moved(top, dy));
            self.nanairo_sync_bar();
            self.base = None;
            self.frame = None;
        }
        false
    }

    /// The primary button came up. Returns whether the release is taken
    /// here: by the panel, or as the end of a drag that moved.
    pub(crate) fn nanairo_pointer_up(&mut self, x: i32, y: i32) -> Result<bool> {
        if !self.is_nanairo() {
            return Ok(false);
        }
        if self.ui.nanairo.panel.is_some() {
            self.nanairo_panel_up(x, y);
            return Ok(true);
        }
        let Some(d) = self.ui.nanairo.drag.take() else {
            return Ok(false);
        };
        if y == d.start_y {
            return Ok(false);
        }
        self.flush_system();
        Ok(true)
    }

    /// A message waits with nothing over it (the window can move).
    fn nanairo_text_up(&self) -> bool {
        self.state == crate::session::State::Text
            && self.dialog.is_none()
            && self.screen.is_none()
            && self.veil.is_none()
            && self.ui.title.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_stays_between_the_top_and_its_place() {
        assert_eq!(moved(TOP, 50), TOP);
        assert_eq!(moved(TOP, -200), TOP - 200);
        assert_eq!(moved(100, -300), 0);
        let mut st = Settings::default();
        assert_eq!(shift(&st), 0);
        st.window_top = Some(300);
        assert_eq!(shift(&st), 300 - TOP);
        st.window_top = Some(900);
        assert_eq!(shift(&st), 0);
    }

    fn session() -> Option<Session> {
        let folder = std::env::var("SILKY_NANAIRO").ok()?;
        let game = silky_format::game::Game::open(&folder).unwrap();
        let config = crate::host::Config {
            language: crate::assets::Language::Japanese,
            ..Default::default()
        };
        let mut s = Session::new(game, config, None, "start.mes").unwrap();
        for _ in 0..10_000 {
            match s.state {
                crate::session::State::Title => {
                    s.press(Button::Title(crate::ui::title::NEW_GAME)).unwrap()
                }
                crate::session::State::Text if !s.log.is_empty() => break,
                crate::session::State::Text => s.proceed().unwrap(),
                _ => {}
            }
            s.tick(100).unwrap();
        }
        s.tick(1).unwrap();
        Some(s)
    }

    /// Fixed (a new install), a press and move does not move the window;
    /// movable, the window follows, the release does not go on, the place
    /// is kept when it is fixed again, and the buttons move with it.
    #[test]
    fn dragging_the_window() {
        let Some(mut s) = session() else { return };
        assert!(s.rt.system.settings.fixed_window);
        s.pointer_move(400, 600);
        s.pointer_down(400, 600).unwrap();
        s.pointer_move(400, 500);
        s.pointer_up(400, 500).unwrap();
        assert_eq!(s.ui.nanairo.shift, 0);
        s.nanairo_menu_command(super::super::menu::command::FIXED_WINDOW)
            .unwrap();
        let save = s.layout.nanairo_bar().unwrap().middle(0).unwrap();
        let (logged, chars) = (s.logged, s.shown_chars);
        s.pointer_move(400, 600);
        s.pointer_down(400, 600).unwrap();
        s.pointer_move(400, 450);
        s.pointer_move(400, 400);
        s.pointer_up(400, 400).unwrap();
        assert_eq!(s.ui.nanairo.shift, -200);
        assert_eq!(s.rt.system.settings.window_top, Some(TOP - 200));
        assert!(
            s.logged == logged && s.shown_chars == chars,
            "the drag went on"
        );
        let moved_save = s.layout.nanairo_bar().unwrap().middle(0).unwrap();
        assert_eq!(moved_save, (save.0, save.1 - 200));
        // Fixed again: the window stays.
        s.nanairo_menu_command(super::super::menu::command::FIXED_WINDOW)
            .unwrap();
        assert_eq!(s.ui.nanairo.shift, -200);
        // Never above the screen's top.
        s.rt.system.settings.fixed_window = false;
        s.pointer_down(400, 600).unwrap();
        s.pointer_move(400, -1000);
        s.pointer_up(400, -1000).unwrap();
        assert_eq!(s.rt.system.settings.window_top, Some(0));
    }
}

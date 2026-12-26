//! 同級生 Remake: the session's parts that only this game uses (the walk, the room, its settings and save screens, the flag list).

use crate::session::{Session, State};

use crate::games::doukyuusei::room;
use crate::games::doukyuusei::town::CANCEL_VAR;
use crate::games::doukyuusei::Panel as DoukPanel;
use crate::save::{self};
use crate::screens::{Action, Mode, Screen};
use crate::system::Settings;
use crate::ui::Button;
use crate::Result;

impl Session {
    /// Steps of the walk on the map, one per step time; a place reached
    /// ends the walk with its id.
    pub(crate) fn tick_town(&mut self, ms: u64) -> Result<()> {
        use crate::games::doukyuusei::town::step_ms;
        self.town_ms += ms;
        let step = step_ms(self.rt.system.settings.map_speed);
        self.town_input.pointer = self.town_pointer_down.then_some(self.ui.pointer);
        self.town_input.hold = self.vm.var_b(CANCEL_VAR) != 0;
        while self.town_ms >= step {
            self.town_ms -= step;
            let input = self.town_input;
            let found = self.rt.town_tick(&mut self.vm, &input);
            self.base = None;
            self.frame = None;
            if let Some(id) = found {
                self.town_ms = 0;
                self.town_pointer_down = false;
                self.ui.panel = None;
                self.ui.side_menu = false;
                self.rt.answer_action(&mut self.vm, id);
                self.run()?;
                break;
            }
        }
        Ok(())
    }

    /// A slider of 同級生 Remake's settings follows the pointer.
    pub(crate) fn drag_douk_config(&mut self, id: i32, x: i32) {
        use crate::games::doukyuusei::{config, sound};
        let (Some(Screen::DoukConfig(s)), Some(sys)) = (&self.screen, &self.douk_system) else {
            return;
        };
        let Some(a) = sys.config_area(s.page, id) else {
            return;
        };
        let old = self.rt.system.settings.clone();
        let changed = match s.page {
            config::Page::Sound => {
                let value = sound::slider_value(a, x);
                sound::apply(&mut self.rt.system.settings, s.voices, id, value)
            }
            _ => config::apply(
                &mut self.rt.system.settings,
                id,
                config::slider_value(a, id, x),
            ),
        };
        if changed {
            self.settings_changed(old);
        }
        self.frame = None;
    }

    /// 同級生 Remake: Escape, Delete and keypad 0 close a dialog or a
    /// notice as a cancel, with the cancel sound (the save dialog's
    /// result is a cancel). Returns whether one was up.
    pub(crate) fn douk_cancel_key(&mut self) -> Result<bool> {
        if self.douk_system.is_none() || self.veil.is_some() || self.menu_sliding() {
            return Ok(false);
        }
        if self.dialog.take().is_some() {
            let _ = self
                .rt
                .play_sound(crate::games::doukyuusei::name::CANCEL_SOUND);
            self.frame = None;
            return Ok(true);
        }
        let notice = match &self.ui.panel {
            Some(DoukPanel::Notice(_) | DoukPanel::Unlocked(_)) => true,
            Some(DoukPanel::Name(n)) => n.notice,
            _ => false,
        };
        if notice && self.screen.is_none() {
            return self.back();
        }
        self.room_cancel()
    }

    /// The cancel of the room and the plain area selection (Escape, Delete,
    /// keypad 0, the secondary click): the cancel sound, then what
    /// [`crate::games::doukyuusei::room::Room::cancel`] says. Returns
    /// whether the room was up.
    pub(crate) fn room_cancel(&mut self) -> Result<bool> {
        use crate::games::doukyuusei::Click;
        if self.screen.is_some() || self.dialog.is_some() {
            return Ok(false);
        }
        let Some(DoukPanel::Room(r)) = &self.ui.panel else {
            return Ok(false);
        };
        let click = r.cancel();
        let _ = self
            .rt
            .play_sound(crate::games::doukyuusei::name::CANCEL_SOUND);
        self.frame = None;
        match click {
            Click::Look(on) => {
                self.room_look(on);
                self.sync_cursor();
            }
            Click::Result(result) => self.room_result(result)?,
            _ => {}
        }
        Ok(true)
    }

    /// Arrow keys on the room and the plain area selection. With the
    /// buttons up they move the focus along the buttons and the menu as
    /// [`crate::games::doukyuusei::room::arrow`] says, setting the hover
    /// where the program warps the pointer, which stays where it is. In
    /// look mode and on the plain selection they move the pointer itself,
    /// 15 pixels (45 with Shift), as the program does.
    pub(crate) fn room_arrow(
        &mut self,
        key: crate::games::apeiria::keys::Arrow,
    ) -> Option<(i32, i32)> {
        use crate::games::apeiria::keys::Arrow;
        use crate::games::doukyuusei::keys::Target;
        use crate::games::doukyuusei::menu::BUTTONS;
        use crate::games::doukyuusei::room::{self, Focus, Go};
        let Some(DoukPanel::Room(r)) = &self.ui.panel else {
            return None;
        };
        if r.look {
            let step = if self.town_input.fast {
                room::STEP_FAST
            } else {
                room::STEP
            };
            let (dx, dy) = match key {
                Arrow::Up => (0, -step),
                Arrow::Down => (0, step),
                Arrow::Left => (-step, 0),
                Arrow::Right => (step, 0),
            };
            let (w, h) = self.screen_size();
            let x = (self.ui.pointer.0 + dx).clamp(0, w as i32 - 1);
            let y = (self.ui.pointer.1 + dy).clamp(0, h as i32 - 1);
            self.pointer_move(x, y);
            return Some((x, y));
        }
        let set = r.set();
        let focus = match self.ui.hover {
            Some(Button::Panel(id)) if (0..256).contains(&id) => Focus::Button(id as u8),
            Some(Button::Bar(id)) => match BUTTONS.iter().position(|&b| b == id) {
                Some(k) => Focus::Menu(k),
                None => Focus::None,
            },
            _ => Focus::None,
        };
        let menu_point =
            |this: &Self, k: usize| this.layout.douk_key_point(&this.ui, Target::Menu(k as i32));
        let hidden5 = menu_point(self, 5).is_none();
        let to = room::arrow(focus, key, self.ui.side_menu, hidden5);
        let point = match to {
            Some(Go::Button(k)) => room::button_point(set, k),
            Some(Go::Menu(k)) => menu_point(self, k),
            None => None,
        };
        if let Some((x, y)) = point {
            let from = self.ui.hover;
            self.ui.hover = self.hit(x, y);
            self.douk_hover_changed(from, x, y);
            self.sync_cursor();
            self.frame = None;
        }
        None
    }

    /// The pointer went from the button `from` to what is hovered now: a
    /// clicked button lights up again, and the room's hint bar follows.
    pub(crate) fn douk_hover_changed(&mut self, from: Option<Button>, x: i32, y: i32) {
        if self.ui.unlit != self.ui.hover {
            self.ui.unlit = None;
        }
        let Some(DoukPanel::Room(r)) = &self.ui.panel else {
            return;
        };
        let line = |b: Option<Button>| match b? {
            Button::Panel(id) => r.hint(Some(id)),
            b @ Button::Bar(id) if self.ui.enabled(b) => {
                crate::games::doukyuusei::menu::hint(id, self.ui.side_menu)
            }
            _ => None,
        };
        let on = self.ui.hover.is_some() || self.layout.douk_on_menu(&self.ui, x, y);
        let line = r.hover_line(line(from), on.then(|| line(self.ui.hover)));
        if let Some(DoukPanel::Room(r)) = &mut self.ui.panel {
            r.line = line;
        }
    }

    /// A click on a menu or room button: it shows as normal from here on.
    pub(crate) fn douk_unlight(&mut self, b: Button) {
        let room = matches!(&self.ui.panel, Some(DoukPanel::Room(_)));
        let menu = matches!(b, Button::Bar(id)
            if crate::games::doukyuusei::menu::BUTTONS.contains(&id));
        if self.douk_system.is_some() && (menu || (room && matches!(b, Button::Panel(_)))) {
            self.ui.unlit = Some(b);
        }
    }

    /// Arrow keys on a 同級生 Remake selection: `Some` when one is up (the
    /// pointer moves to the target, if there is one).
    pub(crate) fn douk_arrow(
        &mut self,
        key: crate::games::apeiria::keys::Arrow,
    ) -> Option<Option<(i32, i32)>> {
        use crate::games::doukyuusei::keys;
        if self.dialog.is_some()
            || self.screen.is_some()
            || self.veil.is_some()
            || self.menu_sliding()
            || self.hmode.is_some()
        {
            return None;
        }
        let state = self.layout.douk_key_state(&self.ui)?;
        let to = keys::arrow(&state, key).and_then(|t| self.layout.douk_key_point(&self.ui, t));
        if let Some((x, y)) = to {
            self.pointer_move(x, y);
        }
        Some(to)
    }

    /// 同級生 Remake: whether the game can be saved now, and whether the
    /// backlog has entries.
    pub(crate) fn douk_can(&self) -> (bool, bool) {
        let at_panel = self.douk_system.is_some() && self.state == State::Choice;
        let can_save = (self.state == State::Text || at_panel) && self.saves.is_some();
        (can_save, !self.log.is_empty())
    }

    /// Opens 同級生 Remake's settings at `page`.
    pub(crate) fn open_douk_settings(&mut self, page: crate::games::doukyuusei::config::Page) {
        use crate::games::doukyuusei::config::{ConfigScreen, Page};
        use crate::games::doukyuusei::menu::Next;
        if self.open_after_fade(Next::Settings {
            sound: page == Page::Sound,
        }) {
            return;
        }
        self.screen = Some(Screen::DoukConfig(ConfigScreen::new(page, self.ui.clock)));
        self.fade_screen_in();
        self.ui.skip = false;
        self.sync_douk_speeds();
        self.ui.hover = None;
        self.frame = None;
    }

    /// A click on 同級生 Remake's settings.
    pub(crate) fn press_douk_config(&mut self, id: i32, x: i32) -> Result<()> {
        use crate::games::doukyuusei::config::{self, ids, Page};
        use crate::games::doukyuusei::sound;
        use crate::games::doukyuusei::system::{side, System};
        let (can_save, has_log) = self.douk_can();
        let (Some(Screen::DoukConfig(s)), Some(sys)) = (&mut self.screen, &self.douk_system) else {
            return Ok(());
        };
        if !System::config_enabled(s, &self.rt.system.settings, id, can_save, has_log) {
            return Ok(());
        }
        if s.page == Page::Sound && id < ids::SIDE {
            let voices = s.voices;
            match id {
                sound::ids::PREVIOUS => s.voices = voices.saturating_sub(1),
                sound::ids::NEXT => s.voices = (voices + 1).min(sound::PAGES - 1),
                _ if (sound::ids::TAB..sound::ids::TAB + sound::PAGES as i32).contains(&id) => {
                    s.voices = (id - sound::ids::TAB) as usize
                }
                sound::ids::RESET => {
                    let old = self.rt.system.settings.clone();
                    let defaults = Settings::for_title(self.rt.assets.game().title);
                    sound::reset(&mut self.rt.system.settings, &defaults);
                    self.settings_changed(old);
                }
                _ => {
                    let value = sys
                        .config_area(s.page, id)
                        .map_or(0.0, |a| sound::slider_value(a, x));
                    let old = self.rt.system.settings.clone();
                    if sound::apply(&mut self.rt.system.settings, voices, id, value) {
                        self.settings_changed(old);
                    }
                }
            }
            self.frame = None;
            return Ok(());
        }
        match id {
            _ if id >= ids::SIDE => match (id - ids::SIDE) as usize {
                side::SETTINGS => s.page = Page::System1,
                side::SOUND => s.page = Page::Sound,
                side::SAVE | side::LOAD => {
                    let mode = if id - ids::SIDE == side::SAVE as i32 {
                        Mode::Save
                    } else {
                        Mode::Load
                    };
                    self.close_screen();
                    self.open_save_load(mode);
                }
                side::LOG => {
                    self.close_screen();
                    self.open_backlog();
                }
                side::TITLE => self.ask(Action::Title)?,
                side::QUIT => self.ask(Action::Quit)?,
                side::BACK => self.close_screen(),
                _ => {}
            },
            ids::PREVIOUS | ids::TAB => s.page = Page::System1,
            ids::NEXT => s.page = Page::System2,
            _ if id == ids::TAB + 1 => s.page = Page::System2,
            ids::RESET => {
                let old = self.rt.system.settings.clone();
                let defaults = Settings::for_title(self.rt.assets.game().title);
                config::reset(&mut self.rt.system.settings, &defaults);
                self.settings_changed(old);
            }
            ids::SKIP => {
                self.ui.skip = !self.ui.skip;
                self.ui.auto = false;
            }
            ids::AUTO => {
                self.ui.auto = !self.ui.auto;
                self.ui.skip = false;
                self.shown_ms = 0;
            }
            _ => {
                let value = sys
                    .config_area(s.page, id)
                    .map_or(0.0, |a| config::slider_value(a, id, x));
                let old = self.rt.system.settings.clone();
                if config::apply(&mut self.rt.system.settings, id, value) {
                    self.settings_changed(old);
                }
            }
        }
        self.sync_douk_speeds();
        self.frame = None;
        Ok(())
    }

    /// Plays the sample of a slider of 同級生 Remake's sound page once it
    /// is let go.
    pub(crate) fn douk_sound_sample(&mut self, voices: usize, id: i32) {
        use crate::games::doukyuusei::sound;
        let Some(file) = sound::sample(voices, id) else {
            return;
        };
        let played = match id {
            sound::ids::EFFECTS => self.rt.play_sound(file),
            _ => self.rt.replay_voice(file),
        };
        if let Err(e) = played {
            eprintln!("sound sample {file}: {e}");
        }
    }

    /// The speed sliders of 同級生 Remake's settings follow their switches.
    pub(crate) fn sync_douk_speeds(&mut self) {
        let speeds = [
            self.rt.system.settings.typewriter,
            self.ui.skip,
            self.ui.auto,
        ];
        if let Some(Screen::DoukConfig(s)) = &mut self.screen {
            s.speeds = speeds;
        }
    }

    /// A click on 同級生 Remake's save screen.
    pub(crate) fn press_douk_save(&mut self, id: i32) -> Result<()> {
        use crate::games::doukyuusei::system::{ids, side, slot_name, SaveScreen};
        let Some(Screen::DoukSave(s)) = &mut self.screen else {
            return Ok(());
        };
        if !s.enabled(id) {
            return Ok(());
        }
        let mut ask = None;
        let mut refresh = false;
        match id {
            _ if id >= ids::SIDE => match (id - ids::SIDE) as usize {
                side::SAVE | side::LOAD => {
                    let load = id - ids::SIDE == side::LOAD as i32;
                    if load || s.can_save {
                        s.load = load;
                        s.page = s
                            .page
                            .min(crate::games::doukyuusei::system::MANUAL_PAGES - 1);
                        s.deleting = false;
                        refresh = true;
                    }
                }
                side::LOG => {
                    self.open_backlog();
                    return Ok(());
                }
                side::SETTINGS | side::SOUND => {
                    use crate::games::doukyuusei::config::Page;
                    let page = match (id - ids::SIDE) as usize {
                        side::SOUND => Page::Sound,
                        _ => Page::System1,
                    };
                    self.close_screen();
                    self.open_douk_settings(page);
                    return Ok(());
                }
                side::TITLE => ask = Some(Action::Title),
                side::QUIT => ask = Some(Action::Quit),
                side::BACK => {
                    self.close_screen();
                    return Ok(());
                }
                _ => {}
            },
            _ if (ids::CARD..ids::CARD + 10).contains(&id) => {
                let i = (id - ids::CARD) as usize;
                let Some(slot) = slot_name(s.page, i) else {
                    return Ok(());
                };
                ask = if s.deleting {
                    Some(Action::Delete(slot))
                } else if s.load {
                    Some(Action::Load(slot))
                } else {
                    Some(Action::Save(Some(slot)))
                };
            }
            ids::PREVIOUS => {
                s.turn(-1);
                refresh = true;
            }
            ids::NEXT => {
                s.turn(1);
                refresh = true;
            }
            ids::QUICK if s.deleting => ask = Some(Action::Delete(save::QUICK.to_string())),
            ids::QUICK if s.load => ask = Some(Action::Load(save::QUICK.to_string())),
            ids::QUICK => {
                self.save(save::QUICK)?;
                self.refresh_screen();
                return Ok(());
            }
            ids::AUTO => {
                if let Some(c) = &s.auto {
                    ask = Some(Action::Load(c.slot.clone()));
                }
            }
            ids::DELETE => s.deleting = !s.deleting,
            ids::DELETE_ALL => ask = Some(Action::DeleteAll),
            _ => {
                if let Some(p) = SaveScreen::page_of(id) {
                    if s.page_open(p) {
                        s.page = p;
                        refresh = true;
                    }
                }
            }
        }
        if refresh {
            self.refresh_screen();
        }
        if let Some(action) = ask {
            self.ask(action)?;
        }
        Ok(())
    }

    /// Whether the side buttons or the room's buttons are sliding (the
    /// program takes no input).
    pub(crate) fn menu_sliding(&self) -> bool {
        self.ui.menu_anim.is_some()
            || self.ui.room_fx.is_some()
            || self.ui.screen_fx.is_some()
            || self.ui.win_fx.is_some()
            || self.family_moving()
    }

    /// The screen speed's factor for slides and fades. Held Ctrl jumps to
    /// their last pass (recorded for the room and the menu).
    pub(crate) fn douk_effect_scale(&self) -> f32 {
        if self.ctrl_held {
            0.0
        } else {
            self.rt.system.settings.effect_scale()
        }
    }

    /// Starts a slide of the room (see [`crate::games::doukyuusei::room::Fx`]).
    /// The hint bar keeps the line it shows while it slides away; `then` is
    /// what the slide hands the script when it ends the room.
    pub(crate) fn room_slide(&mut self, step: room::Step, then: Option<i32>) {
        let mut fx = room::Fx::new(step, self.ui.clock, self.douk_effect_scale());
        fx.then = then;
        self.ui.room_away = false;
        if let Some(DoukPanel::Room(r)) = &mut self.ui.panel {
            let hover = match self.ui.hover {
                Some(Button::Panel(id)) => Some(id),
                _ => None,
            };
            let line = r.line.take();
            fx.hint = if r.look { r.hint(hover) } else { line };
            fx.lit = step == room::Step::HideBack && hover == Some(room::BACK);
        }
        self.ui.room_fx = Some(fx);
        self.ui.hover = None;
        self.ui.unlit = None;
        self.frame = None;
    }

    /// Opens a system screen from a menu button or Backspace. Over the
    /// room with its buttons up the room slides away first (the same
    /// twelve passes as look mode's), and slides back in when the screen
    /// is closed; elsewhere the screen opens at once.
    pub(crate) fn room_system(&mut self, sys: room::Sys) {
        if self.window_fades(sys) {
            self.ui.win_fx = Some(crate::games::doukyuusei::menu::WindowFx::new(
                true,
                self.ui.clock,
                self.douk_effect_scale(),
                Some(sys),
            ));
            self.ui.hover = None;
            self.frame = None;
            return;
        }
        if !self.room_slides(sys) {
            self.open_system(sys);
            return;
        }
        self.room_slide(room::Step::HideRoom, None);
        if let Some(fx) = &mut self.ui.room_fx {
            fx.open = Some(sys);
        }
    }

    /// Whether the message window fades away before `sys` opens over a
    /// message (same twelve passes; the screen opens when it is gone).
    pub(crate) fn window_fades(&self, sys: room::Sys) -> bool {
        self.douk_system.is_some()
            && self.state == State::Text
            && self.rt.scene.text.is_some()
            && !self.ui.window_hidden
            && self.screen.is_none()
            && self.dialog.is_none()
            && self.ui.panel.is_none()
            && self.hmode.is_none()
            && self.ui.win_fx.is_none()
            && !self.menu_sliding()
            && self.can_open(sys)
    }

    /// Ends the message window's fade when its last pass is shown: after
    /// the fade out the screen opens.
    pub(crate) fn tick_window_fx(&mut self) {
        let Some(fx) = self.ui.win_fx else {
            return;
        };
        self.frame = None;
        if !fx.done(self.ui.clock) {
            return;
        }
        self.ui.win_fx = None;
        if !fx.out {
            let (x, y) = self.ui.pointer;
            self.ui.hover = self.hit(x, y);
            self.sync_cursor();
            return;
        }
        if let Some(sys) = fx.open {
            self.ui.win_off = true;
            self.open_system(sys);
        }
    }

    /// The screen that took the message window away is closed: the window
    /// fades back in (unless the game has gone on to something else).
    pub(crate) fn tick_window_return(&mut self) {
        if !self.ui.win_off
            || self.screen.is_some()
            || self.ui.screen_fx.is_some()
            || self.ui.win_fx.is_some()
        {
            return;
        }
        self.ui.win_off = false;
        self.frame = None;
        if self.state == State::Text && self.rt.scene.text.is_some() && !self.ui.window_hidden {
            self.ui.win_fx = Some(crate::games::doukyuusei::menu::WindowFx::new(
                false,
                self.ui.clock,
                self.douk_effect_scale(),
                None,
            ));
            self.ui.hover = None;
        }
    }

    /// Whether the room slides away before `sys` opens (see
    /// [`Session::room_system`]).
    pub(crate) fn room_slides(&self, sys: room::Sys) -> bool {
        let on_room = matches!(&self.ui.panel, Some(DoukPanel::Room(r)) if !r.look);
        on_room && self.ui.room_fx.is_none() && self.can_open(sys)
    }

    /// The system screen opened from the room is closed: the room slides
    /// back in.
    pub(crate) fn room_return(&mut self) {
        if !self.ui.room_away || self.screen.is_some() || self.ui.room_fx.is_some() {
            return;
        }
        self.ui.room_away = false;
        if matches!(&self.ui.panel, Some(DoukPanel::Room(r)) if !r.look && !r.is_plain()) {
            self.room_slide(room::Step::ShowRoom, None);
            if let Some(fx) = &mut self.ui.room_fx {
                fx.back = true;
            }
        }
    }

    /// The look button or the back arrow: look mode starts with the buttons
    /// sliding out, ends with the arrow sliding out.
    pub(crate) fn room_look(&mut self, on: bool) {
        if !on {
            self.vm.set_var_b(room::LOOK_BYTE, 0);
        }
        let step = if on {
            room::Step::HideRoom
        } else {
            room::Step::HideBack
        };
        self.room_slide(step, None);
    }

    /// The room hands `result` to the script: the buttons (or in look mode
    /// the back arrow) slide out first, and a look at a thing makes the
    /// place's next room start in look mode.
    pub(crate) fn room_result(&mut self, result: i32) -> Result<()> {
        let looking = matches!(&self.ui.panel, Some(DoukPanel::Room(r)) if r.look && !r.is_plain());
        let plain = matches!(&self.ui.panel, Some(DoukPanel::Room(r)) if r.is_plain());
        if plain {
            return self.room_answer(result);
        }
        if looking {
            self.vm.set_var_b(room::LOOK_BYTE, 1);
        }
        let step = if looking {
            room::Step::HideBack
        } else {
            room::Step::HideRoom
        };
        self.room_slide(step, Some(result));
        Ok(())
    }

    /// The room is gone; the script goes on with `result`.
    pub(crate) fn room_answer(&mut self, result: i32) -> Result<()> {
        self.ui.panel = None;
        self.ui.hover = None;
        self.base = None;
        self.rt.answer_action(&mut self.vm, result);
        self.run()
    }

    /// A room has come up: it slides in, in look mode with the back arrow
    /// when the last look at a thing left byte 8000 set.
    pub(crate) fn room_opens(&mut self, had_plate: bool) {
        let Some(DoukPanel::Room(r)) = &mut self.ui.panel else {
            return;
        };
        if r.is_plain() {
            return;
        }
        let looking = self.vm.var_b(room::LOOK_BYTE) != 0;
        r.look = looking;
        let step = if looking {
            room::Step::ShowBack
        } else {
            room::Step::ShowRoom
        };
        self.room_slide(step, None);
        if let Some(fx) = &mut self.ui.room_fx {
            fx.chrome = !had_plate;
        }
    }

    /// Ends a slide of the room when its last pass is shown: the next one
    /// starts, or the room's answer goes to the script.
    pub(crate) fn tick_room_fx(&mut self) -> Result<()> {
        use crate::games::doukyuusei::room::Step;
        let Some(fx) = self.ui.room_fx else {
            return Ok(());
        };
        self.frame = None;
        if !fx.done(self.ui.clock) {
            return Ok(());
        }
        self.ui.room_fx = None;
        if let Some(result) = fx.then {
            return self.room_answer(result);
        }
        if let Some(sys) = fx.open {
            self.ui.room_away = true;
            self.open_system(sys);
            return Ok(());
        }
        if let Some(step) = fx.next() {
            // Look mode begins as the buttons are gone, and ends as the
            // arrow is.
            self.ui
                .panel
                .as_mut()
                .map(|p| p.set_look(step == Step::ShowBack));
            self.room_slide(step, None);
            return Ok(());
        }
        // The pointer may rest on something now (not on a button of the
        // room that comes back: its states are reset until the pointer moves).
        if !fx.back {
            let (x, y) = self.ui.pointer;
            self.ui.hover = self.hit(x, y);
            self.douk_hover_changed(None, x, y);
            self.sync_cursor();
        }
        Ok(())
    }

    /// 同級生 Remake: the flag list over the room or the walk.
    pub(crate) fn open_flag(&mut self) {
        use crate::games::doukyuusei::flaglist::{self, Env, FlagScreen};
        if self.douk_system.is_none() || !self.ui.flag_list || self.ui.classic {
            return;
        }
        let (can_save, has_log) = self.douk_can();
        let g = |i| self.vm.var_g(i).int();
        let env = Env {
            bytes: &self.vm.bytes,
            words: &self.vm.words,
            date: g(crate::games::doukyuusei::plate::DATE),
            cash: g(crate::games::doukyuusei::plate::MONEY),
            time: g(crate::games::doukyuusei::plate::TIME),
        };
        // The notice comes once, the first time.
        let notice = self.vm.var_b(flaglist::NOTICE_SEEN) == 0;
        let s = FlagScreen::new(&env, can_save, has_log, notice);
        if notice {
            self.vm.set_var_b(flaglist::NOTICE_SEEN, 1);
        }
        self.screen = Some(Screen::DoukFlag(s));
        self.fade_screen_in();
        self.ui.auto = false;
        self.ui.skip = false;
        self.ui.hover = None;
        self.frame = None;
    }

    /// A click on 同級生 Remake's flag list.
    pub(crate) fn press_douk_flag(&mut self, id: i32) -> Result<()> {
        use crate::games::doukyuusei::flaglist::Click as FlagClick;
        use crate::games::doukyuusei::system::side;
        let Some(Screen::DoukFlag(s)) = &mut self.screen else {
            return Ok(());
        };
        let click = s.click(id);
        if click != FlagClick::None {
            let _ = self.rt.play_sound(crate::games::doukyuusei::name::OK_SOUND);
        }
        self.frame = None;
        match click {
            FlagClick::Side(k) => match k {
                side::SETTINGS | side::SOUND => {
                    use crate::games::doukyuusei::config::Page;
                    let page = if k == side::SOUND {
                        Page::Sound
                    } else {
                        Page::System1
                    };
                    self.close_screen();
                    self.open_douk_settings(page);
                }
                side::SAVE | side::LOAD => {
                    self.close_screen();
                    self.open_save_load(if k == side::LOAD {
                        Mode::Load
                    } else {
                        Mode::Save
                    });
                }
                side::LOG => {
                    self.close_screen();
                    self.open_backlog();
                }
                side::TITLE => self.ask(Action::Title)?,
                side::QUIT => self.ask(Action::Quit)?,
                _ => {}
            },
            FlagClick::Leave => self.close_screen(),
            FlagClick::Jump => self.ask(Action::FlagJump)?,
            FlagClick::Changed | FlagClick::None => {}
        }
        Ok(())
    }

    /// 同級生 Remake: the map jump page over the walk.
    pub(crate) fn open_jump(&mut self) {
        use crate::games::doukyuusei::{jump::Jump, Panel};
        if !matches!(self.ui.panel, Some(Panel::Town)) {
            return;
        }
        if let Ok(j) = Jump::load(&self.rt.assets, &self.vm, self.rt.easy_mode()) {
            self.ui.panel = Some(Panel::Jump(j));
            self.ui.side_menu = true;
            self.ui.hover = None;
            self.base = None;
        }
    }
}

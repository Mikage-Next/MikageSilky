//! How the session runs the family's system screens: opening, pointer,
//! wheel, the passes of the transitions and drawing.

use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::area::Area;

use super::config::{self, Modes};
use super::{
    backlog, menu, menu_ids, saveload, scroll_ids, sound, Anim, AnimKind, LogScreen, MenuScreen,
    Page, System, PASSES,
};
use crate::assets::Assets;
use crate::canvas::Canvas;
use crate::screens::{Action, Mode, Screen};
use crate::session::{Session, State};
use crate::system::Settings;
use crate::text::TextRenderer;
use crate::ui::{draw_family_help, BalloonPlace};
use crate::ui::{Button, Ui};
use crate::{Error, Result};

/// The message window's line pitch in the backlog, by game.
fn line_pitch(title: silky_format::game::Title) -> f32 {
    match title {
        silky_format::game::Title::Kotonatsu => 40.0,
        _ => 41.0,
    }
}

impl Session {
    /// Whether a page of the family's frame is moving (no input then).
    pub(crate) fn family_moving(&self) -> bool {
        matches!(&self.screen, Some(Screen::FamilyMenu(m)) if m.anim.is_some())
    }

    fn family_gate(&self, from_title: bool) -> menu::Gate {
        menu::Gate {
            can_save: self.can_save_here() && self.saves.is_some(),
            has_saves: self.ui.has_saves,
            has_log: !self.log.is_empty() && self.state == State::Text,
            from_title,
        }
    }

    fn family_hidden_voice_shown(&self) -> bool {
        match self.ap_system.as_ref().and_then(|s| s.tables.hidden_voice) {
            Some((flag, _)) => self.vm.var_b(flag) == 1,
            None => true,
        }
    }

    /// The settings button: the page left last.
    pub(crate) fn family_settings(&mut self) {
        let page = match self.rt.system.settings.sound_page {
            true => Page::Sound,
            false => Page::Config,
        };
        self.family_open(page);
        self.ui.skip = false;
    }

    /// Opens a page, or goes to it from another.
    pub(crate) fn family_open(&mut self, page: Page) {
        let clock = self.ui.clock;
        if matches!(page, Page::Save | Page::Load) {
            if page == Page::Save && !(self.can_save_here() && self.saves.is_some()) {
                return;
            }
            // The thumbnail of a save made here.
            if self.thumb.is_none() && self.can_save_here() {
                self.thumb = self.scene_thumb().ok();
            }
            self.ui.auto = false;
            self.ui.skip = false;
        }
        match &mut self.screen {
            Some(Screen::FamilyMenu(m)) => {
                if m.page != page {
                    m.dragging = None;
                    m.anim = Some(Anim {
                        kind: AnimKind::Switch { to: page },
                        start: clock,
                    });
                }
            }
            _ => {
                let from_title = self.state == State::Title;
                let screen = MenuScreen::new(page, clock, from_title);
                self.screen = Some(Screen::FamilyMenu(screen));
                self.family_enter(page);
            }
        }
        self.ui.hover = None;
        self.frame = None;
    }

    /// Sets a page up as it comes into view.
    fn family_enter(&mut self, page: Page) {
        let records = match (&self.saves, page) {
            (Some(saves), Page::Save | Page::Load) => saveload::Records::read(saves),
            _ => Default::default(),
        };
        let Some(Screen::FamilyMenu(m)) = &mut self.screen else {
            return;
        };
        m.page = page;
        m.scroll = 0;
        m.delete_mode = false;
        m.records = records;
        let max = saveload::max_top(page == Page::Save);
        m.top = m.records.newest_manual().map_or(0, |i| i.min(max));
    }

    /// Reads the saves again after one was written or deleted.
    pub(crate) fn family_refresh(&mut self) {
        let (Some(Screen::FamilyMenu(m)), Some(saves)) = (&mut self.screen, &self.saves) else {
            return;
        };
        m.records = saveload::Records::read(saves);
        // With nothing left there is nothing to delete.
        m.delete_mode &= m.records.any();
    }

    /// Keeps what leaving the settings pages keeps.
    fn family_leave_page(&mut self) {
        let Some(Screen::FamilyMenu(m)) = &self.screen else {
            return;
        };
        if m.page.settings() {
            self.rt.system.settings.sound_page = m.page == Page::Sound;
            self.rt.system_changed = true;
            self.flush_system();
        }
    }

    /// Back from a page: the delete mode ends first, then the frame goes.
    pub(crate) fn family_close(&mut self) {
        let clock = self.ui.clock;
        let Some(Screen::FamilyMenu(m)) = &mut self.screen else {
            return;
        };
        if m.delete_mode {
            m.delete_mode = false;
        } else if m.anim.is_none() {
            m.anim = Some(Anim {
                kind: AnimKind::Close,
                start: clock,
            });
            self.family_leave_page();
        }
        self.ui.hover = None;
        self.frame = None;
    }

    /// Opens the backlog, as the window or the full screen as it was left.
    pub(crate) fn family_backlog(&mut self, window: bool) {
        if self.log.is_empty() || self.state != State::Text {
            return;
        }
        if !matches!(self.screen, Some(Screen::FamilyLog(_))) {
            for e in &mut self.log {
                e.marked = false;
            }
        }
        self.family_leave_page();
        self.thumb = None;
        self.rt.system.settings.window_log = window;
        self.rt.system_changed = true;
        self.screen = Some(Screen::FamilyLog(LogScreen::new(window, self.ui.clock)));
        self.ui.auto = false;
        self.ui.skip = false;
        self.ui.hover = None;
        self.frame = None;
    }

    pub(crate) fn family_hit(&self, x: i32, y: i32) -> Option<Button> {
        let sys = self.ap_system.as_ref()?;
        let st = &self.rt.system.settings;
        let id = match &self.screen {
            Some(Screen::FamilyMenu(m)) if m.anim.is_none() => {
                let gate = self.family_gate(m.from_title);
                let modes = Modes {
                    skip: self.ui.skip,
                    auto: self.ui.auto,
                };
                let areas = sys.areas(m.page, self.family_hidden_voice_shown());
                areas.iter().find_map(|a| {
                    let id = a.id;
                    if id >= menu_ids::CONFIG {
                        let on = a.contains(x, y)
                            && gate.enabled(id)
                            && (id != menu_ids::RESET || m.page.settings());
                        return on.then_some(id);
                    }
                    match m.page {
                        Page::Config | Page::Sound => {
                            let a = config::on_screen(a, m.scroll)?;
                            if !a.contains(x, y) || y >= config::VIEW_BOTTOM {
                                return None;
                            }
                            let max = match m.page {
                                Page::Config => config::MAX_SCROLL,
                                _ => sound::MAX_SCROLL,
                            };
                            let off = (id == scroll_ids::UP && m.scroll <= 0)
                                || (id == scroll_ids::DOWN && m.scroll >= max)
                                || match m.page {
                                    Page::Config => {
                                        config::slider(st, modes, id).is_some_and(|(_, on)| !on)
                                    }
                                    _ => sound::channel(id)
                                        .is_some_and(|(c, bar)| bar && !sound::enabled(st, c)),
                                };
                            (!off).then_some(id)
                        }
                        Page::Save | Page::Load => {
                            let v = view(m);
                            (a.contains(x, y) && saveload::enabled(v, &m.records, id)).then_some(id)
                        }
                    }
                })
            }
            Some(Screen::FamilyLog(l)) if !l.hidden => {
                let areas = match l.window {
                    true => &sys.window_log,
                    false => &sys.backlog,
                };
                areas
                    .iter()
                    .find(|a| a.contains(x, y) && backlog::enabled(l, &self.log, a.id))
                    .map(|a| a.id)
            }
            _ => None,
        };
        id.map(Button::Screen)
    }

    /// A click on an enabled control.
    pub(crate) fn family_press(&mut self, id: i32) -> Result<()> {
        self.frame = None;
        match &self.screen {
            Some(Screen::FamilyLog(_)) => return self.family_log_press(id),
            Some(Screen::FamilyMenu(m)) if m.anim.is_none() => {}
            _ => return Ok(()),
        }
        if let Some(page) = menu::page_of(id) {
            self.family_open(page);
            return Ok(());
        }
        match id {
            menu_ids::LOG => {
                let window = self.rt.system.settings.window_log;
                self.family_backlog(window);
                return Ok(());
            }
            menu_ids::RESET => return Ok(self.family_reset()),
            menu_ids::TITLE => return self.ask(Action::Title),
            menu_ids::BACK => return Ok(self.close_screen()),
            _ => {}
        }
        let Some(Screen::FamilyMenu(m)) = &mut self.screen else {
            return Ok(());
        };
        let step = match m.page {
            Page::Config => (config::STEP, config::MAX_SCROLL),
            _ => (sound::STEP, sound::MAX_SCROLL),
        };
        match m.page {
            Page::Config | Page::Sound if id == scroll_ids::UP => {
                m.scroll = (m.scroll - step.0).max(0);
            }
            Page::Config | Page::Sound if id == scroll_ids::DOWN => {
                m.scroll = (m.scroll + step.0).min(step.1);
            }
            Page::Config => {
                let old = self.rt.system.settings.clone();
                let mut modes = Modes {
                    skip: self.ui.skip,
                    auto: self.ui.auto,
                };
                if config::apply(&mut self.rt.system.settings, &mut modes, id) {
                    self.ui.skip = modes.skip;
                    self.ui.auto = modes.auto;
                    self.settings_changed(old);
                }
            }
            Page::Sound => {
                let old = self.rt.system.settings.clone();
                if sound::apply(&mut self.rt.system.settings, id) {
                    self.settings_changed(old);
                    self.family_sample(id)?;
                }
            }
            Page::Save | Page::Load => {
                let mut v = view(m);
                let click = saveload::click(&mut v, &m.records, id);
                m.top = v.top;
                m.delete_mode = v.delete_mode;
                match click {
                    saveload::Click::Show => {}
                    saveload::Click::QuickSave => {
                        self.save(crate::save::QUICK)?;
                        self.family_refresh();
                    }
                    saveload::Click::Ask(action) => self.ask(action)?,
                }
            }
        }
        Ok(())
    }

    fn family_reset(&mut self) {
        let Some(Screen::FamilyMenu(m)) = &self.screen else {
            return;
        };
        let page = m.page;
        let old = self.rt.system.settings.clone();
        let new = Settings::for_title(self.rt.assets.game().title);
        match page {
            Page::Config => {
                config::reset(&mut self.rt.system.settings, &new);
                // Neither mode is on in a new install.
                self.ui.skip = false;
                self.ui.auto = false;
            }
            Page::Sound => sound::reset(&mut self.rt.system.settings, &new),
            _ => return,
        }
        self.settings_changed(old);
    }

    /// The sample of the channel of control `id`. A sample that is still
    /// heard is not started again, and music is left alone.
    fn family_sample(&mut self, id: i32) -> Result<()> {
        use sound::Channel;
        let Some(tables) = self.ap_system.as_ref().map(|s| s.tables) else {
            return Ok(());
        };
        let Some((channel, _)) = sound::channel(id) else {
            return Ok(());
        };
        if !sound::enabled(&self.rt.system.settings, channel) {
            return Ok(());
        }
        let [bgm, voice, se, scene_se] = tables.samples;
        let playing = self.rt.voice_playing();
        let played = match channel {
            Channel::All | Channel::Music => match self.rt.music_playing() {
                true => Ok(()),
                false => self.rt.play_music_once(bgm),
            },
            Channel::Voice if !playing => self.rt.replay_voice(voice),
            Channel::Effect if !self.rt.sample_playing(false) => self.rt.play_sound(se),
            Channel::HEffect if !self.rt.sample_playing(true) => self.rt.play_scene_se(scene_se),
            Channel::Character(i) if !playing => match tables.voices.get(i) {
                Some(v) => self.rt.replay_voice(v.sample),
                None => Ok(()),
            },
            _ => Ok(()),
        };
        match played {
            // A sample the game does not ship makes no sound.
            Err(Error::Missing(_)) => Ok(()),
            r => r,
        }
    }

    /// Starts holding a slider or a scroll track.
    pub(crate) fn family_grab(&mut self, id: i32, x: i32, y: i32) {
        match &mut self.screen {
            Some(Screen::FamilyMenu(m)) if m.anim.is_none() => {
                let held = match m.page {
                    Page::Config => {
                        id == scroll_ids::TRACK || matches!(id, 1 | 257 | 513 | 2048..=2051)
                    }
                    Page::Sound => {
                        id == scroll_ids::TRACK || sound::channel(id).is_some_and(|(_, bar)| bar)
                    }
                    _ => id == saveload::ids::TRACK,
                };
                if !held {
                    return;
                }
                m.dragging = Some(id);
            }
            Some(Screen::FamilyLog(l)) => {
                let track = match l.window {
                    true => backlog::window_ids::TRACK,
                    false => backlog::ids::TRACK,
                };
                if id != track {
                    return;
                }
                l.dragging = true;
            }
            _ => return,
        }
        self.family_drag(x, y);
    }

    /// The held control follows the pointer.
    pub(crate) fn family_drag(&mut self, x: i32, y: i32) -> bool {
        let len = self.log.len();
        let shown = self.family_hidden_voice_shown();
        let Some(sys) = &self.ap_system else {
            return false;
        };
        match &mut self.screen {
            Some(Screen::FamilyLog(l)) if l.dragging => {
                let low = match l.window {
                    true => backlog::WINDOW_THUMB_LOW,
                    false => sys.tables.log.thumb.1,
                };
                l.back = backlog::back_at(y, backlog::max_back(l.window, len), low);
            }
            Some(Screen::FamilyMenu(m)) if m.dragging.is_some() => {
                let id = m.dragging.expect("checked");
                let area = sys.areas(m.page, shown).iter().find(|a| a.id == id);
                let Some(a) = area.and_then(|a| config::on_screen(a, m.scroll)) else {
                    return true;
                };
                match m.page {
                    Page::Config if id == scroll_ids::TRACK => {
                        let (half, travel) = config::THUMB_DRAG;
                        m.scroll = config::scroll_at(y, half, config::MAX_SCROLL, travel);
                    }
                    Page::Sound if id == scroll_ids::TRACK => {
                        let (half, travel) = sound::THUMB_DRAG;
                        m.scroll = config::scroll_at(y, half, sound::MAX_SCROLL, travel);
                    }
                    Page::Config => {
                        let old = self.rt.system.settings.clone();
                        let modes = Modes {
                            skip: self.ui.skip,
                            auto: self.ui.auto,
                        };
                        let v = config::slider_value(&a, x);
                        if config::set_slider(&mut self.rt.system.settings, modes, id, v) {
                            self.settings_changed(old);
                        }
                    }
                    Page::Sound => {
                        if let Some((c, true)) = sound::channel(id) {
                            let old = self.rt.system.settings.clone();
                            if sound::enabled(&old, c) {
                                let v = sound::bar_value(&a, x);
                                sound::set_volume(&mut self.rt.system.settings, c, v);
                                self.settings_changed(old);
                                if let Err(e) = self.family_sample(id) {
                                    eprintln!("sound sample: {e}");
                                }
                            }
                        }
                    }
                    Page::Save | Page::Load => {
                        m.top = saveload::top_at(y, m.page == Page::Save);
                    }
                }
            }
            _ => return false,
        }
        self.frame = None;
        true
    }

    /// The button went up: ends a drag, or brings a hidden window back.
    /// Returns whether that used the click.
    pub(crate) fn family_release(&mut self) -> bool {
        match &mut self.screen {
            Some(Screen::FamilyMenu(m)) => m.dragging.take().is_some(),
            Some(Screen::FamilyLog(l)) => {
                if l.hidden {
                    l.hidden = false;
                    self.frame = None;
                    return true;
                }
                std::mem::take(&mut l.dragging)
            }
            _ => false,
        }
    }

    /// A notch of the wheel: half an arrow click on the settings pages, one row
    /// or message elsewhere.
    pub(crate) fn family_wheel(&mut self, up: bool) -> Result<()> {
        let d: i32 = if up { -1 } else { 1 };
        match &mut self.screen {
            Some(Screen::FamilyMenu(m)) if m.anim.is_none() => match m.page {
                Page::Config => {
                    m.scroll = (m.scroll + d * config::STEP / 2).clamp(0, config::MAX_SCROLL);
                }
                Page::Sound => {
                    m.scroll = (m.scroll + d * sound::STEP / 2).clamp(0, sound::MAX_SCROLL);
                }
                Page::Save | Page::Load => {
                    let max = saveload::max_top(m.page == Page::Save) as i32;
                    m.top = (m.top as i32 + d).clamp(0, max) as usize;
                }
            },
            Some(Screen::FamilyLog(l)) => {
                if !up && l.back == 0 {
                    self.close_screen();
                } else if !l.hidden {
                    backlog::scroll(l, d as isize, self.log.len());
                    let shown = backlog::entry(l.window, l.back, self.log.len(), 0);
                    if l.window {
                        self.family_log_scrolled(shown)?;
                    }
                }
            }
            _ => {}
        }
        self.frame = None;
        Ok(())
    }

    /// The window backlog moved to another message.
    fn family_log_scrolled(&mut self, shown: Option<usize>) -> Result<()> {
        if !self.rt.system.settings.cut_voice {
            self.rt.stop_sound_voice();
        }
        if self.rt.system.settings.log_voice_auto {
            if let Some(i) = shown {
                self.family_voice(i)?;
            }
        }
        Ok(())
    }

    fn family_voice(&mut self, i: usize) -> Result<()> {
        let Some(file) = self.log.get(i).and_then(|e| e.voice.clone()) else {
            return Ok(());
        };
        self.voice_queue.clear();
        self.playing_marked = false;
        if let Some(Screen::FamilyLog(l)) = &mut self.screen {
            l.playing = Some(i);
        }
        self.rt.replay_voice(&file)
    }

    fn family_log_press(&mut self, id: i32) -> Result<()> {
        let len = self.log.len();
        let Some(Screen::FamilyLog(l)) = &mut self.screen else {
            return Ok(());
        };
        if !backlog::enabled(l, &self.log, id) {
            return Ok(());
        }
        let (window, back) = (l.window, l.back);
        let at = |row: i32| backlog::entry(window, back, len, row as usize);
        let mut d = 0;
        if window {
            use backlog::window_ids::*;
            match id {
                VOICE => {
                    if let Some(i) = at(0) {
                        self.family_voice(i)?;
                    }
                }
                TO_FULL => self.family_backlog(false),
                LOOP => self.rt.system.settings.log_voice_loop ^= true,
                AUTO_PLAY => self.rt.system.settings.log_voice_auto ^= true,
                CLOSE => self.close_screen(),
                HIDE => l.hidden = true,
                UP => d = -1,
                DOWN => d = 1,
                _ => {}
            }
            self.rt.system_changed = true;
        } else {
            use backlog::ids::*;
            match id {
                0..=2 => {
                    if let Some(i) = at(id - ROW) {
                        self.family_voice(i)?;
                    }
                }
                512..=514 => {
                    if let Some(e) = at(id - CHECK).and_then(|i| self.log.get_mut(i)) {
                        e.marked = !e.marked;
                    }
                }
                768..=770 => {
                    let Some(i) = at(id - TO_WINDOW) else {
                        return Ok(());
                    };
                    self.family_backlog(true);
                    if let Some(Screen::FamilyLog(l)) = &mut self.screen {
                        l.back = len - 1 - i;
                    }
                }
                UP => d = -1,
                DOWN => d = 1,
                PAGE_UP => d = -(backlog::ROWS as isize),
                PAGE_DOWN => d = backlog::ROWS as isize,
                PLAY_MARKED => {
                    if self.playing_marked {
                        self.playing_marked = false;
                        self.voice_queue.clear();
                        self.rt.stop_sound_voice();
                    } else {
                        l.playing = None;
                        self.voice_queue = self
                            .log
                            .iter()
                            .filter(|e| e.marked)
                            .filter_map(|e| e.voice.clone())
                            .collect();
                        self.playing_marked = true;
                    }
                }
                CLOSE => self.close_screen(),
                _ => {}
            }
        }
        if d != 0 {
            if let Some(Screen::FamilyLog(l)) = &mut self.screen {
                backlog::scroll(l, d, len);
                let shown = backlog::entry(l.window, l.back, len, 0);
                if l.window {
                    self.family_log_scrolled(shown)?;
                }
            }
        }
        Ok(())
    }

    /// Advances the transitions and the sample text. `before` is the clock
    /// of the last tick.
    pub(crate) fn family_tick(&mut self, before: u64) -> Result<()> {
        let clock = self.ui.clock;
        match &mut self.screen {
            Some(Screen::FamilyMenu(m)) => {
                if let Some(anim) = m.anim {
                    self.frame = None;
                    let done = anim.done(clock);
                    match anim.kind {
                        AnimKind::Switch { to } if anim.passes(clock) >= PASSES && m.page != to => {
                            if m.page.settings() {
                                self.rt.system.settings.sound_page = m.page == Page::Sound;
                                self.rt.system_changed = true;
                            }
                            self.family_enter(to);
                        }
                        _ => {}
                    }
                    if done {
                        if anim.kind == AnimKind::Close {
                            self.finish_close();
                        } else if let Some(Screen::FamilyMenu(m)) = &mut self.screen {
                            m.anim = None;
                        }
                    }
                } else if m.page == Page::Config {
                    let st = &self.rt.system.settings;
                    let at = |t: u64| config::sample_chars(st.text_speed, t - m.opened.min(t));
                    if st.typewriter && at(before) != at(clock) {
                        self.frame = None;
                    }
                }
            }
            Some(Screen::FamilyLog(l)) => {
                if clock.saturating_sub(l.opened) <= PASSES * super::PASS_MS + clock - before {
                    self.frame = None;
                }
                let again =
                    l.window && self.rt.system.settings.log_voice_loop && !self.rt.voice_playing();
                if let (true, Some(i)) = (again, l.playing) {
                    let file = self.log.get(i).and_then(|e| e.voice.clone());
                    if let Some(file) = file {
                        self.rt.replay_voice(&file)?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// The frame of a page or of the backlog.
    pub(crate) fn family_frame(&mut self) -> Result<Canvas> {
        // The backlog lies over the game picture without its message
        // window (the full screen's own background lets it through).
        let mut canvas = match &self.screen {
            Some(Screen::FamilyLog(_)) => {
                self.renderer
                    .render_scene(&self.rt.scene, &mut self.rt.assets, false)?
            }
            _ => self.renderer.canvas(),
        };
        let gate = match &self.screen {
            Some(Screen::FamilyMenu(m)) => Some(self.family_gate(m.from_title)),
            _ => None,
        };
        let shown = self.family_hidden_voice_shown();
        let Some(sys) = &self.ap_system else {
            return Ok(canvas);
        };
        let clock = self.ui.clock;
        // The dialog is up: the screen under it shows no hover.
        let mut ui = self.ui.clone();
        if self.dialog.is_some() {
            ui.hover = None;
            ui.pressed = None;
        }
        let voice_playing = self.rt.voice_playing();
        let text = self.renderer.text();
        let assets = &mut self.rt.assets;
        let st = &self.rt.system.settings;
        let mut fade = None;
        match &self.screen {
            Some(Screen::FamilyMenu(m)) => {
                let Some(gate) = gate else {
                    return Ok(canvas);
                };
                let modes = Modes {
                    skip: self.ui.skip,
                    auto: self.ui.auto,
                };
                let page = Frame {
                    sys,
                    ui: &ui,
                    st,
                    modes,
                    shown,
                };
                // How far the buttons are in, and the content's opacity.
                let (mut slide, mut content) = (1.0, 1.0);
                if let Some(a) = m.anim {
                    let p = a.passes(clock) as f32 / PASSES as f32;
                    match a.kind {
                        AnimKind::Open => (slide, fade) = (p, Some(p)),
                        AnimKind::Close => (slide, fade) = (1.0 - p, Some(1.0 - p)),
                        AnimKind::Switch { to } if m.page == to => content = p - 1.0,
                        AnimKind::Switch { .. } => content = 1.0 - p,
                    }
                }
                let (bg_name, sheet_name) = match m.page {
                    Page::Config => ("system_bg.akb", "system_p.akb"),
                    Page::Sound => ("sound_bg.akb", "sound_p.akb"),
                    Page::Save | Page::Load => (sys.tables.save_bg, sys.tables.save_sheet),
                };
                let background = assets.image(bg_name)?;
                let sheet = assets.image(sheet_name)?;
                canvas.draw(&background, 0, 0, false);
                let mut full = canvas.clone();
                page.content(&mut full, assets, m, &sheet, text, clock)?;
                let content = content.clamp(0.0, 1.0);
                canvas = match content < 1.0 {
                    true => Canvas::blend(&canvas, &full, content, None),
                    false => full,
                };
                menu::draw_strip(&mut canvas, &background);
                let buttons = assets.image("menu_p.akb")?;
                menu::draw(&mut canvas, &buttons, &ui, m.page, gate, slide);
                if let (Some(tr), None) = (text, m.anim) {
                    if let Some(line) = help_line(sys, &ui, m) {
                        menu::draw_help(tr, &mut canvas, &line);
                    }
                }
            }
            Some(Screen::FamilyLog(l)) => {
                let marked_playing = self.playing_marked;
                // The message whose voice is heard.
                let playing = match marked_playing {
                    true => {
                        let marked: Vec<usize> = (0..self.log.len())
                            .filter(|&i| self.log[i].marked && self.log[i].voice.is_some())
                            .collect();
                        marked
                            .len()
                            .checked_sub(self.voice_queue.len() + 1)
                            .map(|k| marked[k])
                    }
                    false => l.playing,
                };
                let shown_screen = LogScreen { playing, ..*l };
                let draw = backlog::Draw {
                    geometry: &sys.tables.log,
                    areas: match l.window {
                        true => &sys.window_log,
                        false => &sys.backlog,
                    },
                    ui: &ui,
                    screen: &shown_screen,
                    log: &self.log,
                    voice_playing,
                    marked_playing,
                    voice_loop: st.log_voice_loop,
                    voice_auto: st.log_voice_auto,
                    line: line_pitch(assets.game().title),
                };
                if l.window {
                    let sheet = assets.image("log_message_p.akb")?;
                    backlog::draw_window(
                        &mut canvas,
                        &draw,
                        &sheet,
                        (st.window_color, st.window_opacity),
                        text,
                    );
                } else {
                    canvas.draw(&assets.image("log_bg.akb")?, 0, 0, false);
                    let sheet = assets.image("log_p.akb")?;
                    backlog::draw_full(&mut canvas, &draw, &sheet, text);
                    let p = clock.saturating_sub(l.opened) / super::PASS_MS;
                    if p < PASSES {
                        fade = Some(p as f32 / PASSES as f32);
                    }
                }
                if let (Some(tr), Some(Button::Screen(id)), false) = (text, ui.hover, l.hidden) {
                    if let Some(line) = backlog::help(l.window, id) {
                        if l.window {
                            // Balloons like those of the message window.
                            use backlog::window_ids;
                            let sheet = assets.image("message_p.akb")?;
                            let area = sys.window_log.iter().find(|a| a.id == id);
                            let (area, place) = match (id, area) {
                                (window_ids::TRACK, _) => (
                                    Some(backlog::window_thumb(&shown_screen, self.log.len())),
                                    BalloonPlace::Left,
                                ),
                                (window_ids::UP | window_ids::DOWN, a) => {
                                    (a.copied(), BalloonPlace::Left)
                                }
                                (_, a) => (a.copied(), BalloonPlace::Over),
                            };
                            if let (Some(area), true) = (area, st.tooltips) {
                                let title = sys.tables.title;
                                draw_family_help(&mut canvas, &sheet, title, line, area, place, tr);
                            }
                        } else {
                            super::letters(
                                tr,
                                &mut canvas,
                                line,
                                LOG_HELP,
                                menu::HELP_SIZE,
                                [255; 4],
                            );
                        }
                    }
                }
            }
            _ => {}
        }
        // The screens fade over the game picture.
        if let Some(t) = fade {
            let under = self.game_frame()?;
            canvas = Canvas::blend(&under, &canvas, t, None);
        }
        Ok(canvas)
    }
}

/// The help line of the backlog: left and baseline.
const LOG_HELP: (f32, f32) = (275.0, 689.0);

fn view(m: &MenuScreen) -> saveload::View {
    saveload::View {
        saving: m.page == Page::Save,
        delete_mode: m.delete_mode,
        top: m.top,
    }
}

fn help_line(sys: &System, ui: &Ui, m: &MenuScreen) -> Option<String> {
    let idle = || m.delete_mode.then(|| saveload::DELETE_PROMPT.to_string());
    let Some(Button::Screen(id)) = ui.hover else {
        return idle();
    };
    if id >= menu_ids::CONFIG {
        return menu::help(id, m.page).map(str::to_string);
    }
    match m.page {
        Page::Config => config::help(id).map(str::to_string),
        Page::Sound => sound::help(sys.tables, id),
        Page::Save | Page::Load => saveload::help(view(m), id).or_else(idle),
    }
}

/// What the content of a page is drawn from.
struct Frame<'a> {
    sys: &'a System,
    ui: &'a Ui,
    st: &'a Settings,
    modes: Modes,
    shown: bool,
}

impl Frame<'_> {
    fn content(
        &self,
        canvas: &mut Canvas,
        assets: &mut Assets,
        m: &MenuScreen,
        sheet: &Arc<Image>,
        text: Option<&TextRenderer>,
        clock: u64,
    ) -> Result<()> {
        let areas: &[Area] = self.sys.areas(m.page, self.shown);
        match m.page {
            Page::Config => {
                let cover = assets.image("system_cover_p.akb")?;
                let draw = config::Draw {
                    tables: self.sys.tables,
                    areas,
                    ui: self.ui,
                    st: self.st,
                    modes: self.modes,
                    scroll: m.scroll,
                    ms: clock.saturating_sub(m.opened),
                };
                config::draw(canvas, &draw, &cover, sheet, text);
            }
            Page::Sound => {
                let name = match self.shown {
                    true => "sound_cover_p.akb",
                    false => "sound_cover_p2.akb",
                };
                let cover = assets.image(name)?;
                let draw = sound::Draw {
                    tables: self.sys.tables,
                    areas,
                    ui: self.ui,
                    st: self.st,
                    scroll: m.scroll,
                };
                sound::draw(canvas, &draw, &cover, sheet);
            }
            Page::Save | Page::Load => {
                let draw = saveload::Draw {
                    geometry: &self.sys.tables.save,
                    areas,
                    ui: self.ui,
                    view: view(m),
                    records: &m.records,
                };
                saveload::draw(canvas, &draw, sheet, text);
            }
        }
        Ok(())
    }
}

/// The mode of the page a save or load button opens.
pub(crate) fn page_of(mode: Mode) -> Page {
    match mode {
        Mode::Save => Page::Save,
        Mode::Load => Page::Load,
    }
}

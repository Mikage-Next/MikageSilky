//! How the session runs these pages: opening and switching, pointer, wheel,
//! the passes of the transitions and drawing. The family's code hands over
//! here.

use std::sync::Arc;

use silky_format::akb::Image;
use silky_format::game::Title;

use super::{backlog, config, menu, saveload, sound, TABLES};
use crate::canvas::Canvas;
use crate::games::apeiria::system::config::Modes;
use crate::games::apeiria::system::sound::{self as family_sound, Channel};
use crate::games::apeiria::system::{
    saveload::Records, Anim, AnimKind, LogScreen, MenuScreen, Page, PASSES,
};
use crate::screens::{Action, Screen};
use crate::session::{Session, State};
use crate::system::Settings;
use crate::ui::Button;
use crate::{Error, Result};

/// Clicks, and back.
const OK_SOUND: &str = "ses_001.wav";
const CANCEL_SOUND: &str = "ses_002.wav";

fn settings_page(p: Page) -> bool {
    matches!(p, Page::Config | Page::Sound)
}

fn list_page(p: Page) -> bool {
    matches!(p, Page::Save | Page::Load)
}

fn cover_name(p: Page) -> &'static str {
    match p {
        Page::Config => "config_cover.akb",
        Page::Sound => "sound_cover.akb",
        Page::Log => "log_cover.akb",
        Page::Save => "save_cover.akb",
        Page::Load => "load_cover.akb",
    }
}

fn view(m: &MenuScreen) -> saveload::View {
    saveload::View {
        saving: m.page == Page::Save,
        delete_mode: m.delete_mode,
        top: m.top,
    }
}

/// How far in the parts of the screen are, each 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Shown {
    /// The whole screen over what lies under it.
    screen: f32,
    /// The page's art and controls over its background.
    content: f32,
    /// The reset button and the delete mode's buttons.
    reset: f32,
    delete: f32,
}

/// Where a page stands `p` of the way through its transition: from 0 to 1,
/// and to 2 when one page gives way to another.
fn shown(anim: Option<(AnimKind, f32)>, page: Page, from: Page) -> Shown {
    let has = |f: fn(Page) -> bool, p: Page| if f(p) { 1.0 } else { 0.0 };
    let still = Shown {
        screen: 1.0,
        content: 1.0,
        reset: has(settings_page, page),
        delete: has(list_page, page),
    };
    match anim {
        None => still,
        Some((AnimKind::Open, p)) => Shown { screen: p, ..still },
        Some((AnimKind::Close, p)) => Shown {
            screen: 1.0 - p,
            ..still
        },
        Some((AnimKind::Switch { to }, p)) => {
            // Out over the first half, in over the second.
            let out = page != to;
            let (old, new) = if out { (page, to) } else { (from, to) };
            // A button both pages have stays where it is.
            let button = |f: fn(Page) -> bool| match (f(old), f(new)) {
                (true, true) => 1.0,
                (true, false) => (1.0 - p).clamp(0.0, 1.0),
                (false, true) => (p - 1.0).clamp(0.0, 1.0),
                (false, false) => 0.0,
            };
            Shown {
                screen: 1.0,
                content: (p - 1.0).abs().min(1.0),
                reset: button(settings_page),
                delete: button(list_page),
            }
        }
    }
}

/// Whether a control is an arrow of a list.
fn arrow(page: Page, id: i32) -> bool {
    match page {
        Page::Save | Page::Load => matches!(id, saveload::ids::UP | saveload::ids::DOWN),
        Page::Log => matches!(id, backlog::ids::UP | backlog::ids::DOWN),
        _ => false,
    }
}

impl Session {
    pub(crate) fn kanoseka_screens(&self) -> bool {
        self.ap_system
            .as_ref()
            .is_some_and(|s| s.tables.title == Title::Kanoseka)
    }

    fn kn_menu(&mut self) -> Option<&mut MenuScreen> {
        match &mut self.screen {
            Some(Screen::FamilyMenu(m)) => Some(m),
            _ => None,
        }
    }

    fn kn_sound(&mut self, file: &str) {
        if let Err(e) = self.rt.play_sound(file) {
            if !matches!(e, Error::Missing(_)) {
                eprintln!("system sound: {e}");
            }
        }
    }

    pub(crate) fn kn_open(&mut self, page: Page) {
        // A right click set to a page that cannot open goes to the settings.
        let page = match page {
            Page::Save
                if self.screen.is_none() && !(self.can_save_here() && self.saves.is_some()) =>
            {
                Page::Config
            }
            Page::Load if self.screen.is_none() && !self.ui.has_saves => Page::Config,
            p => p,
        };
        match page {
            Page::Save if !(self.can_save_here() && self.saves.is_some()) => return,
            Page::Log if self.log.is_empty() || self.state != State::Text => return,
            _ => {}
        }
        // The thumbnail of a save made here.
        if page == Page::Save || page == Page::Load {
            if self.thumb.is_none() && self.can_save_here() {
                self.thumb = self.scene_thumb().ok();
            }
        }
        if !settings_page(page) {
            self.ui.auto = false;
            self.ui.skip = false;
        }
        let clock = self.ui.clock;
        if let Some(m) = self.kn_menu() {
            if m.page != page && m.anim.is_none() {
                m.dragging = None;
                m.anim = Some(Anim {
                    kind: AnimKind::Switch { to: page },
                    start: clock,
                });
            }
        } else {
            let from_title = self.state == State::Title;
            let screen = MenuScreen::new(page, TABLES.grid(), clock, from_title);
            self.screen = Some(Screen::FamilyMenu(screen));
            self.kn_enter(page);
            if let Some(m) = self.kn_menu() {
                m.kn.title_help = from_title;
            }
        }
        self.ui.hover = None;
        self.frame = None;
    }

    /// Sets a page up as it comes into view.
    fn kn_enter(&mut self, page: Page) {
        let records = match &self.saves {
            Some(saves) if list_page(page) => Records::read(saves),
            _ => Default::default(),
        };
        if page == Page::Log {
            for e in &mut self.log {
                e.marked = false;
            }
        }
        let clock = self.ui.clock;
        let Some(m) = self.kn_menu() else {
            return;
        };
        m.kn.from = m.page;
        m.kn.title_help = false;
        m.kn.log = LogScreen::new(false, false, clock);
        m.page = page;
        m.delete_mode = false;
        m.records = records;
        m.opened = clock;
        m.top = saveload::first_top(m.records.newest_manual(), page == Page::Save);
    }

    /// Keeps what leaving the settings pages keeps.
    fn kn_leave_page(&mut self, page: Page) {
        if settings_page(page) {
            self.rt.system.settings.sound_page = page == Page::Sound;
            self.rt.system_changed = true;
            self.flush_system();
        }
    }

    /// Starts the way out of the pages.
    fn kn_leave(&mut self, after: Option<Action>) {
        let clock = self.ui.clock;
        let Some(m) = self.kn_menu() else {
            return;
        };
        if m.anim.is_some() {
            return;
        }
        m.dragging = None;
        m.kn.after = after;
        m.anim = Some(Anim {
            kind: AnimKind::Close,
            start: clock,
        });
        let page = m.page;
        self.kn_leave_page(page);
        self.ui.hover = None;
        self.frame = None;
    }

    /// Back or a right click: the delete mode ends first, then the pages go.
    pub(crate) fn kn_close(&mut self) {
        let Some(m) = self.kn_menu() else {
            return;
        };
        if m.anim.is_some() {
            return;
        }
        let deleting = std::mem::take(&mut m.delete_mode);
        self.kn_sound(CANCEL_SOUND);
        if !deleting {
            self.kn_leave(None);
        }
        self.frame = None;
    }

    pub(crate) fn kn_hit(&self, x: i32, y: i32) -> Option<Button> {
        let sys = self.ap_system.as_ref()?;
        let Some(Screen::FamilyMenu(m)) = &self.screen else {
            return None;
        };
        if m.anim.is_some() {
            return None;
        }
        let st = &self.rt.system.settings;
        let gate = self.family_gate(m.from_title);
        let modes = Modes {
            skip: self.ui.skip,
            auto: self.ui.auto,
        };
        sys.areas(m.page, true)
            .iter()
            .filter(|a| a.contains(x, y))
            .find(|a| {
                let id = a.id;
                if id >= menu::ids::CONFIG {
                    return menu::enabled(gate, m.page, id);
                }
                match m.page {
                    Page::Config => !config::slider(st, modes, id).is_some_and(|(_, on)| !on),
                    Page::Sound => !sound::channel(id)
                        .is_some_and(|(c, bar)| bar && !family_sound::enabled(st, c)),
                    Page::Save | Page::Load => saveload::enabled(view(m), &m.records, id),
                    Page::Log => backlog::enabled(m.kn.log.back, &self.log, id),
                }
            })
            .map(|a| Button::Screen(a.id))
    }

    /// A click on an enabled control.
    pub(crate) fn kn_press(&mut self, id: i32) -> Result<()> {
        self.frame = None;
        let Some(m) = self.kn_menu() else {
            return Ok(());
        };
        if m.anim.is_some() {
            return Ok(());
        }
        m.kn.clicked = Some(Button::Screen(id));
        let page = m.page;
        if id >= menu::ids::CONFIG {
            if id == menu::ids::BACK {
                self.kn_close();
                return Ok(());
            }
            self.kn_sound(OK_SOUND);
            match id {
                menu::ids::RESET => self.kn_reset(),
                menu::ids::TITLE => self.kn_leave(Some(Action::Title)),
                menu::ids::QUIT => self.kn_leave(Some(Action::Quit)),
                _ => {
                    if let Some(to) = menu::page_of(id) {
                        self.kn_open(to);
                    }
                }
            }
            return Ok(());
        }
        match page {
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
                    self.kn_sound(OK_SOUND);
                }
            }
            Page::Sound => {
                let old = self.rt.system.settings.clone();
                if sound::apply(&mut self.rt.system.settings, id) {
                    self.settings_changed(old);
                    self.kn_sound(OK_SOUND);
                }
            }
            Page::Save | Page::Load => {
                let Some(m) = self.kn_menu() else {
                    return Ok(());
                };
                let mut v = view(m);
                let click = saveload::click(&mut v, &m.records, id);
                m.top = v.top;
                m.delete_mode = v.delete_mode;
                self.kn_sound(OK_SOUND);
                match click {
                    saveload::Click::Show => {}
                    saveload::Click::QuickSave => {
                        self.save(crate::save::QUICK)?;
                        self.family_refresh();
                    }
                    saveload::Click::LoadNow(slot) => {
                        self.thumb = None;
                        self.load(&slot)?;
                    }
                    saveload::Click::Ask(action) => self.ask(action)?,
                }
            }
            Page::Log => self.kn_log_press(id)?,
        }
        Ok(())
    }

    fn kn_log_press(&mut self, id: i32) -> Result<()> {
        let len = self.log.len();
        let Some(m) = self.kn_menu() else {
            return Ok(());
        };
        let back = m.kn.log.back;
        if !backlog::enabled(back, &self.log, id) {
            return Ok(());
        }
        self.kn_sound(OK_SOUND);
        let at = |first: i32| backlog::entry(back, len, (id - first) as usize);
        let step = |d: isize| (back as isize + d).clamp(0, backlog::max_back(len) as isize);
        let mut to = None;
        match id {
            0..=2 => {
                if let Some(i) = at(backlog::ids::ROW) {
                    self.kn_voice(i)?;
                }
            }
            512..=514 => {
                if let Some(e) = at(backlog::ids::CHECK).and_then(|i| self.log.get_mut(i)) {
                    e.marked = !e.marked;
                }
            }
            768..=770 => {
                if let Some(i) = at(backlog::ids::JUMP) {
                    self.ask(Action::Jump(i))?;
                }
            }
            backlog::ids::UP => to = Some(step(1)),
            backlog::ids::DOWN => to = Some(step(-1)),
            backlog::ids::PAGE_UP => to = Some(step(backlog::ROWS as isize)),
            backlog::ids::PAGE_DOWN => to = Some(step(-(backlog::ROWS as isize))),
            backlog::ids::PLAY_MARKED => {
                if self.playing_marked {
                    self.playing_marked = false;
                    self.voice_queue.clear();
                    self.rt.stop_sound_voice();
                } else {
                    self.voice_queue = self
                        .log
                        .iter()
                        .filter(|e| e.marked)
                        .filter_map(|e| e.voice.clone())
                        .collect();
                    self.playing_marked = true;
                }
            }
            _ => {}
        }
        if let (Some(to), Some(m)) = (to, self.kn_menu()) {
            m.kn.log.back = to as usize;
        }
        Ok(())
    }

    fn kn_voice(&mut self, i: usize) -> Result<()> {
        if !self.rt.system.settings.voice_on {
            return Ok(());
        }
        let Some(file) = self.log.get(i).and_then(|e| e.voice.clone()) else {
            return Ok(());
        };
        self.voice_queue.clear();
        self.playing_marked = false;
        if let Some(m) = self.kn_menu() {
            m.kn.log.playing = Some(i);
        }
        self.rt.replay_voice(&file)
    }

    /// The marked message heard now: the queue holds those still to come.
    fn kn_marked_playing(&self) -> Option<usize> {
        let marked: Vec<usize> = (0..self.log.len())
            .filter(|&i| self.log[i].marked && self.log[i].voice.is_some())
            .collect();
        let k = marked.len().checked_sub(self.voice_queue.len() + 1)?;
        marked.get(k).copied()
    }

    fn kn_reset(&mut self) {
        let Some(page) = self.kn_menu().map(|m| m.page) else {
            return;
        };
        let old = self.rt.system.settings.clone();
        let new = Settings::for_title(self.rt.assets.game().title);
        match page {
            Page::Config => {
                config::reset(&mut self.rt.system.settings, &new);
                // Neither mode is on in a new install.
                self.ui.skip = false;
                self.ui.auto = false;
            }
            Page::Sound => family_sound::reset(&mut self.rt.system.settings, &new),
            _ => return,
        }
        self.settings_changed(old);
    }

    /// The sample of a bar's channel. One still heard is not started again,
    /// and music that plays is left alone.
    fn kn_sample(&mut self, channel: Channel) -> Result<()> {
        let Some(tables) = self.ap_system.as_ref().map(|s| s.tables) else {
            return Ok(());
        };
        let [bgm, voice, se, _] = tables.samples;
        let playing = self.rt.voice_playing();
        let played = match channel {
            Channel::All | Channel::Music if !self.rt.music_playing() => {
                self.rt.play_music_once(bgm)
            }
            Channel::Voice if !playing => self.rt.replay_voice(voice),
            Channel::Effect if !self.rt.sample_playing(false) => self.rt.play_sound(se),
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

    pub(crate) fn kn_grab(&mut self, id: i32, x: i32, y: i32) {
        let st = &self.rt.system.settings;
        let modes = Modes {
            skip: self.ui.skip,
            auto: self.ui.auto,
        };
        let Some(Screen::FamilyMenu(m)) = &mut self.screen else {
            return;
        };
        if m.anim.is_some() {
            return;
        }
        let held = match m.page {
            Page::Config => config::slider(st, modes, id).is_some_and(|(_, on)| on),
            Page::Sound => {
                sound::channel(id).is_some_and(|(c, bar)| bar && family_sound::enabled(st, c))
            }
            Page::Save | Page::Load => id == saveload::ids::TRACK,
            Page::Log => id == backlog::ids::TRACK,
        };
        if !held {
            return;
        }
        if list_page(m.page) {
            m.kn.anchor = saveload::grab(y, view(m));
        }
        m.dragging = Some(id);
        self.kn_drag(x, y);
    }

    /// The held control follows the pointer.
    pub(crate) fn kn_drag(&mut self, x: i32, y: i32) -> bool {
        let len = self.log.len();
        let Some(sys) = &self.ap_system else {
            return false;
        };
        let Some(Screen::FamilyMenu(m)) = &mut self.screen else {
            return false;
        };
        let Some(id) = m.dragging else {
            return false;
        };
        let area = sys.areas(m.page, true).iter().find(|a| a.id == id).copied();
        let mut sample = None;
        match (m.page, area) {
            (Page::Config, Some(a)) => {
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
            (Page::Sound, Some(a)) => {
                if let Some((c, true)) = sound::channel(id) {
                    let old = self.rt.system.settings.clone();
                    let v = sound::bar_value(&a, x);
                    family_sound::set_volume(&mut self.rt.system.settings, c, v);
                    self.settings_changed(old);
                    sample = Some(c);
                }
            }
            (Page::Save | Page::Load, _) => {
                m.top = saveload::top_at(y, m.kn.anchor, m.page == Page::Save);
            }
            (Page::Log, _) => m.kn.log.back = backlog::back_at(y, backlog::max_back(len)),
            _ => {}
        }
        if let Some(c) = sample {
            if let Err(e) = self.kn_sample(c) {
                eprintln!("sound sample: {e}");
            }
        }
        self.frame = None;
        true
    }

    /// A volume's sample stops when its bar is let go.
    pub(crate) fn kn_release(&mut self) {
        let Some(m) = self.kn_menu() else {
            return;
        };
        let held = m.dragging.filter(|_| m.page == Page::Sound);
        match held.and_then(sound::channel) {
            Some((Channel::Voice | Channel::Character(_), true)) => self.rt.stop_sound_voice(),
            _ => {}
        }
    }

    /// A notch of the wheel: a row of the list, or a message of the backlog,
    /// which closes below the newest.
    pub(crate) fn kn_wheel(&mut self, up: bool) -> Result<()> {
        let len = self.log.len();
        let Some(m) = self.kn_menu() else {
            return Ok(());
        };
        if m.anim.is_some() {
            return Ok(());
        }
        match m.page {
            Page::Save | Page::Load => {
                let max = saveload::max_top(m.page == Page::Save) as i32;
                let d = if up { -1 } else { 1 };
                m.top = (m.top as i32 + d).clamp(0, max) as usize;
            }
            Page::Log if up => m.kn.log.back = (m.kn.log.back + 1).min(backlog::max_back(len)),
            Page::Log if m.kn.log.back == 0 => self.kn_leave(None),
            Page::Log => m.kn.log.back -= 1,
            _ => {}
        }
        self.frame = None;
        Ok(())
    }

    pub(crate) fn kn_tick(&mut self, before: u64) -> Result<()> {
        let clock = self.ui.clock;
        let marked = match self.playing_marked {
            true => self.kn_marked_playing(),
            false => None,
        };
        let len = self.log.len();
        let hovered = self.ui.hover;
        let asking = self.dialog.is_some();
        let st = &self.rt.system.settings;
        let (typewriter, speed) = (st.typewriter, st.text_speed);
        let Some(Screen::FamilyMenu(m)) = &mut self.screen else {
            return Ok(());
        };
        if hovered.is_some() {
            m.kn.title_help = false;
        }
        if !asking && hovered != m.kn.clicked {
            m.kn.clicked = None;
        }
        let Some(anim) = m.anim else {
            if m.page == Page::Config {
                use crate::games::apeiria::system::config::sample_chars;
                let at = |t: u64| sample_chars(speed, t.saturating_sub(m.opened));
                if typewriter && at(before) != at(clock) {
                    self.frame = None;
                }
            }
            // Playing the marked voices, the list follows.
            if let (Page::Log, Some(i)) = (m.page, marked) {
                let row =
                    |back| (0..backlog::ROWS).any(|r| backlog::entry(back, len, r) == Some(i));
                if !row(m.kn.log.back) {
                    m.kn.log.back = (len - 1 - i).min(backlog::max_back(len));
                    self.frame = None;
                }
            }
            return Ok(());
        };
        self.frame = None;
        let done = anim.done(clock);
        if let AnimKind::Switch { to } = anim.kind {
            if anim.passes(clock) >= PASSES && m.page != to {
                let page = m.page;
                self.kn_leave_page(page);
                self.kn_enter(to);
            }
        }
        if !done {
            return Ok(());
        }
        if anim.kind == AnimKind::Close {
            let after = self.kn_menu().and_then(|m| m.kn.after.take());
            self.finish_close();
            // What lies under the pointer lights up without its moving.
            let (x, y) = self.ui.pointer;
            self.ui.hover = self.hit(x, y);
            if let Some(action) = after {
                self.ask(action)?;
            }
        } else if let Some(m) = self.kn_menu() {
            m.anim = None;
        }
        Ok(())
    }

    /// The frame of a page.
    pub(crate) fn kn_frame(&mut self) -> Result<Canvas> {
        let under = self.game_frame()?;
        let mut ui = self.ui.clone();
        let Some(Screen::FamilyMenu(m)) = &self.screen else {
            return Ok(under);
        };
        if self.dialog.is_some() {
            ui.hover = m.kn.clicked;
        }
        if m.kn.clicked.is_some() && ui.hover == m.kn.clicked {
            // The arrows of the lists are the exception: they go dark.
            match m.kn.clicked {
                Some(Button::Screen(id)) if arrow(m.page, id) => ui.unlit = ui.hover,
                clicked => ui.pressed = clicked,
            }
        }
        let gate = self.family_gate(m.from_title);
        let marked = match self.playing_marked {
            true => self.kn_marked_playing(),
            false => None,
        };
        let playing_marked = self.playing_marked;
        let voice_playing = self.rt.voice_playing();
        let Some(sys) = &self.ap_system else {
            return Ok(under);
        };
        let clock = self.ui.clock;
        let anim = m
            .anim
            .map(|a| (a.kind, a.passes(clock) as f32 / PASSES as f32));
        let at = shown(anim, m.page, m.kn.from);
        let text = self.renderer.text();
        let assets = &mut self.rt.assets;
        let st = &self.rt.system.settings;
        let art = menu::art(m.page);
        let background = assets.image("system_base.akb")?;
        let sheet = assets.image(art.sheet)?;
        let cover = assets.image(cover_name(m.page))?;
        // The settings page's colour sample shows what lies under.
        let hole = (m.page == Page::Config).then_some(config::SAMPLE_BOX);
        let mut page = under.clone();
        draw_around(&mut page, &background, hole);
        let mut full = page.clone();
        draw_around(&mut full, &cover, hole);
        let areas = sys.areas(m.page, true);
        match m.page {
            Page::Config => {
                config::draw_sample_box(&mut full, st);
                let draw = config::Draw {
                    areas,
                    ui: &ui,
                    st,
                    modes: Modes {
                        skip: self.ui.skip,
                        auto: self.ui.auto,
                    },
                    ms: clock.saturating_sub(m.opened),
                };
                config::draw(&mut full, &draw, &sheet, text);
            }
            Page::Sound => {
                let draw = sound::Draw { areas, ui: &ui, st };
                sound::draw(&mut full, &draw, &sheet);
            }
            Page::Save | Page::Load => {
                let draw = saveload::Draw {
                    areas,
                    ui: &ui,
                    view: view(m),
                    records: &m.records,
                };
                saveload::draw(&mut full, &draw, &sheet, text);
            }
            Page::Log => {
                let mut screen = LogScreen::new(false, false, m.kn.log.opened);
                screen.back = m.kn.log.back;
                screen.playing = match playing_marked {
                    true => marked,
                    false => m.kn.log.playing,
                };
                let draw = backlog::Draw {
                    areas,
                    ui: &ui,
                    screen: &screen,
                    log: &self.log,
                    voice_playing,
                    marked_playing: playing_marked,
                };
                backlog::draw(&mut full, &draw, &sheet, text);
            }
        }
        let mut canvas = match at.content < 1.0 {
            true => Canvas::blend(&page, &full, at.content, None),
            false => full,
        };
        if at.screen < 1.0 {
            canvas = Canvas::blend(&under, &canvas, at.screen, None);
        }
        let bar = menu::In {
            bar: at.screen,
            reset: at.reset,
        };
        menu::draw(&mut canvas, &sheet, &ui, m.page, gate, bar);
        if at.delete > 0.0 {
            // Between the list and another page, their own sheet.
            let sheet = assets.image("save_p.akb")?;
            let y = menu::rise(menu::BUTTON_Y, at.delete.min(at.screen));
            saveload::draw_delete_buttons(&mut canvas, &sheet, &ui, view(m), &m.records, y);
        }
        if let (Some(tr), None) = (text, m.anim) {
            let id = match ui.hover {
                Some(Button::Screen(id)) => Some(id),
                _ => None,
            };
            let line = match id {
                Some(id) if id >= menu::ids::CONFIG => menu::help(id, m.page).map(str::to_string),
                Some(id) => match m.page {
                    Page::Config => config::help(id).map(str::to_string),
                    Page::Sound => sound::help(sys.tables.voices, id),
                    Page::Save | Page::Load => saveload::help(view(m), id),
                    Page::Log => backlog::help(id).map(str::to_string),
                },
                None if m.delete_mode => Some(saveload::DELETE_PROMPT.to_string()),
                None if m.kn.title_help => Some(menu::TITLE_HELP.to_string()),
                None => None,
            };
            if let Some(line) = line {
                menu::help_line(tr, &mut canvas, &line);
            }
        }
        menu::top_strip(&mut canvas, at.screen);
        Ok(canvas)
    }
}

/// Draws a full screen picture but for the hole.
fn draw_around(canvas: &mut Canvas, image: &Arc<Image>, hole: Option<(i32, i32, u32, u32)>) {
    let (w, h) = (image.width as i32, image.height as i32);
    let Some((x, y, hw, hh)) = hole else {
        canvas.draw(image, 0, 0, false);
        return;
    };
    let (right, bottom) = (x + hw as i32, y + hh as i32);
    for (l, t, r, b) in [
        (0, 0, w, y),
        (0, y, x, bottom),
        (right, y, w, bottom),
        (0, bottom, w, h),
    ] {
        if r > l && b > t {
            let part = (l as u32, t as u32, (r - l) as u32, (b - t) as u32);
            canvas.draw_part(image, part, l, t, false, 255);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switch_fades_out_and_in_and_keeps_shared_buttons() {
        let to = AnimKind::Switch { to: Page::Sound };
        let half = shown(Some((to, 0.5)), Page::Config, Page::Config);
        assert_eq!((half.content, half.reset, half.screen), (0.5, 1.0, 1.0));
        let to = AnimKind::Switch { to: Page::Log };
        let half = shown(Some((to, 0.5)), Page::Config, Page::Config);
        assert_eq!(half.reset, 0.5);
        let done = shown(Some((to, 2.0)), Page::Log, Page::Config);
        assert_eq!((done.content, done.reset), (1.0, 0.0));
    }
}

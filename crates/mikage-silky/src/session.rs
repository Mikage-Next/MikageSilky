// SPDX-License-Identifier: GPL-3.0-or-later
//! A game session for an app host: the engine's [`Session`] with fonts,
//! input, a pulled audio mixer and wgpu presentation into the host's view.
//! The C interface (`lib.rs`) and the headless runner both drive this type.

use std::collections::BTreeSet;
use std::path::PathBuf;

use silky_format::game::Game;
use silky_runtime::audio::Mixer;
use silky_runtime::compose::Compositor;
use silky_runtime::games::apeiria::keys::Arrow;
use silky_runtime::games::doukyuusei::town::dir;
use silky_runtime::mikage::HostControls;
use silky_runtime::render::Canvas;
use silky_runtime::save::Saves;
use silky_runtime::text::TextRenderer;
use silky_runtime::{Config as RuntimeConfig, Language, Session, State};

use crate::audio::{AudioOutput, SAMPLE_RATE};
use crate::gpu::{GpuView, Shown};
use crate::input::{self, command, control, vk};
use crate::log;

/// Longest step of the clock; a pause (the app in the background) must not
/// run the game ahead.
const MAX_STEP_MS: u32 = 250;

pub struct Config {
    pub game_dir: PathBuf,
    /// Saves and settings; `<game_dir>/savedata` when `None`.
    pub save_dir: Option<PathBuf>,
    /// `None`: the game's first language.
    pub language: Option<Language>,
    /// Font files, in fallback order.
    pub fonts: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Running,
    Ended,
    Failed(String),
}

pub struct MobileSession {
    session: Session,
    mixer: Mixer,
    /// The host's view (its address, to tell a new view from a resize) and
    /// what draws into it.
    view: Option<(usize, GpuView)>,
    /// Draws frames to bytes when there is no view (the runner).
    headless: Option<Compositor>,
    /// Where the game picture sits in the surface, in drawable pixels;
    /// the whole game screen while there is no surface.
    rect: (u32, u32, u32, u32),
    game_size: (u32, u32),
    /// Arrow keys held (the walking map of 同級生 Remake) and Shift or Ctrl.
    held: u8,
    fast_keys: (bool, bool),
    /// The picture needs drawing again.
    dirty: bool,
    status: Status,
    reported: BTreeSet<String>,
}

fn language_name(l: Language) -> &'static str {
    match l {
        Language::English => "English",
        Language::SimplifiedChinese => "Simplified Chinese",
        Language::TraditionalChinese => "Traditional Chinese",
        Language::Japanese => "Japanese",
    }
}

/// The languages of the game in `dir`, the default first.
pub fn languages(dir: &std::path::Path) -> Result<Vec<Language>, String> {
    let game =
        Game::open(dir).map_err(|e| format!("cannot open game folder {}: {e}", dir.display()))?;
    Ok(silky_runtime::assets::languages(&game))
}

impl MobileSession {
    pub fn open(config: Config) -> Result<Self, String> {
        let game = Game::open(&config.game_dir)
            .map_err(|e| format!("cannot open game folder {}: {e}", config.game_dir.display()))?;
        let available = silky_runtime::assets::languages(&game);
        let language = match config.language {
            None => available[0],
            Some(l) if available.contains(&l) => l,
            Some(l) => {
                let have: Vec<_> = available.iter().map(|l| language_name(*l)).collect();
                return Err(format!(
                    "this game has no {} text (it has: {})",
                    language_name(l),
                    have.join(", ")
                ));
            }
        };
        if config.fonts.is_empty() {
            return Err("no font registered".into());
        }
        let data = config
            .fonts
            .iter()
            .map(|f| std::fs::read(f).map_err(|e| format!("reading {}: {e}", f.display())))
            .collect::<Result<Vec<_>, _>>()?;
        let text = TextRenderer::new(&data).map_err(|e| e.to_string())?;
        let mixer = Mixer::new(SAMPLE_RATE);
        let runtime_config = RuntimeConfig {
            language,
            audio: mixer.clone(),
            ..RuntimeConfig::default()
        };
        let title = game.title;
        let mut session = Session::new(game, runtime_config, Some(text), "start.mes")
            .map_err(|e| format!("starting the game: {e}"))?;
        let save_dir = config
            .save_dir
            .unwrap_or_else(|| config.game_dir.join("savedata"));
        std::fs::create_dir_all(&save_dir)
            .map_err(|e| format!("save folder {}: {e}", save_dir.display()))?;
        session.set_saves(Saves::new(save_dir));
        let game_size = session.screen_size();
        log::emit(
            log::INFO,
            &format!(
                "opened {title:?} in {} ({}x{}); languages: {}",
                language_name(language),
                game_size.0,
                game_size.1,
                available
                    .iter()
                    .map(|l| language_name(*l))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
        let mut s = Self {
            session,
            mixer,
            view: None,
            headless: None,
            rect: (0, 0, game_size.0, game_size.1),
            game_size,
            held: 0,
            fast_keys: (false, false),
            dirty: true,
            status: Status::Running,
            reported: BTreeSet::new(),
        };
        s.log_unhandled();
        Ok(s)
    }

    pub fn screen_size(&self) -> (u32, u32) {
        self.game_size
    }

    pub fn state(&self) -> State {
        self.session.state()
    }

    pub fn status(&self) -> &Status {
        &self.status
    }

    /// The engine's session, for tools.
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// Starts drawing into a view: `make_surface` creates the wgpu surface
    /// on the instance. Called again with the same `view_id` it only sets
    /// the new size.
    pub fn attach(
        &mut self,
        view_id: usize,
        size: (u32, u32),
        make_surface: impl FnOnce(
            &wgpu::Instance,
        ) -> Result<wgpu::Surface<'static>, Box<dyn std::error::Error>>,
    ) -> Result<(), String> {
        if size.0 == 0 || size.1 == 0 {
            return Err("the view has no size".into());
        }
        match &mut self.view {
            Some((id, gpu)) if *id == view_id => gpu.resize(size.0, size.1),
            _ => {
                // The old surface goes first: a view takes one at a time.
                self.view = None;
                let gpu = GpuView::new(make_surface, size).map_err(|e| e.to_string())?;
                self.view = Some((view_id, gpu));
                self.headless = None;
                self.session.set_recording(true);
            }
        }
        self.rect = input::letterbox(size.0, size.1, self.game_size);
        self.session.set_output_height(self.rect.3);
        self.dirty = true;
        Ok(())
    }

    /// Stops drawing; the game goes on without a picture.
    pub fn detach(&mut self) {
        self.view = None;
        self.rect = (0, 0, self.game_size.0, self.game_size.1);
    }

    /// For the runner: frames to bytes without a view. Returns whether the
    /// GPU compositor is there; without it frames come from the software
    /// canvas.
    pub fn enable_headless(&mut self, height: u32) -> bool {
        self.rect = (0, 0, self.game_size.0, self.game_size.1);
        self.session.set_output_height(height);
        self.dirty = true;
        match Compositor::headless() {
            Some(c) => {
                self.headless = Some(c);
                self.session.set_recording(true);
                true
            }
            None => {
                self.session.set_recording(false);
                false
            }
        }
    }

    /// The current picture as RGBA bytes (the runner's screenshots).
    pub fn snapshot(&mut self) -> Result<Canvas, String> {
        let frame = self.session.frame().map_err(|e| e.to_string())?;
        match &mut self.headless {
            Some(c) if frame.ops().is_some() => c
                .render_rgba(frame)
                .ok_or_else(|| "the compositor drew nothing".to_string()),
            _ => Ok(frame.clone()),
        }
    }

    fn fail(&mut self, message: String) {
        log::emit(log::ERROR, &message);
        self.status = Status::Failed(message);
    }

    fn log_unhandled(&mut self) {
        let unhandled = &self.session.rt.unhandled;
        if unhandled.len() == self.reported.len() {
            return;
        }
        for what in unhandled.keys() {
            if self.reported.insert(what.clone()) {
                log::emit(log::WARN, &format!("not handled yet: {what}"));
            }
        }
    }

    /// After anything that ran the game: note an end or an error and ask
    /// for a new picture.
    fn after(&mut self, r: silky_runtime::Result<()>) {
        self.dirty = true;
        if let Err(e) = r {
            self.fail(e.to_string());
        } else if self.session.state() == State::Ended && self.status == Status::Running {
            self.status = Status::Ended;
        }
        self.log_unhandled();
    }

    /// Advances the clock, runs the game and draws when there is a view.
    pub fn step(&mut self, dt_ms: u32) -> Status {
        if self.status != Status::Running {
            return self.status.clone();
        }
        let dt = u64::from(dt_ms.min(MAX_STEP_MS));
        let was_dirty = self.dirty;
        match self.session.tick(dt) {
            Ok(redraw) => {
                self.after(Ok(()));
                // Only a changed picture is drawn again.
                self.dirty = was_dirty || redraw;
            }
            Err(e) => self.after(Err(e)),
        }
        // An ended or failed game keeps its last picture.
        if self.dirty && matches!(self.status, Status::Running | Status::Ended) {
            if let Err(e) = self.draw() {
                self.fail(e);
            }
        }
        self.status.clone()
    }

    fn draw(&mut self) -> Result<(), String> {
        let Some((_, gpu)) = &mut self.view else {
            self.dirty = false;
            return Ok(());
        };
        let (w, h) = gpu.size();
        self.rect = input::letterbox(w, h, self.game_size);
        self.session.set_output_height(self.rect.3);
        let frame = self.session.frame().map_err(|e| e.to_string())?;
        match gpu.present(frame, self.rect).map_err(|e| e.to_string())? {
            Shown::Presented => self.dirty = false,
            // Out of date or timed out: the next step draws again.
            Shown::Skipped => self.dirty = true,
        }
        Ok(())
    }

    /// A pointer event at `x`, `y` in drawable pixels (game pixels while
    /// there is no surface).
    pub fn pointer(&mut self, phase: i32, x: f32, y: f32) {
        let (gx, gy) = input::to_game(x, y, self.rect, self.game_size);
        self.pointer_game(phase, gx, gy, input::is_cancel(x, y));
    }

    fn pointer_game(&mut self, phase: i32, x: i32, y: i32, cancel: bool) {
        self.dirty = true;
        self.session.pointer_move(x, y);
        if cancel {
            return;
        }
        let r = match phase {
            input::POINTER_LEFT_DOWN => self.session.pointer_down(x, y),
            input::POINTER_LEFT_UP => self.session.pointer_up(x, y),
            input::POINTER_RIGHT_UP => self.session.secondary_click(),
            // Moves, and right down, which does nothing.
            _ => Ok(()),
        };
        self.after(r);
    }

    /// One call per notch; positive is up.
    pub fn wheel(&mut self, notches: i32) {
        for _ in 0..notches.unsigned_abs().min(64) {
            let r = self.session.wheel(notches > 0);
            self.after(r);
        }
    }

    fn set_held(&mut self) {
        let fast = self.fast_keys.0 || self.fast_keys.1;
        self.session.set_held_keys(self.held, fast);
    }

    /// A Windows virtual-key code going down or up.
    pub fn key(&mut self, code: u32, down: bool) {
        let arrow = match code {
            vk::LEFT => Some((dir::LEFT, Arrow::Left)),
            vk::UP => Some((dir::UP, Arrow::Up)),
            vk::RIGHT => Some((dir::RIGHT, Arrow::Right)),
            vk::DOWN => Some((dir::DOWN, Arrow::Down)),
            _ => None,
        };
        if let Some((bit, _)) = arrow {
            if down {
                self.held |= bit;
            } else {
                self.held &= !bit;
            }
            self.set_held();
        }
        match code {
            vk::CONTROL => {
                self.fast_keys.0 = down;
                self.set_held();
                // At messages it skips, read text or not.
                self.session.set_ctrl(down);
                return;
            }
            vk::SHIFT => {
                self.fast_keys.1 = down;
                self.set_held();
                return;
            }
            _ => {}
        }
        if !down {
            return;
        }
        let r = match code {
            vk::ENTER => self.session.enter(),
            vk::SPACE => self.session.proceed(),
            vk::ESCAPE => self.session.escape(),
            vk::DELETE => self.session.delete_key(),
            vk::NUMPAD0 => self.session.numpad0(),
            // On a text screen Backspace is an edit, as the player's
            // keyboard text of it is.
            vk::BACKSPACE if self.session.wants_text() => {
                self.session.text_input("\u{8}");
                Ok(())
            }
            vk::BACKSPACE => self.session.backspace_key(),
            _ => match arrow {
                // The point the extras' pointer moved to is for a desktop
                // pointer; a touch screen has none.
                Some((_, a)) => self.session.arrow(a).map(|_| ()),
                None => return,
            },
        };
        self.after(r);
    }

    /// Typed text (the name entry).
    pub fn text(&mut self, text: &str) {
        self.session.preedit("");
        self.session.text_input(text);
        self.after(Ok(()));
    }

    /// A command of the app's button bar (`SILKY_COMMAND_*`). Returns
    /// whether it did something.
    pub fn command(&mut self, command: i32) -> bool {
        let s = &mut self.session;
        let r = match command {
            command::AUTO => Ok(s.host_toggle_auto()),
            command::SKIP => Ok(s.host_toggle_skip()),
            command::QUICK_SAVE => s.host_quick_save(),
            command::QUICK_LOAD => s.host_quick_load(),
            command::BACKLOG => Ok(s.host_open_backlog()),
            command::SAVE => Ok(s.host_open_save(false)),
            command::LOAD => Ok(s.host_open_save(true)),
            _ => Ok(false),
        };
        match r {
            Ok(done) => {
                self.after(Ok(()));
                done
            }
            Err(e) => {
                self.after(Err(e));
                false
            }
        }
    }

    pub fn host_controls(&self) -> HostControls {
        self.session.host_controls()
    }

    /// The `SILKY_CONTROL_*` bits.
    pub fn control_state(&self) -> u32 {
        let c = self.session.host_controls();
        [
            (c.auto_on, control::AUTO_ON),
            (c.skip_on, control::SKIP_ON),
            (c.can_auto, control::CAN_AUTO),
            (c.can_skip, control::CAN_SKIP),
            (c.can_quick_save, control::CAN_QUICK_SAVE),
            (c.can_quick_load, control::CAN_QUICK_LOAD),
            (c.can_backlog, control::CAN_BACKLOG),
            (c.can_save, control::CAN_SAVE),
            (c.can_load, control::CAN_LOAD),
            (c.wants_arrows, control::WANTS_ARROWS),
            (c.wants_text, control::WANTS_TEXT),
        ]
        .into_iter()
        .filter(|(on, _)| *on)
        .fold(0, |bits, (_, bit)| bits | bit)
    }

    /// The app left or came back to the foreground.
    pub fn set_focused(&mut self, focused: bool) {
        if !focused {
            self.held = 0;
            // Ctrl stays: the app holds it for its Skip button, which stays
            // lit while the app is away, and lets go of it itself.
            self.fast_keys.1 = false;
            self.set_held();
            self.session.flush_system();
        }
        self.dirty = true;
    }

    /// An output for the host's audio thread.
    pub fn audio(&self) -> AudioOutput {
        AudioOutput::new(self.mixer.clone())
    }

    /// Writes the settings and ends the session.
    pub fn close(mut self) {
        self.session.flush_system();
    }
}

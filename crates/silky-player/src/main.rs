//! Desktop player: a window that shows a [`Session`] and forwards mouse and
//! keyboard input to it.
//!
//! Frames come from the software renderer and are scaled to the window by
//! the GPU through wgpu (in software with `--software`, or when there is
//! no GPU), letterboxed to 16:9. The GPU also draws E-mote characters.

mod gpu;
mod menu;

use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use clap::Parser;
use silky_format::game::Game;
use silky_runtime::audio::Mixer;
use silky_runtime::display::{Display, Request};
use silky_runtime::render::Canvas;
use silky_runtime::save::Saves;
use silky_runtime::text::TextRenderer;
use silky_runtime::{Config, Language, Session, State};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// Game folder (with Patch.xml or the archives).
    game: PathBuf,
    /// Text language: en, zh-hans, zh-hant or ja (0, 1, 2 also work).
    /// Default: the game's first language.
    #[arg(long)]
    lang: Option<String>,
    /// Font files for the message text, in fallback order. Without one,
    /// the system fonts the game itself uses are tried.
    #[arg(long)]
    font: Vec<PathBuf>,
    /// Script to start with.
    #[arg(long, default_value = "start.mes")]
    start: String,
    /// Folder for save files. Default: a folder named after the game
    /// folder in the user's data folder.
    #[arg(long)]
    saves: Option<PathBuf>,
    /// Draw and scale everything in software, without the GPU.
    #[arg(long)]
    software: bool,
    /// Write the engine calls of the run to this trace file when the
    /// window closes (see docs/trace.md). Each call carries the session
    /// clock in milliseconds.
    #[arg(long)]
    trace: Option<PathBuf>,
}

/// `%APPDATA%\silky-rs\<game>` on Windows, `~/Library/Application
/// Support/silky-rs/<game>` on macOS, `$XDG_DATA_HOME/silky-rs/<game>`
/// (or `~/.local/share/...`) elsewhere.
fn default_save_dir(game: &std::path::Path) -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let base = if cfg!(windows) {
        env("APPDATA")?
    } else if cfg!(target_os = "macos") {
        env("HOME")?.join("Library/Application Support")
    } else {
        env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local/share")))?
    };
    let name = std::fs::canonicalize(game)
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_owned()))
        .unwrap_or_else(|| "game".into());
    Some(base.join("silky-rs").join(name))
}

/// Fonts the game names in its settings, by language, then common
/// fallbacks on other systems.
fn default_fonts(lang: Language) -> Vec<PathBuf> {
    let windows = std::env::var_os("WINDIR")
        .map(|w| PathBuf::from(w).join("Fonts"))
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows\Fonts"));
    let mut names: Vec<PathBuf> = match lang {
        Language::English => vec![windows.join("arial.ttf")],
        Language::SimplifiedChinese => vec![windows.join("msyh.ttc")],
        Language::TraditionalChinese => vec![windows.join("msjh.ttc")],
        Language::Japanese => vec![windows.join("msgothic.ttc")],
    };
    names.extend(
        [
            r"C:\Windows\Fonts\msyh.ttc",
            "/System/Library/Fonts/PingFang.ttc",
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ]
        .map(PathBuf::from),
    );
    names
}

fn load_fonts(cli: &Cli, lang: Language) -> Result<Option<TextRenderer>> {
    let files = if cli.font.is_empty() {
        let found: Vec<_> = default_fonts(lang)
            .into_iter()
            .filter(|p| p.is_file())
            .take(2)
            .collect();
        if found.is_empty() {
            eprintln!("no font found: text is not shown (pass --font)");
            return Ok(None);
        }
        found
    } else {
        cli.font.clone()
    };
    let data = files
        .iter()
        .map(|f| std::fs::read(f).with_context(|| format!("reading {}", f.display())))
        .collect::<Result<Vec<_>>>()?;
    Ok(Some(TextRenderer::new(&data)?))
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let game = Game::open(&cli.game)
        .with_context(|| format!("cannot open game folder {}", cli.game.display()))?;
    let available = silky_runtime::assets::languages(&game);
    let language = match &cli.lang {
        None => available[0],
        Some(name) => Language::parse(name)
            .filter(|l| available.contains(l))
            .with_context(|| format!("--lang {name}: this game has {available:?}"))?,
    };
    let text = load_fonts(&cli, language)?;
    // Keep the stream alive for the whole run.
    let audio = start_audio();
    let config = Config {
        language,
        audio: audio
            .as_ref()
            .map(|a| a.1.clone())
            .unwrap_or_else(Mixer::disabled),
        ..Config::default()
    };
    let title = game.title;
    let mut session = Session::new(game, config, text, &cli.start)?;
    if cli.trace.is_some() {
        // From the first call: start again with recording on.
        session.vm.trace_start();
        session.vm.set_trace_tick(0);
        session.restart()?;
    }
    match cli.saves.clone().or_else(|| default_save_dir(&cli.game)) {
        Some(dir) => session.set_saves(Saves::new(dir)),
        None => eprintln!("no folder for save files: saving is off (pass --saves)"),
    }
    let event_loop = EventLoop::new()?;
    let mut app = App {
        software: cli.software,
        session,
        view: None,
        last_tick: Instant::now(),
        cursor: (0, 0),
        wheel: 0.0,
        held: 0,
        fast: false,
        ctrl: false,
        alt: false,
        shift: false,
        ime: false,
        menu: None,
        error: None,
    };
    event_loop.run_app(&mut app)?;
    if let Some(path) = &cli.trace {
        let mut t = silky_trace::Trace::runtime("silky-player");
        t.game = Some(format!("{title:?}"));
        t.calls = app.session.vm.trace_take();
        t.write(path)
            .with_context(|| format!("writing {}", path.display()))?;
    }
    match app.error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// Opens the default output device and feeds it from a mixer.
fn start_audio() -> Option<(cpal::Stream, Mixer)> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::SampleFormat;
    let device = cpal::default_host().default_output_device()?;
    let supported = match device.default_output_config() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("no sound: {e}");
            return None;
        }
    };
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let channels = config.channels as usize;
    let mixer = Mixer::new(config.sample_rate.0);
    let m = mixer.clone();
    let err = |e| eprintln!("sound: {e}");
    let stream = match format {
        SampleFormat::F32 => device.build_output_stream(
            &config,
            move |out: &mut [f32], _| m.fill(out, channels),
            err,
            None,
        ),
        SampleFormat::I16 => {
            let mut buf = Vec::new();
            device.build_output_stream(
                &config,
                move |out: &mut [i16], _| {
                    buf.resize(out.len(), 0.0);
                    m.fill(&mut buf, channels);
                    for (o, v) in out.iter_mut().zip(&buf) {
                        *o = (v * 32767.0) as i16;
                    }
                },
                err,
                None,
            )
        }
        other => {
            eprintln!("no sound: sample format {other:?}");
            return None;
        }
    };
    match stream.and_then(|s| {
        s.play()
            .map(|_| s)
            .map_err(|e| cpal::BuildStreamError::BackendSpecific {
                err: cpal::BackendSpecificError {
                    description: e.to_string(),
                },
            })
    }) {
        Ok(s) => Some((s, mixer)),
        Err(e) => {
            eprintln!("no sound: {e}");
            None
        }
    }
}

enum Output {
    Gpu(Box<gpu::GpuView>),
    Soft(softbuffer::Surface<Arc<Window>, Arc<Window>>),
}

struct View {
    window: Arc<Window>,
    output: Output,
    /// Where the game picture sits in the window: x, y, width, height.
    rect: (u32, u32, u32, u32),
}

struct App {
    software: bool,
    session: Session,
    view: Option<View>,
    last_tick: Instant,
    /// Cursor in game pixels.
    cursor: (i32, i32),
    /// Trackpad scrolling not yet turned into wheel steps.
    wheel: f64,
    /// Arrow keys held (同級生 Remake's walking map) and Shift or Ctrl.
    held: u8,
    fast: bool,
    /// Ctrl is held (Ctrl+V pastes).
    ctrl: bool,
    /// Alt and Shift are held (the keys of the game's key table).
    alt: bool,
    shift: bool,
    /// The input method is on (the name entry).
    ime: bool,
    /// The window menu of the games that have one.
    menu: Option<menu::WindowMenu>,
    error: Option<anyhow::Error>,
}

const FRAME: Duration = Duration::from_micros(16_667);
const FRAME_SLACK: Duration = Duration::from_millis(3);

impl App {
    fn fail(&mut self, event_loop: &ActiveEventLoop, e: impl Into<anyhow::Error>) {
        self.error = Some(e.into());
        event_loop.exit();
    }

    fn to_game(&self, p: PhysicalPosition<f64>) -> (i32, i32) {
        let Some(view) = &self.view else {
            return (0, 0);
        };
        let (x, y, w, h) = view.rect;
        let (sw, sh) = self.session.screen_size();
        let gx = (p.x - x as f64) * sw as f64 / w.max(1) as f64;
        let gy = (p.y - y as f64) * sh as f64 / h.max(1) as f64;
        (gx.floor() as i32, gy.floor() as i32)
    }

    /// Moves the system pointer to a place on the game screen.
    fn warp(&mut self, (gx, gy): (i32, i32)) {
        self.cursor = (gx, gy);
        let Some(view) = &self.view else {
            return;
        };
        let (x, y, w, h) = view.rect;
        let (sw, sh) = self.session.screen_size();
        let px = x as f64 + (gx as f64 + 0.5) * w as f64 / sw as f64;
        let py = y as f64 + (gy as f64 + 0.5) * h as f64 / sh as f64;
        let _ = view
            .window
            .set_cursor_position(PhysicalPosition::new(px, py));
    }

    fn redraw(&mut self) -> Result<()> {
        let Some(view) = &mut self.view else {
            return Ok(());
        };
        let size = view.window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return Ok(());
        };
        view.rect = letterbox(size.width, size.height);
        self.session.set_output_height(view.rect.3);
        let frame = self.session.frame()?;
        match &mut view.output {
            Output::Gpu(g) => g.present(frame, size.width, size.height, view.rect)?,
            Output::Soft(surface) => {
                surface.resize(w, h).map_err(|e| anyhow::anyhow!("{e}"))?;
                let mut buf = surface.buffer_mut().map_err(|e| anyhow::anyhow!("{e}"))?;
                blit(frame, &mut buf, size.width, size.height, view.rect);
                buf.present().map_err(|e| anyhow::anyhow!("{e}"))?;
            }
        }
        Ok(())
    }

    fn after_input(&mut self, event_loop: &ActiveEventLoop, r: silky_runtime::Result<()>) {
        if let Err(e) = r {
            return self.fail(event_loop, e);
        }
        if self.session.state() == State::Ended {
            event_loop.exit();
        }
        self.window_requests();
        if let Some(v) = &self.view {
            // English types on the keyboard; only the other languages
            // use the input method.
            let wants = self.session.wants_ime();
            if wants != self.ime {
                self.ime = wants;
                v.window.set_ime_allowed(wants);
            }
            v.window.request_redraw();
        }
    }
}

impl App {
    /// Carries out what the game asked of the window (display mode, size)
    /// and greys and checks the menu as the game is now.
    fn window_requests(&mut self) {
        let Some(view) = &self.view else {
            return;
        };
        let w = &view.window;
        for r in self.session.take_window_requests() {
            match r {
                Request::Display(Display::Windowed) => {
                    w.set_minimized(false);
                    w.set_fullscreen(None);
                    if let Some(m) = &self.menu {
                        m.set_visible(w, true);
                    }
                }
                Request::Display(Display::FullScreen) => {
                    w.set_minimized(false);
                    if let Some(m) = &self.menu {
                        m.set_visible(w, false);
                    }
                    w.set_fullscreen(Some(Fullscreen::Borderless(None)));
                }
                Request::Display(Display::Minimised) => w.set_minimized(true),
                Request::WindowSize(width, height) => {
                    let _ = w.request_inner_size(PhysicalSize::new(width, height));
                }
            }
        }
        if let Some(m) = &self.menu {
            m.sync(&self.session);
        }
    }

    /// Tells the game the window's size, and the display mode when the
    /// system changed it (shown again after being minimised, full screen
    /// left by the system).
    fn window_changed(&mut self) {
        let Some(view) = &self.view else {
            return;
        };
        let w = &view.window;
        let size = w.inner_size();
        let largest = w
            .current_monitor()
            .map(|m| m.size())
            .unwrap_or(PhysicalSize::new(0, 0));
        self.session
            .nanairo_set_window_size((size.width, size.height), (largest.width, largest.height));
        let (mode, before) = self.session.display();
        let minimised = w.is_minimized() == Some(true);
        let now = match mode {
            Display::Minimised if !minimised && size.width > 0 => before,
            Display::FullScreen if !minimised && w.fullscreen().is_none() => Display::Windowed,
            Display::Windowed if w.fullscreen().is_some() => Display::FullScreen,
            m => m,
        };
        if now != mode {
            self.session.display_changed(now);
            if let Some(m) = &self.menu {
                m.set_visible(w, now != Display::FullScreen);
                m.sync(&self.session);
            }
        }
    }
}

/// The Windows key code of a key the game's key table may hold.
fn virtual_key(k: &Key) -> Option<u16> {
    match k {
        Key::Named(NamedKey::Enter) => Some(0x0d),
        Key::Named(NamedKey::F4) => Some(0x73),
        _ => None,
    }
}

/// The walking map's direction bit of an arrow key.
fn arrow_bit(k: NamedKey) -> u8 {
    use silky_runtime::games::doukyuusei::town::dir;
    match k {
        NamedKey::ArrowUp => dir::UP,
        NamedKey::ArrowDown => dir::DOWN,
        NamedKey::ArrowLeft => dir::LEFT,
        NamedKey::ArrowRight => dir::RIGHT,
        _ => 0,
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.view.is_some() {
            return;
        }
        let title = self
            .session
            .nanairo_window_title()
            .unwrap_or_else(|| "Silky Player".to_string());
        let attrs = Window::default_attributes()
            .with_title(title)
            .with_inner_size(LogicalSize::new(1280, 720))
            .with_min_inner_size(LogicalSize::new(320, 180));
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => return self.fail(event_loop, e),
        };
        let gpu = if self.software {
            None
        } else {
            match gpu::GpuView::new(window.clone()) {
                Ok(g) => Some(g),
                Err(e) => {
                    eprintln!("no GPU ({e}): drawing in software");
                    None
                }
            }
        };
        let output = match gpu {
            Some(g) => {
                self.session.set_recording(true);
                Output::Gpu(Box::new(g))
            }
            None => match softbuffer::Context::new(window.clone())
                .and_then(|ctx| softbuffer::Surface::new(&ctx, window.clone()))
            {
                Ok(surface) => Output::Soft(surface),
                Err(e) => return self.fail(event_loop, anyhow::anyhow!("{e}")),
            },
        };
        self.menu = menu::WindowMenu::new(&self.session, &window);
        let size = window.inner_size();
        self.view = Some(View {
            window,
            output,
            rect: letterbox(size.width, size.height),
        });
        self.window_changed();
        // The mode the game starts in (きまぐれテンプテーション's kept full
        // screen).
        self.window_requests();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            // なないろリンカネーション asks first, and ignores the close
            // button while a box is up.
            WindowEvent::CloseRequested => match self.session.close_requested() {
                Ok(true) => {
                    self.session.flush_system();
                    event_loop.exit();
                }
                r => self.after_input(event_loop, r.map(|_| ())),
            },
            WindowEvent::Focused(true) => {
                self.window_changed();
                self.after_input(event_loop, Ok(()));
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.redraw() {
                    self.fail(event_loop, e);
                }
            }
            WindowEvent::Resized(_) => {
                self.window_changed();
                if let Some(v) = &self.view {
                    v.window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = self.to_game(position);
                let (x, y) = self.cursor;
                self.session.pointer_move(x, y);
                if let Some(v) = &self.view {
                    v.window.set_cursor_visible(!self.session.own_cursor());
                }
                self.after_input(event_loop, Ok(()));
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let (x, y) = self.cursor;
                let r = match (button, state) {
                    (MouseButton::Left, ElementState::Pressed) => self.session.pointer_down(x, y),
                    (MouseButton::Left, ElementState::Released) => self.session.pointer_up(x, y),
                    (MouseButton::Right, ElementState::Released) => self.session.secondary_click(),
                    _ => Ok(()),
                };
                self.after_input(event_loop, r);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                // One step per notch, or per 40 pixels of trackpad travel.
                self.wheel += match delta {
                    MouseScrollDelta::LineDelta(_, y) => y.signum() as f64 * 40.0,
                    MouseScrollDelta::PixelDelta(p) => p.y,
                };
                if self.wheel.abs() >= 40.0 {
                    let r = self.session.wheel(self.wheel > 0.0);
                    self.wheel = 0.0;
                    self.after_input(event_loop, r);
                }
            }
            WindowEvent::Ime(Ime::Commit(text)) => {
                self.session.preedit("");
                self.session.text_input(&text);
                self.after_input(event_loop, Ok(()));
            }
            WindowEvent::Ime(Ime::Preedit(text, _)) => {
                self.session.preedit(&text);
                self.after_input(event_loop, Ok(()));
            }
            WindowEvent::Ime(Ime::Disabled) => {
                self.session.preedit("");
                self.after_input(event_loop, Ok(()));
            }
            WindowEvent::ModifiersChanged(m) => {
                self.ctrl = m.state().control_key();
                self.alt = m.state().alt_key();
                self.shift = m.state().shift_key();
                self.session.set_ctrl(self.ctrl);
                self.fast = m.state().shift_key() || m.state().control_key();
                self.session.set_held_keys(self.held, self.fast);
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Released => {
                if let Key::Named(k) = event.logical_key {
                    self.held &= !arrow_bit(k);
                    self.session.set_held_keys(self.held, self.fast);
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if let Key::Named(k) = event.logical_key {
                    self.held |= arrow_bit(k);
                    self.session.set_held_keys(self.held, self.fast);
                }
                // The game's key table (Alt+F4, Alt+Enter).
                if self.alt && !event.repeat {
                    let cmd = virtual_key(&event.logical_key).and_then(|k| {
                        self.session
                            .nanairo_key_command(k, true, self.ctrl, self.shift)
                    });
                    if let Some(cmd) = cmd {
                        let r = self.session.nanairo_menu_command(cmd);
                        return self.after_input(event_loop, r);
                    }
                }
                // Ctrl+V pastes on the screens that take text, once per
                // press; the runtime has no clipboard code.
                if self.ctrl
                    && !event.repeat
                    && event.physical_key == PhysicalKey::Code(KeyCode::KeyV)
                {
                    if self.session.wants_text() {
                        if let Some(text) = clipboard_text() {
                            self.session.paste(&text);
                        }
                    }
                    self.after_input(event_loop, Ok(()));
                    return;
                }
                // Keypad 0 cancels a dialog, as Escape does; its digit
                // still goes on to the text path.
                if event.physical_key == PhysicalKey::Code(KeyCode::Numpad0) && !event.repeat {
                    let r = self.session.numpad0();
                    if r.is_err() {
                        return self.after_input(event_loop, r);
                    }
                }
                let r = match event.logical_key {
                    Key::Named(NamedKey::Enter) => self.session.enter(),
                    Key::Named(NamedKey::Space) => self.session.space(),
                    Key::Named(NamedKey::Escape) => self.session.escape(),
                    Key::Named(NamedKey::Delete) => self.session.delete_key(),
                    Key::Named(NamedKey::F1) if !event.repeat => self.session.f1_key(),
                    Key::Named(NamedKey::Backspace) if !self.session.wants_text() => {
                        self.session.backspace_key()
                    }
                    Key::Named(
                        k @ (NamedKey::ArrowUp
                        | NamedKey::ArrowDown
                        | NamedKey::ArrowLeft
                        | NamedKey::ArrowRight),
                    ) => {
                        use silky_runtime::games::apeiria::keys::Arrow;
                        let a = match k {
                            NamedKey::ArrowUp => Arrow::Up,
                            NamedKey::ArrowDown => Arrow::Down,
                            NamedKey::ArrowLeft => Arrow::Left,
                            _ => Arrow::Right,
                        };
                        self.session.arrow(a).map(|to| {
                            if let Some(p) = to {
                                self.warp(p);
                            }
                        })
                    }
                    _ => {
                        if let Some(t) = &event.text {
                            self.session.text_input(t);
                        }
                        Ok(())
                    }
                };
                self.after_input(event_loop, r);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // Timers wake a little early or late (on Windows in steps of about
        // 15.6 ms), so a tick goes out when the frame is nearly due, and
        // only whole milliseconds are taken off the clock.
        let chosen = self.menu.as_ref().map(|m| m.chosen()).unwrap_or_default();
        for id in chosen {
            let r = self.session.nanairo_menu_command(id);
            self.after_input(event_loop, r);
        }
        let now = Instant::now();
        let ms = now.duration_since(self.last_tick).as_millis() as u64;
        if now + FRAME_SLACK >= self.last_tick + FRAME && ms > 0 {
            self.last_tick += Duration::from_millis(ms);
            match self.session.tick(ms) {
                Ok(true) => self.after_input(event_loop, Ok(())),
                Ok(false) => {
                    if let Some(m) = &self.menu {
                        m.sync(&self.session);
                    }
                }
                Err(e) => return self.fail(event_loop, e),
            }
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.last_tick + FRAME));
    }
}

/// The clipboard's text, if it holds any.
fn clipboard_text() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok()
}

/// The largest 16:9 rectangle centred in a window.
fn letterbox(w: u32, h: u32) -> (u32, u32, u32, u32) {
    // Every game's screen is 16:9.
    let (sw, sh) = (16u64, 9u64);
    let (fw, fh) = if w as u64 * sh > h as u64 * sw {
        ((h as u64 * sw / sh) as u32, h)
    } else {
        (w, (w as u64 * sh / sw) as u32)
    };
    ((w - fw) / 2, (h - fh) / 2, fw.max(1), fh.max(1))
}

/// Scales the frame into the window buffer (0RGB), bilinear, with black
/// bars around it.
fn blit(frame: &Canvas, buf: &mut [u32], w: u32, h: u32, rect: (u32, u32, u32, u32)) {
    let (rx, ry, rw, rh) = rect;
    buf.fill(0);
    let fw = frame.width as usize;
    let px = |x: usize, y: usize| -> [f32; 3] {
        let i = (y * fw + x) * 4;
        let p = &frame.rgba[i..i + 3];
        [p[0] as f32, p[1] as f32, p[2] as f32]
    };
    let sx = frame.width as f32 / rw as f32;
    let sy = frame.height as f32 / rh as f32;
    for y in 0..rh.min(h - ry) {
        let fy = ((y as f32 + 0.5) * sy - 0.5).max(0.0);
        let y0 = (fy as usize).min(frame.height as usize - 1);
        let y1 = (y0 + 1).min(frame.height as usize - 1);
        let ty = fy - y0 as f32;
        let row = &mut buf[((ry + y) * w + rx) as usize..][..rw.min(w - rx) as usize];
        for (x, out) in row.iter_mut().enumerate() {
            let fx = ((x as f32 + 0.5) * sx - 0.5).max(0.0);
            let x0 = (fx as usize).min(fw - 1);
            let x1 = (x0 + 1).min(fw - 1);
            let tx = fx - x0 as f32;
            let (a, b, c, d) = (px(x0, y0), px(x1, y0), px(x0, y1), px(x1, y1));
            let mut rgb = [0u32; 3];
            for k in 0..3 {
                let top = a[k] + (b[k] - a[k]) * tx;
                let bottom = c[k] + (d[k] - c[k]) * tx;
                rgb[k] = (top + (bottom - top) * ty).round() as u32;
            }
            *out = (rgb[0] << 16) | (rgb[1] << 8) | rgb[2];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::letterbox;

    #[test]
    fn letterbox_fits_16_9() {
        assert_eq!(letterbox(1280, 720), (0, 0, 1280, 720));
        assert_eq!(letterbox(1920, 1200), (0, 60, 1920, 1080));
        assert_eq!(letterbox(1000, 720), (0, 79, 1000, 562));
    }
}

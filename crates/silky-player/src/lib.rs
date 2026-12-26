//! The player window: shows a [`Session`] and forwards mouse, keyboard and
//! touch input to it. The desktop player and the mobile apps share it.
//!
//! Frames come from the software renderer and are scaled to the window by
//! the GPU through wgpu (in software with `--software`, or when there is
//! no GPU), letterboxed to 16:9. The GPU also draws E-mote characters.

pub mod gpu;
mod menu;

use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use silky_runtime::audio::Mixer;
use silky_runtime::display::{Display, Request};
use silky_runtime::render::Canvas;
use silky_runtime::{Session, State};
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{
    ElementState, Ime, MouseButton, MouseScrollDelta, Touch, TouchPhase, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowAttributes, WindowId};

/// The sound output: a stream on the default device, fed from a mixer.
pub struct Audio {
    stream: cpal::Stream,
    pub mixer: Mixer,
}

impl Audio {
    fn pause(&self) {
        use cpal::traits::StreamTrait;
        let _ = self.stream.pause();
    }

    fn play(&self) {
        use cpal::traits::StreamTrait;
        let _ = self.stream.play();
    }
}

/// Opens the default output device and feeds it from a mixer.
pub fn start_audio() -> Option<Audio> {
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
        Ok(stream) => Some(Audio { stream, mixer }),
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

/// A place in the window: x, y, width, height.
pub type Rect = (u32, u32, u32, u32);

/// A picture of the frontend's own, shown beside or over the game's at the
/// window's own pixels. It is opaque.
pub struct Patch {
    /// Tells pictures apart: a changed picture takes a new number.
    pub id: u64,
    pub picture: Canvas,
    pub at: (u32, u32),
}

/// A window and what draws into it.
pub struct View {
    window: Arc<Window>,
    output: Output,
    /// Where the game picture sits in the window.
    rect: Rect,
    /// The place the frontend gave the picture, instead of the middle.
    place: Option<Rect>,
    patches: Vec<Patch>,
}

impl View {
    /// Opens a window and its output: the GPU, or software when asked or
    /// when there is no GPU.
    pub fn open(
        event_loop: &ActiveEventLoop,
        attrs: WindowAttributes,
        software: bool,
    ) -> Result<Self> {
        let window = Arc::new(event_loop.create_window(attrs)?);
        let gpu = if software {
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
            Some(g) => Output::Gpu(Box::new(g)),
            None => Output::Soft(
                softbuffer::Context::new(window.clone())
                    .and_then(|ctx| softbuffer::Surface::new(&ctx, window.clone()))
                    .map_err(|e| anyhow::anyhow!("{e}"))?,
            ),
        };
        let size = full_size(&window);
        Ok(Self {
            window,
            output,
            rect: letterbox(size.width, size.height),
            place: None,
            patches: Vec::new(),
        })
    }

    pub fn window(&self) -> &Window {
        &self.window
    }

    /// Whether frames go through the GPU (and can be recorded).
    pub fn gpu(&self) -> bool {
        matches!(self.output, Output::Gpu(_))
    }

    /// The size of the whole window, in its pixels.
    pub fn size(&self) -> (u32, u32) {
        let s = full_size(&self.window);
        (s.width, s.height)
    }

    /// Puts the game picture (16:9) somewhere other than the middle of the
    /// window, until the window changes size; `None` is the middle again.
    pub fn set_place(&mut self, place: Option<Rect>) {
        self.place = place;
    }

    /// The frontend's own pictures, drawn over the game in this order.
    pub fn set_patches(&mut self, patches: Vec<Patch>) {
        self.patches = patches;
    }

    /// Fits the 16:9 picture to the window as it is now; the window's size,
    /// or `None` while it has none.
    pub fn layout(&mut self) -> Option<(NonZeroU32, NonZeroU32)> {
        let (width, height) = self.size();
        let (w, h) = (NonZeroU32::new(width)?, NonZeroU32::new(height)?);
        self.rect = match self.place {
            Some(r) if r.0 + r.2 <= width && r.1 + r.3 <= height => r,
            _ => letterbox(width, height),
        };
        Some((w, h))
    }

    /// The height of the picture in the window.
    pub fn picture_height(&self) -> u32 {
        self.rect.3
    }

    /// Shows a frame, scaled into the picture's place.
    pub fn present(&mut self, frame: &Canvas) -> Result<()> {
        let Some((w, h)) = self.layout() else {
            return Ok(());
        };
        self.show(frame, w, h, self.rect)
    }

    /// Shows a picture over the whole window, for the frontend's own
    /// screens; the patches are left out.
    pub fn present_page(&mut self, page: &Canvas) -> Result<()> {
        let Some((w, h)) = self.layout() else {
            return Ok(());
        };
        self.patches.clear();
        self.show(page, w, h, (0, 0, w.get(), h.get()))
    }

    fn show(&mut self, frame: &Canvas, w: NonZeroU32, h: NonZeroU32, rect: Rect) -> Result<()> {
        let (width, height) = (w.get(), h.get());
        match &mut self.output {
            Output::Gpu(g) => g.present(frame, width, height, rect, &self.patches)?,
            Output::Soft(surface) => {
                surface.resize(w, h).map_err(|e| anyhow::anyhow!("{e}"))?;
                let mut buf = surface.buffer_mut().map_err(|e| anyhow::anyhow!("{e}"))?;
                blit(frame, &mut buf, width, height, rect);
                for p in &self.patches {
                    patch(p, &mut buf, width, height);
                }
                buf.present().map_err(|e| anyhow::anyhow!("{e}"))?;
            }
        }
        Ok(())
    }

    /// A window position in the pixels of a screen of `size`.
    pub fn to_screen(&self, p: PhysicalPosition<f64>, size: (u32, u32)) -> (i32, i32) {
        let (x, y, w, h) = self.rect;
        let gx = (p.x - x as f64) * size.0 as f64 / w.max(1) as f64;
        let gy = (p.y - y as f64) * size.1 as f64 / h.max(1) as f64;
        (gx.floor() as i32, gy.floor() as i32)
    }
}

/// The whole window. On iOS winit's inner size leaves out the edges the
/// system keeps clear, but the picture and the touches cover them.
fn full_size(window: &Window) -> PhysicalSize<u32> {
    if cfg!(target_os = "ios") {
        window.outer_size()
    } else {
        window.inner_size()
    }
}

/// How the player behaves on its platform.
#[derive(Clone, Copy, Default)]
pub struct Options {
    /// Draw and scale everything in software, without the GPU.
    pub software: bool,
    /// Take touches as the pointer: a tap clicks; the system's back key is
    /// a right click. The frontend asks for typed text itself.
    pub touch: bool,
    /// With `touch`, a second finger is a right click.
    pub second_finger: bool,
    /// Stay in the event loop when the game ends or fails, for a frontend
    /// that goes on to something else ([`App::ended`]).
    pub keep_running: bool,
}

/// The finger that acts as the pointer, while down.
struct Finger {
    id: u64,
    /// A second finger came: this one no longer clicks.
    cancelled: bool,
}

pub struct App {
    options: Options,
    session: Session,
    audio: Option<Audio>,
    view: Option<View>,
    ended: bool,
    finger: Option<Finger>,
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
    /// A player for a session; the window opens when the event loop
    /// resumes, unless one is given with [`App::attach`]. `audio` plays
    /// the session's mixer.
    pub fn new(session: Session, audio: Option<Audio>, options: Options) -> Self {
        Self {
            options,
            session,
            audio,
            view: None,
            ended: false,
            finger: None,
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
        }
    }

    /// Shows the game in a window that is already open.
    pub fn attach(&mut self, view: View) {
        self.session.set_recording(view.gpu());
        self.view = Some(view);
        self.window_changed();
        self.window_requests();
        if let Some(v) = &self.view {
            v.window.request_redraw();
        }
    }

    /// The window, taken back for another use.
    pub fn detach(&mut self) -> Option<View> {
        self.menu = None;
        self.view.take()
    }

    pub fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    pub fn view_mut(&mut self) -> Option<&mut View> {
        self.view.as_mut()
    }

    /// Hands the session something the frontend's own controls ask for (a
    /// wheel step, a right click), as if it came from an input device.
    pub fn act(
        &mut self,
        event_loop: &ActiveEventLoop,
        f: impl FnOnce(&mut Session) -> silky_runtime::Result<()>,
    ) {
        if self.ended {
            return;
        }
        let r = f(&mut self.session);
        self.after_input(event_loop, r);
    }

    /// Lets go of the finger that is the pointer without a click: the
    /// frontend took its movement for something else.
    pub fn drop_touch(&mut self, event_loop: &ActiveEventLoop) {
        if self.finger.take().is_some_and(|f| !f.cancelled) {
            self.act(event_loop, |s| s.pointer_up(-1, -1));
        }
    }

    /// The game ended, was closed or failed.
    pub fn ended(&self) -> bool {
        self.ended
    }

    /// Why the game stopped, if it failed.
    pub fn take_error(&mut self) -> Option<anyhow::Error> {
        self.error.take()
    }

    fn finish(&mut self, event_loop: &ActiveEventLoop) {
        self.ended = true;
        self.session.flush_system();
        if !self.options.keep_running {
            event_loop.exit();
        }
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, e: impl Into<anyhow::Error>) {
        self.error = Some(e.into());
        self.ended = true;
        if !self.options.keep_running {
            event_loop.exit();
        }
    }

    fn to_game(&self, p: PhysicalPosition<f64>) -> (i32, i32) {
        match &self.view {
            Some(view) => view.to_screen(p, self.session.screen_size()),
            None => (0, 0),
        }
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
        if view.layout().is_none() {
            return Ok(());
        }
        self.session.set_output_height(view.picture_height());
        let frame = self.session.frame()?;
        view.present(frame)
    }

    /// The finger that is the pointer moves, lands or lifts; another
    /// finger on the screen at the same time is a right click.
    fn touch(&mut self, event_loop: &ActiveEventLoop, t: Touch) {
        let p = self.to_game(t.location);
        let r = match (t.phase, &mut self.finger) {
            (TouchPhase::Started, None) => {
                self.finger = Some(Finger {
                    id: t.id,
                    cancelled: false,
                });
                self.cursor = p;
                self.session.pointer_move(p.0, p.1);
                self.session.pointer_down(p.0, p.1)
            }
            (TouchPhase::Started, Some(f)) if !f.cancelled && self.options.second_finger => {
                // Let go of the first finger's press away from everything.
                f.cancelled = true;
                self.session
                    .pointer_up(-1, -1)
                    .and_then(|_| self.session.secondary_click())
            }
            (TouchPhase::Moved, Some(f)) if f.id == t.id && !f.cancelled => {
                self.cursor = p;
                self.session.pointer_move(p.0, p.1);
                Ok(())
            }
            (TouchPhase::Ended | TouchPhase::Cancelled, Some(f)) if f.id == t.id => {
                let cancelled = f.cancelled;
                self.finger = None;
                if cancelled || t.phase == TouchPhase::Cancelled {
                    if cancelled {
                        Ok(())
                    } else {
                        self.session.pointer_up(-1, -1)
                    }
                } else {
                    self.cursor = p;
                    self.session.pointer_move(p.0, p.1);
                    self.session.pointer_up(p.0, p.1)
                }
            }
            _ => Ok(()),
        };
        self.after_input(event_loop, r);
    }

    fn after_input(&mut self, event_loop: &ActiveEventLoop, r: silky_runtime::Result<()>) {
        if let Err(e) = r {
            return self.fail(event_loop, e);
        }
        if self.session.state() == State::Ended {
            return self.finish(event_loop);
        }
        self.window_requests();
        if let Some(v) = &self.view {
            // English types on the keyboard; only the other languages
            // use the input method.
            let wants = self.session.wants_ime() && !self.options.touch;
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
        self.last_tick = Instant::now();
        if let Some(a) = &self.audio {
            a.play();
        }
        if self.view.is_some() || self.ended {
            return;
        }
        let title = self
            .session
            .nanairo_window_title()
            .unwrap_or_else(|| "Silky Player".to_string());
        let attrs = Window::default_attributes().with_title(title);
        // On a phone the window is the screen; iOS would take a size at its
        // word.
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let attrs = attrs
            .with_inner_size(winit::dpi::LogicalSize::new(1280, 720))
            .with_min_inner_size(winit::dpi::LogicalSize::new(320, 180));
        let view = match View::open(event_loop, attrs, self.options.software) {
            Ok(v) => v,
            Err(e) => return self.fail(event_loop, e),
        };
        self.menu = menu::WindowMenu::new(&self.session, &view.window);
        // The mode the game starts in (きまぐれテンプテーション's kept full
        // screen).
        self.attach(view);
    }

    /// The app went to the background: sound stops, the system data is
    /// written, and on Android the window's surface goes away.
    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(a) = &self.audio {
            a.pause();
        }
        self.session.flush_system();
        if cfg!(target_os = "android") {
            self.detach();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            // なないろリンカネーション asks first, and ignores the close
            // button while a box is up.
            WindowEvent::CloseRequested => match self.session.close_requested() {
                Ok(true) => self.finish(event_loop),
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
            WindowEvent::Touch(t) if self.options.touch => self.touch(event_loop, t),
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
                    // The system's back key.
                    Key::Named(NamedKey::BrowserBack | NamedKey::GoBack) if self.options.touch => {
                        self.session.secondary_click()
                    }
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
        if self.ended || self.view.is_none() {
            return;
        }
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
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn clipboard_text() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok()
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn clipboard_text() -> Option<String> {
    None
}

/// Copies a patch into the window buffer.
fn patch(p: &Patch, buf: &mut [u32], w: u32, h: u32) {
    let (x, y) = p.at;
    let (pw, ph) = (p.picture.width, p.picture.height);
    if pw == 0 || x + pw > w || y + ph > h {
        return;
    }
    for (row, line) in p.picture.rgba.chunks_exact(pw as usize * 4).enumerate() {
        let out = &mut buf[((y + row as u32) * w + x) as usize..][..pw as usize];
        for (o, c) in out.iter_mut().zip(line.chunks_exact(4)) {
            *o = (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32;
        }
    }
}

/// The largest 16:9 rectangle centred in a window.
pub fn letterbox(w: u32, h: u32) -> (u32, u32, u32, u32) {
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
    let fw = frame.width as usize;
    if rect == (0, 0, w, h) && (frame.width, frame.height) == (w, h) {
        // Nothing to scale: a page of the mobile app.
        for (out, p) in buf.iter_mut().zip(frame.rgba.chunks_exact(4)) {
            *out = u32::from_be_bytes([0, p[0], p[1], p[2]]);
        }
        return;
    }
    buf.fill(0);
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
    use super::{blit, letterbox, Canvas};

    #[test]
    fn a_page_is_copied_as_it_is() {
        let mut page = Canvas::new(2, 1);
        page.rgba.copy_from_slice(&[1, 2, 3, 255, 4, 5, 6, 255]);
        let mut buf = [0; 2];
        blit(&page, &mut buf, 2, 1, (0, 0, 2, 1));
        assert_eq!(buf, [0x010203, 0x040506]);
    }

    #[test]
    fn letterbox_fits_16_9() {
        assert_eq!(letterbox(1280, 720), (0, 0, 1280, 720));
        assert_eq!(letterbox(1920, 1200), (0, 60, 1920, 1080));
        assert_eq!(letterbox(1000, 720), (0, 79, 1000, 562));
    }
}

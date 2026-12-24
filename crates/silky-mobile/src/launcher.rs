//! The game list, and the player while a game runs.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use silky_format::game::Game;
use silky_player::{App, Options, View};
use silky_runtime::audio::Mixer;
use silky_runtime::render::Canvas;
use silky_runtime::save::Saves;
use silky_runtime::text::TextRenderer;
use silky_runtime::{Config, Language, Session};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

use crate::{fonts, Place};

/// The list is drawn at this size and scaled to the screen.
const SIZE: (u32, u32) = (1280, 720);
const MARGIN: f32 = 64.0;
const TOP: f32 = 136.0;
const ROW: f32 = 84.0;
const ROW_GAP: f32 = 12.0;
/// Travel, in list pixels, that makes a touch a drag instead of a tap.
const DRAG: f32 = 16.0;

const BACKGROUND: [u8; 4] = [22, 22, 28, 255];
const ROW_COLOR: [u8; 4] = [42, 42, 54, 255];
const TEXT: [u8; 4] = [235, 235, 240, 255];
const DIM: [u8; 4] = [150, 150, 165, 255];
const ERROR: [u8; 4] = [255, 130, 120, 255];

/// A game folder the list offers.
struct Entry {
    name: String,
    path: PathBuf,
    languages: Vec<Language>,
}

/// A finger or the mouse button, while down on the list.
struct Press {
    id: Option<u64>,
    from: (f32, f32),
    scroll: f32,
    dragged: bool,
}

enum Mode {
    List,
    /// Choosing the text language of a game.
    Languages(usize),
    Playing(Box<App>),
}

pub struct Launcher {
    place: Place,
    view: Option<View>,
    mode: Mode,
    entries: Vec<Entry>,
    text: Option<TextRenderer>,
    /// Why the last game stopped, when it failed.
    message: Option<String>,
    scroll: f32,
    press: Option<Press>,
    cursor: (f32, f32),
}

impl Launcher {
    pub fn new(place: Place) -> Self {
        let _ = std::fs::create_dir_all(&place.data);
        let text = fonts::load(&place.data, Language::Japanese);
        let mut l = Self {
            place,
            view: None,
            mode: Mode::List,
            entries: Vec::new(),
            text,
            message: None,
            scroll: 0.0,
            press: None,
            cursor: (0.0, 0.0),
        };
        l.scan();
        l
    }

    /// Finds the games: each folder or disc image in the app's folder that
    /// opens as a game.
    fn scan(&mut self) {
        let mut entries: Vec<Entry> = std::fs::read_dir(&self.place.data)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let path = e.path();
                let name = if path.is_dir() {
                    path.file_name()
                } else {
                    path.file_stem()
                };
                let name = name?.to_string_lossy().into_owned();
                if name.starts_with('.') || name == "saves" || name == "fonts" {
                    return None;
                }
                let game = Game::open(&path).ok()?;
                Some(Entry {
                    name,
                    path,
                    languages: silky_runtime::assets::languages(&game),
                })
            })
            .collect();
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        self.entries = entries;
        self.scroll = 0.0;
    }

    fn rows(&self) -> Vec<String> {
        match self.mode {
            Mode::Languages(i) => {
                let mut rows: Vec<String> = self.entries[i]
                    .languages
                    .iter()
                    .map(|l| language_name(*l).to_string())
                    .collect();
                rows.push("Back".into());
                rows
            }
            _ => self.entries.iter().map(|e| e.name.clone()).collect(),
        }
    }

    fn max_scroll(&self) -> f32 {
        let content = self.rows().len() as f32 * (ROW + ROW_GAP);
        (content - (SIZE.1 as f32 - TOP - 24.0)).max(0.0)
    }

    fn draw(&self) -> Canvas {
        let mut c = Canvas::new(SIZE.0, SIZE.1);
        c.fill(0, 0, SIZE.0, SIZE.1, BACKGROUND);
        let Some(t) = &self.text else {
            return c;
        };
        let rows = self.rows();
        for (i, row) in rows.iter().enumerate() {
            let y = TOP + i as f32 * (ROW + ROW_GAP) - self.scroll;
            if y + ROW < TOP - ROW_GAP || y > SIZE.1 as f32 {
                continue;
            }
            let w = SIZE.0 - 2 * MARGIN as u32;
            c.fill(MARGIN as i32, y as i32, w, ROW as u32, ROW_COLOR);
            let name = fit(t, row, 32.0, w as f32 - 48.0 - 200.0);
            t.draw_plain(&mut c, &name, MARGIN + 24.0, y + 54.0, 32.0, TEXT);
            if let (Mode::List, Some(e)) = (&self.mode, self.entries.get(i)) {
                let langs: Vec<&str> = e.languages.iter().map(|l| language_short(*l)).collect();
                let s = langs.join(" ");
                let sw = t.width(&s, 24.0);
                let x = MARGIN + w as f32 - 24.0 - sw;
                t.draw_plain(&mut c, &s, x, y + 52.0, 24.0, DIM);
            }
        }
        // The heading over the rows that scroll under it.
        c.fill(0, 0, SIZE.0, TOP as u32 - ROW_GAP as u32, BACKGROUND);
        let heading = match self.mode {
            Mode::Languages(i) => fit(t, &self.entries[i].name, 40.0, 1100.0),
            _ => "Silky Player".to_string(),
        };
        t.draw_plain(&mut c, &heading, MARGIN, 88.0, 44.0, TEXT);
        if let Mode::List = self.mode {
            let v = concat!("v", env!("CARGO_PKG_VERSION"));
            let vw = t.width(v, 22.0);
            t.draw_plain(&mut c, v, SIZE.0 as f32 - MARGIN - vw, 88.0, 22.0, DIM);
        }
        if rows.is_empty() {
            let lines = [
                "No games yet.".to_string(),
                "Copy each game's folder (the one with its .arc files) into:".to_string(),
                self.place.hint.clone(),
                "then come back to this screen; it looks again each time.".to_string(),
                "Fonts in a \"fonts\" folder there are used for the text.".to_string(),
            ];
            let mut y = TOP + 40.0;
            for (i, line) in lines.iter().enumerate() {
                let colour = if i == 2 { TEXT } else { DIM };
                for part in t.wrap(line, 28.0, SIZE.0 as f32 - 2.0 * MARGIN) {
                    t.draw_plain(&mut c, &part, MARGIN, y, 28.0, colour);
                    y += 42.0;
                }
                y += 10.0;
            }
        }
        if let Some(m) = &self.message {
            let lines = t.wrap(m, 22.0, SIZE.0 as f32 - 2.0 * MARGIN);
            let h = 34.0 * lines.len() as f32 + 20.0;
            let top = SIZE.1 as f32 - h;
            c.fill(0, top as i32, SIZE.0, h as u32, [50, 24, 24, 255]);
            for (i, line) in lines.iter().enumerate() {
                let y = top + 34.0 * (i as f32 + 1.0);
                t.draw_plain(&mut c, line, MARGIN, y, 22.0, ERROR);
            }
        }
        c
    }

    fn redraw(&mut self) {
        let frame = self.draw();
        if let Some(v) = &mut self.view {
            if let Err(e) = v.present(&frame) {
                eprintln!("{e}");
            }
        }
    }

    fn request_redraw(&self) {
        if let Some(v) = &self.view {
            v.window().request_redraw();
        }
    }

    fn to_list(&self, p: PhysicalPosition<f64>) -> (f32, f32) {
        match &self.view {
            Some(v) => {
                let (x, y) = v.to_screen(p, SIZE);
                (x as f32, y as f32)
            }
            None => (0.0, 0.0),
        }
    }

    fn press(&mut self, id: Option<u64>, at: (f32, f32)) {
        if self.press.is_none() {
            self.press = Some(Press {
                id,
                from: at,
                scroll: self.scroll,
                dragged: false,
            });
        }
    }

    fn drag(&mut self, id: Option<u64>, at: (f32, f32)) {
        let max = self.max_scroll();
        let Some(p) = &mut self.press else {
            return;
        };
        if p.id != id {
            return;
        }
        let dy = at.1 - p.from.1;
        if dy.abs() > DRAG {
            p.dragged = true;
        }
        if p.dragged {
            self.scroll = (p.scroll - dy).clamp(0.0, max);
            self.request_redraw();
        }
    }

    fn release(&mut self, event_loop: &ActiveEventLoop, id: Option<u64>, at: (f32, f32)) {
        let Some(p) = self.press.take_if(|p| p.id == id) else {
            return;
        };
        if !p.dragged {
            self.tap(event_loop, at);
        }
    }

    /// The row under a point of the list.
    fn row_at(&self, (x, y): (f32, f32)) -> Option<usize> {
        if x < MARGIN || x > SIZE.0 as f32 - MARGIN || y < TOP {
            return None;
        }
        let y = y - TOP + self.scroll;
        let i = (y / (ROW + ROW_GAP)) as usize;
        let within = y - i as f32 * (ROW + ROW_GAP);
        (within <= ROW && i < self.rows().len()).then_some(i)
    }

    fn tap(&mut self, event_loop: &ActiveEventLoop, at: (f32, f32)) {
        let Some(row) = self.row_at(at) else {
            return;
        };
        match self.mode {
            Mode::List => {
                self.message = None;
                if self.entries[row].languages.len() > 1 {
                    self.mode = Mode::Languages(row);
                    self.scroll = 0.0;
                } else {
                    let lang = self.entries[row].languages[0];
                    self.start(event_loop, row, lang);
                }
            }
            Mode::Languages(game) => match self.entries[game].languages.get(row) {
                Some(&lang) => self.start(event_loop, game, lang),
                None => self.back(),
            },
            Mode::Playing(_) => {}
        }
        self.request_redraw();
    }

    fn back(&mut self) {
        if let Mode::Languages(_) = self.mode {
            self.mode = Mode::List;
            self.scroll = 0.0;
            self.request_redraw();
        }
    }

    /// Starts a game in the window the list was in.
    fn start(&mut self, event_loop: &ActiveEventLoop, game: usize, lang: Language) {
        let Some(view) = self.view.take() else {
            return;
        };
        let entry = &self.entries[game];
        let audio = silky_player::start_audio();
        let mixer = audio
            .as_ref()
            .map(|a| a.mixer.clone())
            .unwrap_or_else(Mixer::disabled);
        match open(&self.place.data, entry, lang, mixer) {
            Ok(session) => {
                let options = Options {
                    touch: true,
                    keep_running: true,
                    ..Options::default()
                };
                let mut app = Box::new(App::new(session, audio, options));
                app.attach(view);
                app.resumed(event_loop);
                self.mode = Mode::Playing(app);
            }
            Err(e) => {
                self.view = Some(view);
                self.message = Some(format!("{}: {e:#}", entry.name));
                self.mode = Mode::List;
            }
        }
    }

    /// Back to the list once the game ended or failed.
    fn after_game(&mut self) {
        let Mode::Playing(app) = &mut self.mode else {
            return;
        };
        if !app.ended() {
            return;
        }
        if let Some(e) = app.take_error() {
            self.message = Some(format!("{e:#}"));
        }
        if let Some(v) = app.detach() {
            self.view = Some(v);
        }
        self.mode = Mode::List;
        self.press = None;
        self.scan();
        if let Some(v) = &self.view {
            v.window().set_ime_allowed(false);
            v.window().set_cursor_visible(true);
        }
        self.request_redraw();
    }
}

/// Opens a game for a language, with its fonts and save folder.
fn open(data: &Path, entry: &Entry, lang: Language, audio: Mixer) -> Result<Session> {
    let game =
        Game::open(&entry.path).with_context(|| format!("cannot open {}", entry.path.display()))?;
    let text = fonts::load(data, lang);
    let config = Config {
        language: lang,
        audio,
        ..Config::default()
    };
    let mut session = Session::new(game, config, text, "start.mes")?;
    session.set_saves(Saves::new(data.join("saves").join(&entry.name)));
    Ok(session)
}

fn window_attributes() -> winit::window::WindowAttributes {
    let attrs = Window::default_attributes()
        .with_title("Silky Player")
        .with_inner_size(winit::dpi::LogicalSize::new(1280, 720));
    #[cfg(target_os = "ios")]
    let attrs = {
        use winit::platform::ios::{ScreenEdge, WindowAttributesExtIOS};
        attrs
            .with_prefers_status_bar_hidden(true)
            .with_prefers_home_indicator_hidden(true)
            .with_preferred_screen_edges_deferring_system_gestures(ScreenEdge::ALL)
    };
    attrs
}

/// A line cut to a width, with an ellipsis when it was longer.
fn fit(t: &TextRenderer, line: &str, size: f32, width: f32) -> String {
    if t.width(line, size) <= width {
        return line.to_string();
    }
    let mut s = String::new();
    for c in line.chars() {
        if t.width(&format!("{s}{c}…"), size) > width {
            break;
        }
        s.push(c);
    }
    s + "…"
}

fn language_name(l: Language) -> &'static str {
    match l {
        Language::English => "English",
        Language::SimplifiedChinese => "简体中文",
        Language::TraditionalChinese => "繁體中文",
        Language::Japanese => "日本語",
    }
}

fn language_short(l: Language) -> &'static str {
    match l {
        Language::English => "EN",
        Language::SimplifiedChinese => "简",
        Language::TraditionalChinese => "繁",
        Language::Japanese => "日",
    }
}

impl ApplicationHandler for Launcher {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Mode::Playing(app) = &mut self.mode {
            app.resumed(event_loop);
            return self.after_game();
        }
        if self.view.is_none() {
            match View::open(event_loop, window_attributes(), false) {
                Ok(v) => self.view = Some(v),
                Err(e) => {
                    eprintln!("{e:#}");
                    return event_loop.exit();
                }
            }
        }
        // Games copied in while the app was away.
        if let Mode::List = self.mode {
            self.scan();
        }
        self.request_redraw();
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        match &mut self.mode {
            Mode::Playing(app) => app.suspended(event_loop),
            _ if cfg!(target_os = "android") => self.view = None,
            _ => {}
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let Mode::Playing(app) = &mut self.mode {
            app.window_event(event_loop, id, event);
            return self.after_game();
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::Resized(_) => self.request_redraw(),
            WindowEvent::Touch(t) => {
                let at = self.to_list(t.location);
                match t.phase {
                    TouchPhase::Started => self.press(Some(t.id), at),
                    TouchPhase::Moved => self.drag(Some(t.id), at),
                    TouchPhase::Ended => self.release(event_loop, Some(t.id), at),
                    TouchPhase::Cancelled => self.press = None,
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = self.to_list(position);
                self.drag(None, self.cursor);
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } => match state {
                ElementState::Pressed => self.press(None, self.cursor),
                ElementState::Released => self.release(event_loop, None, self.cursor),
            },
            WindowEvent::MouseInput {
                button: MouseButton::Right,
                state: ElementState::Released,
                ..
            } => self.back(),
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y * ROW,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32,
                };
                self.scroll = (self.scroll - dy).clamp(0.0, self.max_scroll());
                self.request_redraw();
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if let Key::Named(NamedKey::BrowserBack | NamedKey::GoBack | NamedKey::Escape) =
                    event.logical_key
                {
                    self.back();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Mode::Playing(app) = &mut self.mode {
            app.about_to_wait(event_loop);
            return self.after_game();
        }
        event_loop.set_control_flow(ControlFlow::Wait);
    }
}

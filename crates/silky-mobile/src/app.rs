//! The app: its pages, and the player while a game runs.

use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result};
use silky_format::game::Game;
use silky_player::{App, Options, View};
use silky_runtime::audio::Mixer;
use silky_runtime::text::TextRenderer;
use silky_runtime::{Config, Language, Session};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

use crate::controls::{Command, Controls};
use crate::import::{self, Imports, Local, State};
use crate::platform::{self, Orientation};
use crate::settings::{AppLanguage, Settings, Side};
use crate::text::Lang;
use crate::ui::data::{self, Library, SaveList};
use crate::ui::pages::{self, Drawn, Model, Screen};
use crate::ui::paint::{Cache, Painter, Picture, BG, BLACK};
use crate::ui::{host, Action, Page, Stop};
use crate::{fonts, Place};

/// Travel, in points, that makes a touch a drag instead of a tap.
const DRAG: f32 = 10.0;

/// A finger or the mouse button, while down on a page.
struct Press {
    id: Option<u64>,
    from: (f32, f32),
    scroll: f32,
    /// It started on a tablet's left list.
    side: bool,
    dragged: bool,
    action: Option<Action>,
}

struct Playing {
    app: Box<App>,
    controls: Controls,
    name: String,
}

/// Where a game starts.
enum From {
    Start,
    Newest,
    Slot(String),
}

pub struct Launcher {
    place: Place,
    view: Option<View>,
    settings: Settings,
    lang: Lang,
    text: Option<TextRenderer>,
    cache: Cache,
    sea: Picture,
    library: Library,
    imports: Imports,
    /// Copies already seen to have finished.
    finished: HashSet<u64>,
    saves: SaveList,
    fonts: Vec<String>,
    free: Option<u64>,
    /// The pages over the library, each with its scroll.
    stack: Vec<(Page, f32)>,
    side_scroll: f32,
    selected: Option<String>,
    copied: bool,
    drawn: Drawn,
    press: Option<Press>,
    cursor: PhysicalPosition<f64>,
    playing: Option<Playing>,
    /// When the progress of copies was last drawn.
    shown: Instant,
}

impl Launcher {
    pub fn new(place: Place) -> Self {
        if let Err(e) = std::fs::create_dir_all(&place.data) {
            eprintln!("{}: {e}", place.data.display());
        }
        import::clean(&place.data);
        let settings = Settings::load(&place.data);
        let lang = app_language(&settings);
        let text = ui_fonts(&place.data, lang);
        let mut library = Library::default();
        library.scan(&place.data);
        let mut imports = Imports::default();
        for path in host::imports() {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
            if let Some(name) = name {
                imports.start(&place.data, name, Box::new(Local { path }));
            }
        }
        Self {
            place,
            view: None,
            settings,
            lang,
            text,
            cache: Cache::default(),
            sea: sunset(),
            library,
            imports,
            finished: HashSet::new(),
            saves: SaveList::default(),
            fonts: Vec::new(),
            free: None,
            stack: vec![(Page::Library, 0.0)],
            side_scroll: 0.0,
            selected: None,
            copied: false,
            drawn: Drawn::default(),
            press: None,
            cursor: PhysicalPosition::new(0.0, 0.0),
            playing: None,
            shown: Instant::now(),
        }
    }

    fn page(&self) -> &Page {
        self.stack.last().map_or(&Page::Library, |p| &p.0)
    }

    fn request_redraw(&self) {
        if let Some(v) = &self.view {
            v.window().request_redraw();
        }
    }

    /// Draws the page on top and shows it.
    fn redraw(&mut self) {
        let Some(view) = &self.view else {
            return;
        };
        let size = view.size();
        if size.0 == 0 || size.1 == 0 {
            return;
        }
        let s = host::scale(view.window());
        let insets = host::insets(view.window());
        let insets = platform::Insets {
            left: insets.left / s,
            top: insets.top / s,
            right: insets.right / s,
            bottom: insets.bottom / s,
        };
        let (w, h) = (size.0 as f32 / s, size.1 as f32 / s);
        let Some((page, scroll)) = self.stack.last().cloned() else {
            return;
        };
        self.want_sizes(&page, w, h);
        let imports = self.imports.list();
        let pressed = self.press.as_ref().and_then(|p| p.action.as_ref());
        let model = Model {
            lang: self.lang,
            settings: &self.settings,
            library: &self.library,
            imports: &imports,
            free: self.free,
            fonts: &self.fonts,
            android: host::android(),
            pickers: host::pickers(),
            hint: &self.place.hint,
            pressed,
            selected: self.selected.as_deref(),
            copied: self.copied,
            sea: &self.sea,
        };
        let mut screen = Screen {
            p: Painter::new(size, s, BG, self.text.as_ref(), &mut self.cache),
            m: model,
            w,
            h,
            insets,
            scroll,
            side_scroll: self.side_scroll,
            out: Drawn::default(),
        };
        screen.draw(&page, &mut self.saves);
        let canvas = screen.p.canvas;
        self.drawn = screen.out;
        // A page that got shorter, or a window that grew, pulls back.
        let most = (self.drawn.height - h).max(0.0);
        let most_side = self.drawn.side.map_or(0.0, |s| (s.1 - h).max(0.0));
        let over = scroll > most || self.side_scroll > most_side;
        if over && (self.library.scanned || page != Page::Library) {
            if let Some(top) = self.stack.last_mut() {
                top.1 = scroll.min(most);
            }
            self.side_scroll = self.side_scroll.min(most_side);
            self.request_redraw();
        }
        if let Some(v) = &mut self.view {
            if let Err(e) = v.present_page(&canvas) {
                eprintln!("{e}");
            }
        }
    }

    /// Starts counting the sizes the page is going to show.
    fn want_sizes(&mut self, page: &Page, w: f32, h: f32) {
        let shown = match page {
            Page::Game(n) | Page::Confirm(n) => Some(n.as_str()),
            Page::Library if pages::tablet(w, h) => self
                .selected
                .as_deref()
                .filter(|n| self.library.get(n).is_some())
                .or_else(|| pages::hero(&self.library, &self.settings).map(|e| e.name.as_str())),
            _ => None,
        };
        let paths: Vec<_> = self
            .library
            .entries
            .iter()
            .filter(|e| *page == Page::Settings || Some(e.name.as_str()) == shown)
            .map(|e| e.path.clone())
            .collect();
        for p in paths {
            self.library.sizes.want(&p);
        }
    }

    fn go(&mut self, page: Page) {
        match &page {
            Page::Saves(name) => self.saves = SaveList::open(&self.place.data, name),
            Page::Settings | Page::Font => {
                self.fonts = fonts::own(&self.place.data)
                    .iter()
                    .filter_map(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .collect();
            }
            Page::Add => self.free = import::free_space(&self.place.data),
            Page::Stopped(_) => self.copied = false,
            _ => {}
        }
        self.stack.push((page, 0.0));
        self.press = None;
        self.request_redraw();
    }

    fn back(&mut self) {
        if self.stack.len() < 2 {
            return;
        }
        if let Some((Page::Add, _)) = self.stack.pop() {
            // What was shown as finished need not be shown again.
            for i in self.imports.list() {
                if matches!(i.state, State::Done | State::Failed(_)) {
                    self.imports.remove(i.id);
                }
            }
        }
        self.press = None;
        self.request_redraw();
    }

    fn to_library(&mut self) {
        while self.stack.len() > 1 {
            self.back();
        }
    }

    fn act(&mut self, event_loop: &ActiveEventLoop, action: Action) {
        match action {
            Action::Back => self.back(),
            Action::Go(page) => self.go(page),
            Action::Select(name) => self.selected = Some(name),
            Action::Continue(name) => self.start(event_loop, &name, From::Newest),
            Action::Start(name) => self.start(event_loop, &name, From::Start),
            Action::Load(name, slot) => self.start(event_loop, &name, From::Slot(slot)),
            Action::TextLanguage(name, l) => {
                self.settings.set_text_language(&name, l);
                self.settings.store(&self.place.data);
            }
            Action::Remove(name) => {
                self.to_library();
                self.library.remove(&name);
                self.settings.text.remove(&name);
                self.settings.played.remove(&name);
                self.settings.last.take_if(|l| *l == name);
                self.selected = None;
                self.settings.store(&self.place.data);
            }
            Action::Pick(what) => {
                if let Some(v) = &self.view {
                    platform::pick(v.window(), what);
                }
            }
            Action::StopImport(id) => self.imports.remove(id),
            Action::Side(side) => {
                self.settings.side = side;
                self.settings.store(&self.place.data);
            }
            Action::TwoFinger => {
                self.settings.two_finger = !self.settings.two_finger;
                self.settings.store(&self.place.data);
            }
            Action::Swipe => {
                self.settings.swipe = !self.settings.swipe;
                self.settings.store(&self.place.data);
            }
            Action::Font(font) => {
                self.settings.font = font;
                self.settings.store(&self.place.data);
            }
            Action::AppLanguage(l) => {
                self.settings.language = l;
                self.settings.store(&self.place.data);
                let lang = app_language(&self.settings);
                if lang != self.lang {
                    self.lang = lang;
                    self.text = ui_fonts(&self.place.data, lang);
                }
            }
            Action::CopyDetails => {
                if let (Some(v), Page::Stopped(stop)) = (&self.view, self.page()) {
                    let details = format!(
                        "{}\nSilky Player {}\n{} {}\n{}",
                        stop.name,
                        env!("CARGO_PKG_VERSION"),
                        std::env::consts::OS,
                        std::env::consts::ARCH,
                        stop.error
                    );
                    platform::copy_text(v.window(), &details);
                    self.copied = true;
                }
            }
            Action::Nothing => {}
        }
        self.request_redraw();
    }

    fn stopped(&mut self, name: &str, error: &anyhow::Error) {
        eprintln!("{name}: {error:#}");
        let saves = data::saves_of(&self.place.data, name);
        self.to_library();
        self.go(Page::Stopped(Box::new(Stop {
            name: name.to_string(),
            error: format!("{error:#}"),
            newest: data::slots(&saves).first().map(|s| s.1),
        })));
    }

    /// Starts a game in the window the pages were in.
    fn start(&mut self, event_loop: &ActiveEventLoop, name: &str, from: From) {
        let Some(entry) = self.library.get(name).cloned() else {
            return;
        };
        let Some(mut view) = self.view.take() else {
            return;
        };
        // Black while the game opens, or the page would be seen turned.
        let (w, h) = view.size();
        let black = Painter::new((w.max(1), h.max(1)), 1.0, BLACK, None, &mut self.cache);
        if let Err(e) = view.present_page(&black.canvas) {
            eprintln!("{e}");
        }
        platform::set_orientation(view.window(), Orientation::Game);
        host::turn(view.window(), true);
        let audio = silky_player::start_audio();
        let mixer = audio
            .as_ref()
            .map(|a| a.mixer.clone())
            .unwrap_or_else(Mixer::disabled);
        let lang = self.settings.text_language(name, &entry.languages);
        match open(&self.place.data, &self.settings, &entry, lang, mixer, from) {
            Ok(session) => {
                let options = Options {
                    touch: true,
                    keep_running: true,
                    // Without buttons the two fingers are told apart from
                    // three and from a hold here, not by the player.
                    second_finger: self.settings.two_finger && self.settings.side != Side::Hidden,
                    ..Options::default()
                };
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs());
                self.settings.last = Some(name.to_string());
                self.settings.played.insert(name.to_string(), now);
                self.settings.store(&self.place.data);
                let mut app = Box::new(App::new(session, audio, options));
                app.attach(view);
                app.resumed(event_loop);
                let controls =
                    Controls::new(&self.settings, self.place.data.clone(), name.to_string());
                self.to_library();
                self.press = None;
                self.playing = Some(Playing {
                    app,
                    controls,
                    name: name.to_string(),
                });
                self.relayout(event_loop);
            }
            Err(e) => {
                platform::set_orientation(view.window(), Orientation::Pages);
                host::turn(view.window(), false);
                self.view = Some(view);
                self.stopped(name, &e);
            }
        }
    }

    fn relayout(&mut self, event_loop: &ActiveEventLoop) {
        let Some(p) = &mut self.playing else {
            return;
        };
        let Some(view) = p.app.view_mut() else {
            return;
        };
        let (scale, insets) = (host::scale(view.window()), host::insets(view.window()));
        p.controls.relayout(&mut p.app, event_loop, scale, insets);
        p.controls
            .apply(&mut p.app, self.text.as_ref(), &mut self.cache, self.lang);
    }

    /// After anything that happened in a game: redraws the controls, and
    /// goes back to the pages once the game ended or failed.
    fn after_game(&mut self, event_loop: &ActiveEventLoop) {
        let Some(p) = &mut self.playing else {
            return;
        };
        p.controls.tick(&mut p.app, event_loop, self.lang);
        p.controls
            .apply(&mut p.app, self.text.as_ref(), &mut self.cache, self.lang);
        if p.app.ended() {
            self.leave();
        }
    }

    /// Ends the game in play and takes its window back.
    fn leave(&mut self) {
        let Some(mut p) = self.playing.take() else {
            return;
        };
        // The session goes with the app, so nothing stays held.
        p.app.session_mut().set_ctrl(false);
        p.app.session_mut().flush_system();
        let error = p.app.take_error();
        if let Some(mut v) = p.app.detach() {
            v.set_place(None);
            v.set_patches(Vec::new());
            let w = v.window();
            platform::set_orientation(w, Orientation::Pages);
            host::turn(w, false);
            w.set_ime_allowed(false);
            w.set_cursor_visible(true);
            w.set_fullscreen(None);
            w.set_title("Silky Player");
            self.view = Some(v);
        }
        self.press = None;
        self.library.refresh(&self.place.data, &p.name);
        self.library.scan(&self.place.data);
        self.selected = Some(p.name.clone());
        if let Some(e) = error {
            self.stopped(&p.name, &e);
        }
        self.request_redraw();
    }

    fn points(&self, p: PhysicalPosition<f64>) -> (f32, f32) {
        let s = self.view.as_ref().map_or(1.0, |v| host::scale(v.window()));
        (p.x as f32 / s, p.y as f32 / s)
    }

    fn hit(&self, (x, y): (f32, f32)) -> Option<&Action> {
        self.drawn
            .hits
            .iter()
            .rev()
            .find(|h| h.0.holds(x, y))
            .map(|h| &h.1)
    }

    fn press(&mut self, id: Option<u64>, at: (f32, f32)) {
        if self.press.is_some() {
            return;
        }
        let side = self.drawn.side.is_some_and(|s| at.0 < s.0);
        let scroll = if side {
            self.side_scroll
        } else {
            self.stack.last().map_or(0.0, |p| p.1)
        };
        self.press = Some(Press {
            id,
            from: at,
            scroll,
            side,
            dragged: false,
            action: self.hit(at).cloned(),
        });
        self.request_redraw();
    }

    fn drag(&mut self, id: Option<u64>, at: (f32, f32)) {
        let h = self
            .view
            .as_ref()
            .map_or(0.0, |v| v.size().1 as f32 / host::scale(v.window()));
        let height = |side: bool| match self.drawn.side {
            Some(s) if side => s.1,
            _ => self.drawn.height,
        };
        let Some(p) = &mut self.press else {
            return;
        };
        if p.id != id {
            return;
        }
        let dy = at.1 - p.from.1;
        if dy.abs() > DRAG || (at.0 - p.from.0).abs() > DRAG {
            p.dragged = true;
            p.action = None;
        }
        if !p.dragged {
            return;
        }
        let to = (p.scroll - dy).clamp(0.0, (height(p.side) - h).max(0.0));
        let now = if p.side {
            Some(&mut self.side_scroll)
        } else {
            self.stack.last_mut().map(|p| &mut p.1)
        };
        if let Some(now) = now {
            if *now != to {
                *now = to;
                self.request_redraw();
            }
        }
    }

    fn release(&mut self, event_loop: &ActiveEventLoop, id: Option<u64>, at: (f32, f32)) {
        let Some(p) = self.press.take_if(|p| p.id == id) else {
            return;
        };
        self.request_redraw();
        if let Some(a) = p.action {
            if self.hit(at) == Some(&a) {
                self.act(event_loop, a);
            }
        }
    }

    fn wheel(&mut self, dy: f32) {
        let at = self.points(self.cursor);
        self.press(None, at);
        if let Some(p) = &mut self.press {
            p.dragged = true;
            p.action = None;
        }
        self.drag(None, (at.0, at.1 + dy));
        self.press = None;
    }

    fn open_view(&mut self, event_loop: &ActiveEventLoop) -> Option<View> {
        match View::open(event_loop, window_attributes(), false) {
            Ok(v) => Some(v),
            Err(e) => {
                eprintln!("{e:#}");
                event_loop.exit();
                None
            }
        }
    }

    /// What threads and the system finished since the last look.
    fn poll(&mut self) {
        let mut changed = self.library.poll(&self.place.data);
        if let Some(picked) = platform::picked() {
            self.imports
                .start(&self.place.data, picked.name, picked.source);
            changed = true;
        }
        let list = self.imports.list();
        for i in &list {
            if i.state == State::Done && self.finished.insert(i.id) {
                self.library.scan(&self.place.data);
                changed = true;
            }
        }
        // Progress moves on the page that shows it.
        let again = self.shown.elapsed() >= Duration::from_millis(250);
        let adding = *self.page() == Page::Add;
        if adding && again && (self.imports.busy() || changed) {
            self.free = import::free_space(&self.place.data);
        }
        if adding && again && self.imports.busy() {
            changed = true;
        }
        // A copy that just ended.
        if adding
            && list
                .iter()
                .any(|i| matches!(i.state, State::Failed(_)) && self.finished.insert(i.id))
        {
            changed = true;
        }
        if changed {
            self.shown = Instant::now();
            self.request_redraw();
        }
    }
}

fn app_language(settings: &Settings) -> Lang {
    match settings.language {
        AppLanguage::System => Lang::of_system(&platform::language()),
        AppLanguage::English => Lang::En,
        AppLanguage::Chinese => Lang::Zh,
    }
}

/// The fonts of the pages; game names are mostly Japanese.
fn ui_fonts(data: &Path, lang: Lang) -> Option<TextRenderer> {
    let l = match lang {
        Lang::En => Language::Japanese,
        Lang::Zh => Language::SimplifiedChinese,
    };
    fonts::load_pages(data, l)
}

/// Opens a game for a language, with its fonts and save folder.
fn open(
    data: &Path,
    settings: &Settings,
    entry: &data::Entry,
    lang: Language,
    audio: Mixer,
    from: From,
) -> Result<Session> {
    let game =
        Game::open(&entry.path).with_context(|| format!("cannot open {}", entry.path.display()))?;
    let text = fonts::load(data, lang, settings.font.as_deref());
    let config = Config {
        language: lang,
        audio,
        ..Config::default()
    };
    let mut session = Session::new(game, config, text, "start.mes")?;
    session.set_saves(data::saves_of(data, &entry.name));
    match from {
        From::Start => {}
        From::Newest => session.load_latest()?,
        From::Slot(slot) => session.load(&slot)?,
    }
    Ok(session)
}

fn window_attributes() -> winit::window::WindowAttributes {
    let mut attrs = Window::default_attributes().with_title("Silky Player");
    attrs.inner_size = host::first_size();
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

/// The picture of the first run: the sun going down over the sea, drawn on
/// a 320 x 180 board at four times that.
fn sunset() -> Picture {
    let mut cache = Cache::default();
    let mut p = Painter::new((1280, 720), 4.0, BG, None, &mut cache);
    let rect = crate::ui::paint::Rect::new;
    let rgb = |r, g, b| [r, g, b, 255];
    let light = rgb(0xff, 0xe3, 0xb0);
    p.fill(rect(0.0, 0.0, 320.0, 180.0), 0.0, rgb(0xf0, 0xa5, 0x8c));
    p.fill(rect(0.0, 0.0, 320.0, 46.0), 0.0, rgb(0xc9, 0x7a, 0x92));
    p.fill(rect(0.0, 46.0, 320.0, 28.0), 0.0, rgb(0xe0, 0x8f, 0x8e));
    p.circle(196.0, 98.0, 30.0, light);
    p.fill(rect(0.0, 102.0, 320.0, 78.0), 0.0, rgb(0x2f, 0x5f, 0x7d));
    p.fill(rect(0.0, 102.0, 320.0, 16.0), 0.0, rgb(0x4b, 0x7f, 0x97));
    let glints = [
        (106.0, 58.0),
        (114.0, 44.0),
        (123.0, 50.0),
        (133.0, 30.0),
        (144.0, 36.0),
        (156.0, 18.0),
    ];
    for (y, w) in glints {
        p.fill(rect(196.0 - w / 2.0, y, w, 3.0), 1.5, light);
    }
    let headland = [
        (0.0, 102.0),
        (0.0, 66.0),
        (15.0, 64.0),
        (33.0, 65.0),
        (52.0, 74.0),
        (68.0, 84.0),
        (86.0, 93.0),
        (104.0, 102.0),
    ];
    p.polygon(&headland, rgb(0x4a, 0x35, 0x52));
    p.fill(rect(24.0, 42.0, 9.0, 26.0), 0.0, rgb(0xf7, 0xec, 0xe3));
    p.fill(rect(22.0, 38.0, 13.0, 5.0), 0.0, rgb(0xa3, 0x3f, 0x54));
    let shore = [
        (0.0, 180.0),
        (0.0, 150.0),
        (30.0, 146.0),
        (60.0, 148.0),
        (90.0, 160.0),
        (120.0, 180.0),
    ];
    p.polygon(&shore, rgb(0x24, 0x1c, 0x33));
    Picture::new(silky_format::akb::Image {
        width: 1280,
        height: 720,
        rgba: p.canvas.rgba,
    })
}

impl ApplicationHandler for Launcher {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(p) = &mut self.playing {
            // Android took the window with it; the game gets a new one
            // here, so the player does not open its own.
            if p.app.view_mut().is_none() {
                let Some(view) = self.open_view(event_loop) else {
                    return;
                };
                if let Some(p) = &mut self.playing {
                    platform::set_orientation(view.window(), Orientation::Game);
                    p.app.attach(view);
                }
            }
            if let Some(p) = &mut self.playing {
                p.app.resumed(event_loop);
            }
            self.relayout(event_loop);
            return self.after_game(event_loop);
        }
        if self.view.is_none() {
            let Some(view) = self.open_view(event_loop) else {
                return;
            };
            platform::set_orientation(view.window(), Orientation::Pages);
            self.view = Some(view);
        }
        // Games copied in while the app was away.
        self.library.scan(&self.place.data);
        self.poll();
        self.request_redraw();
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.press = None;
        match &mut self.playing {
            Some(p) => {
                p.controls.release(&mut p.app, event_loop);
                p.app.suspended(event_loop);
            }
            None if cfg!(target_os = "android") => self.view = None,
            None => {}
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let Some(p) = &mut self.playing {
            let resized = matches!(
                event,
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }
            );
            let command = p
                .controls
                .event(&mut p.app, event_loop, id, event, self.lang);
            if command == Some(Command::Leave) {
                return self.leave();
            }
            if resized {
                self.relayout(event_loop);
            }
            return self.after_game(event_loop);
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.press = None;
                self.request_redraw();
            }
            WindowEvent::Touch(t) => {
                let at = self.points(t.location);
                match t.phase {
                    TouchPhase::Started => self.press(Some(t.id), at),
                    TouchPhase::Moved => self.drag(Some(t.id), at),
                    TouchPhase::Ended => self.release(event_loop, Some(t.id), at),
                    TouchPhase::Cancelled => {
                        self.press = None;
                        self.request_redraw();
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = position;
                self.drag(None, self.points(position));
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } => match state {
                ElementState::Pressed => self.press(None, self.points(self.cursor)),
                ElementState::Released => {
                    self.release(event_loop, None, self.points(self.cursor));
                }
            },
            WindowEvent::MouseInput {
                button: MouseButton::Right,
                state: ElementState::Released,
                ..
            } => self.back(),
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y * 60.0,
                    MouseScrollDelta::PixelDelta(p) => self.points((p.x, p.y).into()).1,
                };
                self.wheel(dy);
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                match event.logical_key {
                    Key::Named(NamedKey::BrowserBack | NamedKey::GoBack)
                        if self.stack.len() < 2 && cfg!(target_os = "android") =>
                    {
                        event_loop.exit()
                    }
                    Key::Named(NamedKey::BrowserBack | NamedKey::GoBack | NamedKey::Escape) => {
                        self.back();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(p) = &mut self.playing {
            p.app.about_to_wait(event_loop);
            return self.after_game(event_loop);
        }
        self.poll();
        if let (Some(view), Some(side)) = (&self.view, host::turned()) {
            let o = if side {
                Orientation::Game
            } else {
                Orientation::Pages
            };
            platform::set_orientation(view.window(), o);
            host::turn(view.window(), side);
        }
        let soon = |ms| ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(ms));
        let picking = *self.page() == Page::Add && !platform::PICKERS.is_empty();
        event_loop.set_control_flow(if self.library.busy() || self.imports.busy() {
            soon(100)
        } else if picking || host::turning() {
            soon(200)
        } else {
            ControlFlow::Wait
        });
    }
}

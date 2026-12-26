//! In a game: the strip of buttons beside the picture, the menu, the
//! gestures and the name entry. Everything a finger does in a game comes
//! through here; what is not the controls' own goes on to the player.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use silky_player::{App, Patch};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton, Touch, TouchPhase, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};
use winit::window::WindowId;

use crate::platform::{self, Insets, Typed};
use crate::settings::{Settings, Side};
use crate::text::{self as t, Lang};
use crate::ui::data;
use crate::ui::icons::Icon;
use crate::ui::paint::{baseline, lighter, Cache, Painter, Rect, BLACK, DM, S1, TX};
use silky_runtime::text::TextRenderer;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Menu,
    Back,
    Log,
    Skip,
}

/// Where things go, in the window's pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// The game's 16:9 picture.
    pub picture: silky_player::Rect,
    /// The room kept for the buttons; `None` when they are hidden.
    pub strip: Option<silky_player::Rect>,
    /// The strip is under the picture, not beside it.
    pub under: bool,
    /// On the left of the picture.
    pub left: bool,
    pub buttons: Vec<(Button, silky_player::Rect)>,
}

/// The width a strip beside the picture needs, in points.
const STRIP: f32 = 74.0;
/// The height a strip under the picture needs, in points.
const UNDER: f32 = 78.0;

/// Places the picture and the buttons so that no button lies over the
/// picture.
pub fn layout(
    (w, h): (u32, u32),
    scale: f32,
    insets: Insets,
    side: Side,
    camera_on_right: Option<bool>,
) -> Layout {
    let px = |v: f32| (v * scale).round().max(0.0) as u32;
    if side == Side::Hidden {
        return Layout {
            picture: silky_player::letterbox(w, h),
            strip: None,
            under: false,
            left: false,
            buttons: Vec::new(),
        };
    }
    // Buttons go away from the camera's cutout.
    let left = match (side, camera_on_right) {
        (Side::Left, Some(false)) => false,
        (Side::Right, Some(true)) => true,
        (s, _) => s == Side::Left,
    };
    let strip = px(STRIP);
    let opposite = if left { insets.right } else { insets.left }
        .max(0.0)
        .round() as u32;
    let full = (h as u64 * 16 / 9).min(w as u64) as u32;
    let margin = w - full;
    let wide = (w as u64 * 9 / 16) as u32;
    let bottom = insets.bottom.max(0.0).round() as u32;

    if margin < strip + opposite && h >= wide && h - wide >= px(UNDER) + bottom {
        return under(w, h, scale, insets, wide, left);
    }

    let (picture, area) = if margin >= strip + opposite {
        let x = if margin / 2 >= strip {
            margin / 2
        } else if left {
            strip
        } else {
            margin - strip
        };
        let picture = (x, 0, full, h);
        let area = if left {
            (0, 0, x, h)
        } else {
            (x + full, 0, w - x - full, h)
        };
        (picture, area)
    } else {
        // A 16:9 window: the picture gives up the strip's width.
        let room = w.saturating_sub(strip + opposite);
        let pw = room.min((h as u64 * 16 / 9) as u32).max(1);
        let ph = (pw as u64 * 9 / 16).max(1) as u32;
        let free = w - pw;
        let x = if left {
            (free - opposite).max(strip.min(free))
        } else {
            opposite + (room - pw) / 2
        };
        let picture = (x, (h - ph.min(h)) / 2, pw, ph.min(h));
        let area = if left {
            (0, 0, x, h)
        } else {
            (x + pw, 0, w - x - pw, h)
        };
        (picture, area)
    };

    let side_px = px(62.0).min(area.2);
    let step = side_px + px(10.0);
    let x = area.0 + (area.2 - side_px) / 2;
    let top = (insets.top.round() as u32).max(px(20.0));
    let end = h.saturating_sub((bottom + px(7.0)).max(px(28.0)));
    let from_end = |n: u32| end.saturating_sub(side_px + n * step);
    let buttons = [
        (Button::Menu, top),
        (Button::Back, from_end(2)),
        (Button::Log, from_end(1)),
        (Button::Skip, from_end(0)),
    ]
    .map(|(b, y)| (b, (x, y, side_px, side_px)))
    .into();
    Layout {
        picture,
        strip: Some(area),
        under: false,
        left,
        buttons,
    }
}

/// The picture at the top, the buttons in a row under it.
fn under(w: u32, h: u32, scale: f32, insets: Insets, ph: u32, left: bool) -> Layout {
    let px = |v: f32| (v * scale).round().max(0.0) as u32;
    let bottom = insets.bottom.max(0.0).round() as u32;
    let y = (insets.top.max(0.0).round() as u32).min(h - ph - px(UNDER) - bottom);
    let picture = (0, y, w, ph);
    let area = (0, y + ph, w, h - y - ph);
    let pad = if w as f32 / scale >= 700.0 {
        px(32.0)
    } else {
        px(12.0)
    };
    let (l, r) = (
        pad.max(insets.left.round() as u32),
        pad.max(insets.right.round() as u32),
    );
    let gap = px(12.0);
    let bw = px(92.0).min(w.saturating_sub(l + r + 3 * gap) / 4).max(1);
    let bh = px(62.0);
    let space = h - y - ph - bottom;
    let below = (space.saturating_sub(bh) / 2).min(px(44.0)) + bottom;
    let by = h.saturating_sub(below + bh);
    let buttons = [
        (Button::Menu, l),
        (Button::Back, l + bw + gap),
        (Button::Log, w - r - 2 * bw - gap),
        (Button::Skip, w - r - bw),
    ]
    .map(|(b, x)| (b, (x, by, bw, bh)))
    .into();
    Layout {
        picture,
        strip: Some(area),
        under: true,
        left,
        buttons,
    }
}

fn holds(r: silky_player::Rect, p: PhysicalPosition<f64>) -> bool {
    p.x >= r.0 as f64 && p.y >= r.1 as f64 && p.x < (r.0 + r.2) as f64 && p.y < (r.1 + r.3) as f64
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    Resume,
    TitleMenu,
    Keyboard,
    Leave,
}

struct Panel {
    newest: Option<SystemTime>,
    keyboard: bool,
    rect: silky_player::Rect,
    items: Vec<(Item, silky_player::Rect)>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Owner {
    Button(Button),
    Panel(Option<Item>),
    /// Landed beside the open menu.
    Outside,
    /// The player's; `swipe` while it may still turn into one.
    Game {
        swipe: bool,
    },
    /// A swipe: the height the next log step counts from.
    Swipe(f64),
    /// Two fingers held, without buttons.
    Chord,
    /// Nobody's any more.
    Dead,
}

struct Finger {
    id: u64,
    owner: Owner,
    from: PhysicalPosition<f64>,
    at: PhysicalPosition<f64>,
    since: Instant,
}

struct Chord {
    since: Instant,
    spent: bool,
}

/// The mouse acts as this finger.
const MOUSE: u64 = u64::MAX;
/// How soon a swipe down must have gone its way.
const SWIPE_TIME: Duration = Duration::from_millis(250);
/// Travel of a swipe, and of each further log step, in points.
const SWIPE_STEP: f64 = 36.0;
const HOLD: Duration = Duration::from_millis(600);

/// What the app is asked to do.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Leave,
}

pub struct Controls {
    side: Side,
    two_finger: bool,
    swipe: bool,
    /// The game's save folder is read for the menu.
    data: PathBuf,
    game: String,
    scale: f32,
    layout: Option<Layout>,
    panel: Option<Panel>,
    fingers: Vec<Finger>,
    chord: Option<Chord>,
    skip: bool,
    cursor: PhysicalPosition<f64>,
    wanted_text: bool,
    /// The buttons or the menu look different now.
    dirty: bool,
    patches: u64,
}

impl Controls {
    pub fn new(settings: &Settings, data: PathBuf, game: String) -> Self {
        Self {
            side: settings.side,
            two_finger: settings.two_finger,
            swipe: settings.swipe,
            data,
            game,
            scale: 1.0,
            layout: None,
            panel: None,
            fingers: Vec::new(),
            chord: None,
            skip: false,
            cursor: PhysicalPosition::new(0.0, 0.0),
            wanted_text: false,
            dirty: true,
            patches: 0,
        }
    }

    /// Lays out again for the window as it is now; fingers on the glass
    /// are forgotten.
    pub fn relayout(
        &mut self,
        app: &mut App,
        event_loop: &ActiveEventLoop,
        scale: f32,
        insets: Insets,
    ) {
        self.release(app, event_loop);
        let Some(view) = app.view_mut() else {
            return;
        };
        let camera = platform::camera_on_right(view.window());
        self.scale = scale;
        self.layout = Some(layout(view.size(), scale, insets, self.side, camera));
        self.dirty = true;
        if let Some(p) = self.panel.take() {
            self.panel = self.make_panel(p.newest, p.keyboard, app);
        }
    }

    /// Hands the view the picture's place and the drawn controls, when
    /// they changed.
    pub fn apply(
        &mut self,
        app: &mut App,
        text: Option<&TextRenderer>,
        cache: &mut Cache,
        lang: Lang,
    ) {
        if !self.dirty {
            return;
        }
        let Some(layout) = self.layout.clone() else {
            return;
        };
        let Some(view) = app.view_mut() else {
            return;
        };
        self.dirty = false;
        let mut patches = Vec::new();
        for &(button, r) in &layout.buttons {
            self.patches += 1;
            let pressed = match button {
                Button::Skip => self.skip,
                _ => self
                    .fingers
                    .iter()
                    .any(|f| f.owner == Owner::Button(button) && holds(r, f.at)),
            };
            let mut p = Painter::new((r.2, r.3), self.scale, BLACK, text, cache);
            let (w, h) = (r.2 as f32 / self.scale, r.3 as f32 / self.scale);
            let fill = if pressed { lighter(lighter(S1)) } else { S1 };
            p.fill(Rect::new(0.0, 0.0, w, h), 16.0, fill);
            let (icon, label) = match button {
                Button::Menu => (Icon::Menu, t::MENU),
                Button::Back => (Icon::Undo, t::BACK),
                Button::Log => (Icon::Log, t::LOG),
                Button::Skip => (Icon::Skip, t::SKIP),
            };
            let top = (h - 40.6) / 2.0;
            p.icon(icon, (w - 22.0) / 2.0, top, 22.0, TX);
            let label = lang.t(label);
            let x = (w - p.width(label, 13.0)) / 2.0;
            p.text(label, x, baseline(top + 25.0, 15.6, 13.0), 13.0, TX);
            patches.push(Patch {
                id: self.patches,
                picture: p.canvas,
                at: (r.0, r.1),
            });
        }
        if let Some(panel) = &self.panel {
            self.patches += 1;
            patches.push(Patch {
                id: self.patches,
                picture: self.draw_panel(panel, text, cache, lang),
                at: (panel.rect.0, panel.rect.1),
            });
        }
        view.set_place(Some(layout.picture));
        view.set_patches(patches);
        // Touches are mapped by the new place from now on.
        view.layout();
        view.window().request_redraw();
    }

    fn draw_panel(
        &self,
        panel: &Panel,
        text: Option<&TextRenderer>,
        cache: &mut Cache,
        lang: Lang,
    ) -> silky_runtime::render::Canvas {
        let s = self.scale;
        let r = panel.rect;
        let mut p = Painter::new((r.2, r.3), s, S1, text, cache);
        let pressed = |item| {
            self.fingers
                .iter()
                .any(|f| f.owner == Owner::Panel(Some(item)))
        };
        let w = r.2 as f32 / s;
        if let Some(first) = panel.items.first() {
            let top = (first.1 .1 - r.1) as f32 / s - 35.5;
            let name = p.fit(&self.game, 19.0, w - 48.0);
            p.bold(&name, 24.0, baseline(top, 27.5, 19.0), 19.0, TX);
        }
        for &(item, at) in &panel.items {
            let row = Rect::new(
                (at.0 - r.0) as f32 / s,
                (at.1 - r.1) as f32 / s,
                at.2 as f32 / s,
                at.3 as f32 / s,
            );
            if pressed(item) {
                p.fill(row, 12.0, lighter(S1));
            }
            let (icon, title, sub) = match item {
                Item::Resume => (Icon::Play, t::TO_GAME, lang.t(t::TO_GAME_SUB).into()),
                Item::TitleMenu => (Icon::Home, t::TITLE_MENU, lang.t(t::TITLE_MENU_SUB).into()),
                Item::Keyboard => (Icon::Keyboard, t::KEYBOARD, lang.t(t::KEYBOARD_SUB).into()),
                Item::Leave => (
                    Icon::Close,
                    t::LEAVE,
                    panel
                        .newest
                        .map_or_else(|| lang.t(t::NO_SAVES).into(), |at| t::last_save(lang, at)),
                ),
            };
            let sub: String = sub;
            p.icon(icon, row.x + 12.0, row.y + (row.h - 22.0) / 2.0, 22.0, TX);
            let x = row.x + 48.0;
            let room = row.w - 60.0;
            let title = p.fit(lang.t(title), 16.0, room);
            p.text(&title, x, baseline(row.y + 7.0, 23.0, 16.0), 16.0, TX);
            let sub = p.fit(&sub, 14.0, room);
            p.text(&sub, x, baseline(row.y + 30.0, 18.0, 14.0), 14.0, DM);
        }
        p.canvas
    }

    fn make_panel(
        &self,
        newest: Option<SystemTime>,
        keyboard: bool,
        app: &mut App,
    ) -> Option<Panel> {
        let (w, h) = app.view_mut()?.size();
        let layout = self.layout.as_ref()?;
        let s = self.scale;
        let px = |v: f32| (v * s).round().max(0.0) as u32;
        let mut items = vec![Item::Resume, Item::TitleMenu];
        if keyboard {
            items.push(Item::Keyboard);
        }
        items.push(Item::Leave);
        let content = 35.5 + items.len() as f32 * 62.0 - 4.0;
        let rect = match layout.strip {
            Some(strip) if layout.under => {
                let pw = px(360.0).min(w);
                let ph = px(content + 36.0).min(strip.1 + strip.3);
                let bottom = layout.buttons.first().map_or(strip.1, |b| b.1 .1);
                let x = layout.buttons.first().map_or(0, |b| b.1 .0).min(w - pw);
                (x, bottom.saturating_sub(ph + px(12.0)), pw, ph)
            }
            strip => {
                let pw = px(300.0).min(w);
                let x = match strip {
                    Some(a) if layout.left => (a.0 + a.2).min(w - pw),
                    Some(a) => a.0.saturating_sub(pw),
                    None => w - pw,
                };
                (x, 0, pw, h)
            }
        };
        let top = rect.1 + (rect.3.saturating_sub(px(content))) / 2 + px(35.5);
        let items = items
            .into_iter()
            .enumerate()
            .map(|(i, item)| {
                let y = top + px(i as f32 * 62.0);
                (item, (rect.0 + px(12.0), y, rect.2 - px(24.0), px(58.0)))
            })
            .collect();
        Some(Panel {
            newest,
            keyboard,
            rect,
            items,
        })
    }

    fn open_panel(&mut self, app: &mut App, event_loop: &ActiveEventLoop) {
        self.set_skip(app, event_loop, false);
        // The game gets no touches while the menu is up.
        app.drop_touch(event_loop);
        for f in &mut self.fingers {
            f.owner = Owner::Dead;
        }
        self.chord = None;
        let saves = data::saves_of(&self.data, &self.game);
        let newest = data::slots(&saves).first().map(|s| s.1);
        let keyboard = app.session().wants_text();
        self.panel = self.make_panel(newest, keyboard, app);
        self.dirty = true;
    }

    fn close_panel(&mut self) {
        self.panel = None;
        self.dirty = true;
    }

    fn set_skip(&mut self, app: &mut App, event_loop: &ActiveEventLoop, on: bool) {
        if self.skip != on {
            self.skip = on;
            self.dirty = true;
            app.act(event_loop, |s| {
                s.set_ctrl(on);
                s.set_held_keys(0, on);
                Ok(())
            });
        }
    }

    /// Lets go of everything held, for leaving, suspending or a window
    /// that changed.
    pub fn release(&mut self, app: &mut App, event_loop: &ActiveEventLoop) {
        // Or the player would take the next finger for a second one.
        app.drop_touch(event_loop);
        if self.skip {
            self.skip = false;
            app.session_mut().set_ctrl(false);
            app.session_mut().set_held_keys(0, false);
        }
        self.fingers.clear();
        self.chord = None;
        self.dirty = true;
    }

    fn ask_name(&self, app: &mut App, lang: Lang) {
        if let Some(view) = app.view_mut() {
            platform::ask_text(
                view.window(),
                lang.t(t::NAME),
                "",
                lang.t(t::OK),
                lang.t(t::CANCEL),
            );
        }
    }

    /// Passes an event of the window on, keeping what is the controls'.
    pub fn event(
        &mut self,
        app: &mut App,
        event_loop: &ActiveEventLoop,
        id: WindowId,
        event: WindowEvent,
        lang: Lang,
    ) -> Option<Command> {
        match event {
            WindowEvent::Touch(touch) => {
                return self.finger(app, event_loop, id, touch, lang);
            }
            WindowEvent::CursorMoved {
                device_id,
                position,
            } => {
                self.cursor = position;
                if self.fingers.iter().any(|f| f.id == MOUSE) {
                    let touch = mouse(device_id, TouchPhase::Moved, position);
                    return self.finger(app, event_loop, id, touch, lang);
                }
                if self.panel.is_none() {
                    app.window_event(event_loop, id, event);
                }
            }
            WindowEvent::MouseInput {
                device_id,
                state,
                button: MouseButton::Left,
            } => {
                let phase = match state {
                    ElementState::Pressed => TouchPhase::Started,
                    ElementState::Released => TouchPhase::Ended,
                };
                let touch = mouse(device_id, phase, self.cursor);
                return self.finger(app, event_loop, id, touch, lang);
            }
            WindowEvent::MouseInput { state, .. } if self.panel.is_some() => {
                if state == ElementState::Released {
                    self.close_panel();
                }
            }
            WindowEvent::MouseWheel { .. } if self.panel.is_some() => {}
            WindowEvent::KeyboardInput { ref event, .. }
                if self.panel.is_some() && event.state == ElementState::Pressed =>
            {
                if let Key::Named(NamedKey::BrowserBack | NamedKey::GoBack | NamedKey::Escape) =
                    event.logical_key
                {
                    self.close_panel();
                }
            }
            WindowEvent::Focused(false) => {
                self.release(app, event_loop);
                app.window_event(event_loop, id, event);
            }
            _ => app.window_event(event_loop, id, event),
        }
        None
    }

    fn finger(
        &mut self,
        app: &mut App,
        event_loop: &ActiveEventLoop,
        window: WindowId,
        touch: Touch,
        lang: Lang,
    ) -> Option<Command> {
        let at = touch.location;
        let forward = |app: &mut App| {
            app.window_event(event_loop, window, WindowEvent::Touch(touch));
        };
        if touch.phase == TouchPhase::Started {
            self.fingers.retain(|f| f.id != touch.id);
            let owner = self.landed(app, event_loop, at);
            self.fingers.push(Finger {
                id: touch.id,
                owner,
                from: at,
                at,
                since: Instant::now(),
            });
            match owner {
                Owner::Game { .. } => forward(app),
                Owner::Button(Button::Skip) => self.set_skip(app, event_loop, true),
                Owner::Button(_) | Owner::Panel(_) => self.dirty = true,
                _ => {}
            }
            return None;
        }
        let Some(i) = self.fingers.iter().position(|f| f.id == touch.id) else {
            return None;
        };
        self.fingers[i].at = at;
        let (owner, from, since) = {
            let f = &self.fingers[i];
            (f.owner, f.from, f.since)
        };
        let over = matches!(touch.phase, TouchPhase::Ended | TouchPhase::Cancelled);
        let tapped = touch.phase == TouchPhase::Ended;
        if over {
            self.fingers.remove(i);
        }
        let s = self.scale as f64;
        match owner {
            Owner::Game { swipe } => {
                let (dx, dy) = ((at.x - from.x) / s, (at.y - from.y) / s);
                if swipe && !over && since.elapsed() <= SWIPE_TIME {
                    if dy >= SWIPE_STEP && dx.abs() < dy / 2.0 {
                        self.fingers[i].owner = Owner::Swipe(at.y);
                        app.drop_touch(event_loop);
                        app.act(event_loop, |s| s.wheel(true));
                        return None;
                    }
                }
                forward(app);
            }
            Owner::Swipe(mut anchor) if !over => {
                while (at.y - anchor).abs() >= SWIPE_STEP * s {
                    let down = at.y > anchor;
                    anchor += (SWIPE_STEP * s).copysign(at.y - anchor);
                    app.act(event_loop, |s| s.wheel(down));
                }
                self.fingers[i].owner = Owner::Swipe(anchor);
            }
            Owner::Button(button) => {
                let inside = self.button_at(at) == Some(button);
                if button == Button::Skip {
                    if over || !inside {
                        self.set_skip(app, event_loop, false);
                        if !over {
                            self.fingers[i].owner = Owner::Dead;
                        }
                    }
                    return None;
                }
                self.dirty = true;
                if tapped && inside {
                    match button {
                        Button::Menu => self.open_panel(app, event_loop),
                        Button::Back => app.act(event_loop, |s| s.secondary_click()),
                        Button::Log => app.act(event_loop, |s| s.wheel(true)),
                        Button::Skip => {}
                    }
                }
            }
            Owner::Panel(item) => {
                let inside = item.is_some() && self.item_at(at) == item;
                if over || !inside {
                    self.dirty = true;
                    if !over {
                        self.fingers[i].owner = Owner::Panel(None);
                    }
                }
                if tapped && inside {
                    match item {
                        Some(Item::Resume) => self.close_panel(),
                        Some(Item::TitleMenu) => {
                            self.close_panel();
                            app.act(event_loop, |s| s.to_title());
                        }
                        Some(Item::Keyboard) => {
                            self.close_panel();
                            self.ask_name(app, lang);
                        }
                        Some(Item::Leave) => return Some(Command::Leave),
                        None => {}
                    }
                }
            }
            Owner::Outside => {
                if tapped {
                    self.close_panel();
                }
            }
            Owner::Chord => {
                let moved = (at.x - from.x).hypot(at.y - from.y) > 20.0 * s;
                let two_finger = self.two_finger;
                if let Some(c) = &mut self.chord {
                    if moved {
                        c.spent = true;
                    }
                    if over && !c.spent {
                        c.spent = true;
                        if tapped && two_finger && c.since.elapsed() < HOLD {
                            app.act(event_loop, |s| s.secondary_click());
                        }
                    }
                }
                if !self.fingers.iter().any(|f| f.owner == Owner::Chord) {
                    self.chord = None;
                }
            }
            Owner::Swipe(_) | Owner::Dead => {}
        }
        None
    }

    /// Who a finger landing here belongs to.
    fn landed(
        &mut self,
        app: &mut App,
        event_loop: &ActiveEventLoop,
        at: PhysicalPosition<f64>,
    ) -> Owner {
        if let Some(p) = &self.panel {
            return if holds(p.rect, at) {
                Owner::Panel(self.item_at(at))
            } else {
                Owner::Outside
            };
        }
        if let Some(b) = self.button_at(at) {
            return Owner::Button(b);
        }
        let others = self
            .fingers
            .iter()
            .filter(|f| matches!(f.owner, Owner::Game { .. } | Owner::Swipe(_) | Owner::Chord))
            .count();
        // Without buttons, two and three fingers also reach the menu.
        if self.side == Side::Hidden && others > 0 {
            if others >= 2 {
                self.open_panel(app, event_loop);
                return Owner::Dead;
            }
            app.drop_touch(event_loop);
            for f in &mut self.fingers {
                if matches!(f.owner, Owner::Game { .. } | Owner::Swipe(_)) {
                    f.owner = Owner::Chord;
                }
            }
            self.chord = Some(Chord {
                since: Instant::now(),
                spent: false,
            });
            return Owner::Chord;
        }
        if others > 0 {
            for f in &mut self.fingers {
                if let Owner::Game { swipe } = &mut f.owner {
                    *swipe = false;
                }
            }
        }
        let in_picture = self.layout.as_ref().is_some_and(|l| holds(l.picture, at));
        Owner::Game {
            swipe: self.swipe && others == 0 && in_picture,
        }
    }

    fn button_at(&self, at: PhysicalPosition<f64>) -> Option<Button> {
        let layout = self.layout.as_ref()?;
        layout.buttons.iter().find(|b| holds(b.1, at)).map(|b| b.0)
    }

    fn item_at(&self, at: PhysicalPosition<f64>) -> Option<Item> {
        let panel = self.panel.as_ref()?;
        panel.items.iter().find(|i| holds(i.1, at)).map(|i| i.0)
    }

    /// After events and frames: the held two fingers, and the name entry.
    pub fn tick(&mut self, app: &mut App, event_loop: &ActiveEventLoop, lang: Lang) {
        let held = self
            .chord
            .as_ref()
            .is_some_and(|c| !c.spent && c.since.elapsed() >= HOLD);
        if held {
            self.open_panel(app, event_loop);
        }
        if let Some(Typed::Text(text)) = platform::typed() {
            app.act(event_loop, |s| {
                // What the field holds gives way to what was typed.
                for _ in 0..40 {
                    s.text_input("\u{8}");
                }
                s.text_input(&text);
                Ok(())
            });
        }
        let wants = !app.ended() && app.session().wants_text();
        if wants && !self.wanted_text {
            self.ask_name(app, lang);
        }
        self.wanted_text = wants;
    }
}

fn mouse(
    device_id: winit::event::DeviceId,
    phase: TouchPhase,
    location: PhysicalPosition<f64>,
) -> Touch {
    Touch {
        device_id,
        phase,
        location,
        force: None,
        id: MOUSE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn insets(left: f32, right: f32, bottom: f32) -> Insets {
        Insets {
            left,
            top: 0.0,
            right,
            bottom,
        }
    }

    /// The picture is 16:9 and no button lies over it or leaves the
    /// window.
    fn check(size: (u32, u32), l: &Layout) {
        let (x, y, w, h) = l.picture;
        assert!(x + w <= size.0 && y + h <= size.1, "{l:?}");
        assert!((w as f32 / h as f32 - 16.0 / 9.0).abs() < 0.01, "{l:?}");
        for &(_, (bx, by, bw, bh)) in &l.buttons {
            assert!(bx + bw <= size.0 && by + bh <= size.1, "{l:?}");
            assert!(
                bx >= x + w || bx + bw <= x || by >= y + h || by + bh <= y,
                "{l:?}"
            );
        }
    }

    fn lay(size: (u32, u32), scale: f32, i: Insets, side: Side) -> Layout {
        let l = layout(size, scale, i, side, None);
        check(size, &l);
        l
    }

    #[test]
    fn iphone() {
        let i = insets(141.0, 141.0, 63.0);
        let l = lay((2532, 1170), 3.0, i, Side::Right);
        assert_eq!(l.picture, (226, 0, 2080, 1170));
        assert!(!l.under);
        assert_eq!(l.buttons.len(), 4);
        // 62 points square, centred in the margin.
        assert_eq!(l.buttons[0].1, (2326, 60, 186, 186));
        let left = lay((2532, 1170), 3.0, i, Side::Left);
        assert_eq!(left.picture, l.picture);
        assert_eq!(left.buttons[0].1 .0, 20);
    }

    #[test]
    fn android_phone() {
        let l = lay((2400, 1080), 2.625, insets(0.0, 0.0, 0.0), Side::Right);
        assert_eq!(l.picture, (240, 0, 1920, 1080));
        assert!(!l.under);
    }

    #[test]
    fn a_16_9_phone_shrinks_the_picture() {
        let l = lay((1920, 1080), 3.0, insets(0.0, 0.0, 0.0), Side::Right);
        assert_eq!(l.picture, (0, 62, 1698, 955));
        assert_eq!(l.strip, Some((1698, 0, 222, 1080)));
        let l = lay((1920, 1080), 3.0, insets(0.0, 0.0, 0.0), Side::Left);
        assert_eq!(l.picture, (222, 62, 1698, 955));
    }

    #[test]
    fn ipad_has_the_buttons_under() {
        let l = lay((2360, 1640), 2.0, insets(0.0, 0.0, 40.0), Side::Right);
        assert!(l.under);
        assert_eq!(l.picture, (0, 0, 2360, 1327));
        assert_eq!(l.buttons[0].1 .2, 184);
        assert_eq!(l.buttons[3].1 .0 + 184, 2360 - 64);
    }

    #[test]
    fn a_small_tablet_shrinks_the_picture() {
        let l = lay((1280, 800), 1.33, insets(0.0, 0.0, 0.0), Side::Right);
        assert!(!l.under);
        assert_eq!(l.picture, (0, 68, 1182, 664));
    }

    #[test]
    fn hidden() {
        let l = lay((2532, 1170), 3.0, insets(141.0, 141.0, 63.0), Side::Hidden);
        assert_eq!(l.picture, (226, 0, 2080, 1170));
        assert!(l.strip.is_none() && l.buttons.is_empty());
    }

    #[test]
    fn the_camera_side_is_left_free() {
        let i = insets(0.0, 141.0, 0.0);
        let l = layout((2532, 1170), 3.0, i, Side::Right, Some(true));
        assert!(l.left);
        assert!(l.buttons[0].1 .0 < l.picture.0);
    }
}

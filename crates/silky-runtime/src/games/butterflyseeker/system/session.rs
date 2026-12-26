//! How the session draws this game's system screens, and the notebook
//! button. The rest is in the family's
//! ([`crate::games::apeiria::system`]).

use std::sync::Arc;

use silky_format::akb::Image;

use super::{backlog, config, draw_frame, draw_help, help, page_sheets, saveload, sound};
use super::{Here, Slide, Strip, BASE, BUTTONS};
use crate::canvas::Canvas;
use crate::games::apeiria::system::config::{self as family_config, Modes};
use crate::games::apeiria::system::session::view;
use crate::games::apeiria::system::{
    menu_ids, saveload as family_save, AnimKind, LogScreen, MenuScreen, Page, PASSES, PASS_MS,
};
use crate::screens::Screen;
use crate::session::{Session, State};
use crate::ui::{Button, Ui};
use crate::Result;

fn image(canvas: &Canvas) -> Arc<Image> {
    let c = canvas.rasterize();
    Arc::new(Image {
        width: c.width,
        height: c.height,
        rgba: c.rgba,
    })
}

impl Session {
    /// The frame of a page or of the backlog.
    pub(crate) fn strip_frame(&mut self) -> Result<Canvas> {
        // Under a dialog the control that opened it stays pressed.
        let mut ui = self.ui.clone();
        if self.dialog.is_some() {
            ui.hover = self.strip_held.map(Button::Screen);
            ui.pressed = ui.hover;
        }
        match self.screen.take() {
            Some(Screen::FamilyMenu(m)) => {
                let canvas = self.strip_page(&m, &ui);
                self.screen = Some(Screen::FamilyMenu(m));
                canvas
            }
            Some(Screen::FamilyLog(l)) => {
                let canvas = self.strip_log(&l, &ui);
                self.screen = Some(Screen::FamilyLog(l));
                canvas
            }
            other => {
                self.screen = other;
                Ok(self.renderer.canvas())
            }
        }
    }

    fn strip_page(&mut self, m: &MenuScreen, ui: &Ui) -> Result<Canvas> {
        let clock = self.ui.clock;
        // How far the frame is in, and the page's opacity over the base
        // picture or, as it opens and closes, over the game.
        let (mut slide, mut content, mut over_game) = (Slide::IN, 1.0, false);
        if let Some(a) = m.anim {
            let p = a.passes(clock) as f32 / PASSES as f32;
            let all = |t| Slide {
                top: t,
                bottom: t,
                buttons: t,
            };
            match a.kind {
                AnimKind::Open => (slide, content, over_game) = (all(p), p, true),
                AnimKind::Close => (slide, content, over_game) = (all(1.0 - p), 1.0 - p, true),
                AnimKind::Switch { to } => {
                    content = if m.page == to { p - 1.0 } else { 1.0 - p };
                    // Between save and load only the page changes.
                    if m.frame_moves {
                        slide = Slide {
                            bottom: 1.0,
                            ..all(content)
                        };
                    }
                }
            }
        }
        let gate = self.family_gate(m.from_title);
        let scene = match m.page {
            Page::Config => Some(image(&self.renderer.render_scene(
                &self.rt.scene,
                &mut self.rt.assets,
                false,
            )?)),
            _ => None,
        };
        let under = match over_game {
            true => Some(self.game_frame()?),
            false => None,
        };
        let mut canvas = self.renderer.canvas();
        let Some(sys) = &self.ap_system else {
            return Ok(canvas);
        };
        let text = self.renderer.text();
        let assets = &mut self.rt.assets;
        let st = &self.rt.system.settings;
        let base = assets.image(BASE)?;
        let buttons = assets.image(BUTTONS)?;
        let (cover, sheet) = page_sheets(m.page);
        let (cover, sheet) = (assets.image(cover)?, assets.image(sheet)?);
        let areas = sys.areas(m.page, true);
        canvas.draw(&base, 0, 0, false);
        let empty = canvas.clone();
        let list = saveload::Draw {
            areas,
            ui,
            view: view(m),
            records: &m.records,
            button_y: super::button_y(slide),
        };
        match (m.page, &scene) {
            (Page::Config, Some(scene)) => {
                let draw = config::Draw {
                    areas,
                    ui,
                    st,
                    modes: Modes {
                        skip: self.ui.skip,
                        auto: self.ui.auto,
                    },
                    ms: clock.saturating_sub(m.opened),
                    scene,
                };
                config::draw(&mut canvas, &draw, &cover, &sheet);
            }
            (Page::Save | Page::Load, _) => {
                saveload::draw(&mut canvas, &list, &base, &cover, &sheet, text);
            }
            _ => {
                let draw = sound::Draw { areas, ui, st };
                sound::draw(&mut canvas, &draw, &cover, &sheet);
            }
        }
        if content < 1.0 {
            let under = under.as_ref().unwrap_or(&empty);
            canvas = Canvas::blend(under, &canvas, content.clamp(0.0, 1.0), None);
        }
        let here = Here::Page(m.page);
        let strip = Strip {
            areas,
            ui,
            gate,
            here,
            slide,
        };
        draw_frame(&mut canvas, &strip, &buttons, &sheet);
        if !m.page.settings() {
            saveload::draw_buttons(&mut canvas, &list, &sheet);
        }
        if let (Some(tr), None) = (text, m.anim) {
            let idle = || {
                m.delete_mode
                    .then(|| family_save::DELETE_PROMPT.to_string())
            };
            let line = match ui.hover {
                Some(Button::Screen(id)) if id >= menu_ids::CONFIG => {
                    help(id, here).map(str::to_string)
                }
                Some(Button::Screen(id)) => match m.page {
                    Page::Config => family_config::help(id).map(str::to_string),
                    Page::Sound => sound::help(sys.tables, id),
                    Page::Save | Page::Load => family_save::help(view(m), id).or_else(idle),
                    Page::Log => None,
                },
                _ => idle(),
            };
            if let Some(line) = line {
                draw_help(tr, &mut canvas, &line);
            }
        }
        Ok(canvas)
    }

    /// The notebook button: the notebook opens over the message, which is
    /// there again when it closes.
    pub(crate) fn family_notebook(&mut self) {
        if self.state != State::Text || !self.family_gate(false).notebook {
            return;
        }
        if self.screen.is_some() {
            self.family_leave_page();
            self.finish_close();
        }
        self.ui.auto = false;
        self.ui.skip = false;
        self.rt.notebook_by_hand(&self.vm);
        self.notebook_by_hand = true;
        self.state = State::Choice;
        self.base = None;
        self.frame = None;
    }

    fn strip_log(&mut self, l: &LogScreen, ui: &Ui) -> Result<Canvas> {
        let mut canvas = self
            .renderer
            .render_scene(&self.rt.scene, &mut self.rt.assets, false)?;
        // The window put away leaves the picture alone.
        if l.hidden {
            return Ok(canvas);
        }
        let p = (self.ui.clock.saturating_sub(l.opened) / PASS_MS).min(PASSES);
        let t = p as f32 / PASSES as f32;
        let under = if t < 1.0 {
            Some(self.game_frame()?)
        } else {
            None
        };
        let gate = self.family_gate(false);
        let voice_playing = self.rt.voice_playing();
        let Some(sys) = &self.ap_system else {
            return Ok(canvas);
        };
        let text = self.renderer.text();
        let assets = &mut self.rt.assets;
        let st = &self.rt.system.settings;
        let buttons = assets.image(BUTTONS)?;
        let areas = match l.window {
            true => &sys.window_log,
            false => &sys.backlog,
        };
        let draw = backlog::Draw {
            areas,
            ui,
            screen: l,
            log: &self.log,
            voice_playing,
            voice_loop: st.log_voice_loop,
            voice_auto: st.log_voice_auto,
        };
        if l.window {
            let sheet = assets.image("log_message_p.akb")?;
            let window = (st.window_color, st.window_opacity);
            backlog::draw_window(&mut canvas, &draw, &sheet, window, text);
        } else {
            let cover = assets.image("log_cover.akb")?;
            let sheet = assets.image("log_p.akb")?;
            canvas.draw(&assets.image(BASE)?, 0, 0, false);
            backlog::draw_full(&mut canvas, &draw, &cover, &sheet, text);
        }
        if let Some(under) = &under {
            canvas = Canvas::blend(under, &canvas, t, None);
        }
        let strip = Strip {
            areas,
            ui,
            gate,
            here: Here::Log,
            slide: Slide {
                top: t,
                bottom: t,
                buttons: t,
            },
        };
        draw_frame(&mut canvas, &strip, &buttons, &buttons);
        if let (Some(tr), Some(Button::Screen(id)), None) = (text, ui.hover, &under) {
            let line = match id >= menu_ids::CONFIG {
                true => help(id, Here::Log),
                false => backlog::help(l.window, id),
            };
            if let Some(line) = line {
                draw_help(tr, &mut canvas, line);
            }
        }
        Ok(canvas)
    }
}

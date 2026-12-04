//! Apeiria and Casablanca: the session's parts that only these games use.

use crate::session::Session;

use crate::audio::Bus;
use crate::menus::ExtrasScreen;
use crate::screens::Screen;
use crate::ui::Button;
use crate::{Extras, Result};

impl Session {
    /// 景の海のアペイリア: a clothes-change movie ran to its end. Its last
    /// picture stays on the movie's layer, and `Movie.3` answers 0. Returns
    /// whether it was one.
    pub(crate) fn apeiria_movie_ended(&mut self, movie: &crate::movie::Movie) -> bool {
        if !std::mem::take(&mut self.rt.movie_layer) {
            return false;
        }
        let image = silky_format::akb::Image {
            width: movie.width,
            height: movie.height,
            rgba: movie.rgba.clone(),
        };
        self.rt.scene.panels.cover_with(std::sync::Arc::new(image));
        self.rt.movie = None;
        self.base = None;
        self.frame = None;
        true
    }

    /// 景の海のアペイリア: the message window's opacity (0 to 1) while it
    /// fades away (`MesWnd.2(0)`).
    pub(crate) fn apeiria_window_fade(&self) -> Option<f32> {
        let t = self.rt.scene.panels.window_out.as_ref()?;
        Some(t.value() as f32 / 255.0)
    }

    /// 景の海のアペイリア: the next message ends the voice line's picture
    /// change (see [`crate::games::apeiria::vo::flush`]).
    ///
    /// The picture on screen is kept for a transition the leaving line
    /// starts (a standing character fading in) to fade from; when a change
    /// was ended or made, it is drawn again with the change done.
    pub(crate) fn apeiria_flush_vo(&mut self) {
        if self.vo_steps.is_empty() && self.rt.scene.vo_fade.is_none() {
            return;
        }
        let pending = std::mem::take(&mut self.vo_steps)
            .into_iter()
            .map(|(_, step)| step)
            .collect();
        crate::games::apeiria::vo::flush(&mut self.rt.scene, pending);
        let had_base = self.base.take().is_some();
        self.frame = None;
        if had_base {
            // Best effort: without it the next transition only cuts.
            let _ = self.frame();
        }
    }

    /// 景の海のアペイリア: the changes of the voice line whose time has come
    /// begin, and the ones under way go a tick on.
    pub(crate) fn apeiria_play_vo(&mut self, clock: u64) {
        use crate::games::apeiria::vo;
        let n = self
            .vo_steps
            .iter()
            .take_while(|(at, _)| *at <= clock)
            .count();
        let mut changed = false;
        if n > 0 {
            let at = self.vo_steps[0].0;
            let due: Vec<_> = self.vo_steps.drain(..n).map(|(_, s)| s).collect();
            vo::begin(&mut self.rt.scene, due, at);
            changed = true;
        }
        changed |= vo::tick(&mut self.rt.scene, clock);
        if changed {
            self.base = None;
            self.frame = None;
        }
    }

    /// A button of 景の海のアペイリア's extras.
    pub(crate) fn press_apeiria(&mut self, id: i32, _x: i32, _y: i32) -> Result<()> {
        use crate::games::apeiria::omake::{self, ids::*, View};
        let Some(Screen::Extras(s)) = &mut self.screen else {
            return Ok(());
        };
        self.frame = None;
        let t = s.ap.t;
        if let Some(v) = &mut s.ap.view {
            match id {
                VIEW_PREVIOUS => v.page = v.page.saturating_sub(1),
                VIEW_NEXT => v.page = (v.page + 1).min(omake::view_pages(t, v.entry) - 1),
                VIEW_BACK => {
                    s.page = v.entry / t.cg.cells;
                    s.ap.view = None;
                }
                _ if (VIEW_CELL..VIEW_CELL + 12).contains(&id) => {
                    v.picture = Some(v.page * 12 + (id - VIEW_CELL) as usize);
                }
                _ => {}
            }
            self.ui.hover = None;
            return Ok(());
        }
        let pages = match s.kind {
            Extras::Gallery => t.cg.pages,
            _ => t.scene.pages,
        };
        match id {
            _ if (MODE..MODE + 3).contains(&id) => {
                let kind = [Extras::Gallery, Extras::Scenes, Extras::Music][(id - MODE) as usize];
                if kind != s.kind {
                    *s = ExtrasScreen::new(kind);
                    s.ap = omake::Omake::new(t);
                    self.ui.hover = None;
                    self.apeiria_extras_music(kind);
                }
                return Ok(());
            }
            BACK => return self.leave_extras(-1),
            _ if s.kind == Extras::Music => match id {
                PREVIOUS => s.scroll = s.scroll.saturating_sub(1),
                NEXT => s.scroll = (s.scroll + 1).min(t.max_scroll()),
                _ if (0..8).contains(&id) => {
                    let Some(track) = omake::item(t, Extras::Music, 0, s.scroll, id as usize)
                    else {
                        return Ok(());
                    };
                    if s.playing == Some(track) {
                        s.playing = None;
                        self.rt.stop_music();
                    } else {
                        s.playing = Some(track);
                        self.rt.play_music(t.track_files[track])?;
                    }
                }
                _ => {}
            },
            PREVIOUS => s.page = s.page.saturating_sub(1),
            NEXT => s.page = (s.page + 1).min(pages - 1),
            _ if (PAGE..PAGE + pages as i32).contains(&id) => s.page = (id - PAGE) as usize,
            _ if (0..12).contains(&id) => {
                let Some(item) = omake::item(t, s.kind, s.page, 0, id as usize) else {
                    return Ok(());
                };
                match s.kind {
                    // The engine plays the scene without asking.
                    Extras::Scenes => return self.leave_extras(item as i32),
                    _ => {
                        s.ap.view = Some(View {
                            entry: item,
                            page: 0,
                            picture: None,
                        });
                        self.ui.hover = None;
                    }
                }
            }
            _ => {}
        }
        if matches!(id, PREVIOUS | NEXT) || (PAGE..PAGE + pages as i32).contains(&id) {
            s.ap.preview = None;
        }
        Ok(())
    }

    /// 景の海のアペイリア: the music of its extras. The music mode stops what
    /// plays; the others play their own track when nothing does.
    pub(crate) fn apeiria_extras_music(&mut self, kind: Extras) {
        let extras_music = match &self.screen {
            Some(Screen::Extras(e)) => e.ap.t.extras_music,
            _ => return,
        };
        if kind == Extras::Music {
            self.rt.stop_music();
        } else if !self.rt.audio.is_playing(Bus::Music, 0) {
            // A missing track only leaves the screens silent.
            let _ = self.rt.play_music(extras_music);
        }
    }

    /// The scroll bar of 景の海のアペイリア's music mode follows the pointer.
    pub(crate) fn drag_apeiria_scroll(&mut self, y: i32) {
        if let Some(Screen::Extras(e)) = &mut self.screen {
            e.scroll = crate::games::apeiria::omake::scroll_at(e.ap.t, y);
            self.frame = None;
        }
    }

    /// The scene under the pointer in 景の海のアペイリア's scene mode starts
    /// its slide show.
    pub(crate) fn apeiria_preview(&mut self) {
        use crate::games::apeiria::omake;
        if !self.menus.is_apeiria() {
            return;
        }
        let Some(Screen::Extras(e)) = &mut self.screen else {
            return;
        };
        let scene = match (e.kind, self.ui.hover) {
            (Extras::Scenes, Some(Button::Screen(id))) if (0..12).contains(&id) => {
                omake::item(e.ap.t, Extras::Scenes, e.page, 0, id as usize)
            }
            _ => None,
        };
        if e.ap.preview.map(|p| p.0) != scene {
            e.ap.preview = scene.map(|s| (s, self.ui.clock));
        }
    }
}

/// The wheel over the extras of 景の海のアペイリア: pictures, pages or the
/// music list move by one.
pub(crate) fn wheel_extras(e: &mut crate::menus::ExtrasScreen, bytes: &[u8], up: bool) {
    let d = if up { -1 } else { 1 };
    use crate::games::apeiria::omake;
    let t = e.ap.t;
    match (&mut e.ap.view, e.kind) {
        (Some(v), _) => match v.picture {
            Some(p) => {
                let to = if up {
                    omake::previous_seen(t, bytes, v.entry, p)
                } else {
                    omake::next_seen(t, bytes, v.entry, p)
                };
                if let Some((entry, p)) = to {
                    v.entry = entry;
                    v.picture = Some(p);
                }
            }
            None => {
                let max = omake::view_pages(t, v.entry) as isize - 1;
                v.page = (v.page as isize + d).clamp(0, max) as usize;
            }
        },
        (None, Extras::Music) => {
            e.scroll = (e.scroll as isize + d).clamp(0, t.max_scroll() as isize) as usize;
        }
        (None, kind) => {
            let pages = if kind == Extras::Gallery {
                t.cg.pages
            } else {
                t.scene.pages
            };
            e.page = (e.page as isize + d).clamp(0, pages as isize - 1) as usize;
            e.ap.preview = None;
        }
    }
}

//! Apeiria and Casablanca: the session's parts that only these games use.

use crate::session::{Session, State};
use silky_format::game::Title;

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
        self.rt.scene.panels.cover_with(movie_picture(movie));
        self.rt.movie = None;
        self.base = None;
        self.frame = None;
        true
    }

    /// 景の海のアペイリア and 言の葉舞い散る夏の風鈴: whether a movie plays (`Movie.3`). The primary
    /// click does nothing then.
    pub(crate) fn apeiria_movie_up(&self) -> bool {
        self.state == State::Movie
            && matches!(
                self.rt.assets.game().title,
                Title::Apeiria | Title::Kotonatsu | Title::Kanoseka
            )
    }

    /// 景の海のアペイリア: a cancel (Escape, Delete, the secondary click; or
    /// Ctrl held, `ctrl`) while a movie plays (`Movie.3`). It cuts the
    /// movie short when global 55 allows it (see [`movie_cut_by`]); the
    /// primary click and every other input do nothing. Returns whether a
    /// movie was playing.
    pub(crate) fn apeiria_movie_cancel(&mut self, ctrl: bool) -> crate::Result<bool> {
        if !self.apeiria_movie_up() {
            return Ok(false);
        }
        if movie_cut_by(self.vm.var_g(55).int(), ctrl) {
            self.apeiria_cut_movie()?;
        }
        Ok(true)
    }

    /// Cuts the movie short: `Movie.3` answers 1. A clothes-change movie
    /// goes on playing on its layer while the script goes on (the layer
    /// fades out over it with `Game.999` sub 1); any other is closed.
    fn apeiria_cut_movie(&mut self) -> crate::Result<()> {
        if !self.rt.movie_layer {
            return self.end_movie(true);
        }
        let Some(play) = self.movie.take() else {
            return Ok(());
        };
        self.rt.movie_layer = false;
        self.rt.scene.panels.cover_with(movie_picture(&play.movie));
        self.rt.movie = None;
        self.base = None;
        self.frame = None;
        self.movie_behind = Some(play);
        self.rt.answer_movie(&mut self.vm, true);
        self.state = State::Busy;
        self.run()
    }

    /// A clothes-change movie cut short goes a tick on, on its layer; it
    /// stops when the layer is gone (or with its last picture).
    pub(crate) fn apeiria_movie_behind(&mut self, ms: u64) {
        let Some(p) = &mut self.movie_behind else {
            return;
        };
        let Some(cover) = &mut self.rt.scene.panels.movie_cover else {
            self.movie_behind = None;
            return;
        };
        p.ms += ms as f64;
        if p.movie.seek_forward(p.ms) {
            cover.image = movie_picture(&p.movie);
            self.base = None;
            self.frame = None;
        }
        if p.movie.ended {
            self.movie_behind = None;
        }
    }

    /// 景の海のアペイリア: the message window's opacity (0 to 1) while it
    /// fades away (`MesWnd.2(0)`) or back in.
    pub(crate) fn apeiria_window_fade(&self) -> Option<f32> {
        let t = self.rt.scene.panels.window_fade.as_ref()?;
        Some(t.value() as f32 / 255.0)
    }

    /// 景の海のアペイリア: how far the ring of window buttons is open while
    /// the window fades; it folds and unfolds on its own over the fade.
    pub(crate) fn apeiria_ring_turn(&self) -> Option<crate::games::apeiria::ui::RingTurn> {
        let p = &self.rt.scene.panels;
        let t = p.window_fade.as_ref()?;
        Some(crate::games::apeiria::ui::RingTurn {
            open: t.value() as f32 / 255.0,
            coming: p.window_coming,
        })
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
        // A track not heard yet takes no click.
        if s.kind == Extras::Music && s.ap.view.is_none() && (0..8).contains(&id) {
            let track = omake::item(t, s.kind, 0, s.scroll, id as usize);
            if !track.is_some_and(|k| omake::track_heard(t, &self.vm.bytes, k)) {
                return Ok(());
            }
        }
        if t.look.own_input {
            // A missing sound only leaves the click silent.
            let _ = self.rt.play_sound(crate::games::kotonatsu::title::OK_SOUND);
        }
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
                    if let Some(k) = &mut self.ui.koto {
                        k.scene_page = 0;
                    }
                    if let Some(k) = &mut self.ui.kano {
                        k.scene_page = 0;
                    }
                    *s = ExtrasScreen::new(kind);
                    s.ap = omake::Omake::new(t);
                    self.ui.hover = None;
                    self.apeiria_extras_music(kind);
                }
                return Ok(());
            }
            BACK => {
                if let Some(k) = &mut self.ui.koto {
                    k.scene_page = 0;
                }
                self.kano_scene_page(0);
                return self.leave_extras(-1);
            }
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
                    Extras::Scenes => {
                        if let Some(k) = &mut self.ui.koto {
                            k.scene_page = s.page;
                        }
                        if let Some(k) = &mut self.ui.kano {
                            k.scene_page = s.page;
                        }
                        return self.leave_extras(item as i32);
                    }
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

/// The movie's current picture.
fn movie_picture(movie: &crate::movie::Movie) -> std::sync::Arc<silky_format::akb::Image> {
    std::sync::Arc::new(silky_format::akb::Image {
        width: movie.width,
        height: movie.height,
        rgba: movie.rgba.clone(),
    })
}

/// Global 55: bit 11 lets a cancel cut a movie short; bit 14 keeps held
/// Ctrl from doing it.
const CAN_CUT: i32 = 0x800;
const NO_CTRL: i32 = 0x4000;

/// Whether a cancel (or held Ctrl, `ctrl`) cuts a movie short, by global
/// 55.
pub(crate) fn movie_cut_by(g55: i32, ctrl: bool) -> bool {
    g55 & CAN_CUT != 0 && !(ctrl && g55 & NO_CTRL != 0)
}

#[cfg(test)]
mod movie_cut_tests {
    use super::movie_cut_by;

    #[test]
    fn a_cancel_cuts_a_movie_short_only_when_global_55_allows() {
        assert!(!movie_cut_by(0, false));
        assert!(!movie_cut_by(0, true));
        assert!(movie_cut_by(0x800, false));
        assert!(movie_cut_by(0x800, true));
        assert!(movie_cut_by(0x4800, false));
        assert!(!movie_cut_by(0x4800, true));
        assert!(!movie_cut_by(0x4000, false));
    }
}

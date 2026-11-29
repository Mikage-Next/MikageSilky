//! きまぐれテンプテーション2: the session's parts that only this game uses (H mode, the sliding bar, the archive flags).

use crate::session::{Session, State};

use crate::games::kimaten2::archive::{self};
use crate::Result;

impl Session {
    /// Plays the voice recording on: the next part when one ends.
    /// Starts H mode (`Game.49`) over the scene.
    pub(crate) fn open_hmode(&mut self) {
        let assets = &self.rt.assets;
        let areas = crate::screens::area_file(assets, "hmode.area");
        let carea = assets.data("anne_h.carea").unwrap_or_default();
        let vm = &self.vm;
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        self.hmode = Some(crate::games::kimaten2::hmode::HMode::new(
            areas,
            carea,
            |i| vm.var_b(i),
            seed,
        ));
        self.ui.waiting = false;
        self.ui.skip = false;
        self.ui.auto = false;
        self.skip_to_choice = false;
        self.state = State::Choice;
        self.base = None;
        self.frame = None;
    }

    pub(crate) fn tick_hmode(&mut self, ms: u64) -> Result<()> {
        let voice = self.rt.voice_playing();
        #[cfg(feature = "emote")]
        // Without a model yet (not drawn), nothing is started on it.
        let main = match self.hmode_slot() {
            Some(s) => self
                .renderer
                .emote_stage(s)
                .is_none_or(|st| st.character().main_playing()),
            None => true,
        };
        #[cfg(not(feature = "emote"))]
        let main = true;
        let mut ops = Vec::new();
        let Some(h) = &mut self.hmode else {
            return Ok(());
        };
        h.tick(ms, voice, main, &mut ops);
        let done = h.done;
        self.apply_hmode(ops);
        self.frame = None;
        if done {
            self.hmode = None;
            self.base = None;
            self.state = State::Busy;
            self.run()?;
        }
        Ok(())
    }

    /// The standing slot that holds the H mode model (the first one).
    pub(crate) fn hmode_slot(&self) -> Option<i32> {
        self.rt.scene.emotes.keys().next().copied()
    }

    pub(crate) fn apply_hmode(&mut self, ops: Vec<crate::games::kimaten2::hmode::Op>) {
        use crate::games::kimaten2::hmode::Op;
        for op in ops {
            match op {
                Op::Voice(name) => {
                    if let Err(e) = self.rt.replay_voice(&format!("{name}.ogg")) {
                        self.rt.note_unhandled(format!("H mode voice {name}: {e}"));
                    }
                }
                Op::Sound(name) => {
                    if let Err(e) = self.rt.play_sound(name) {
                        self.rt.note_unhandled(format!("H mode sound {name}: {e}"));
                    }
                }
                #[cfg(feature = "emote")]
                op => {
                    let Some(slot) = self.hmode_slot() else {
                        continue;
                    };
                    let Some(stage) = self.renderer.emote_stage(slot) else {
                        continue;
                    };
                    let c = stage.character();
                    match op {
                        Op::Main { index, file, cut } => c.h_main(index, file, cut),
                        Op::StopMain => c.h_stop_main(),
                        Op::Diff { index, file } => c.h_diff(index, file),
                        Op::StopDiff(i) => c.h_stop_diff(i),
                        Op::Pass => c.h_pass(),
                        Op::Face(f) => c.h_face(f),
                        Op::Voice(_) | Op::Sound(_) => {}
                    }
                    self.base = None;
                }
                #[cfg(not(feature = "emote"))]
                _ => {}
            }
        }
        self.frame = None;
    }

    /// きまぐれテンプテーション2's bar: up while pinned or while the
    /// pointer is low enough, else it slides away (see [`crate::ui::BAR_DROP`]).
    pub(crate) fn slide_bar(&mut self, before: u64) {
        use crate::ui::{BAR_DROP, BAR_SHOW_Y, BAR_STEP_MS};
        self.ui.menu_lock = self.rt.system.settings.menu_lock;
        let target = if self.ui.menu_lock || self.ui.pointer.1 >= BAR_SHOW_Y {
            0
        } else {
            BAR_DROP
        };
        let steps = (self.ui.clock / BAR_STEP_MS - before / BAR_STEP_MS) as i32;
        let d = self.ui.bar_drop;
        let to = if target > d {
            (d + 2 * steps).min(target)
        } else {
            (d - 2 * steps).max(target)
        };
        if to != d {
            self.ui.bar_drop = to;
            self.frame = None;
        }
    }

    /// Whether some notebook entry and some collection item are open, for
    /// the buttons that lead there.
    pub(crate) fn refresh_archive_flags(&mut self) {
        let any = |base: usize, n: usize| (base..base + n).any(|i| self.vm.var_b(i) != 0);
        let notebook = any(archive::NOTEBOOK_VAR, archive::NOTEBOOK_ENTRIES);
        let collection = any(archive::ITEM_VAR, archive::ITEMS);
        // The costume button is grey until the scripts set byte 700.
        let costume = self.vm.var_b(archive::COSTUME_ON) != 0;
        if (notebook, collection, costume)
            != (self.ui.notebook, self.ui.collection, self.ui.costume)
        {
            self.ui.notebook = notebook;
            self.ui.collection = collection;
            self.ui.costume = costume;
            self.frame = None;
        }
    }
}

/// The wheel over the extras of きまぐれテンプテーション2. False when the
/// wheel does nothing there.
pub(crate) fn wheel_extras(e: &mut crate::menus::ExtrasScreen, up: bool) -> bool {
    let d = if up { -1 } else { 1 };
    use crate::games::kimaten2::omake;
    use crate::Extras;
    match (&mut e.k2.view, e.kind) {
        (Some(v), _) if v.picture.is_none() => {
            let max = omake::view_pages(v.entry) as isize - 1;
            v.page = (v.page as isize + d).clamp(0, max) as usize;
        }
        (Some(_), _) | (None, Extras::Scenes) => return false,
        (None, Extras::Music) => {
            e.scroll = (e.scroll as isize + d).clamp(0, omake::MAX_SCROLL as isize) as usize;
        }
        (None, Extras::Gallery) => {
            e.page = (e.page as isize + d).clamp(0, omake::CG_PAGES as isize - 1) as usize;
        }
    }
    true
}

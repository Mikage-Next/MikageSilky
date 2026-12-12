//! The screens of きまぐれテンプテーション that the script opens and waits
//! on (action menu, map, investigation, ...). Each answers the script
//! with a number, or closes without one.

use super::actsel::ActSelect;
use super::areasel::AreaSelect;
use super::chrome;
use super::exselect::ExSelect;
use super::itemsel::ItemSelect;
use super::map::Map;
use super::notebook::{Notebook, Voice};
use super::omake::{Music, Omake};
use super::replay::ReplayConfirm;
use super::staff::Staff;
use super::viewer::Viewer;
use crate::assets::Assets;
use crate::render::Canvas;
use crate::text::TextRenderer;
use crate::Result;

/// What a press on a screen did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    /// Nothing to answer yet (the screen may have changed).
    None,
    /// Close and push this value for the script.
    Result(i32),
    /// Close without a value (the call returns nothing).
    Close,
    /// Stay up and do what this message window button does (save, load,
    /// settings, backlog, ...).
    Bar(i32),
}

/// What a screen draws with: the pointer's element, the pressed one, the
/// time in ms since the screen opened, and the text renderer if any.
#[derive(Clone, Copy)]
pub struct Look<'a> {
    pub hover: Option<i32>,
    pub pressed: Option<i32>,
    pub ms: u64,
    pub text: Option<&'a TextRenderer>,
}

/// A screen that is up.
#[derive(Debug, Clone)]
pub enum Screen {
    /// The action menu (`Game.42`).
    Action(ActSelect),
    /// Investigation over the background (`Game.41`).
    Area(AreaSelect),
    /// The option list (`Game.45`).
    Ex(ExSelect),
    /// Choosing a piece of evidence (`Game.46`).
    Item(ItemSelect),
    /// The map of the apartment (`Game.43`).
    Map(Map),
    /// The 捜査手帳.
    Notebook(Notebook),
    /// The CG, scene and music modes (`Game.30` to `Game.32`).
    Omake(Box<Omake>),
    /// The CG, scene and music modes of 先輩が私の妄想にドージンする.
    Doujin(Box<crate::games::doujin::omake::Omake>),
    /// The CG, scene, music and ending modes of バタフライシーカー.
    Butterfly(Box<crate::games::butterflyseeker::omake::Omake>),
    /// The music mode of なないろリンカネーション (`Game.32`).
    NanairoMusic(Box<crate::games::nanairo::music::MusicMode>),
    /// The CG mode of なないろリンカネーション (`Game.30`).
    NanairoCg(Box<crate::games::nanairo::cgmode::CgMode>),
    /// The scene mode of なないろリンカネーション (`Game.31`).
    NanairoScene(Box<crate::games::nanairo::scene::SceneMode>),
    /// The アンネViewer (`Game.33`).
    Viewer(Box<Viewer>),
    /// The staff roll (`Game.990`).
    Staff(Staff),
    /// "Return to the scene list?" over the message window of a replay.
    ReplayConfirm(ReplayConfirm),
}

impl Screen {
    /// The element under (x, y), as an id for
    /// [`crate::ui::Button::Kimaten1`].
    pub fn hit(&self, x: i32, y: i32) -> Option<i32> {
        match self {
            Screen::Action(s) => {
                if s.fade.leaving() || s.fade.hidden() {
                    None
                } else {
                    s.hit(x, y)
                }
            }
            Screen::Area(s) => {
                if s.fade.leaving() || s.fade.hidden() {
                    None
                } else {
                    s.hit(x, y)
                }
            }
            Screen::Ex(s) => {
                if s.fade.leaving() || s.fade.hidden() {
                    None
                } else {
                    s.hit(x, y)
                }
            }
            Screen::Item(s) => {
                if s.fade.leaving() || s.fade.hidden() {
                    None
                } else {
                    s.hit(x, y)
                }
            }
            Screen::Map(m) => m.hit(x, y),
            Screen::Notebook(n) => n.hit(x, y),
            Screen::Omake(o) => o.hit(x, y),
            Screen::Doujin(o) => o.hit(x, y),
            Screen::Butterfly(o) => o.hit(x, y),
            Screen::NanairoMusic(o) => o.hit(x, y),
            Screen::NanairoCg(o) => o.hit(x, y),
            Screen::NanairoScene(o) => o.hit(x, y),
            Screen::Viewer(v) => v.hit(x, y),
            Screen::Staff(s) => s.hit(x, y),
            Screen::ReplayConfirm(d) => d.hit(x, y),
        }
    }

    /// Whether the element can be pressed (a disabled one shows grey).
    pub fn enabled(&self, id: i32) -> bool {
        match self {
            Screen::Action(s) => s.enabled(id),
            Screen::Area(s) => s.enabled(id),
            Screen::Ex(s) => s.enabled(id),
            Screen::Item(s) => s.enabled(id),
            Screen::Map(m) => m.enabled(id),
            Screen::Notebook(n) => n.enabled(id),
            Screen::Omake(o) => o.enabled(id),
            Screen::Doujin(o) => o.enabled(id),
            Screen::Butterfly(o) => o.enabled(id),
            Screen::NanairoMusic(o) => o.enabled(id),
            Screen::NanairoCg(o) => o.enabled(id),
            Screen::NanairoScene(o) => o.enabled(id),
            Screen::Viewer(v) => v.enabled(id),
            Screen::Staff(_) | Screen::ReplayConfirm(_) => true,
        }
    }

    /// A press on element `id`.
    pub fn click(&mut self, id: i32) -> Click {
        match self {
            Screen::Action(s) => {
                let c = s.click(id);
                s.fade.begin(c)
            }
            Screen::Area(s) => {
                let c = s.click(id);
                s.fade.begin(c)
            }
            Screen::Ex(s) => {
                let c = s.click(id);
                s.fade.begin(c)
            }
            Screen::Item(s) => {
                let c = s.click(id);
                s.fade.begin(c)
            }
            Screen::Map(m) => m.click(id),
            Screen::Notebook(n) => n.click(id),
            Screen::Omake(o) => o.click(id),
            Screen::Doujin(o) => o.click(id),
            Screen::Butterfly(o) => o.click(id),
            Screen::NanairoMusic(o) => o.click(id),
            Screen::NanairoCg(o) => o.click(id),
            Screen::NanairoScene(o) => o.click(id),
            Screen::Viewer(v) => v.click(id),
            Screen::Staff(s) => s.click(id),
            Screen::ReplayConfirm(d) => d.click(id),
        }
    }

    /// A right click or Escape: what the original does then (most screens
    /// ignore it).
    pub fn cancel(&mut self) -> Click {
        match self {
            Screen::Action(s) if !s.fade.leaving() => {
                let c = s.cancel();
                s.fade.begin(c)
            }
            Screen::Area(s) if !s.fade.leaving() => {
                let c = s.cancel();
                s.fade.begin(c)
            }
            Screen::Ex(s) if !s.fade.leaving() => {
                let c = s.cancel();
                s.fade.begin(c)
            }
            Screen::Item(s) => s.cancel(),
            Screen::Map(m) => m.cancel(),
            Screen::Notebook(n) => n.cancel(),
            Screen::Omake(o) => o.cancel(),
            Screen::Doujin(o) => o.cancel(),
            Screen::Butterfly(o) => o.cancel(),
            Screen::NanairoMusic(o) => o.cancel(),
            Screen::NanairoCg(o) => o.cancel(),
            Screen::NanairoScene(o) => o.cancel(),
            Screen::Viewer(v) => v.cancel(),
            Screen::ReplayConfirm(d) => d.cancel(),
            _ => Click::None,
        }
    }

    /// Whether the right click of this screen goes by the right-click
    /// setting (`/Config/System`): the action menu, the evidence choice,
    /// the map without a back button and the music mode. The option list
    /// and the investigation always answer 100.
    pub fn follows_setting(&self) -> bool {
        match self {
            Screen::Action(s) => s.follows_setting(),
            Screen::Item(s) => !s.fade.leaving(),
            Screen::Map(m) => m.follows_setting(),
            Screen::Omake(o) => o.follows_setting(),
            _ => false,
        }
    }

    /// Whether the screen is drawn over the message window and its bar
    /// (the rest take the window away).
    pub fn over_window(&self) -> bool {
        matches!(self, Screen::ReplayConfirm(_))
    }

    /// Whether the buttons are put away by a right click.
    pub fn hidden(&self) -> bool {
        match self {
            Screen::Action(s) => s.fade.hidden(),
            Screen::Item(s) => s.fade.hidden(),
            Screen::Map(m) => m.hidden(),
            _ => false,
        }
    }

    /// Byte variables the screen changed, to write back to the script
    /// (taken once).
    pub fn take_bytes(&mut self) -> Vec<(usize, u8)> {
        match self {
            Screen::Action(s) => s.take_bytes(),
            Screen::Notebook(n) => n.take_bytes(),
            Screen::Omake(o) => o.take_bytes(),
            Screen::Doujin(o) => o.take_bytes(),
            Screen::Butterfly(o) => o.take_bytes(),
            Screen::Viewer(v) => v.take_bytes(),
            _ => Vec::new(),
        }
    }

    /// A sound effect to play for the last press or change (taken once).
    pub fn take_sound(&mut self) -> Option<String> {
        match self {
            Screen::Action(s) => s.take_sound(),
            Screen::Area(s) => s.take_sound(),
            Screen::Ex(s) => s.take_sound(),
            Screen::Item(s) => s.take_sound(),
            Screen::Map(m) => m.take_sound(),
            Screen::Notebook(n) => n.take_sound(),
            Screen::Omake(o) => o.take_sound(),
            Screen::Doujin(o) => o.take_sound(),
            Screen::Butterfly(o) => o.take_sound(),
            Screen::NanairoMusic(o) => o.take_sound(),
            Screen::NanairoCg(o) => o.take_sound(),
            Screen::NanairoScene(o) => o.take_sound(),
            Screen::Viewer(v) => v.take_sound(),
            Screen::Staff(_) => None,
            Screen::ReplayConfirm(d) => d.take_sound(),
        }
    }

    /// Draws the screen over the scene.
    pub fn draw(&self, canvas: &mut Canvas, assets: &mut Assets, look: &Look) -> Result<()> {
        match self {
            Screen::Action(s) => s.fade.draw(canvas, look, |c, l| s.draw(c, assets, l)),
            Screen::Area(s) => s.fade.draw(canvas, look, |c, l| s.draw(c, assets, l)),
            Screen::Ex(s) => s.fade.draw(canvas, look, |c, l| s.draw(c, assets, l)),
            Screen::Item(s) => s.fade.draw(canvas, look, |c, l| s.draw(c, assets, l)),
            Screen::Map(m) => m.draw(canvas, assets, look),
            Screen::Notebook(n) => n.draw(canvas, assets, look),
            Screen::Omake(o) => o.draw(canvas, assets, look),
            Screen::Doujin(o) => o.draw(canvas, assets, look),
            Screen::Butterfly(o) => o.draw(canvas, assets, look),
            Screen::NanairoMusic(o) => o.draw(canvas, assets, look),
            Screen::NanairoCg(o) => o.draw(canvas, assets, look),
            Screen::NanairoScene(o) => o.draw(canvas, assets, look),
            Screen::Viewer(v) => v.draw(canvas, assets, look),
            Screen::Staff(s) => s.draw(canvas, assets, look),
            Screen::ReplayConfirm(d) => d.draw(canvas, assets, look),
        }
    }

    /// The press a headless run makes (`silky-run snap`), and a short name
    /// for the frame it saves.
    pub fn auto_pick(&self) -> (Option<i32>, &'static str) {
        match self {
            Screen::Action(s) => (s.auto_pick(), "actmenu"),
            Screen::Area(s) => (s.auto_pick(), "area"),
            Screen::Ex(s) => (s.auto_pick(), "exselect"),
            Screen::Item(s) => (s.auto_pick(), "item"),
            Screen::Map(m) => m.auto_pick(),
            Screen::Notebook(n) => n.auto_pick(),
            Screen::Omake(o) => (o.auto_pick(), "omake"),
            Screen::Doujin(o) => (o.auto_pick(), "omake"),
            Screen::Butterfly(o) => (o.auto_pick(), "extras"),
            Screen::NanairoMusic(o) => (o.auto_pick(), "nmusic"),
            Screen::NanairoCg(o) => (o.auto_pick(), "ncg"),
            Screen::NanairoScene(o) => (o.auto_pick(), "nscene"),
            Screen::Viewer(v) => (v.auto_pick(), "viewer"),
            Screen::Staff(_) => (Some(super::staff::END_NOW), "staff"),
            Screen::ReplayConfirm(_) => (Some(super::replay::YES), "replay"),
        }
    }

    /// A press or drag at (x, y) on element `id` (the bars of the music
    /// mode).
    pub fn press_at(&mut self, id: i32, x: i32, y: i32) {
        match self {
            Screen::Notebook(n) => n.press_at(id, x, y),
            Screen::Omake(o) => o.press_at(id, x, y),
            Screen::Doujin(o) => o.press_at(id, x, y),
            Screen::Butterfly(o) => o.press_at(id, x, y),
            Screen::NanairoMusic(o) => o.press_at(id, x, y),
            Screen::Viewer(v) => v.press_at(id, x, y),
            _ => {}
        }
    }

    /// The notebook this screen is.
    pub fn notebook(&self) -> Option<&Notebook> {
        match self {
            Screen::Notebook(n) => Some(n),
            _ => None,
        }
    }

    /// Whether this is one of なないろリンカネーション's own mode screens
    /// (CG, scene, music).
    pub fn is_nanairo_mode(&self) -> bool {
        matches!(
            self,
            Screen::NanairoMusic(_) | Screen::NanairoCg(_) | Screen::NanairoScene(_)
        )
    }

    /// An arrow key on one of those screens: where the pointer goes (the
    /// middle of the next button), if anywhere. `at` is the button under
    /// the pointer.
    pub fn nanairo_arrow(
        &self,
        at: Option<i32>,
        key: crate::games::apeiria::keys::Arrow,
    ) -> Option<(i32, i32)> {
        match self {
            Screen::NanairoMusic(o) => o.arrow(at, key).and_then(|id| o.centre(id)),
            Screen::NanairoCg(o) => o.arrow(at, key).and_then(|id| o.centre(id)),
            Screen::NanairoScene(o) => o.arrow(at, key).and_then(|id| o.centre(id)),
            _ => None,
        }
    }

    /// The mouse wheel (`up` away from the player); true when the screen
    /// has something to scroll.
    pub fn wheel(&mut self, up: bool) -> bool {
        match self {
            Screen::Notebook(n) => n.wheel(up),
            Screen::Viewer(v) => v.wheel(up),
            _ => false,
        }
    }

    /// Puts the model the screen shows into the scene; true when the
    /// scene changed.
    pub fn sync_scene(&mut self, scene: &mut crate::scene::Scene) -> bool {
        match self {
            Screen::Viewer(v) => v.sync_scene(scene),
            _ => false,
        }
    }

    /// Steps what the screen does by itself (the viewer's fades) `ms`
    /// after it opened: whether the scene changed, and whether the screen
    /// is to be drawn again.
    pub fn tick_scene(&mut self, scene: &mut crate::scene::Scene, ms: u64) -> (bool, bool) {
        match self {
            Screen::Viewer(v) => v.tick(scene, ms),
            _ => (false, false),
        }
    }

    /// Gives the scene back when the screen closes.
    pub fn leave_scene(&mut self, scene: &mut crate::scene::Scene) {
        if let Screen::Viewer(v) = self {
            v.leave_scene(scene);
        }
    }

    /// Script variables (`g` index, value) the screen set (taken once).
    pub fn take_globals(&mut self) -> Vec<(usize, i32)> {
        match self {
            Screen::NanairoCg(o) => o.take_globals(),
            Screen::Omake(o) => o.take_globals(),
            _ => Vec::new(),
        }
    }

    /// The music the screen asks for (taken once).
    pub fn take_music(&mut self) -> Option<Music> {
        match self {
            Screen::Omake(o) => o.take_music(),
            Screen::Doujin(o) => o.take_music(),
            Screen::Butterfly(o) => o.take_music(),
            Screen::NanairoMusic(o) => o.take_music(),
            Screen::Staff(s) => s.take_stop().then_some(Music::Stop),
            _ => None,
        }
    }

    /// Clears the music row of the extras screen of 先輩が私の妄想にドージンする
    /// once its track ended; true when the screen changed.
    pub fn track_ended(&mut self) -> bool {
        match self {
            Screen::Doujin(o) => o.track_ended(),
            Screen::Butterfly(o) => o.track_ended(),
            Screen::NanairoMusic(o) => o.track_ended(),
            _ => false,
        }
    }

    /// Whether the screen waits for a picked track to end.
    pub fn track_playing(&self) -> bool {
        match self {
            Screen::Doujin(o) => o.track_playing(),
            Screen::Butterfly(o) => o.track_playing(),
            Screen::NanairoMusic(o) => o.track_playing(),
            _ => false,
        }
    }

    /// The music volume the screen set (taken once).
    pub fn take_volume(&mut self) -> Option<f32> {
        match self {
            Screen::Omake(o) => o.take_volume(),
            Screen::Doujin(o) => o.take_volume(),
            Screen::Butterfly(o) => o.take_volume(),
            Screen::NanairoMusic(o) => o.take_volume(),
            _ => None,
        }
    }

    /// What the engine knows about the bar's buttons (the original asks
    /// each time the bar is drawn or pressed): greys them by the screen's
    /// rule. Returns whether any button changed.
    pub fn set_bar(&mut self, f: &chrome::BarFacts) -> bool {
        use chrome::BarKind::{Action, Option};
        let (off, now) = match self {
            Screen::Action(s) => (&mut s.off, chrome::grey(Action, f)),
            Screen::Area(s) => (&mut s.off, chrome::grey(Action, f)),
            Screen::Item(s) => (&mut s.off, chrome::grey(Action, f)),
            Screen::Map(m) => return m.set_bar(f),
            Screen::Ex(s) => (&mut s.off, chrome::grey(Option, f)),
            _ => return false,
        };
        std::mem::replace(off, now) != now
    }

    /// Whether the screen runs on the clock by itself (it is redrawn each
    /// frame) and the milliseconds since it opened at which it ends.
    pub fn timed(&self) -> bool {
        matches!(self, Screen::Staff(_))
    }

    /// Whether the screen has run its time (see [`Self::timed`]).
    pub fn over(&self, ms: u64) -> bool {
        match self {
            Screen::Staff(s) => s.over(ms),
            _ => false,
        }
    }

    /// Whether the screen is fading in or out at `ms` since it opened (it
    /// is redrawn each frame then, and [`Self::tick`] runs it).
    pub fn animating(&self, ms: u64) -> bool {
        match self {
            Screen::Action(s) => s.fade.animating(ms) || s.animating(ms),
            Screen::Area(s) => s.fade.animating(ms),
            Screen::Ex(s) => s.fade.animating(ms),
            Screen::Item(s) => s.fade.animating(ms),
            Screen::Map(m) => m.animating(ms),
            Screen::Notebook(n) => n.animating(ms),
            Screen::NanairoMusic(o) => o.animating(ms),
            Screen::NanairoCg(o) => o.animating(ms),
            Screen::NanairoScene(o) => o.animating(ms),
            Screen::ReplayConfirm(d) => d.animating(ms),
            _ => false,
        }
    }

    /// Whether the screen takes no input at `ms` since it opened: its fade
    /// in or out is waited for inside the original's own call, so what the
    /// player does then is lost.
    pub fn blocks_input(&self, ms: u64) -> bool {
        matches!(
            self,
            Screen::Action(_)
                | Screen::Area(_)
                | Screen::Ex(_)
                | Screen::Item(_)
                | Screen::Map(_)
                | Screen::Notebook(_)
                | Screen::ReplayConfirm(_)
        ) && self.animating(ms)
    }

    /// Runs the screen's own clock: a screen that fades out after its
    /// answer gives the answer here once the fade is over.
    pub fn tick(&mut self, ms: u64) -> Option<Click> {
        match self {
            Screen::Action(s) => {
                let leave = s.fade.tick(ms);
                let popup = s.tick(ms);
                leave.or(popup)
            }
            Screen::Area(s) => s.fade.tick(ms),
            Screen::Ex(s) => s.fade.tick(ms),
            Screen::Item(s) => s.fade.tick(ms),
            Screen::Map(m) => m.tick(ms),
            Screen::Notebook(n) => n.tick(ms),
            Screen::NanairoMusic(o) => o.tick(ms),
            Screen::NanairoCg(o) => o.tick(ms),
            Screen::NanairoScene(o) => o.tick(ms),
            _ => None,
        }
    }

    /// For a run without time (`silky-run snap`): the answer a fade out
    /// is holding back, now.
    pub fn settle(&mut self) -> Option<Click> {
        match self {
            Screen::Action(s) => s.fade.settle().or_else(|| s.settle()),
            Screen::Area(s) => s.fade.settle(),
            Screen::Ex(s) => s.fade.settle(),
            Screen::Item(s) => s.fade.settle(),
            Screen::Map(m) => m.settle(),
            Screen::Notebook(n) => n.settle(),
            Screen::NanairoMusic(o) => o.settle(),
            Screen::NanairoCg(o) => o.settle(),
            Screen::NanairoScene(o) => o.settle(),
            _ => None,
        }
    }

    /// What the screen asks of the voice channel (taken once).
    pub fn take_voice(&mut self) -> Option<Voice> {
        match self {
            Screen::Notebook(n) => n.take_voice(),
            _ => None,
        }
    }

    /// Whether the screen waits for the voice line it started to end.
    pub fn voice_wait(&self) -> bool {
        match self {
            Screen::Notebook(n) => n.voice_wait(),
            _ => false,
        }
    }

    /// The voice line ended; true when the screen changed (it may ask for
    /// the next line with [`Self::take_voice`]).
    pub fn voice_ended(&mut self) -> bool {
        match self {
            Screen::Notebook(n) => n.voice_ended(),
            _ => false,
        }
    }
}

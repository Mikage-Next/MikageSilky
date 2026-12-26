//! `Game` commands of バタフライシーカー, read from its executable.
//!
//! The game's handlers pop their own sub command, and several take none
//! ([`NO_SUB`]), so its calls come here before the common code splits off
//! a sub. Commands 20 and 23 are not the common selection and text
//! commands here: they open the game's own screens.

use silky_vm::{Flow, Value, Vm};

use crate::games::cmd::{CHARACTER, PICTURE, PORTRAIT, SPEAKER, TITLE};
use crate::games::Call;
use crate::host::Runtime;

/// Auto save point.
const AUTO_SAVE: i32 = 14;
/// The web background with butterflies: 0 sets it up, 2 (n) starts a
/// mode, 3 (n) switches mode, 1 drops it.
const WEB: i32 = 16;
/// The search view: 0 sets it up, 2 (picture) shows it, 3 (picture)
/// changes the picture, 1 drops it.
const SEARCH_VIEW: i32 = 17;
/// The monitor: 0 sets it up, 2 (picture), 3 turns it on, 4 starts the
/// scan lines, 5 turns it off, 1 drops it.
const MONITOR: i32 = 18;
/// A picture in the band: 0 (picture), 2 opens it, 3 closes it, 5
/// (picture) crossfades to a second, 4 shows it, 1 drops it.
const BAND: i32 = 19;
/// A picture on layer 6: 0 (picture) wipes it in, 1 wipes it out, 2
/// (picture) shows it, 3 hides it.
const PLATE: i32 = 24;
/// A tutorial screen (n), modal.
const TUTORIAL: i32 = 25;
/// 1 (frames, to, from): mosaic; 2: slush flash; on the fan disc 3 and 4
/// (direction, picture): slides.
const SCREEN_EFFECT: i32 = 1002;
/// Search select screens: 0 and 3 create one, 1 and 4 run it with a file
/// and return the answer, 2 and 5 drop it.
const SEARCH_SELECT: i32 = 20;
/// Fill-in-the-blank puzzle: 0 (a, b, c) sets it up, 1 (n) runs it and
/// returns the result, 2 drops it.
const FILL_BLANK: i32 = 21;
/// The notebook (a, b, c): modal, returns nothing.
const NOTEBOOK: i32 = 22;
/// Case allocation puzzle: 0 sets it up, 1 runs it and returns the
/// result, 2 drops it.
const CASE_ALLOCATION: i32 = 23;
/// Staff roll (n), returns a value.
const STAFF: i32 = 990;
/// Screen shake: 0 set up, 2 (kind) its steps, 3 start, 1 stop.
const QUAKE: i32 = 993;
/// (value): reads nothing and does nothing in the executable.
const NOTHING: i32 = 1001;
/// Zoom and white flash.
const FLUSH: i32 = 1005;
/// Animation list: 0 (a, b, file) returns a slot, 11 clears the list.
const ANIMATIONS: i32 = 1006;
/// Pictures that change with the voice line (`.vo` files).
const VOICE_PICTURE: i32 = 1007;
/// Redraws the screen at once.
const REDRAW: i32 = 10008;
/// Byte of the first bit of the pictures seen in the CG mode, and the
/// bytes the game sets when one is added.
const CG_SEEN: usize = 3300;
const CG_CHANGED: usize = 3002;

/// Commands whose handlers pop no sub command.
const NO_SUB: &[i32] = &[
    SPEAKER, AUTO_SAVE, NOTEBOOK, 25, 30, 31, 32, 33, TITLE, STAFF, NOTHING, 1003, FLUSH, 1009,
    1010, 1011, REDRAW, 10009,
];

/// Commands left to the common set, which handles them as this game's
/// executable does: the portrait, speaker, pictures and characters as far
/// as [`Runtime::butterflyseeker_game`] does not take them, the title menu
/// and the extras.
const SHARED_COMMANDS: &[i32] = &[PORTRAIT, SPEAKER, PICTURE, CHARACTER, TITLE];

/// (command, sub) of the calls that push a value for that sub only.
const RETURNS_FOR_SUB: &[(i32, i32)] = &[
    (SEARCH_SELECT, 1),
    (SEARCH_SELECT, 4),
    (SEARCH_SELECT, 7),
    (FILL_BLANK, 1),
    (FILL_BLANK, 4),
    (FILL_BLANK, 7),
    (CASE_ALLOCATION, 1),
    (ANIMATIONS, 0),
];

/// Engine calls this runtime has nothing to do for, checked on the
/// executable: the set of 景の海のアペイリア, plus `MesWnd.3` when no line of
/// text is waiting.
pub(crate) fn nothing_to_do(class: i32, sub: i32) -> bool {
    crate::games::apeiria::commands::nothing_to_do(class, sub) || (class, sub) == (2, 3)
}

impl Runtime {
    /// The running game is カオスナイトメア.
    pub(crate) fn fan_disc(&self) -> bool {
        self.assets.game().title == silky_format::game::Title::ChaosNightmare
    }

    /// What the extras hold.
    pub(crate) fn extras_book(&self) -> &'static super::omake::Book {
        if self.fan_disc() {
            &crate::games::chaosnightmare::cgdata::BOOK
        } else {
            &super::omake::BOOK
        }
    }

    /// This game's own commands, from the values of the statement (the
    /// command popped). `None` hands the call to the common set.
    pub(crate) fn butterflyseeker_game(
        &mut self,
        vm: &mut Vm,
        command: i32,
        values: &[Value],
    ) -> Option<silky_vm::Result<Flow>> {
        let mut args = values.to_vec();
        let sub = if NO_SUB.contains(&command) {
            -1
        } else {
            match args.pop() {
                Some(Value::Int(s)) => s,
                _ => -1,
            }
        };
        let c = Call { command, sub, args };
        if let Some(flow) = self.butterflyseeker_own(vm, &c) {
            return Some(flow);
        }
        if SHARED_COMMANDS.contains(&command) {
            return None;
        }
        let name = if sub >= 0 {
            format!("Game.{command}.{sub}")
        } else {
            format!("Game.{command}")
        };
        self.skip(name, vm, silky_vm::native::GAME, command);
        // The calls that return a value for one sub only.
        if RETURNS_FOR_SUB.contains(&(command, sub)) {
            vm.push(0);
        }
        Some(Ok(Flow::Continue))
    }

    fn butterflyseeker_own(&mut self, vm: &mut Vm, c: &Call) -> Option<silky_vm::Result<Flow>> {
        if let Some(flow) = self.butterflyseeker_overlay(vm, c) {
            return Some(flow);
        }
        use super::fillblank::Mode;
        match (c.command, c.sub, c.args.len()) {
            // 0 and 3 create the screen, 2 and 5 drop it: it lives while
            // it runs.
            (SEARCH_SELECT, 0 | 2 | 3 | 5, 0) => self.done(),
            // (question): runs the screen over the options the script
            // registered, and returns 1 (right), 0 (wrong) or 2 (skip).
            (SEARCH_SELECT, 1 | 4, 1) => {
                let question = c.str(0)?;
                Some(self.open_search_select(vm, &question))
            }
            // The fan disc's third kind: every pick goes to the script at
            // once, as the number of the option (6: solved, 7: skip).
            (SEARCH_SELECT, 6 | 8, 0) if self.fan_disc() => self.done(),
            (SEARCH_SELECT, 7, 1) if self.fan_disc() => {
                let question = c.str(0)?;
                let flow = self.open_search_select(vm, &question);
                if let Some(s) = &mut self.scene.search_select {
                    s.each_pick = true;
                }
                Some(flow)
            }
            // (a, b, puzzle): sets the puzzle up. The fan disc has two
            // kinds more: 3 to 5, whose blanks start out filled, and 6 to
            // 8, whose keywords are clicked in the sentence.
            (FILL_BLANK, 0, 3) => {
                let (a, puzzle) = (c.int(0), c.int(2));
                self.open_fill_blank(vm, Mode::from_arg(a), a, puzzle)
            }
            (FILL_BLANK, 3 | 6, 3) if self.fan_disc() => {
                let (a, puzzle) = (c.int(0), c.int(2));
                let mode = if c.sub == 3 { Mode::Swap } else { Mode::Find };
                self.open_fill_blank(vm, mode, a, puzzle)
            }
            (FILL_BLANK, 4 | 7, 1) if self.fan_disc() => self.run_fill_blank(vm),
            (FILL_BLANK, 5 | 8, 0) if self.fan_disc() => {
                self.scene.fill_blank = None;
                self.done()
            }
            // (0): runs the puzzle and returns 1 (right), 0 (wrong) or 2
            // (skip).
            (FILL_BLANK, 1, 1) => self.run_fill_blank(vm),
            (FILL_BLANK, 2, 0) => {
                self.scene.fill_blank = None;
                self.done()
            }
            // (page, mode, chapter): the notebook, until it is closed.
            (NOTEBOOK, -1, 3) => {
                let (page, mode, chapter) = (c.int(0), c.int(1), c.int(2));
                self.open_notebook(vm, chapter, mode, page)
            }
            // The extras: the CG mode (30), the scene mode (31), the music
            // mode (32) and the ending list (33), which switch among
            // themselves. The script gets -1 to go back to the title, or
            // the scene or ending picked.
            (30..=33, _, 0) => self.open_extras(vm, (c.command - 30) as usize),
            (CASE_ALLOCATION, 0, _) => self.open_case_allocation(vm),
            (CASE_ALLOCATION, 1, _) => self.run_case_allocation(vm),
            (CASE_ALLOCATION, 2, _) => {
                self.scene.case_allocation = None;
                self.done()
            }
            // 4 ends the scene skip, 5 turns the setting off; nothing to do
            // with it off.
            (PORTRAIT, 4 | 5, 0) => self.done(),
            // (name): the background for the CG mode only; nothing is
            // drawn.
            (PICTURE, 10, 1) => {
                self.mark_seen(&c.str(0)?);
                self.done()
            }
            // (slot, name): a difference picture for the CG mode only.
            (PICTURE, 12, 2) => {
                self.mark_seen(&c.str(1)?);
                self.done()
            }
            (AUTO_SAVE, _, 0) => {
                self.auto_save = true;
                self.done()
            }
            (QUAKE, 1, 0) => {
                self.scene.quake_steps = None;
                self.scene.shake = (0, 0);
                self.done()
            }
            // (): the screen zooms to 120% and flashes white, then fades
            // back, as in 景の海のアペイリア. With the scene skip setting on
            // it only redraws.
            (FLUSH, _, 1) if self.scene_skip() => self.done(),
            (FLUSH, _, 1) => {
                self.scene.zoom = Some(120);
                self.then = Some(crate::host::FollowUp::FlushWhite);
                self.handled += 1;
                Some(Ok(self.transition(1, None)))
            }
            // (n): the staff roll; returns 0, or 1 when the player cut it
            // short.
            (STAFF, _, 1) => self.butterflyseeker_staff(vm, c),
            // (): the title icon of the bar shows pressed and normal in
            // turn, 0.4 s each, pressed first, five times over 2 s; a
            // click does not cut it short.
            (PORTRAIT, 15, 0) => {
                self.bs_blink = true;
                self.wait_for(crate::host::Pause::Transition(crate::host::Transition {
                    ms: 2000,
                    rule: None,
                    spin: None,
                    live: false,
                }))
            }
            // Calls an object whose effect nothing shows; the scripts pass
            // it four values it never reads.
            (1003, _, _) => self.done(),
            // The handler reads the value and drops it.
            (NOTHING, _, 1) => self.done(),
            // Clears a list no script of this game fills.
            (ANIMATIONS, 11, 0) => self.done(),
            // (file): a picture changes a set time into the voice line;
            // the files have 景の海のアペイリア's layout. 1 cancels it.
            (VOICE_PICTURE, 0, 1) => {
                let steps = c
                    .str(0)
                    .and_then(|f| self.assets.data(&f).ok())
                    .map(|b| crate::games::apeiria::vo::parse(&b))
                    .unwrap_or_default();
                self.vo_steps = steps;
                self.done()
            }
            (VOICE_PICTURE, 1, 0) => {
                self.vo_steps.clear();
                self.vo_cancel = true;
                self.done()
            }
            // The runtime draws every frame anyway.
            (REDRAW, _, 0) => self.done(),
            _ => None,
        }
    }

    /// Opens the search select screen over the options registered since
    /// `Select.0(-1)`; the script goes on when the screen answers.
    fn open_search_select(&mut self, vm: &mut Vm, question: &str) -> silky_vm::Result<Flow> {
        use super::search::{SearchOption, SearchSelect};
        // The last entry is a terminator with an empty body: it has no
        // label and is not shown.
        let labels = std::mem::take(&mut vm.option_labels);
        let options: Vec<SearchOption> = self
            .option_numbers
            .iter()
            .zip(labels)
            .filter(|(_, l)| !l.is_empty())
            .map(|(&number, label)| SearchOption { number, label })
            .collect();
        self.option_count = 0;
        self.option_numbers.clear();
        let g2 = vm.var_g(2).int();
        let g3 = vm.var_g(3).int();
        let (mut screen, store) = SearchSelect::open(question, options, |i| vm.var_b(i), g2, g3);
        screen.skip_enabled = super::skip_flag(vm);
        if let Some(n) = store {
            vm.set_g(3, n);
        }
        self.scene.search_select = Some(screen);
        self.choices.clear();
        self.choice_status.clear();
        self.wait_for(crate::host::Pause::Choice)
            .expect("wait_for answers")
    }

    /// Ends the search select screen with `finish`: writes the bytes,
    /// plays the sound and returns the result to the script.
    pub(crate) fn finish_search_select(&mut self, vm: &mut Vm, finish: super::search::Finish) {
        for (i, v) in finish.writes {
            vm.set_var_b(i, v);
        }
        if let Some(s) = &mut self.scene.search_select {
            s.shown = false;
        }
        self.choices.clear();
        self.choice_status.clear();
        let _ = self.play(
            crate::audio::Bus::Effect,
            silky_format::game::Kind::Effect,
            super::search::SOUND_CHANNEL,
            finish.sound,
        );
        vm.push(finish.result);
    }

    /// A left click at (`x`, `y`) game pixels on the search select
    /// screen. Returns whether the screen took it; the script goes on
    /// when the click ends it.
    pub fn search_select_click(&mut self, vm: &mut Vm, x: i32, y: i32) -> bool {
        let Some(s) = self.scene.search_select.as_mut().filter(|s| s.shown) else {
            return false;
        };
        let finish = s.click_at(x, y);
        self.search_select_sound();
        if let Some(f) = finish {
            self.finish_search_select(vm, f);
        }
        true
    }

    /// Plays the sound a click on the search select screen left.
    fn search_select_sound(&mut self) {
        let Some(name) = self
            .scene
            .search_select
            .as_mut()
            .and_then(|s| s.pending_sound.take())
        else {
            return;
        };
        let _ = self.play(
            crate::audio::Bus::Effect,
            silky_format::game::Kind::Effect,
            super::search::SOUND_CHANNEL,
            name,
        );
    }

    /// Enter on the search select screen: clicks the area under the
    /// pointer.
    pub fn search_select_enter(&mut self, vm: &mut Vm) -> bool {
        let Some(s) = self.scene.search_select.as_mut().filter(|s| s.shown) else {
            return false;
        };
        let finish = s.click_hover();
        self.search_select_sound();
        if let Some(f) = finish {
            self.finish_search_select(vm, f);
        }
        true
    }

    /// The pointer moved over the search select screen: whether its look
    /// changed.
    pub fn search_select_hover(&mut self, x: i32, y: i32) -> bool {
        self.scene
            .search_select
            .as_mut()
            .filter(|s| s.shown)
            .is_some_and(|s| s.hover_at(x, y))
    }

    /// The search select screen is up.
    pub fn search_select_up(&self) -> bool {
        self.scene.search_select.as_ref().is_some_and(|s| s.shown)
    }

    /// Answers the screen as a player who knows the answer (headless).
    pub fn answer_search_select(&mut self, vm: &mut Vm) {
        if let Some(s) = self.scene.search_select.as_mut().filter(|s| s.shown) {
            let f = s.answer_known();
            self.finish_search_select(vm, f);
        }
    }

    /// Sets the fill-in-the-blank puzzle up; the bytes it reads are those
    /// of this moment.
    fn open_fill_blank(
        &mut self,
        vm: &mut Vm,
        mode: super::fillblank::Mode,
        arg: i32,
        puzzle: i32,
    ) -> Option<silky_vm::Result<Flow>> {
        use super::fillblank::FillBlank;
        let fan = self.fan_disc();
        self.scene.fill_blank = usize::try_from(puzzle)
            .ok()
            .and_then(|p| FillBlank::open(p, fan, mode, arg, |i| vm.var_b(i)))
            .map(|mut f| {
                f.skip_enabled = super::skip_flag(vm);
                f
            });
        self.done()
    }

    /// Runs the puzzle: the script goes on when it answers. Without one
    /// (an unknown puzzle number) it answers 0.
    fn run_fill_blank(&mut self, vm: &mut Vm) -> Option<silky_vm::Result<Flow>> {
        let Some(s) = self.scene.fill_blank.as_mut() else {
            vm.push(0);
            return Some(Ok(Flow::Continue));
        };
        s.shown = true;
        self.choices.clear();
        self.choice_status.clear();
        self.wait_for(crate::host::Pause::Choice)
    }

    /// Ends the puzzle with `outcome`: writes the bytes, plays the sound
    /// and, when it ends, returns the result to the script. Whether it
    /// ended.
    pub(crate) fn apply_fill_blank(
        &mut self,
        vm: &mut Vm,
        outcome: super::fillblank::Outcome,
    ) -> bool {
        self.apply_fill_blank_with(vm, outcome, true)
    }

    /// [`Self::apply_fill_blank`]; with `flash` false (headless) a right
    /// drop does not flash and hold the finished sentence.
    fn apply_fill_blank_with(
        &mut self,
        vm: &mut Vm,
        outcome: super::fillblank::Outcome,
        flash: bool,
    ) -> bool {
        for (i, v) in outcome.writes {
            vm.set_var_b(i, v);
        }
        if let Some(sound) = outcome.sound {
            let _ = self.play(
                crate::audio::Bus::Effect,
                silky_format::game::Kind::Effect,
                super::fillblank::SOUND_CHANNEL,
                sound,
            );
        }
        let Some(result) = outcome.result else {
            if let (true, true, Some(s)) = (flash, outcome.flash, &mut self.scene.fill_blank) {
                s.flash = Some(0);
            }
            return false;
        };
        if let (true, true, Some(s)) = (flash, outcome.flash, &mut self.scene.fill_blank) {
            // The last blank: the finished sentence stays a while.
            s.flash = Some(0);
            s.ending = Some(result);
            s.drag = None;
            return false;
        }
        self.end_fill_blank(vm, result);
        true
    }

    /// Takes the puzzle down and returns `result` to the script.
    pub(crate) fn end_fill_blank(&mut self, vm: &mut Vm, result: i32) {
        if let Some(s) = &mut self.scene.fill_blank {
            s.shown = false;
            s.drag = None;
            s.flash = None;
            s.ending = None;
        }
        self.choices.clear();
        self.choice_status.clear();
        vm.push(result);
    }

    /// Steps the puzzle's flash by `ms`; the answer when a solved puzzle
    /// has been held long enough.
    pub(crate) fn step_fill_blank(&mut self, vm: &mut Vm, ms: u64) -> Option<bool> {
        let s = self
            .scene
            .fill_blank
            .as_mut()
            .filter(|s| s.shown && (s.busy() || s.blinks()))?;
        let result = s.advance(ms)?;
        self.end_fill_blank(vm, result);
        Some(true)
    }

    fn fill_blank_mut(&mut self) -> Option<&mut super::fillblank::FillBlank> {
        self.scene.fill_blank.as_mut().filter(|s| s.shown)
    }

    /// The puzzle is up.
    pub fn fill_blank_up(&self) -> bool {
        self.scene.fill_blank.as_ref().is_some_and(|s| s.shown)
    }

    /// Left button down on the puzzle: whether the screen took it and
    /// whether the press ended it.
    pub fn fill_blank_press(&mut self, vm: &mut Vm, x: i32, y: i32) -> bool {
        let Some(out) = self.fill_blank_mut().map(|s| s.press_at(x, y)) else {
            return false;
        };
        out.is_some_and(|o| self.apply_fill_blank(vm, o))
    }

    /// Left button up on the puzzle: whether that ended it.
    pub fn fill_blank_release(&mut self, vm: &mut Vm, x: i32, y: i32) -> bool {
        let Some(out) = self.fill_blank_mut().map(|s| s.release_at(x, y)) else {
            return false;
        };
        out.is_some_and(|o| self.apply_fill_blank(vm, o))
    }

    /// Enter on the puzzle: clicks the area under the pointer. Whether
    /// that ended it.
    pub fn fill_blank_enter(&mut self, vm: &mut Vm) -> bool {
        let Some(out) = self.fill_blank_mut().map(|s| s.click_hover()) else {
            return false;
        };
        out.is_some_and(|o| self.apply_fill_blank(vm, o))
    }

    /// The pointer moved over the puzzle: whether its look changed.
    pub fn fill_blank_hover(&mut self, x: i32, y: i32) -> bool {
        self.fill_blank_mut().is_some_and(|s| s.hover_at(x, y))
    }

    /// Answers the puzzle as a player who knows the answer (headless).
    pub fn answer_fill_blank(&mut self, vm: &mut Vm) {
        if let Some(out) = self.fill_blank_mut().map(|s| s.answer_known()) {
            self.apply_fill_blank_with(vm, out, false);
        }
    }

    /// Opens the notebook and waits until it is closed.
    fn open_notebook(
        &mut self,
        vm: &mut Vm,
        chapter: i32,
        mode: i32,
        page: i32,
    ) -> Option<silky_vm::Result<Flow>> {
        self.show_notebook(vm, chapter, mode, page);
        self.wait_for(crate::host::Pause::Choice)
    }

    /// Shows the notebook at the chapter the story is in, for its button.
    pub fn notebook_by_hand(&mut self, vm: &Vm) {
        self.show_notebook(vm, -1, 0, 0);
    }

    fn show_notebook(&mut self, vm: &Vm, chapter: i32, mode: i32, page: i32) {
        use super::notebook::{self, Notebook};
        self.scene.notebook = Some(Notebook::open(chapter, mode, page, |i| vm.var_b(i)));
        let _ = self.play(
            crate::audio::Bus::Effect,
            silky_format::game::Kind::Effect,
            notebook::SOUND_CHANNEL,
            notebook::SOUND_OPEN,
        );
        self.choices.clear();
        self.choice_status.clear();
    }

    /// The notebook is up. A tutorial screen is a modal screen that is
    /// closed the same way, so the front end treats it as the notebook.
    pub fn notebook_up(&self) -> bool {
        self.scene.notebook.as_ref().is_some_and(|n| n.shown) || self.tutorial_up()
    }

    /// A tutorial screen is up.
    pub fn tutorial_up(&self) -> bool {
        self.scene.bsfx.tutorial.as_ref().is_some_and(|t| t.up())
    }

    fn notebook_mut(&mut self) -> Option<&mut super::notebook::Notebook> {
        self.scene.notebook.as_mut().filter(|n| n.shown)
    }

    /// Acts on what the notebook did: whether it closed (the script goes
    /// on).
    fn apply_notebook(&mut self, event: super::notebook::Event) -> bool {
        use super::notebook::{self, Event};
        let sound = self.scene.notebook.as_mut().and_then(|n| n.sound.take());
        if let Some(name) = sound {
            let _ = self.play(
                crate::audio::Bus::Effect,
                silky_format::game::Kind::Effect,
                notebook::SOUND_CHANNEL,
                name,
            );
        }
        if event != Event::Close {
            return false;
        }
        if let Some(n) = &mut self.scene.notebook {
            n.shown = false;
            n.viewer = None;
        }
        let _ = self.play(
            crate::audio::Bus::Effect,
            silky_format::game::Kind::Effect,
            notebook::SOUND_CHANNEL,
            notebook::SOUND_CLOSE,
        );
        self.choices.clear();
        self.choice_status.clear();
        true
    }

    /// Left click on the notebook: whether it closed.
    pub fn notebook_click(&mut self, x: i32, y: i32) -> bool {
        if self.tutorial_up() {
            return self.tutorial_click(x, y);
        }
        let Some(e) = self.notebook_mut().map(|n| n.click_at(x, y)) else {
            return false;
        };
        self.apply_notebook(e)
    }

    /// Enter on the notebook: whether it closed.
    pub fn notebook_enter(&mut self) -> bool {
        if self.tutorial_up() {
            return self.tutorial_enter();
        }
        let Some(e) = self.notebook_mut().map(|n| n.click_hover()) else {
            return false;
        };
        self.apply_notebook(e)
    }

    /// Escape or the right button on the notebook: whether it closed. The
    /// tutorial closes the same way (silently, without the button's
    /// press).
    pub fn notebook_cancel(&mut self) -> bool {
        if self.tutorial_up() {
            return self.end_tutorial();
        }
        let Some(e) = self.notebook_mut().map(|n| n.cancel()) else {
            return false;
        };
        self.apply_notebook(e)
    }

    /// The pointer moved over the notebook: whether its look changed.
    pub fn notebook_hover(&mut self, x: i32, y: i32) -> bool {
        if self.tutorial_up() {
            return self.tutorial_hover(x, y);
        }
        self.notebook_mut().is_some_and(|n| n.hover_at(x, y))
    }

    /// Closes the notebook at once, as a player who looked and left
    /// (headless).
    pub fn close_notebook(&mut self) {
        if self.tutorial_up() {
            self.scene.bsfx.tutorial = None;
            self.choices.clear();
            self.choice_status.clear();
            return;
        }
        self.apply_notebook(super::notebook::Event::Close);
    }

    /// The pointer moved over the tutorial: whether the button's look
    /// changed.
    fn tutorial_hover(&mut self, x: i32, y: i32) -> bool {
        let Some(t) = self.scene.bsfx.tutorial.as_mut() else {
            return false;
        };
        let on = super::overlay::Tutorial::on_button(x, y);
        std::mem::replace(&mut t.hover, on) != on
    }

    /// A click on the tutorial: the OK button closes it (the picture fades
    /// out while the script goes on). Whether it closed.
    fn tutorial_click(&mut self, x: i32, y: i32) -> bool {
        if !super::overlay::Tutorial::on_button(x, y) {
            return false;
        }
        self.end_tutorial()
    }

    /// Enter on the tutorial: clicks the button when the pointer is on it.
    fn tutorial_enter(&mut self) -> bool {
        if self.scene.bsfx.tutorial.as_ref().is_some_and(|t| t.hover) {
            return self.end_tutorial();
        }
        false
    }

    fn end_tutorial(&mut self) -> bool {
        if let Some(t) = &mut self.scene.bsfx.tutorial {
            t.closing = Some(0);
            t.hover = false;
        }
        self.choices.clear();
        self.choice_status.clear();
        true
    }

    /// Sets the case allocation up from the bytes of this moment.
    fn open_case_allocation(&mut self, vm: &mut Vm) -> Option<silky_vm::Result<Flow>> {
        use super::caseallocation::CaseAllocation;
        let mut screen = CaseAllocation::open(|i| vm.var_b(i));
        screen.skip_enabled = super::skip_flag(vm);
        self.scene.case_allocation = Some(screen);
        self.done()
    }

    /// Runs the case allocation: the script goes on when it answers.
    fn run_case_allocation(&mut self, vm: &mut Vm) -> Option<silky_vm::Result<Flow>> {
        let Some(s) = self.scene.case_allocation.as_mut() else {
            vm.push(0);
            return Some(Ok(Flow::Continue));
        };
        s.shown = true;
        self.choices.clear();
        self.choice_status.clear();
        self.wait_for(crate::host::Pause::Choice)
    }

    /// Ends or goes on with the case allocation after `outcome`: writes
    /// the bytes, plays the sound and, when it ends, returns the result to
    /// the script. Whether it ended.
    pub(crate) fn apply_case_allocation(
        &mut self,
        vm: &mut Vm,
        outcome: super::fillblank::Outcome,
    ) -> bool {
        for (i, v) in outcome.writes {
            vm.set_var_b(i, v);
        }
        if let Some(sound) = outcome.sound {
            let _ = self.play(
                crate::audio::Bus::Effect,
                silky_format::game::Kind::Effect,
                super::caseallocation::SOUND_CHANNEL,
                sound,
            );
        }
        let Some(result) = outcome.result else {
            return false;
        };
        if let Some(s) = &mut self.scene.case_allocation {
            s.shown = false;
            s.drag = None;
        }
        self.choices.clear();
        self.choice_status.clear();
        vm.push(result);
        true
    }

    fn case_allocation_mut(&mut self) -> Option<&mut super::caseallocation::CaseAllocation> {
        self.scene.case_allocation.as_mut().filter(|s| s.shown)
    }

    /// The case allocation is up.
    pub fn case_allocation_up(&self) -> bool {
        self.scene.case_allocation.as_ref().is_some_and(|s| s.shown)
    }

    /// Left button down on the case allocation: whether it ended.
    pub fn case_allocation_press(&mut self, vm: &mut Vm, x: i32, y: i32) -> bool {
        let Some(out) = self.case_allocation_mut().map(|s| s.press_at(x, y)) else {
            return false;
        };
        out.is_some_and(|o| self.apply_case_allocation(vm, o))
    }

    /// Left button up on the case allocation: whether it ended.
    pub fn case_allocation_release(&mut self, vm: &mut Vm, x: i32, y: i32) -> bool {
        let Some(out) = self.case_allocation_mut().map(|s| s.release_at(x, y)) else {
            return false;
        };
        out.is_some_and(|o| self.apply_case_allocation(vm, o))
    }

    /// Enter on the case allocation: whether it ended.
    pub fn case_allocation_enter(&mut self, vm: &mut Vm) -> bool {
        let Some(out) = self.case_allocation_mut().map(|s| s.click_hover()) else {
            return false;
        };
        out.is_some_and(|o| self.apply_case_allocation(vm, o))
    }

    /// The pointer moved over the case allocation: whether its look
    /// changed.
    pub fn case_allocation_hover(&mut self, x: i32, y: i32) -> bool {
        self.case_allocation_mut().is_some_and(|s| s.hover_at(x, y))
    }

    /// Answers the case allocation as a player who knows the answer
    /// (headless).
    pub fn answer_case_allocation(&mut self, vm: &mut Vm) {
        if let Some(out) = self.case_allocation_mut().map(|s| s.answer_known()) {
            self.apply_case_allocation(vm, out);
        }
    }

    /// Presses skip on whichever deduction screen is up (headless). Whether
    /// the screen took it: skip only works when the script enabled it.
    pub fn press_skip(&mut self, vm: &mut Vm) -> bool {
        if let Some(f) = self
            .scene
            .search_select
            .as_mut()
            .filter(|s| s.shown)
            .and_then(|s| s.click(super::search::SKIP_AREA))
        {
            self.finish_search_select(vm, f);
            return true;
        }
        if let Some(out) = self
            .fill_blank_mut()
            .and_then(|s| s.click(super::fillblank::Target::Skip))
        {
            return self.apply_fill_blank(vm, out);
        }
        if let Some(out) = self
            .case_allocation_mut()
            .and_then(|s| s.click(super::caseallocation::Target::Skip))
        {
            return self.apply_case_allocation(vm, out);
        }
        false
    }

    /// Whether skip works on the deduction screen that is up.
    pub fn skip_available(&self) -> bool {
        let s = &self.scene;
        s.search_select
            .as_ref()
            .is_some_and(|s| s.shown && s.skip_enabled)
            || s.fill_blank
                .as_ref()
                .is_some_and(|s| s.shown && s.skip_enabled)
            || s.case_allocation
                .as_ref()
                .is_some_and(|s| s.shown && s.skip_enabled)
    }

    /// The overlays: commands 16 to 19, 24, 25 and 1002, and the picture
    /// calls 12.13 and 12.14. They draw nothing while the scene skip
    /// setting is on (the arguments are read anyway).
    fn butterflyseeker_overlay(&mut self, vm: &mut Vm, c: &Call) -> Option<silky_vm::Result<Flow>> {
        use super::overlay::{
            Band, BandAnim, BandKind, Bg30, Monitor, Mosaic, Plate, Tutorial, View,
            BAND_FADE_FRAMES, PLATE_FRAMES, SLUSH_FRAMES, SQUASH_FRAMES,
        };
        use crate::games::chaosnightmare::pan::Pan;
        let skip = self.scene_skip();
        let o = &mut self.scene.bsfx;
        match (c.command, c.sub, c.args.len()) {
            (WEB, 0, 0) => o.bg30 = Some(Bg30::new()),
            // Takes the web away and hides layer 6 (the picture of 24).
            (WEB, 1, 0) => {
                o.bg30 = None;
                if let Some(p) = &mut o.plate {
                    p.shown = false;
                    p.wipe = None;
                }
            }
            (WEB, 2 | 3, 1) => {
                if skip {
                    return self.done();
                }
                if let Some(b) = &mut o.bg30 {
                    b.set_mode(c.int(0), c.sub == 2);
                    if c.sub == 2 {
                        b.shown = true;
                    }
                }
            }
            (SEARCH_VIEW, 0, 0) => o.view = Some(View::default()),
            (SEARCH_VIEW, 1, 0) => o.view = None,
            (SEARCH_VIEW, 2, 1) => {
                if skip {
                    return self.done();
                }
                let name = c.str(0)?;
                if let Some(v) = &mut o.view {
                    v.load(&name);
                }
            }
            (SEARCH_VIEW, 3, 1) => {
                if skip {
                    return self.done();
                }
                let name = c.str(0)?;
                if let Some(v) = &mut o.view {
                    v.change = Some((name, 0));
                }
            }
            (MONITOR, 0, 0) => o.monitor = Some(Monitor::default()),
            (MONITOR, 1, 0) => o.monitor = None,
            (MONITOR, 2, 1) => {
                if skip {
                    return self.done();
                }
                let name = c.str(0)?;
                if let Some(m) = &mut o.monitor {
                    m.name = name;
                    m.loaded = true;
                    m.ticks = 0;
                }
            }
            (MONITOR, 3, 0) => {
                if skip {
                    return self.done();
                }
                if let Some(m) = &mut o.monitor {
                    m.shown = true;
                    m.anim = Some((true, 0));
                    return self.overlay_wait(SQUASH_FRAMES);
                }
            }
            (MONITOR, 4, 0) => {
                if skip {
                    return self.done();
                }
                if let Some(m) = &mut o.monitor {
                    m.shown = true;
                    m.running = true;
                }
            }
            (MONITOR, 5, 0) => {
                if skip {
                    return self.done();
                }
                if let Some(m) = &mut o.monitor {
                    m.anim = Some((false, 0));
                    return self.overlay_wait(SQUASH_FRAMES);
                }
            }
            (BAND, 0, 1) => {
                let name = c.str(0)?;
                o.band = Some(Band {
                    name,
                    shown: false,
                    anim: None,
                });
            }
            (BAND, 1, 0) => o.band = None,
            (BAND, 2 | 3, 0) => {
                if skip {
                    return self.done();
                }
                if let Some(b) = &mut o.band {
                    let kind = if c.sub == 2 {
                        BandKind::In
                    } else {
                        BandKind::Out
                    };
                    b.shown = true;
                    b.anim = Some(BandAnim {
                        kind,
                        at: 0,
                        next: None,
                    });
                    return self.overlay_wait(SQUASH_FRAMES);
                }
            }
            (BAND, 4, 0) => {
                if skip {
                    return self.done();
                }
                if let Some(b) = &mut o.band {
                    b.shown = true;
                }
            }
            (BAND, 5, 1) => {
                if skip {
                    return self.done();
                }
                let name = c.str(0)?;
                if let Some(b) = &mut o.band {
                    b.anim = Some(BandAnim {
                        kind: BandKind::In,
                        at: 0,
                        next: Some(name),
                    });
                    return self.overlay_wait(BAND_FADE_FRAMES);
                }
            }
            (PLATE, 0 | 2, 1) => {
                let name = c.str(0)?;
                if !skip {
                    let coming = c.sub == 0;
                    o.plate = Some(Plate {
                        name,
                        shown: !coming,
                        wipe: coming.then_some((true, 0)),
                    });
                    if coming {
                        return self.overlay_wait(PLATE_FRAMES);
                    }
                }
            }
            (PLATE, 1, 0) => {
                if skip {
                    return self.done();
                }
                if let Some(p) = &mut o.plate {
                    p.wipe = Some((false, 0));
                    return self.overlay_wait(PLATE_FRAMES);
                }
            }
            (PLATE, 3, 0) => {
                if skip {
                    return self.done();
                }
                if let Some(p) = &mut o.plate {
                    p.shown = false;
                    p.wipe = None;
                }
            }
            // (n): the tutorial screen, until its button is clicked.
            (TUTORIAL, -1, 1) => {
                o.tutorial = Some(Tutorial::new(c.int(0)));
                let _ = self.play(
                    crate::audio::Bus::Effect,
                    silky_format::game::Kind::Effect,
                    super::overlay::SOUND_CHANNEL,
                    super::overlay::SOUND_OPEN,
                );
                self.choices.clear();
                self.choice_status.clear();
                return self.wait_for(crate::host::Pause::Choice);
            }
            // (frames, to, from): the picture turns into blocks of `from`
            // pixels, then of `to`, while a black cover fades.
            (SCREEN_EFFECT, 1, 3) => {
                if skip {
                    return self.done();
                }
                o.mosaic = Some(Mosaic::new(c.int(2), c.int(1), c.int(0)));
                let frames = c.int(0);
                return self.overlay_wait(frames);
            }
            (SCREEN_EFFECT, 2, 0) => {
                if skip {
                    return self.done();
                }
                o.slush = Some(0);
                return self.overlay_wait(2 * SLUSH_FRAMES);
            }
            // The fan disc's slides: a pair of pictures, or (direction,
            // picture).
            (SCREEN_EFFECT, 3, 0) | (SCREEN_EFFECT, 4, 2) => {
                if skip {
                    return self.done();
                }
                let pan = if c.sub == 3 {
                    Pan::pair()
                } else {
                    Pan::one(c.str(1)?, c.int(0))
                };
                let frames = pan.frames();
                o.pan = Some(pan);
                return self.overlay_wait(frames);
            }
            // (n): the picture counts as seen in the CG mode.
            (PICTURE, 13, 1) => {
                let n = c.int(0).max(0) as usize;
                let at = CG_SEEN + n / 8;
                vm.set_var_b(at, vm.var_b(at) | 1 << (n % 8));
                vm.set_var_b(CG_CHANGED, 1);
                vm.set_var_b(CG_CHANGED - 1, 1);
                return self.done();
            }
            // (_, _, slot, parameter, name): a difference picture in a
            // slot, as 12.1 has it; the first two numbers are stored with
            // it (meaning not known).
            (PICTURE, 14, 5) => {
                let name = c.str(4)?;
                let slot = c.int(2);
                if !name.is_empty() {
                    self.mark_seen(&name);
                }
                if slot >= 0 {
                    if name.is_empty() {
                        self.scene.overlays.remove(&slot);
                    } else {
                        self.scene.overlays.insert(slot, name);
                    }
                }
                return self.done();
            }
            _ => return None,
        }
        self.done()
    }

    /// Opens the extras on mode `mode`.
    fn open_extras(&mut self, vm: &mut Vm, mode: usize) -> Option<silky_vm::Result<Flow>> {
        use super::omake::{self, Omake, Saved};
        let book = self.extras_book();
        let areas: Option<Vec<_>> = Omake::area_files(book)
            .iter()
            .map(|name| {
                let data = self.assets.data(name).ok()?;
                silky_format::area::parse(&data).ok()
            })
            .collect();
        let Some(areas) = areas else {
            vm.push(omake::LEAVE);
            return self.done();
        };
        let last_bit = book.pictures.last().map_or(0, |p| p.0);
        let mut saved = Saved {
            seen: (0..=last_bit / 8)
                .map(|i| vm.var_b(omake::CG_SEEN + i))
                .collect(),
            scenes: (0..book.scenes)
                .map(|i| vm.var_b(omake::SCENE_FIRST + i))
                .collect(),
            tracks: (0..book.tracks.len())
                .map(|i| vm.var_b(book.first_heard + i))
                .collect(),
            volume: self.system.settings.music,
            ..Saved::default()
        };
        for (i, e) in saved.endings.iter_mut().enumerate() {
            *e = vm.var_b(omake::ENDING_FIRST + i);
        }
        for (t, b) in saved.tabs.iter_mut().zip(omake::TAB_BYTES) {
            *t = vm.var_b(b);
        }
        // Whenever a mode begins with no music playing, a theme starts.
        if !self.audio.is_playing(crate::audio::Bus::Music, 0) {
            let _ = self.play_music(book.bgm);
        }
        self.k1 = Some(crate::games::kimaten1::Screen::Butterfly(Box::new(
            Omake::open(book, mode, areas, saved),
        )));
        self.wait_for(crate::host::Pause::Kimaten1)
    }

    /// Waits `frames` frames while the overlays play on.
    fn overlay_wait(&mut self, frames: i32) -> Option<silky_vm::Result<Flow>> {
        let ms = (frames.max(0) as u32 + 1) * 1000 / 60;
        self.wait_for(crate::host::Pause::Transition(crate::host::Transition {
            ms,
            rule: None,
            spin: None,
            live: true,
        }))
    }

    /// Counts a picture as seen for the CG mode.
    fn mark_seen(&mut self, name: &str) {
        self.system
            .seen
            .insert(crate::assets::with_ext(&name.to_ascii_lowercase()));
        self.system_changed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sub_only_returns_are_listed_once() {
        for (i, a) in RETURNS_FOR_SUB.iter().enumerate() {
            assert!(!RETURNS_FOR_SUB[i + 1..].contains(a));
            assert!(!NO_SUB.contains(&a.0));
        }
    }
}

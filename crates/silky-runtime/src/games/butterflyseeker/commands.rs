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

/// Commands whose handlers pop no sub command.
const NO_SUB: &[i32] = &[
    SPEAKER, AUTO_SAVE, NOTEBOOK, 25, 30, 31, 32, 33, TITLE, STAFF, NOTHING, 1003, FLUSH, 1009,
    1010, 1011, REDRAW, 10009,
];

/// Commands left to the common set, which handles them as this game's
/// executable does: the portrait, speaker, pictures and characters as far
/// as [`Runtime::butterflyseeker_game`] does not take them, the title menu
/// and the extras.
const SHARED_COMMANDS: &[i32] = &[PORTRAIT, SPEAKER, PICTURE, CHARACTER, TITLE, 30, 31, 32];

/// (command, sub) of the calls that push a value for that sub only.
const RETURNS_FOR_SUB: &[(i32, i32)] = &[
    (SEARCH_SELECT, 1),
    (SEARCH_SELECT, 4),
    (FILL_BLANK, 1),
    (CASE_ALLOCATION, 1),
    (ANIMATIONS, 0),
];

impl Runtime {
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
            // (a, b, puzzle): sets the puzzle up.
            (FILL_BLANK, 0, 3) => {
                let (a, puzzle) = (c.int(0), c.int(2));
                self.open_fill_blank(vm, a, puzzle)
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
        if let Some(f) = s.click_at(x, y) {
            self.finish_search_select(vm, f);
        }
        true
    }

    /// Enter on the search select screen: clicks the area under the
    /// pointer.
    pub fn search_select_enter(&mut self, vm: &mut Vm) -> bool {
        let Some(s) = self.scene.search_select.as_mut().filter(|s| s.shown) else {
            return false;
        };
        if let Some(f) = s.click_hover() {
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
        arg: i32,
        puzzle: i32,
    ) -> Option<silky_vm::Result<Flow>> {
        use super::fillblank::FillBlank;
        self.scene.fill_blank = usize::try_from(puzzle)
            .ok()
            .and_then(|p| FillBlank::open(p, arg, |i| vm.var_b(i)))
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
            return false;
        };
        if let Some(s) = &mut self.scene.fill_blank {
            s.shown = false;
            s.drag = None;
        }
        self.choices.clear();
        self.choice_status.clear();
        vm.push(result);
        true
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
            self.apply_fill_blank(vm, out);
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
        self.wait_for(crate::host::Pause::Choice)
    }

    /// The notebook is up.
    pub fn notebook_up(&self) -> bool {
        self.scene.notebook.as_ref().is_some_and(|n| n.shown)
    }

    fn notebook_mut(&mut self) -> Option<&mut super::notebook::Notebook> {
        self.scene.notebook.as_mut().filter(|n| n.shown)
    }

    /// Acts on what the notebook did: whether it closed (the script goes
    /// on).
    fn apply_notebook(&mut self, event: super::notebook::Event) -> bool {
        use super::notebook::{self, Event};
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
        let Some(e) = self.notebook_mut().map(|n| n.click_at(x, y)) else {
            return false;
        };
        self.apply_notebook(e)
    }

    /// Enter on the notebook: whether it closed.
    pub fn notebook_enter(&mut self) -> bool {
        let Some(e) = self.notebook_mut().map(|n| n.click_hover()) else {
            return false;
        };
        self.apply_notebook(e)
    }

    /// Escape or the right button on the notebook: whether it closed.
    pub fn notebook_cancel(&mut self) -> bool {
        let Some(e) = self.notebook_mut().map(|n| n.cancel()) else {
            return false;
        };
        self.apply_notebook(e)
    }

    /// The pointer moved over the notebook: whether its look changed.
    pub fn notebook_hover(&mut self, x: i32, y: i32) -> bool {
        self.notebook_mut().is_some_and(|n| n.hover_at(x, y))
    }

    /// Closes the notebook at once, as a player who looked and left
    /// (headless).
    pub fn close_notebook(&mut self) {
        self.apply_notebook(super::notebook::Event::Close);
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

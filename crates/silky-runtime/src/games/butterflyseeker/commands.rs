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
    SPEAKER, AUTO_SAVE, 22, 25, 30, 31, 32, 33, TITLE, STAFF, NOTHING, 1003, FLUSH, 1009, 1010,
    1011, REDRAW, 10009,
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

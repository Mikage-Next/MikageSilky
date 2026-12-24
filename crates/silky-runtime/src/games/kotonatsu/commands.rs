//! `Game` commands of 言の葉舞い散る夏の風鈴 that differ from
//! 景の海のアペイリア's, read from its executable. What is left here goes to
//! [`Runtime::apeiria_game`].

use silky_vm::{Flow, Vm};

use crate::games::cmd::PORTRAIT;
use crate::games::Call;
use crate::host::Runtime;

/// The pages of vertical text over the scene.
pub(crate) const LIBRETTO: i32 = 40;
/// Voices that go on over the next messages.
const LONG_VOICE: i32 = 961;
/// The staff roll.
const STAFF: i32 = 990;
/// The half-transparent copy of the picture that shakes over it.
const SHAKE: i32 = 993;
/// Speed lines and pulsing characters.
const PULSE: i32 = 1001;
/// The picture changes through ever larger blocks.
const MOSAIC: i32 = 1002;

impl Runtime {
    /// This game's own commands. `None` for the others.
    pub(crate) fn kotonatsu_game(
        &mut self,
        vm: &mut Vm,
        c: &Call,
    ) -> Option<silky_vm::Result<Flow>> {
        match c.command {
            // The window's layers go at once.
            PORTRAIT if c.sub == 14 => {
                self.scene.portrait_visible = false;
                self.done()
            }
            LIBRETTO | LONG_VOICE | SHAKE | PULSE | MOSAIC | 2010..=2014 => None,
            STAFF => {
                vm.push(0);
                self.done()
            }
            _ => None,
        }
    }
}

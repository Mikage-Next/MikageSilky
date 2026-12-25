//! 缶詰少女ノ終末世界: the `Game` commands that are not the ones
//! 景の海のアペイリア has.

use silky_vm::{Flow, Vm};

use crate::games::Call;
use crate::host::Runtime;

impl Runtime {
    /// This game's own commands. `None` for the others.
    pub(crate) fn kanoseka_game(
        &mut self,
        vm: &mut Vm,
        c: &Call,
    ) -> Option<silky_vm::Result<Flow>> {
        match c.command {
            990 => self.kanoseka_staff(vm, c),
            _ => None,
        }
    }
}

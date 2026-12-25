//! 缶詰少女ノ終末世界: the `Game` commands that are not the ones
//! 景の海のアペイリア has.

use silky_vm::{Flow, Vm};

use crate::games::{cmd, Call};
use crate::host::Runtime;

impl Runtime {
    /// This game's own commands. `None` for the others.
    pub(crate) fn kanoseka_game(
        &mut self,
        vm: &mut Vm,
        c: &Call,
    ) -> Option<silky_vm::Result<Flow>> {
        match (c.command, c.sub, c.args.len()) {
            (990, _, _) => self.kanoseka_staff(vm, c),
            // Sub 12 is sub 1, a layer of the picture, under another number.
            (cmd::PICTURE, 12, 3) => {
                let layer = Call {
                    command: c.command,
                    sub: 1,
                    args: c.args.clone(),
                };
                self.apeiria_game(vm, &layer)
                    .or_else(|| self.common_game(vm, &layer))
            }
            // Sub 10 clears the window's text (no script uses it).
            (cmd::PORTRAIT, 10, 0) => {
                if let Some(text) = &mut self.scene.text {
                    text.clear();
                }
                self.done()
            }
            _ => None,
        }
    }
}

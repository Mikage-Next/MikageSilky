//! `Game` commands of 言の葉舞い散る夏の風鈴 that differ from
//! 景の海のアペイリア's, read from its executable. What is left here goes to
//! [`Runtime::apeiria_game`].

use silky_vm::{Flow, Vm};

use crate::games::cmd::{PICTURE, PORTRAIT};
use crate::games::Call;
use crate::host::Runtime;

/// The pages of vertical text over the scene.
pub(crate) const LIBRETTO: i32 = 40;
/// The staff roll.
const STAFF: i32 = 990;
/// Speed lines and pulsing characters.
const PULSE: i32 = 1001;
/// The picture changes through ever larger blocks.
const MOSAIC: i32 = 1002;
/// The timed sequence of pictures and lines.
const SEQUENCE: i32 = 2014;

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
            // The mosaic needs the picture that was shown before.
            PICTURE if (c.sub, c.args.len()) == (0, 1) => {
                self.scene.koto.old_background = self.scene.background.clone();
                None
            }
            LIBRETTO => self.libretto(vm, c),
            PULSE | MOSAIC | 2010..=2013 => self.kotonatsu_effect(vm, c),
            SEQUENCE => self.sequence(vm, c),
            STAFF => {
                vm.push(0);
                self.done()
            }
            _ => None,
        }
    }
}

//! バタフライシーカー: what its interface needs beyond the game data.
//!
//! Its engine is that of 景の海のアペイリア (engine-2017) and many of its
//! `Game` commands match Apeiria's; the investigation screens (search
//! view, search select, fill-in-the-blank, case allocation) are its own.
//!
//! See `docs/games/butterflyseeker.md`.

pub mod caseallocation;
pub mod cgdata;
pub(crate) mod commands;
pub mod figures;
pub mod fillblank;
pub mod fillblank_data;
pub mod notebook;
pub mod notebook_data;
pub mod omake;
pub mod overlay;
pub mod search;
pub mod select;
pub mod staff;
pub mod system;
pub mod title;
pub mod window;

/// Raw byte that tells the deduction screens whether skip works. The scripts
/// copy a "cleared before" byte (bytes 1100 and up, which the game keeps in
/// its system flag file) into it before each screen.
pub(crate) const SKIP_FLAG_AT: usize = 7600;

/// Whether skip is enabled in the VM's raw area.
pub(crate) fn skip_flag(vm: &silky_vm::Vm) -> bool {
    vm.raw.get(SKIP_FLAG_AT).is_some_and(|&b| b != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skip_flag_reads_the_raw_byte() {
        let mut vm = silky_vm::Vm::new(silky_format::mes::Profile::default());
        assert!(!skip_flag(&vm));
        vm.raw.resize(8000, 0);
        assert!(!skip_flag(&vm));
        vm.raw[SKIP_FLAG_AT] = 1;
        assert!(skip_flag(&vm));
        vm.raw[SKIP_FLAG_AT] = 0;
        vm.raw[SKIP_FLAG_AT + 1] = 1;
        assert!(!skip_flag(&vm));
    }
}

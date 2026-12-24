//! Leaves out the program's drawing while a run only collects calls: Wine
//! draws in software, which takes most of a run's time. The scripts do not
//! see the difference; the draw calls answer as if they had worked.
//!
//! The methods are swapped in the interfaces' method tables once the
//! program has made its device: Direct3D 9, or Direct3D 11 with its swap
//! chain. `on` lets them through again, for screenshots.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::win;

/// Whether drawing goes through.
static ON: AtomicBool = AtomicBool::new(true);

pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Puts `hook` in place `index` of the method table of the object at `obj`,
/// and the method that was there in `real`. A table already changed (a
/// second device) is left alone.
unsafe fn swap(obj: usize, index: usize, hook: usize, real: &AtomicUsize) {
    let place = (*(obj as *const *mut usize)).add(index);
    if *place == hook {
        return;
    }
    let mut old = 0;
    win::VirtualProtect(place as _, 4, win::PAGE_EXECUTE_READWRITE, &mut old);
    real.store(*place, Ordering::Relaxed);
    *place = hook;
    win::VirtualProtect(place as _, 4, old, &mut old);
}

/// A method that does nothing (and returns 0) while drawing is off.
macro_rules! gate {
    ($name:ident, $real:ident, ($($a:ident: $t:ty),*)) => {
        static $real: AtomicUsize = AtomicUsize::new(0);
        extern "system" fn $name($($a: $t),*) -> i32 {
            if !on() {
                return 0;
            }
            unsafe {
                std::mem::transmute::<usize, extern "system" fn($($t),*) -> i32>(
                    $real.load(Ordering::Relaxed),
                )($($a),*)
            }
        }
    };
}

/// Swaps in a `gate!` by its place in the method table.
macro_rules! install {
    ($obj:expr, $($index:literal => $name:ident, $real:ident;)*) => {
        $(swap($obj, $index, $name as *const () as usize, &$real);)*
    };
}

// ---- Direct3D 9 --------------------------------------------------------------

gate!(d9_present, D9_PRESENT, (this: usize, src: usize, dst: usize, wnd: usize, dirty: usize));
gate!(d9_draw, D9_DRAW, (this: usize, kind: u32, start: u32, n: u32));
gate!(d9_indexed, D9_INDEXED, (this: usize, kind: u32, base: i32, min: u32, nv: u32, start: u32, n: u32));
gate!(d9_draw_up, D9_DRAW_UP, (this: usize, kind: u32, n: u32, data: usize, stride: u32));
gate!(d9_indexed_up, D9_INDEXED_UP, (this: usize, kind: u32, min: u32, nv: u32, n: u32, idx: usize, fmt: u32, data: usize, stride: u32));

/// The program's own `Direct3DCreate9`.
pub static REAL_CREATE9: AtomicUsize = AtomicUsize::new(0);
static CREATE_DEVICE9: AtomicUsize = AtomicUsize::new(0);

type CreateDevice9 = extern "system" fn(usize, u32, u32, usize, u32, usize, *mut usize) -> i32;

extern "system" fn create_device9(
    this: usize,
    adapter: u32,
    kind: u32,
    wnd: usize,
    flags: u32,
    params: usize,
    out: *mut usize,
) -> i32 {
    unsafe {
        let real: CreateDevice9 = std::mem::transmute(CREATE_DEVICE9.load(Ordering::Relaxed));
        let r = real(this, adapter, kind, wnd, flags, params, out);
        if r >= 0 && !out.is_null() && *out != 0 {
            install!(*out,
                17 => d9_present, D9_PRESENT;
                81 => d9_draw, D9_DRAW;
                82 => d9_indexed, D9_INDEXED;
                83 => d9_draw_up, D9_DRAW_UP;
                84 => d9_indexed_up, D9_INDEXED_UP;
            );
            crate::note("#drawing off: Direct3D 9".into());
        }
        r
    }
}

/// Stands in for `Direct3DCreate9`.
///
/// # Safety
///
/// Called by the program in its place, with the same arguments.
pub unsafe extern "system" fn create9(version: u32) -> usize {
    unsafe {
        let real: extern "system" fn(u32) -> usize =
            std::mem::transmute(REAL_CREATE9.load(Ordering::Relaxed));
        let d3d = real(version);
        if d3d != 0 {
            swap(
                d3d,
                16,
                create_device9 as *const () as usize,
                &CREATE_DEVICE9,
            );
        }
        d3d
    }
}

// ---- Direct3D 11 -------------------------------------------------------------

gate!(dxgi_present, DXGI_PRESENT, (this: usize, sync: u32, flags: u32));
gate!(d11_indexed, D11_INDEXED, (this: usize, n: u32, start: u32, base: i32));
gate!(d11_draw, D11_DRAW, (this: usize, n: u32, start: u32));
gate!(d11_indexed_inst, D11_INDEXED_INST, (this: usize, n: u32, inst: u32, start: u32, base: i32, first: u32));
gate!(d11_draw_inst, D11_DRAW_INST, (this: usize, n: u32, inst: u32, start: u32, first: u32));

/// The program's own `D3D11CreateDeviceAndSwapChain`.
pub static REAL_CREATE11: AtomicUsize = AtomicUsize::new(0);

type Create11 = extern "system" fn(
    usize,
    u32,
    usize,
    u32,
    usize,
    u32,
    u32,
    usize,
    *mut usize,
    *mut usize,
    usize,
    *mut usize,
) -> i32;

/// Stands in for `D3D11CreateDeviceAndSwapChain`.
///
/// # Safety
///
/// Called by the program in its place, with the same arguments.
#[allow(clippy::too_many_arguments)]
pub unsafe extern "system" fn create11(
    adapter: usize,
    kind: u32,
    software: usize,
    flags: u32,
    levels: usize,
    n_levels: u32,
    sdk: u32,
    desc: usize,
    chain: *mut usize,
    device: *mut usize,
    level: usize,
    context: *mut usize,
) -> i32 {
    unsafe {
        let real: Create11 = std::mem::transmute(REAL_CREATE11.load(Ordering::Relaxed));
        let r = real(
            adapter, kind, software, flags, levels, n_levels, sdk, desc, chain, device, level,
            context,
        );
        if r < 0 {
            return r;
        }
        if !chain.is_null() && *chain != 0 {
            install!(*chain, 8 => dxgi_present, DXGI_PRESENT;);
        }
        if !context.is_null() && *context != 0 {
            install!(*context,
                12 => d11_indexed, D11_INDEXED;
                13 => d11_draw, D11_DRAW;
                20 => d11_indexed_inst, D11_INDEXED_INST;
                21 => d11_draw_inst, D11_DRAW_INST;
            );
            crate::note("#drawing off: Direct3D 11".into());
        }
        r
    }
}

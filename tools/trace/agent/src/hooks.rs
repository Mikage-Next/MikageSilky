//! Import-table hooks in the game's program: a clock that can run faster
//! than real time, and keys and a mouse the plan can press without the X
//! server (the program reads them through these calls).

use std::sync::atomic::{AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::sync::Mutex;

use crate::draw;
use crate::win::{self, POINT};

static REAL: [AtomicUsize; HOOKS] = [const { AtomicUsize::new(0) }; HOOKS];
const HOOKS: usize = 14;

const TIME_GET_TIME: usize = 0;
const GET_TICK_COUNT: usize = 1;
const GET_TICK_COUNT64: usize = 2;
const QPC: usize = 3;
const SLEEP: usize = 4;
const MSG_WAIT: usize = 5;
const WAIT_SINGLE: usize = 6;
const ASYNC_KEY: usize = 7;
const KEY_STATE: usize = 8;
const KEYBOARD_STATE: usize = 9;
const CURSOR_POS: usize = 10;
const SLEEP_EX: usize = 11;
const CREATE9: usize = 12;
const CREATE11: usize = 13;

// ---- clock -------------------------------------------------------------------

/// Speed as a fixed-point factor (1000 = real time).
static SPEED: AtomicU32 = AtomicU32::new(1000);

/// For each clock source: the real and the game's reading when the speed
/// last changed.
struct Base {
    real: [f64; 3],
    game: [f64; 3],
    set: [bool; 3],
}

static BASE: Mutex<Base> = Mutex::new(Base {
    real: [0.0; 3],
    game: [0.0; 3],
    set: [false; 3],
});

pub fn speed() -> f64 {
    SPEED.load(Ordering::Relaxed) as f64 / 1000.0
}

fn real_reading(src: usize) -> Option<f64> {
    unsafe {
        match src {
            0 => {
                let f = REAL[TIME_GET_TIME].load(Ordering::Relaxed);
                (f != 0)
                    .then(|| std::mem::transmute::<usize, extern "system" fn() -> u32>(f)() as f64)
            }
            1 => {
                let f = REAL[GET_TICK_COUNT].load(Ordering::Relaxed);
                (f != 0)
                    .then(|| std::mem::transmute::<usize, extern "system" fn() -> u32>(f)() as f64)
            }
            _ => {
                let f = REAL[QPC].load(Ordering::Relaxed);
                (f != 0).then(|| {
                    let mut v = 0i64;
                    std::mem::transmute::<usize, extern "system" fn(*mut i64) -> i32>(f)(&mut v);
                    v as f64
                })
            }
        }
    }
}

fn game_reading(src: usize, real: f64) -> f64 {
    let mut b = BASE.lock().unwrap();
    if !b.set[src] {
        b.set[src] = true;
        b.real[src] = real;
        b.game[src] = real;
    }
    b.game[src] + (real - b.real[src]) * speed()
}

pub fn set_speed(f: f64) {
    let f = f.clamp(0.05, 1000.0);
    // Rebase every clock at the old speed first, so time stays continuous.
    for src in 0..3 {
        if let Some(r) = real_reading(src) {
            let g = game_reading(src, r);
            let mut b = BASE.lock().unwrap();
            b.real[src] = r;
            b.game[src] = g;
        }
    }
    SPEED.store((f * 1000.0) as u32, Ordering::Relaxed);
}

fn scale_ms(ms: u32) -> u32 {
    if ms == win::INFINITE || ms == 0 {
        return ms;
    }
    (ms as f64 / speed()).round() as u32
}

extern "system" fn time_get_time() -> u32 {
    let r = real_reading(0).unwrap_or(0.0);
    game_reading(0, r) as u64 as u32
}

extern "system" fn get_tick_count() -> u32 {
    let r = real_reading(1).unwrap_or(0.0);
    game_reading(1, r) as u64 as u32
}

extern "system" fn get_tick_count64() -> u64 {
    let r = real_reading(1).unwrap_or(0.0);
    game_reading(1, r) as u64
}

extern "system" fn query_performance_counter(out: *mut i64) -> i32 {
    match real_reading(2) {
        Some(r) => {
            unsafe { *out = game_reading(2, r) as i64 };
            1
        }
        None => 0,
    }
}

extern "system" fn sleep(ms: u32) {
    let f = REAL[SLEEP].load(Ordering::Relaxed);
    unsafe { std::mem::transmute::<usize, extern "system" fn(u32)>(f)(scale_ms(ms)) }
}

extern "system" fn sleep_ex(ms: u32, alertable: i32) -> u32 {
    let f = REAL[SLEEP_EX].load(Ordering::Relaxed);
    unsafe {
        std::mem::transmute::<usize, extern "system" fn(u32, i32) -> u32>(f)(
            scale_ms(ms),
            alertable,
        )
    }
}

extern "system" fn msg_wait(n: u32, h: *const usize, all: i32, ms: u32, mask: u32) -> u32 {
    let f = REAL[MSG_WAIT].load(Ordering::Relaxed);
    unsafe {
        std::mem::transmute::<usize, extern "system" fn(u32, *const usize, i32, u32, u32) -> u32>(f)(
            n,
            h,
            all,
            scale_ms(ms),
            mask,
        )
    }
}

extern "system" fn wait_single(h: usize, ms: u32) -> u32 {
    let f = REAL[WAIT_SINGLE].load(Ordering::Relaxed);
    unsafe {
        std::mem::transmute::<usize, extern "system" fn(usize, u32) -> u32>(f)(h, scale_ms(ms))
    }
}

// ---- input -------------------------------------------------------------------

/// Keys the plan holds down, one bit per virtual-key code.
static DOWN: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
/// The plan's mouse, in client coordinates; x < 0 while it has none.
static MOUSE_X: AtomicI32 = AtomicI32::new(-1);
static MOUSE_Y: AtomicI32 = AtomicI32::new(-1);

pub fn set_key(vk: u8, down: bool) {
    let (i, bit) = ((vk / 32) as usize, 1u32 << (vk % 32));
    if down {
        DOWN[i].fetch_or(bit, Ordering::Relaxed);
    } else {
        DOWN[i].fetch_and(!bit, Ordering::Relaxed);
    }
    // The left/right variants of Ctrl, Shift and Alt follow the plain key.
    let pair = match vk {
        0x10 => Some(0xA0),
        0x11 => Some(0xA2),
        0x12 => Some(0xA4),
        _ => None,
    };
    if let Some(p) = pair {
        set_key(p, down);
    }
}

pub fn key_down(vk: u8) -> bool {
    DOWN[(vk / 32) as usize].load(Ordering::Relaxed) & (1 << (vk % 32)) != 0
}

pub fn set_mouse(x: i32, y: i32) {
    MOUSE_X.store(x, Ordering::Relaxed);
    MOUSE_Y.store(y, Ordering::Relaxed);
}

pub fn mouse() -> Option<(i32, i32)> {
    let x = MOUSE_X.load(Ordering::Relaxed);
    (x >= 0).then(|| (x, MOUSE_Y.load(Ordering::Relaxed)))
}

extern "system" fn get_async_key_state(vk: i32) -> i16 {
    if (0..256).contains(&vk) && key_down(vk as u8) {
        return 0x8001u16 as i16;
    }
    let f = REAL[ASYNC_KEY].load(Ordering::Relaxed);
    unsafe { std::mem::transmute::<usize, extern "system" fn(i32) -> i16>(f)(vk) }
}

extern "system" fn get_key_state(vk: i32) -> i16 {
    if (0..256).contains(&vk) && key_down(vk as u8) {
        return 0x8000u16 as i16;
    }
    let f = REAL[KEY_STATE].load(Ordering::Relaxed);
    unsafe { std::mem::transmute::<usize, extern "system" fn(i32) -> i16>(f)(vk) }
}

extern "system" fn get_keyboard_state(buf: *mut u8) -> i32 {
    let f = REAL[KEYBOARD_STATE].load(Ordering::Relaxed);
    let r = unsafe { std::mem::transmute::<usize, extern "system" fn(*mut u8) -> i32>(f)(buf) };
    if r != 0 && !buf.is_null() {
        for vk in 0..=255u8 {
            if key_down(vk) {
                unsafe { *buf.add(vk as usize) |= 0x80 };
            }
        }
    }
    r
}

extern "system" fn get_cursor_pos(p: *mut POINT) -> i32 {
    if let (Some((x, y)), Some(h)) = (mouse(), crate::window()) {
        let mut pt = POINT { x, y };
        unsafe {
            win::ClientToScreen(h, &mut pt);
            *p = pt;
        }
        return 1;
    }
    let f = REAL[CURSOR_POS].load(Ordering::Relaxed);
    unsafe { std::mem::transmute::<usize, extern "system" fn(*mut POINT) -> i32>(f)(p) }
}

// ---- the import table ------------------------------------------------------

fn hook_table(clock: bool, no_draw: bool) -> Vec<(&'static str, usize, usize)> {
    let mut t = vec![
        (
            "GetAsyncKeyState",
            ASYNC_KEY,
            get_async_key_state as *const () as usize,
        ),
        (
            "GetKeyState",
            KEY_STATE,
            get_key_state as *const () as usize,
        ),
        (
            "GetKeyboardState",
            KEYBOARD_STATE,
            get_keyboard_state as *const () as usize,
        ),
        (
            "GetCursorPos",
            CURSOR_POS,
            get_cursor_pos as *const () as usize,
        ),
    ];
    if no_draw {
        t.extend([
            (
                "Direct3DCreate9",
                CREATE9,
                draw::create9 as *const () as usize,
            ),
            (
                "D3D11CreateDeviceAndSwapChain",
                CREATE11,
                draw::create11 as *const () as usize,
            ),
        ]);
    }
    if clock {
        t.extend([
            (
                "timeGetTime",
                TIME_GET_TIME,
                time_get_time as *const () as usize,
            ),
            (
                "GetTickCount",
                GET_TICK_COUNT,
                get_tick_count as *const () as usize,
            ),
            (
                "GetTickCount64",
                GET_TICK_COUNT64,
                get_tick_count64 as *const () as usize,
            ),
            (
                "QueryPerformanceCounter",
                QPC,
                query_performance_counter as *const () as usize,
            ),
            ("Sleep", SLEEP, sleep as *const () as usize),
            ("SleepEx", SLEEP_EX, sleep_ex as *const () as usize),
            (
                "MsgWaitForMultipleObjects",
                MSG_WAIT,
                msg_wait as *const () as usize,
            ),
            (
                "WaitForSingleObject",
                WAIT_SINGLE,
                wait_single as *const () as usize,
            ),
        ]);
    }
    t
}

/// Points the program's imports of the hooked functions at the hooks.
/// Returns the names hooked. With `clock` false the clock is left alone,
/// with `no_draw` false the drawing.
///
/// # Safety
/// `module` is the program's image, and none of its code runs yet.
pub unsafe fn install(module: usize, clock: bool, no_draw: bool) -> Vec<String> {
    let table = hook_table(clock, no_draw);
    let mut hooked = Vec::new();
    let rd = |off: usize| -> u32 { std::ptr::read_unaligned((module + off) as *const u32) };
    let nt = rd(0x3C) as usize;
    let opt = nt + 24;
    let imports = rd(opt + 96 + 8) as usize;
    if imports == 0 {
        return hooked;
    }
    let mut desc = imports;
    loop {
        let names = rd(desc) as usize;
        let thunks = rd(desc + 16) as usize;
        if rd(desc + 12) == 0 {
            break;
        }
        if names != 0 {
            let mut i = 0;
            loop {
                let entry = rd(names + 4 * i);
                if entry == 0 {
                    break;
                }
                if entry & 0x8000_0000 == 0 {
                    let name_ptr = (module + entry as usize + 2) as *const u8;
                    let name = std::ffi::CStr::from_ptr(name_ptr as *const _).to_string_lossy();
                    if let Some((n, slot, hook)) = table.iter().find(|(n, _, _)| *n == name) {
                        let at = (module + thunks + 4 * i) as *mut usize;
                        let mut old = 0;
                        win::VirtualProtect(at as _, 4, win::PAGE_EXECUTE_READWRITE, &mut old);
                        REAL[*slot].store(*at, Ordering::Relaxed);
                        match *slot {
                            CREATE9 => draw::REAL_CREATE9.store(*at, Ordering::Relaxed),
                            CREATE11 => draw::REAL_CREATE11.store(*at, Ordering::Relaxed),
                            _ => {}
                        }
                        *at = *hook;
                        win::VirtualProtect(at as _, 4, old, &mut old);
                        hooked.push(n.to_string());
                    }
                }
                i += 1;
            }
        }
        desc += 20;
    }
    // The clock hooks share their bases, so every source they read must be
    // there even when the program imports only some of them.
    for (dll, name, slot) in [
        ("winmm.dll", "timeGetTime", TIME_GET_TIME),
        ("kernel32.dll", "GetTickCount", GET_TICK_COUNT),
        ("kernel32.dll", "QueryPerformanceCounter", QPC),
    ] {
        if REAL[slot].load(Ordering::Relaxed) == 0 {
            let m = win::GetModuleHandleW(win::wide(dll).as_ptr());
            if m != 0 {
                let p = win::GetProcAddress(m, format!("{name}\0").as_ptr());
                REAL[slot].store(p, Ordering::Relaxed);
            }
        }
    }
    hooked
}

/// The game's clock in milliseconds (real time while the speed is 1).
pub fn game_ms() -> f64 {
    let r = real_reading(0).unwrap_or(0.0);
    game_reading(0, r)
}

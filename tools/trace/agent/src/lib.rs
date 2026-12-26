//! The agent: a DLL that `silky-agent.exe` loads into an original Silky's
//! engine program before it runs. Inside the program it
//!
//! - records the engine calls at the probe spec's breakpoints (an `int3`
//!   caught by a vectored exception handler, so a stop costs a few
//!   microseconds instead of a round trip through a debugger),
//! - can run the program's clock faster than real time,
//! - can leave out the program's drawing, which Wine does in software,
//! - follows a plan: keys, clicks, screenshots and the end of the run set
//!   off by the calls themselves or by a quiet spell.
//!
//! Calls go to a live file, one JSON object per line; lines that start
//! with `#` are notes (hooks, fired rules, unread stops, the end). The
//! launcher turns that file into a silky-trace document.

pub mod draw;
pub mod hooks;
#[path = "../../../../crates/silky-trace/src/plan.rs"]
pub mod plan;
pub mod spec;
pub mod win;

use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::Value;

use plan::{Action, Plan};
use spec::{Regs, Spec, Val};

/// The environment variable that names the agent's config file.
pub const CONFIG_ENV: &str = "SILKY_AGENT_CONFIG";

struct Bp {
    index: usize,
    original: u8,
}

struct State {
    spec: Option<Spec>,
    /// Breakpoint addresses in the running image.
    by_addr: HashMap<u32, Bp>,
    live: Mutex<Option<std::fs::File>>,
    /// Actions written here while the game runs are carried out.
    steer: Option<String>,
    shots: Option<String>,
    clock: bool,
    tick: Option<u32>,
    max_calls: u64,
    arm_after: u64,
    /// End the run after this many milliseconds without a call; 0: never.
    stall: u64,
    start: Instant,
    stop_event: Option<String>,
    inner: Mutex<Inner>,
    actions: Mutex<VecDeque<Action>>,
    wake: Condvar,
}

struct Inner {
    held: HashMap<String, Vec<Val>>,
    plan: Option<Plan>,
    lines: Vec<String>,
    calls: u64,
    unread: u64,
    last_call: Instant,
    /// When the idle rule last fired.
    idled: Instant,
}

static STATE: OnceLock<State> = OnceLock::new();
static ARMED: AtomicBool = AtomicBool::new(false);
static STOPPING: AtomicBool = AtomicBool::new(false);
/// The thread that is reading a stop: its own faults (a spec that reads
/// a bad address) are not the program's.
static IN_HIT: AtomicU32 = AtomicU32::new(0);
/// The address of the last fault noted, and how many were.
static LAST_FAULT: AtomicU32 = AtomicU32::new(0);
static FAULTS: AtomicU32 = AtomicU32::new(0);
static WINDOW: AtomicUsize = AtomicUsize::new(0);
/// Threads that stepped over a breakpoint, and its address, to put back.
static STEPPING: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());

fn note(line: String) {
    if let Some(st) = STATE.get() {
        st.inner.lock().unwrap().lines.push(line);
    }
}

// ---- breakpoints -------------------------------------------------------------

unsafe fn write_code(addr: u32, byte: u8) {
    let p = addr as usize as *mut u8;
    *p = byte;
    win::FlushInstructionCache(win::GetCurrentProcess(), p as _, 1);
}

unsafe fn arm(st: &State) {
    for addr in st.by_addr.keys() {
        let mut old = 0;
        win::VirtualProtect(
            *addr as usize as _,
            1,
            win::PAGE_EXECUTE_READWRITE,
            &mut old,
        );
        write_code(*addr, 0xCC);
    }
    ARMED.store(true, Ordering::SeqCst);
}

unsafe extern "system" fn veh(p: *mut win::EXCEPTION_POINTERS) -> i32 {
    let rec = &*(*p).record;
    let ctx = (*p).context;
    let reg = |off: usize| ctx.add(off) as *mut u32;
    match rec.code {
        win::EXCEPTION_BREAKPOINT => {
            let Some(st) = STATE.get() else {
                return win::EXCEPTION_CONTINUE_SEARCH;
            };
            let a = rec.address as u32;
            let (addr, bp) = match st.by_addr.get(&a) {
                Some(bp) => (a, bp),
                None => match st.by_addr.get(&a.wrapping_sub(1)) {
                    Some(bp) => (a - 1, bp),
                    None => return win::EXCEPTION_CONTINUE_SEARCH,
                },
            };
            let mut regs: Regs = [0; 10];
            for (i, (_, off)) in win::REGS.iter().enumerate() {
                regs[i] = *reg(*off);
            }
            regs[7] = addr;
            if !STOPPING.load(Ordering::Relaxed) {
                hit(st, bp.index, &regs);
            }
            // Run the original instruction once, then put the int3 back.
            write_code(addr, bp.original);
            *reg(win::EIP) = addr;
            *reg(win::EFLAGS) |= 0x100;
            STEPPING
                .lock()
                .unwrap()
                .push((win::GetCurrentThreadId(), addr));
            win::EXCEPTION_CONTINUE_EXECUTION
        }
        win::EXCEPTION_SINGLE_STEP => {
            let tid = win::GetCurrentThreadId();
            let mut s = STEPPING.lock().unwrap();
            match s.iter().position(|(t, _)| *t == tid) {
                Some(i) => {
                    let (_, addr) = s.swap_remove(i);
                    write_code(addr, 0xCC);
                    *reg(win::EFLAGS) &= !0x100;
                    win::EXCEPTION_CONTINUE_EXECUTION
                }
                None => win::EXCEPTION_CONTINUE_SEARCH,
            }
        }
        code => {
            fault(code, rec.address as u32);
            win::EXCEPTION_CONTINUE_SEARCH
        }
    }
}

/// Notes a fault in the program (bad memory access and the like). It may
/// well handle it; the launcher shows the last one if the program then dies.
fn fault(code: u32, addr: u32) {
    const STACK_OVERFLOW: u32 = 0xC000_00FD;
    if code >> 28 != 0xC
        || code == STACK_OVERFLOW
        || IN_HIT.load(Ordering::Relaxed) == unsafe { win::GetCurrentThreadId() }
        || LAST_FAULT.swap(addr, Ordering::Relaxed) == addr
        || FAULTS.fetch_add(1, Ordering::Relaxed) >= 100
    {
        return;
    }
    if let Some(st) = STATE.get() {
        let n = st.inner.lock().unwrap().calls;
        note(format!("#fault {code:#x} at {addr:#x}, after call {n}"));
        flush(st);
    }
}

/// Records the stop and writes it out at once, so a program that dies in
/// the call leaves the call behind.
fn hit(st: &State, index: usize, regs: &Regs) {
    {
        let mut inner = st.inner.lock().unwrap();
        IN_HIT.store(unsafe { win::GetCurrentThreadId() }, Ordering::Relaxed);
        record(st, &mut inner, index, regs);
        IN_HIT.store(0, Ordering::Relaxed);
    }
    flush(st);
}

fn record(st: &State, inner: &mut Inner, index: usize, regs: &Regs) {
    let Some(spec) = &st.spec else { return };
    let bp = &spec.breakpoints[index];
    let stop = if bp.is_result() {
        // Its own line; the launcher puts it on the call before it.
        match bp.returned(regs) {
            Ok(Some(v)) => {
                inner.lines.push(format!("{{\"result\":{}}}", v.json()));
                return;
            }
            Ok(None) => return,
            Err(e) => Err(e),
        }
    } else {
        bp.record(regs, &mut inner.held)
    };
    let call = match stop {
        Ok(Some(c)) => c,
        Ok(None) => return,
        Err(e) => {
            inner.unread += 1;
            if inner.unread <= 200 {
                inner
                    .lines
                    .push(format!("#unread {} at {:#x}: {e}", bp.label(), bp.at));
            }
            return;
        }
    };
    let tick = if let Some(t) = st.tick {
        spec::u32_at(t).ok().map(u64::from)
    } else if st.clock {
        Some(hooks::game_ms() as u64 - START_MS.get().copied().unwrap_or(0.0) as u64)
    } else {
        None
    };
    inner.lines.push(call.json(tick));
    inner.calls += 1;
    inner.last_call = Instant::now();
    let n = inner.calls;
    if let Some(plan) = &mut inner.plan {
        let fired = plan.on_call(&call.name, call.args.first().map(|a| a.text()).as_deref());
        if !fired.is_empty() {
            let mut q = st.actions.lock().unwrap();
            for (rule, acts) in fired {
                inner
                    .lines
                    .push(format!("#fired rule {rule} at call {n} ({})", call.name));
                // Key changes at the head of the list take effect before the
                // call runs (Ctrl let go before a save, say); the rest waits
                // its turn on the action thread.
                let mut acts = acts.into_iter().peekable();
                while let Some(a) = acts.next_if(|a| matches!(a, Action::Down(_) | Action::Up(_))) {
                    if let Action::Down(vk) | Action::Up(vk) = a {
                        hooks::set_key(vk, matches!(a, Action::Down(_)));
                    }
                }
                q.extend(acts);
            }
            st.wake.notify_all();
        }
    }
    if n >= st.max_calls {
        inner.lines.push(format!("#end max-calls {n}"));
        STOPPING.store(true, Ordering::SeqCst);
        st.wake.notify_all();
    }
}

static START_MS: OnceLock<f64> = OnceLock::new();

// ---- the window ----------------------------------------------------------------

unsafe extern "system" fn enum_cb(h: win::HWND, best: isize) -> win::BOOL {
    let best = &mut *(best as *mut (win::HWND, i32));
    let mut pid = 0;
    win::GetWindowThreadProcessId(h, &mut pid);
    if pid == win::GetCurrentProcessId() && win::IsWindowVisible(h) != 0 {
        let mut r = win::RECT::default();
        win::GetClientRect(h, &mut r);
        let area = (r.right - r.left) * (r.bottom - r.top);
        if area > best.1 {
            *best = (h, area);
        }
    }
    1
}

/// The program's main window: its largest visible one.
pub fn window() -> Option<win::HWND> {
    let h = WINDOW.load(Ordering::Relaxed) as win::HWND;
    unsafe {
        if !h.is_null() && win::IsWindow(h) != 0 && win::IsWindowVisible(h) != 0 {
            return Some(h);
        }
        let mut best: (win::HWND, i32) = (std::ptr::null_mut(), 0);
        win::EnumWindows(enum_cb, &mut best as *mut _ as isize);
        if best.0.is_null() {
            return None;
        }
        WINDOW.store(best.0 as usize, Ordering::Relaxed);
        Some(best.0)
    }
}

/// How long a message box may stand with no call before the run ends.
const DIALOG_MS: u64 = 5000;

unsafe extern "system" fn dialog_cb(h: win::HWND, out: isize) -> win::BOOL {
    let mut pid = 0;
    win::GetWindowThreadProcessId(h, &mut pid);
    if pid == win::GetCurrentProcessId()
        && win::IsWindowVisible(h) != 0
        && win::window_class(h) == "#32770"
    {
        *(out as *mut win::HWND) = h;
        return 0;
    }
    1
}

unsafe extern "system" fn text_cb(h: win::HWND, out: isize) -> win::BOOL {
    if win::window_class(h).eq_ignore_ascii_case("static") {
        let t = win::window_text(h);
        if !t.trim().is_empty() {
            (*(out as *mut Vec<String>)).push(t);
        }
    }
    1
}

/// The title and text of a standard message box the program shows.
fn dialog() -> Option<String> {
    let mut h: win::HWND = std::ptr::null_mut();
    unsafe {
        win::EnumWindows(dialog_cb, &mut h as *mut _ as isize);
        if h.is_null() {
            return None;
        }
        let mut parts = vec![win::window_text(h)];
        win::EnumChildWindows(h, text_cb, &mut parts as *mut _ as isize);
        parts.retain(|p| !p.trim().is_empty());
        Some(
            parts
                .join(": ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
        )
    }
}

fn lparam(x: i32, y: i32) -> isize {
    ((y as u32 & 0xFFFF) << 16 | (x as u32 & 0xFFFF)) as i32 as isize
}

fn mouse_to(h: win::HWND, x: i32, y: i32) {
    hooks::set_mouse(x, y);
    let mut pt = win::POINT { x, y };
    unsafe {
        win::ClientToScreen(h, &mut pt);
        win::SetCursorPos(pt.x, pt.y);
        win::PostMessageW(h, win::WM_MOUSEMOVE, 0, lparam(x, y));
    }
}

/// How long a click or a key stays down, in real time: longer than a frame
/// even at Wine's low frame rates, so a program that polls sees it.
const PRESS_MS: u64 = 120;

fn real_sleep(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

fn shot(dir: &str, name: &str) -> Result<(), String> {
    let h = window().ok_or("no window")?;
    unsafe {
        let mut r = win::RECT::default();
        win::GetClientRect(h, &mut r);
        let (w, ht) = (r.right - r.left, r.bottom - r.top);
        if w <= 0 || ht <= 0 {
            return Err("empty window".into());
        }
        let mut pt = win::POINT::default();
        win::ClientToScreen(h, &mut pt);
        let screen = win::GetDC(std::ptr::null_mut());
        let mem = win::CreateCompatibleDC(screen);
        let bmp = win::CreateCompatibleBitmap(screen, w, ht);
        let old = win::SelectObject(mem, bmp);
        win::BitBlt(mem, 0, 0, w, ht, screen, pt.x, pt.y, 0x00CC_0020);
        win::SelectObject(mem, old);
        let stride = ((w * 3 + 3) & !3) as usize;
        let mut bits = vec![0u8; stride * ht as usize];
        let mut bi = win::BITMAPINFOHEADER {
            size: 40,
            width: w,
            height: ht,
            planes: 1,
            bit_count: 24,
            compression: 0,
            size_image: 0,
            xppm: 0,
            yppm: 0,
            clr_used: 0,
            clr_important: 0,
        };
        win::GetDIBits(mem, bmp, 0, ht as u32, bits.as_mut_ptr(), &mut bi, 0);
        win::DeleteObject(bmp);
        win::DeleteDC(mem);
        win::ReleaseDC(std::ptr::null_mut(), screen);
        let path = format!("{}\\{}.bmp", dir.trim_end_matches(['\\', '/']), name);
        let mut f = std::fs::File::create(&path).map_err(|e| format!("{path}: {e}"))?;
        let size = 54 + bits.len() as u32;
        let mut head = Vec::with_capacity(54);
        head.extend_from_slice(b"BM");
        head.extend_from_slice(&size.to_le_bytes());
        head.extend_from_slice(&[0; 4]);
        head.extend_from_slice(&54u32.to_le_bytes());
        head.extend_from_slice(&40u32.to_le_bytes());
        head.extend_from_slice(&w.to_le_bytes());
        head.extend_from_slice(&ht.to_le_bytes());
        head.extend_from_slice(&1u16.to_le_bytes());
        head.extend_from_slice(&24u16.to_le_bytes());
        head.extend_from_slice(&[0; 24]);
        f.write_all(&head)
            .and_then(|_| f.write_all(&bits))
            .map_err(|e| e.to_string())
    }
}

/// How long a run without drawing draws before a screenshot, in real time:
/// a few frames at Wine's rate, each drawn in full.
const REDRAW_MS: u64 = 1500;

/// A screenshot, with the drawing turned on for it if it is off.
fn drawn_shot(dir: &str, name: &str) -> Result<(), String> {
    if draw::on() {
        return shot(dir, name);
    }
    draw::set(true);
    real_sleep(REDRAW_MS);
    let r = shot(dir, name);
    draw::set(false);
    r
}

fn run_action(st: &State, a: &Action) {
    let calls = st.inner.lock().unwrap().calls;
    match a {
        Action::Click(x, y) | Action::RightClick(x, y) => {
            let Some(h) = window() else {
                note(format!("#skipped {a:?}: no window"));
                return;
            };
            let right = matches!(a, Action::RightClick(..));
            let (vk, down, up, mk) = if right {
                (
                    0x02,
                    win::WM_RBUTTONDOWN,
                    win::WM_RBUTTONUP,
                    win::MK_RBUTTON,
                )
            } else {
                (
                    0x01,
                    win::WM_LBUTTONDOWN,
                    win::WM_LBUTTONUP,
                    win::MK_LBUTTON,
                )
            };
            mouse_to(h, *x, *y);
            real_sleep(40);
            hooks::set_key(vk, true);
            unsafe { win::PostMessageW(h, down, mk, lparam(*x, *y)) };
            real_sleep(PRESS_MS);
            hooks::set_key(vk, false);
            unsafe { win::PostMessageW(h, up, 0, lparam(*x, *y)) };
        }
        Action::Move(x, y) => {
            if let Some(h) = window() {
                mouse_to(h, *x, *y);
            }
        }
        Action::Wheel(d) => {
            if let Some(h) = window() {
                let (x, y) = hooks::mouse().unwrap_or((0, 0));
                let mut pt = win::POINT { x, y };
                unsafe {
                    win::ClientToScreen(h, &mut pt);
                    win::PostMessageW(
                        h,
                        win::WM_MOUSEWHEEL,
                        ((*d * 120) as u32 as usize) << 16,
                        lparam(pt.x, pt.y),
                    );
                }
            }
        }
        Action::Key(vk) => {
            key(*vk, true);
            real_sleep(PRESS_MS);
            key(*vk, false);
        }
        Action::Down(vk) => key(*vk, true),
        Action::Up(vk) => key(*vk, false),
        Action::Wait(ms) => real_sleep(*ms as u64),
        Action::Shot(name) => match &st.shots {
            Some(dir) => match drawn_shot(dir, name) {
                Ok(()) => note(format!("#shot {name} at call {calls}")),
                Err(e) => note(format!("#shot {name} failed: {e}")),
            },
            None => note("#shot without --shots".into()),
        },
        Action::Speed(f) => {
            hooks::set_speed(*f);
            note(format!("#speed {f} at call {calls}"));
        }
        Action::Draw(on) => draw::set(*on),
        Action::Stop => {
            note(format!("#end stop at call {calls}"));
            STOPPING.store(true, Ordering::SeqCst);
        }
        Action::Log(t) => note(format!("#log {t} at call {calls}")),
    }
}

fn key(vk: u8, down: bool) {
    hooks::set_key(vk, down);
    if vk <= 2 {
        return;
    }
    if let Some(h) = window() {
        let l = if down {
            1
        } else {
            0xC000_0001u32 as i32 as isize
        };
        unsafe {
            win::PostMessageW(
                h,
                if down { win::WM_KEYDOWN } else { win::WM_KEYUP },
                vk as usize,
                l,
            )
        };
    }
}

fn action_thread() {
    let st = STATE.get().unwrap();
    // How much of the steering file is done: what an earlier run left there
    // is not for this one.
    let left = st.steer.as_ref().and_then(|p| std::fs::metadata(p).ok());
    let mut read = left.map_or(0, |m| m.len() as usize);
    let mut q = st.actions.lock().unwrap();
    // The idle rule waits for the window and the first call, so a long
    // start-up does not count as a stall.
    loop {
        if STOPPING.load(Ordering::SeqCst) {
            return;
        }
        if let Some(a) = q.pop_front() {
            drop(q);
            // Lines steered by hand go first, or a rule that keeps firing
            // would never let them in.
            let acts = steered(st, &mut read);
            if acts.is_empty() {
                run_action(st, &a);
                q = st.actions.lock().unwrap();
            } else {
                q = st.actions.lock().unwrap();
                q.push_front(a);
                for a in acts.into_iter().rev() {
                    q.push_front(a);
                }
            }
            continue;
        }
        let (guard, _) = st.wake.wait_timeout(q, Duration::from_millis(100)).unwrap();
        q = guard;
        if !q.is_empty() {
            continue;
        }
        // `hit` takes the queue while it holds the calls, so let go of the
        // queue before looking at them.
        drop(q);
        let mut acts = steered(st, &mut read);
        if acts.is_empty() {
            acts = idle(st);
        }
        q = st.actions.lock().unwrap();
        q.extend(acts);
    }
}

/// The actions of the lines added to the steering file since the last look
/// (`read` bytes of it are done): someone watching the run plays along. The
/// idle rule starts its wait again after them.
fn steered(st: &State, read: &mut usize) -> Vec<Action> {
    let Some(text) = st.steer.as_ref().and_then(|p| std::fs::read(p).ok()) else {
        return Vec::new();
    };
    // Whole lines only: the last one may still be being written.
    let new = text.get(*read..).unwrap_or_default();
    let Some(end) = new.iter().rposition(|&b| b == b'\n') else {
        return Vec::new();
    };
    *read += end + 1;
    let mut acts = Vec::new();
    for line in String::from_utf8_lossy(&new[..end]).lines() {
        note(format!("#steer {line}"));
        for a in line.split(';').map(str::trim).filter(|a| !a.is_empty()) {
            match plan::parse_action(a) {
                Ok(a) => acts.push(a),
                Err(e) => note(format!("#steer error: {e}")),
            }
        }
    }
    st.inner.lock().unwrap().idled = Instant::now();
    acts
}

/// The idle rule's actions, if it is time for them. Also ends a run that
/// hangs: no call for `stall` milliseconds, or an error box on the screen.
fn idle(st: &State) -> Vec<Action> {
    let (calls, quiet) = {
        let inner = st.inner.lock().unwrap();
        (inner.calls, inner.last_call.elapsed().as_millis() as u64)
    };
    let end = if quiet >= DIALOG_MS && dialog().is_some() {
        dialog().map(|t| format!("message box: {t}"))
    } else if st.stall > 0 && quiet >= st.stall {
        Some(format!("stalled: no call for {} s", quiet / 1000))
    } else {
        None
    };
    if let Some(why) = end {
        note(format!("#end {why}"));
        STOPPING.store(true, Ordering::SeqCst);
        return Vec::new();
    }
    let mut inner = st.inner.lock().unwrap();
    let Some(after) = inner.plan.as_ref().and_then(|p| p.idle_after) else {
        return Vec::new();
    };
    if calls == 0 || inner.idled.elapsed().as_millis() < after as u128 || quiet < after as u64 {
        return Vec::new();
    }
    inner.lines.push(format!("#idle at call {calls}"));
    inner.idled = Instant::now();
    inner.plan.as_mut().map(Plan::on_idle).unwrap_or_default()
}

fn flush(st: &State) {
    // The file first: two threads must not write their lines out of order.
    let mut live = st.live.lock().unwrap();
    let lines = std::mem::take(&mut st.inner.lock().unwrap().lines);
    if lines.is_empty() {
        return;
    }
    if let Some(f) = live.as_mut() {
        let mut s = lines.join("\n");
        s.push('\n');
        let _ = f.write_all(s.as_bytes());
        let _ = f.flush();
    }
}

/// The totals of the run.
fn done_note(st: &State, inner: &Inner) -> String {
    let left_out: u64 = st
        .spec
        .iter()
        .flat_map(|s| &s.breakpoints)
        .map(|b| b.left_out.load(Ordering::Relaxed))
        .sum();
    format!(
        "#done {} calls, {} unread, {left_out} left out by the spec",
        inner.calls, inner.unread
    )
}

/// The program is closing by itself. Its other threads are gone, perhaps
/// in the middle of a write, so take the locks only if they are free.
fn closing() {
    let Some(st) = STATE.get() else { return };
    if STOPPING.load(Ordering::SeqCst) {
        return;
    }
    if let (Ok(mut live), Ok(mut inner)) = (st.live.try_lock(), st.inner.try_lock()) {
        let done = done_note(st, &inner);
        inner.lines.push(done);
        if let Some(f) = live.as_mut() {
            let _ = f.write_all((inner.lines.join("\n") + "\n").as_bytes());
        }
        inner.lines.clear();
    }
}

fn writer_thread() {
    let st = STATE.get().unwrap();
    let ev = st
        .stop_event
        .as_ref()
        .map(|n| unsafe { win::OpenEventW(0x0010_0000, 0, win::wide(n).as_ptr()) });
    loop {
        if !ARMED.load(Ordering::SeqCst) && st.start.elapsed().as_millis() as u64 >= st.arm_after {
            unsafe { arm(st) };
            note(format!(
                "#armed after {} ms",
                st.start.elapsed().as_millis()
            ));
        }
        let asked = match ev {
            Some(h) if !h.is_null() => {
                (unsafe { win::WaitForSingleObject(h, 0) }) == win::WAIT_OBJECT_0
            }
            _ => false,
        };
        if asked {
            note("#end asked".into());
            STOPPING.store(true, Ordering::SeqCst);
        }
        if STOPPING.load(Ordering::SeqCst) {
            st.wake.notify_all();
            // Let a stop that is being recorded finish, then end the program.
            std::thread::sleep(Duration::from_millis(50));
            let done = done_note(st, &st.inner.lock().unwrap());
            note(done);
            flush(st);
            unsafe { win::TerminateProcess(win::GetCurrentProcess(), 0) };
        }
        flush(st);
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn start() -> Result<(), String> {
    let path = win::env(CONFIG_ENV).ok_or("no config")?;
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
    let cfg: Value = serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
    let live_path = cfg
        .get("live")
        .and_then(Value::as_str)
        .ok_or("config without live")?;
    let live = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(live_path)
        .map_err(|e| format!("{live_path}: {e}"))?;
    let module = unsafe { win::GetModuleHandleW(std::ptr::null()) };
    let spec = match cfg.get("spec") {
        Some(v) if !v.is_null() => Some(Spec::parse(v)?),
        _ => None,
    };
    let plan = match cfg.get("plan") {
        Some(v) if !v.is_null() => Some(Plan::parse(v)?),
        _ => None,
    };
    let speed = cfg.get("speed").and_then(Value::as_f64).unwrap_or(1.0);
    let clock = cfg.get("clock").and_then(Value::as_bool).unwrap_or(false);
    // The clock hooks go in when the run may change the speed.
    let wants_clock = speed != 1.0
        || cfg
            .get("clock_hooks")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        || plan
            .as_ref()
            .is_some_and(|p| p.all().iter().any(|a| matches!(a, Action::Speed(_))));
    let no_draw = cfg.get("no_draw").and_then(Value::as_bool).unwrap_or(false);
    draw::set(!no_draw);
    let hooked = unsafe { hooks::install(module, wants_clock, no_draw) };
    if speed != 1.0 {
        hooks::set_speed(speed);
    }
    let _ = START_MS.set(hooks::game_ms());
    let mut by_addr = HashMap::new();
    let delta = |at: u32, base: u32| at.wrapping_sub(base).wrapping_add(module as u32);
    if let Some(s) = &spec {
        for (index, b) in s.breakpoints.iter().enumerate() {
            let addr = delta(b.at, s.image_base);
            let original = unsafe { *(addr as usize as *const u8) };
            by_addr.insert(addr, Bp { index, original });
        }
    }
    let image_base = spec.as_ref().map(|s| s.image_base).unwrap_or(0x40_0000);
    let start_actions = plan.as_ref().map(|p| p.start.clone()).unwrap_or_default();
    let st = State {
        by_addr,
        live: Mutex::new(Some(live)),
        steer: cfg
            .get("live")
            .and_then(Value::as_str)
            .map(|p| format!("{p}.do")),
        shots: cfg.get("shots").and_then(Value::as_str).map(str::to_string),
        clock,
        tick: cfg
            .get("tick")
            .and_then(Value::as_u64)
            .map(|t| delta(t as u32, image_base)),
        max_calls: cfg
            .get("max_calls")
            .and_then(Value::as_u64)
            .unwrap_or(u64::MAX),
        arm_after: cfg.get("arm_after").and_then(Value::as_u64).unwrap_or(0),
        stall: cfg.get("stall").and_then(Value::as_u64).unwrap_or(0),
        start: Instant::now(),
        stop_event: cfg
            .get("stop_event")
            .and_then(Value::as_str)
            .map(str::to_string),
        inner: Mutex::new(Inner {
            held: HashMap::new(),
            plan,
            lines: vec![format!(
                "#agent {} spec {:?}, speed {speed}, hooks {}",
                env!("CARGO_PKG_VERSION"),
                spec.as_ref().map(|s| s.name.as_str()).unwrap_or("none"),
                hooked.join(",")
            )],
            calls: 0,
            unread: 0,
            last_call: Instant::now(),
            idled: Instant::now(),
        }),
        actions: Mutex::new(start_actions.into()),
        wake: Condvar::new(),
        spec,
    };
    let arm_now = st.arm_after == 0;
    let seed = cfg.pointer("/plan/seed").and_then(Value::as_u64);
    STATE.set(st).map_err(|_| "started twice")?;
    let st = STATE.get().unwrap();
    unsafe {
        win::AddVectoredExceptionHandler(1, veh);
        if arm_now {
            arm(st);
        }
    }
    if let Some(seed) = seed {
        note(format!("#seed {seed}"));
    }
    std::thread::spawn(writer_thread);
    std::thread::spawn(action_thread);
    Ok(())
}

/// # Safety
/// Called by the loader.
#[no_mangle]
pub unsafe extern "system" fn DllMain(_module: usize, reason: u32, _reserved: usize) -> i32 {
    if reason == 0 {
        closing();
    } else if reason == 1 {
        if let Err(e) = start() {
            // The launcher reads this from the live file, or sees no file.
            if let Some(p) = win::env(CONFIG_ENV) {
                let _ = std::fs::write(format!("{p}.error"), e);
            }
            return 0;
        }
    }
    1
}

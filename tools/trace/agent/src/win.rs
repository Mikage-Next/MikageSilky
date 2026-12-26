//! The few Win32 calls the agent and its launcher need, declared by hand
//! (32-bit Windows, `stdcall`).

#![allow(non_snake_case, clippy::upper_case_acronyms)]

use std::ffi::c_void;

pub type HANDLE = *mut c_void;
pub type HWND = *mut c_void;
pub type HDC = *mut c_void;
pub type BOOL = i32;
pub type DWORD = u32;

pub const PAGE_EXECUTE_READWRITE: DWORD = 0x40;
pub const INFINITE: DWORD = 0xFFFF_FFFF;
pub const WAIT_OBJECT_0: DWORD = 0;
pub const CREATE_SUSPENDED: DWORD = 0x4;
pub const CREATE_UNICODE_ENVIRONMENT: DWORD = 0x400;
pub const MEM_COMMIT: DWORD = 0x1000;
pub const MEM_RESERVE: DWORD = 0x2000;
pub const PAGE_READWRITE: DWORD = 0x04;
pub const CONTEXT_CONTROL: DWORD = 0x10001;
pub const CONTEXT_SIZE: usize = 716;

pub const EXCEPTION_BREAKPOINT: u32 = 0x8000_0003;
pub const EXCEPTION_SINGLE_STEP: u32 = 0x8000_0004;
pub const EXCEPTION_CONTINUE_EXECUTION: i32 = -1;
pub const EXCEPTION_CONTINUE_SEARCH: i32 = 0;

pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_RBUTTONDOWN: u32 = 0x0204;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_MOUSEWHEEL: u32 = 0x020A;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_KEYUP: u32 = 0x0101;
pub const MK_LBUTTON: usize = 1;
pub const MK_RBUTTON: usize = 2;

/// Offsets of the registers in an i386 `CONTEXT`.
pub const REGS: [(&str, usize); 10] = [
    ("edi", 0x9C),
    ("esi", 0xA0),
    ("ebx", 0xA4),
    ("edx", 0xA8),
    ("ecx", 0xAC),
    ("eax", 0xB0),
    ("ebp", 0xB4),
    ("eip", 0xB8),
    ("eflags", 0xC0),
    ("esp", 0xC4),
];
pub const EIP: usize = 0xB8;
pub const EFLAGS: usize = 0xC0;

#[repr(C)]
pub struct EXCEPTION_RECORD {
    pub code: u32,
    pub flags: u32,
    pub record: *mut EXCEPTION_RECORD,
    pub address: usize,
    pub nparams: u32,
    pub info: [usize; 15],
}

#[repr(C)]
pub struct EXCEPTION_POINTERS {
    pub record: *mut EXCEPTION_RECORD,
    pub context: *mut u8,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
pub struct STARTUPINFOW {
    pub cb: u32,
    pub rest: [u8; 64],
}

#[repr(C)]
#[derive(Default)]
pub struct PROCESS_INFORMATION {
    pub process: usize,
    pub thread: usize,
    pub pid: u32,
    pub tid: u32,
}

#[repr(C)]
pub struct BITMAPINFOHEADER {
    pub size: u32,
    pub width: i32,
    pub height: i32,
    pub planes: u16,
    pub bit_count: u16,
    pub compression: u32,
    pub size_image: u32,
    pub xppm: i32,
    pub yppm: i32,
    pub clr_used: u32,
    pub clr_important: u32,
}

pub type VehFn = unsafe extern "system" fn(*mut EXCEPTION_POINTERS) -> i32;
pub type ThreadFn = unsafe extern "system" fn(*mut c_void) -> u32;
pub type EnumFn = unsafe extern "system" fn(HWND, isize) -> BOOL;

#[link(name = "kernel32")]
extern "system" {
    pub fn AddVectoredExceptionHandler(first: u32, f: VehFn) -> *mut c_void;
    pub fn VirtualProtect(addr: *mut c_void, size: usize, prot: DWORD, old: *mut DWORD) -> BOOL;
    pub fn FlushInstructionCache(p: HANDLE, addr: *const c_void, size: usize) -> BOOL;
    pub fn GetCurrentProcess() -> HANDLE;
    pub fn GetCurrentProcessId() -> DWORD;
    pub fn GetCurrentThreadId() -> DWORD;
    pub fn GetModuleHandleW(name: *const u16) -> usize;
    pub fn GetModuleFileNameW(m: usize, buf: *mut u16, size: DWORD) -> DWORD;
    pub fn GetProcAddress(m: usize, name: *const u8) -> usize;
    pub fn IsBadReadPtr(p: *const c_void, size: usize) -> BOOL;
    pub fn MultiByteToWideChar(
        cp: u32,
        flags: u32,
        s: *const u8,
        n: i32,
        w: *mut u16,
        wn: i32,
    ) -> i32;
    pub fn TerminateProcess(p: HANDLE, code: u32) -> BOOL;
    pub fn CreateEventW(sa: *mut c_void, manual: BOOL, initial: BOOL, name: *const u16) -> HANDLE;
    pub fn OpenEventW(access: DWORD, inherit: BOOL, name: *const u16) -> HANDLE;
    pub fn SetEvent(h: HANDLE) -> BOOL;
    pub fn WaitForSingleObject(h: HANDLE, ms: DWORD) -> DWORD;
    pub fn CloseHandle(h: HANDLE) -> BOOL;
    pub fn CreateProcessW(
        app: *const u16,
        cmd: *mut u16,
        pa: *mut c_void,
        ta: *mut c_void,
        inherit: BOOL,
        flags: DWORD,
        env: *mut c_void,
        cwd: *const u16,
        si: *mut STARTUPINFOW,
        pi: *mut PROCESS_INFORMATION,
    ) -> BOOL;
    pub fn ResumeThread(t: HANDLE) -> DWORD;
    pub fn SuspendThread(t: HANDLE) -> DWORD;
    pub fn GetThreadContext(t: HANDLE, ctx: *mut u8) -> BOOL;
    pub fn ReadProcessMemory(
        p: HANDLE,
        addr: usize,
        buf: *mut u8,
        n: usize,
        got: *mut usize,
    ) -> BOOL;
    pub fn WriteProcessMemory(
        p: HANDLE,
        addr: usize,
        buf: *const u8,
        n: usize,
        got: *mut usize,
    ) -> BOOL;
    pub fn VirtualAllocEx(p: HANDLE, addr: usize, n: usize, ty: DWORD, prot: DWORD) -> usize;
    pub fn CreateRemoteThread(
        p: HANDLE,
        sa: *mut c_void,
        stack: usize,
        start: usize,
        param: usize,
        flags: DWORD,
        tid: *mut DWORD,
    ) -> HANDLE;
    pub fn GetExitCodeThread(t: HANDLE, code: *mut DWORD) -> BOOL;
    pub fn GetExitCodeProcess(p: HANDLE, code: *mut DWORD) -> BOOL;
    pub fn SetEnvironmentVariableW(name: *const u16, value: *const u16) -> BOOL;
    pub fn GetEnvironmentVariableW(name: *const u16, buf: *mut u16, size: DWORD) -> DWORD;
    pub fn CreateThread(
        sa: *mut c_void,
        stack: usize,
        f: ThreadFn,
        param: *mut c_void,
        flags: DWORD,
        tid: *mut DWORD,
    ) -> HANDLE;
}

#[link(name = "ntdll")]
extern "system" {
    pub fn NtQueryInformationProcess(
        p: HANDLE,
        class: u32,
        info: *mut u8,
        len: u32,
        ret: *mut u32,
    ) -> i32;
}

#[link(name = "user32")]
extern "system" {
    pub fn EnumWindows(f: EnumFn, l: isize) -> BOOL;
    pub fn EnumChildWindows(h: HWND, f: EnumFn, l: isize) -> BOOL;
    pub fn GetClassNameW(h: HWND, buf: *mut u16, n: i32) -> i32;
    pub fn InternalGetWindowText(h: HWND, buf: *mut u16, n: i32) -> i32;
    pub fn GetWindowThreadProcessId(h: HWND, pid: *mut DWORD) -> DWORD;
    pub fn IsWindowVisible(h: HWND) -> BOOL;
    pub fn IsWindow(h: HWND) -> BOOL;
    pub fn GetClientRect(h: HWND, r: *mut RECT) -> BOOL;
    pub fn ClientToScreen(h: HWND, p: *mut POINT) -> BOOL;
    pub fn PostMessageW(h: HWND, msg: u32, w: usize, l: isize) -> BOOL;
    pub fn SetCursorPos(x: i32, y: i32) -> BOOL;
    pub fn GetDC(h: HWND) -> HDC;
    pub fn ReleaseDC(h: HWND, dc: HDC) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    pub fn CreateCompatibleDC(dc: HDC) -> HDC;
    pub fn CreateCompatibleBitmap(dc: HDC, w: i32, h: i32) -> *mut c_void;
    pub fn SelectObject(dc: HDC, o: *mut c_void) -> *mut c_void;
    pub fn BitBlt(
        d: HDC,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        s: HDC,
        sx: i32,
        sy: i32,
        op: u32,
    ) -> BOOL;
    pub fn GetDIBits(
        dc: HDC,
        bm: *mut c_void,
        start: u32,
        lines: u32,
        bits: *mut u8,
        bi: *mut BITMAPINFOHEADER,
        usage: u32,
    ) -> i32;
    pub fn DeleteObject(o: *mut c_void) -> BOOL;
    pub fn DeleteDC(dc: HDC) -> BOOL;
}

/// A NUL-terminated UTF-16 copy of `s`.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// # Safety
/// `h` is a window handle, alive or not.
pub unsafe fn window_class(h: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = GetClassNameW(h, buf.as_mut_ptr(), 64);
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// A window's text, without asking the thread that owns it.
///
/// # Safety
/// `h` is a window handle, alive or not.
pub unsafe fn window_text(h: HWND) -> String {
    let mut buf = [0u16; 512];
    let n = InternalGetWindowText(h, buf.as_mut_ptr(), 512);
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

pub fn env(name: &str) -> Option<String> {
    let n = wide(name);
    let mut buf = vec![0u16; 4096];
    let len = unsafe { GetEnvironmentVariableW(n.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) };
    if len == 0 || len as usize >= buf.len() {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..len as usize]))
}

/// The code page number for an encoding name of the spec.
pub fn code_page(name: &str) -> u32 {
    match name.to_ascii_lowercase().replace(['-', '_'], "").as_str() {
        "utf8" => 65001,
        "cp936" | "gbk" | "gb2312" => 936,
        "cp949" | "euckr" => 949,
        "cp950" | "big5" => 950,
        "cp1252" | "latin1" => 1252,
        _ => 932,
    }
}

/// Bytes in a Windows code page, decoded.
pub fn decode(bytes: &[u8], cp: u32) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    if cp == 65001 {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    unsafe {
        let n = MultiByteToWideChar(
            cp,
            0,
            bytes.as_ptr(),
            bytes.len() as i32,
            std::ptr::null_mut(),
            0,
        );
        if n <= 0 {
            return String::from_utf8_lossy(bytes).into_owned();
        }
        let mut w = vec![0u16; n as usize];
        MultiByteToWideChar(cp, 0, bytes.as_ptr(), bytes.len() as i32, w.as_mut_ptr(), n);
        String::from_utf16_lossy(&w)
    }
}

/// A JSON string literal.
pub fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

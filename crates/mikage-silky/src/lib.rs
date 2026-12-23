// SPDX-License-Identifier: GPL-3.0-or-later
//! The C interface for app hosts: `platform/ios/include/silky_mobile.h`.
//!
//! A session is a [`session::MobileSession`]: the engine's `Session` with
//! fonts, input, a pulled audio mixer and wgpu presentation into the host's
//! view. The host steps it once per display frame. Every entry point
//! catches panics and reports them as errors; all but `silky_audio_render`
//! belong on the thread that opened the session.
#![allow(clippy::missing_safety_doc)]

pub mod audio;
pub mod gpu;
pub mod input;
pub mod log;
pub mod session;

use std::{
    cell::RefCell,
    ffi::{c_char, c_void, CStr, CString},
    panic::{catch_unwind, AssertUnwindSafe},
    path::PathBuf,
    sync::Mutex,
};

use session::{Config, MobileSession, Status};
use silky_runtime::Language;

/// `SILKY_ABI_VERSION`.
pub const ABI_VERSION: u32 = 1;

/// `SilkyConfig`.
#[repr(C)]
pub struct SilkyConfig {
    pub struct_size: u32,
    pub game_dir: *const c_char,
    pub save_dir: *const c_char,
    pub language: u32,
}

/// `SilkySession`.
pub struct SilkySession(MobileSession);
/// `SilkyAudio`.
pub struct SilkyAudio(audio::AudioOutput);

const RUNNING: i32 = 0;
const ENDED: i32 = 1;
const FAILED: i32 = 2;

const LANGUAGE_AUTOMATIC: u32 = 0;
const LANGUAGE_ENGLISH: u32 = 1;
const LANGUAGE_SIMPLIFIED_CHINESE: u32 = 2;
const LANGUAGE_TRADITIONAL_CHINESE: u32 = 3;
const LANGUAGE_JAPANESE: u32 = 4;

thread_local! {
    static LAST_ERROR: RefCell<CString> = RefCell::new(CString::default());
}
static FONTS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

fn set_error(message: impl Into<String>) {
    let message = message.into().replace('\0', " ");
    log::emit(log::ERROR, &message);
    store_error(&message);
}
fn store_error(message: &str) {
    LAST_ERROR
        .with(|e| *e.borrow_mut() = CString::new(message.replace('\0', " ")).unwrap_or_default());
}
fn clear_error() {
    LAST_ERROR.with(|e| *e.borrow_mut() = CString::default());
}

/// Runs `f`, turning a panic into an error and `fallback`.
fn guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(v) => v,
        Err(p) => {
            let message = p
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| p.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "unknown".into());
            set_error(format!("panic: {message}"));
            fallback
        }
    }
}

fn fonts() -> Vec<PathBuf> {
    match FONTS.lock() {
        Ok(f) => f.clone(),
        Err(p) => p.into_inner().clone(),
    }
}

/// A borrowed C string; None for NULL or empty.
///
/// # Safety
/// `p` is NULL or a NUL-terminated string.
#[allow(unsafe_code)]
unsafe fn string(p: *const c_char) -> Option<String> {
    if p.is_null() {
        return None;
    }
    // SAFETY: the caller passes a NUL-terminated string.
    let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
    (!s.is_empty()).then_some(s)
}

/// The game's language for a `SILKY_LANGUAGE_*`: `Ok(None)` is automatic.
fn language(code: u32) -> Result<Option<Language>, String> {
    Ok(Some(match code {
        LANGUAGE_AUTOMATIC => return Ok(None),
        LANGUAGE_ENGLISH => Language::English,
        LANGUAGE_SIMPLIFIED_CHINESE => Language::SimplifiedChinese,
        LANGUAGE_TRADITIONAL_CHINESE => Language::TraditionalChinese,
        LANGUAGE_JAPANESE => Language::Japanese,
        other => return Err(format!("unknown language {other}")),
    }))
}

fn language_code(l: Language) -> u32 {
    match l {
        Language::English => LANGUAGE_ENGLISH,
        Language::SimplifiedChinese => LANGUAGE_SIMPLIFIED_CHINESE,
        Language::TraditionalChinese => LANGUAGE_TRADITIONAL_CHINESE,
        Language::Japanese => LANGUAGE_JAPANESE,
    }
}

fn status_code(status: &Status) -> i32 {
    match status {
        Status::Running => RUNNING,
        Status::Ended => ENDED,
        Status::Failed(message) => {
            store_error(message);
            FAILED
        }
    }
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub extern "C" fn silky_abi_version() -> u32 {
    ABI_VERSION
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub extern "C" fn silky_last_error() -> *const c_char {
    LAST_ERROR.with(|e| e.borrow().as_ptr())
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub extern "C" fn silky_set_log_callback(
    callback: Option<log::Callback>,
    context: *mut c_void,
    max_level: i32,
) {
    guard((), || log::set(callback, context, max_level))
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub unsafe extern "C" fn silky_register_font(path: *const c_char) -> i32 {
    guard(-1, || {
        clear_error();
        // SAFETY: a C string from the host.
        let Some(path) = (unsafe { string(path) }) else {
            set_error("no font path");
            return -1;
        };
        let path = PathBuf::from(path);
        if !path.is_file() {
            set_error(format!("font {} is missing", path.display()));
            return -1;
        }
        match FONTS.lock() {
            Ok(mut fonts) => fonts.push(path),
            Err(p) => p.into_inner().push(path),
        }
        0
    })
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub extern "C" fn silky_clear_fonts() {
    guard((), || match FONTS.lock() {
        Ok(mut fonts) => fonts.clear(),
        Err(p) => p.into_inner().clear(),
    })
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub unsafe extern "C" fn silky_game_languages(game_dir: *const c_char) -> u32 {
    guard(0, || {
        clear_error();
        // SAFETY: a C string from the host.
        let Some(dir) = (unsafe { string(game_dir) }) else {
            return 0;
        };
        match session::languages(std::path::Path::new(&dir)) {
            Ok(list) => list
                .into_iter()
                .fold(0, |mask, l| mask | 1 << language_code(l)),
            Err(_) => 0,
        }
    })
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub unsafe extern "C" fn silky_open(config: *const SilkyConfig) -> *mut SilkySession {
    guard(std::ptr::null_mut(), || {
        clear_error();
        // SAFETY: the host passes a live config of at least `struct_size` bytes.
        let Some(config) = (unsafe { config.as_ref() }) else {
            set_error("no config");
            return std::ptr::null_mut();
        };
        if (config.struct_size as usize) < std::mem::size_of::<SilkyConfig>() {
            set_error("config is from an older header");
            return std::ptr::null_mut();
        }
        // SAFETY: C strings from the host.
        let Some(game_dir) = (unsafe { string(config.game_dir) }) else {
            set_error("no game folder");
            return std::ptr::null_mut();
        };
        let language = match language(config.language) {
            Ok(l) => l,
            Err(e) => {
                set_error(e);
                return std::ptr::null_mut();
            }
        };
        let config = Config {
            game_dir: game_dir.into(),
            // SAFETY: as above.
            save_dir: unsafe { string(config.save_dir) }.map(PathBuf::from),
            language,
            fonts: fonts(),
        };
        match MobileSession::open(config) {
            Ok(session) => Box::into_raw(Box::new(SilkySession(session))),
            Err(e) => {
                set_error(e);
                std::ptr::null_mut()
            }
        }
    })
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub unsafe extern "C" fn silky_screen_size(
    session: *const SilkySession,
    width: *mut u32,
    height: *mut u32,
) {
    guard((), || {
        // SAFETY: a session from silky_open, or NULL.
        let Some(SilkySession(s)) = (unsafe { session.as_ref() }) else {
            return;
        };
        let (w, h) = s.screen_size();
        // SAFETY: NULL or writable pointers from the host.
        unsafe {
            if let Some(out) = width.as_mut() {
                *out = w;
            }
            if let Some(out) = height.as_mut() {
                *out = h;
            }
        }
    })
}

#[cfg(any(target_os = "ios", target_os = "tvos", target_os = "visionos"))]
fn surface_target(view: *mut c_void) -> Option<wgpu::SurfaceTargetUnsafe> {
    use raw_window_handle::{
        RawDisplayHandle, RawWindowHandle, UiKitDisplayHandle, UiKitWindowHandle,
    };
    let view = std::ptr::NonNull::new(view)?;
    Some(wgpu::SurfaceTargetUnsafe::RawHandle {
        raw_display_handle: Some(RawDisplayHandle::UiKit(UiKitDisplayHandle::new())),
        raw_window_handle: RawWindowHandle::UiKit(UiKitWindowHandle::new(view)),
    })
}

#[cfg(target_os = "macos")]
fn surface_target(view: *mut c_void) -> Option<wgpu::SurfaceTargetUnsafe> {
    use raw_window_handle::{
        AppKitDisplayHandle, AppKitWindowHandle, RawDisplayHandle, RawWindowHandle,
    };
    let view = std::ptr::NonNull::new(view)?;
    Some(wgpu::SurfaceTargetUnsafe::RawHandle {
        raw_display_handle: RawDisplayHandle::AppKit(AppKitDisplayHandle::new()),
        raw_window_handle: RawWindowHandle::AppKit(AppKitWindowHandle::new(view)),
    })
}

#[cfg(not(target_vendor = "apple"))]
fn surface_target(_view: *mut c_void) -> Option<wgpu::SurfaceTargetUnsafe> {
    None
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub unsafe extern "C" fn silky_set_surface(
    session: *mut SilkySession,
    ui_view: *mut c_void,
    width_px: u32,
    height_px: u32,
) -> i32 {
    guard(-1, || {
        clear_error();
        // SAFETY: a session from silky_open, used on its thread.
        let Some(SilkySession(s)) = (unsafe { session.as_mut() }) else {
            set_error("no session");
            return -1;
        };
        let result = s.attach(ui_view as usize, (width_px, height_px), |instance| {
            let target =
                surface_target(ui_view).ok_or("views are not supported on this platform")?;
            // SAFETY: the host keeps the view alive until it detaches or closes.
            Ok(unsafe { instance.create_surface_unsafe(target) }?)
        });
        match result {
            Ok(()) => 0,
            Err(e) => {
                set_error(e);
                -1
            }
        }
    })
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub unsafe extern "C" fn silky_detach_surface(session: *mut SilkySession) {
    guard((), || {
        // SAFETY: as in silky_set_surface.
        if let Some(SilkySession(s)) = unsafe { session.as_mut() } {
            s.detach();
        }
    })
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub unsafe extern "C" fn silky_step(session: *mut SilkySession, dt_ms: u32) -> i32 {
    guard(FAILED, || {
        // SAFETY: as in silky_set_surface.
        let Some(SilkySession(s)) = (unsafe { session.as_mut() }) else {
            set_error("no session");
            return FAILED;
        };
        status_code(&s.step(dt_ms))
    })
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub unsafe extern "C" fn silky_pointer(session: *mut SilkySession, phase: i32, x: f32, y: f32) {
    guard((), || {
        // SAFETY: as in silky_set_surface.
        if let Some(SilkySession(s)) = unsafe { session.as_mut() } {
            s.pointer(phase, x, y);
        }
    })
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub unsafe extern "C" fn silky_wheel(session: *mut SilkySession, notches: i32) {
    guard((), || {
        // SAFETY: as in silky_set_surface.
        if let Some(SilkySession(s)) = unsafe { session.as_mut() } {
            s.wheel(notches);
        }
    })
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub unsafe extern "C" fn silky_key(session: *mut SilkySession, vk: i32, down: i32) {
    guard((), || {
        // SAFETY: as in silky_set_surface.
        if let Some(SilkySession(s)) = unsafe { session.as_mut() } {
            s.key(vk as u32, down != 0);
        }
    })
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub unsafe extern "C" fn silky_text(session: *mut SilkySession, utf8: *const c_char) {
    guard((), || {
        // SAFETY: as in silky_set_surface; a C string from the host.
        if let (Some(SilkySession(s)), Some(text)) =
            (unsafe { session.as_mut() }, unsafe { string(utf8) })
        {
            s.text(&text);
        }
    })
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub unsafe extern "C" fn silky_command(session: *mut SilkySession, command: i32) -> i32 {
    guard(0, || {
        // SAFETY: as in silky_set_surface.
        match unsafe { session.as_mut() } {
            Some(SilkySession(s)) => i32::from(s.command(command)),
            None => 0,
        }
    })
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub unsafe extern "C" fn silky_control_state(session: *const SilkySession) -> u32 {
    guard(0, || {
        // SAFETY: as in silky_set_surface.
        match unsafe { session.as_ref() } {
            Some(SilkySession(s)) => s.control_state(),
            None => 0,
        }
    })
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub unsafe extern "C" fn silky_set_focused(session: *mut SilkySession, focused: i32) {
    guard((), || {
        // SAFETY: as in silky_set_surface.
        if let Some(SilkySession(s)) = unsafe { session.as_mut() } {
            s.set_focused(focused != 0);
        }
    })
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub unsafe extern "C" fn silky_audio(session: *mut SilkySession) -> *mut SilkyAudio {
    guard(std::ptr::null_mut(), || {
        clear_error();
        // SAFETY: as in silky_set_surface.
        let Some(SilkySession(s)) = (unsafe { session.as_mut() }) else {
            set_error("no session");
            return std::ptr::null_mut();
        };
        Box::into_raw(Box::new(SilkyAudio(s.audio())))
    })
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub extern "C" fn silky_audio_sample_rate() -> u32 {
    audio::SAMPLE_RATE
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub unsafe extern "C" fn silky_audio_render(audio: *mut SilkyAudio, out: *mut f32, frames: u32) {
    // No guard: render never panics, and catch_unwind is not free on an audio thread.
    if out.is_null() {
        return;
    }
    // SAFETY: the host passes a buffer of 2 * frames floats.
    let out = unsafe { std::slice::from_raw_parts_mut(out, 2 * frames as usize) };
    // SAFETY: an output from silky_audio.
    match unsafe { audio.as_ref() } {
        Some(SilkyAudio(a)) => a.render(out),
        None => out.fill(0.0),
    }
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub unsafe extern "C" fn silky_audio_release(audio: *mut SilkyAudio) {
    if !audio.is_null() {
        // SAFETY: an output from silky_audio, released once.
        drop(unsafe { Box::from_raw(audio) });
    }
}

#[unsafe(no_mangle)]
#[allow(unsafe_code)]
pub unsafe extern "C" fn silky_close(session: *mut SilkySession) {
    guard((), || {
        if !session.is_null() {
            // SAFETY: a session from silky_open, closed once.
            let SilkySession(s) = *unsafe { Box::from_raw(session) };
            s.close();
        }
    })
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! Headless runner: drives the session code of the C interface without a
//! window, with scripted taps, keys and commands, and saves PNG frames.
//!
//! ```text
//! silky-mobile-run <game> --font F [--font F2] [--lang ja|zh-hans|zh-hant|en]
//!     [--saves DIR] [--tap X,Y@MS]... [--key VK@MS]... [--cmd N@MS]...
//!     [--key-down VK@MS]... [--key-up VK@MS]...
//!     [--shot PATH@MS]... [--end MS] [--height H]
//! ```
//!
//! Times are milliseconds of game clock; taps are in game pixels; keys are
//! Windows virtual-key codes (decimal or 0x..); commands are the
//! `SILKY_COMMAND_*` numbers. The clock runs in steps of 16 ms.

use std::ffi::{c_char, c_void, CStr};
use std::path::PathBuf;
use std::process::ExitCode;

use mikage_silky::input::{POINTER_LEFT_DOWN, POINTER_LEFT_UP};
use mikage_silky::log;
use mikage_silky::session::{Config, MobileSession, Status};
use silky_runtime::{Language, State};

const TICK_MS: u64 = 16;
/// How long a tap or a key is held.
const HOLD_MS: u64 = 48;

enum Action {
    Down(f32, f32),
    Up(f32, f32),
    KeyDown(u32),
    KeyUp(u32),
    Command(i32),
    Shot(PathBuf),
}

struct Args {
    game: PathBuf,
    fonts: Vec<PathBuf>,
    language: Option<Language>,
    saves: Option<PathBuf>,
    height: Option<u32>,
    end: Option<u64>,
    events: Vec<(u64, Action)>,
}

fn number(s: &str) -> Result<u32, String> {
    let n = match s.strip_prefix("0x") {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => s.parse(),
    };
    n.map_err(|_| format!("not a number: {s}"))
}

fn at(value: &str) -> Result<(&str, u64), String> {
    let (what, ms) = value
        .rsplit_once('@')
        .ok_or_else(|| format!("{value}: expected <value>@<ms>"))?;
    Ok((
        what,
        ms.parse().map_err(|_| format!("bad time in {value}"))?,
    ))
}

fn parse() -> Result<Args, String> {
    let mut args = Args {
        game: PathBuf::new(),
        fonts: Vec::new(),
        language: None,
        saves: None,
        height: None,
        end: None,
        events: Vec::new(),
    };
    let mut it = std::env::args().skip(1);
    let mut game = None;
    while let Some(a) = it.next() {
        if !a.starts_with("--") {
            game = Some(PathBuf::from(a));
            continue;
        }
        let mut value = || it.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--font" => args.fonts.push(value()?.into()),
            "--lang" => {
                let v = value()?;
                args.language =
                    Some(Language::parse(&v).ok_or_else(|| format!("--lang {v}: unknown"))?);
            }
            "--saves" => args.saves = Some(value()?.into()),
            "--height" => args.height = Some(number(&value()?)?),
            "--end" => args.end = Some(u64::from(number(&value()?)?)),
            "--tap" => {
                let v = value()?;
                let (xy, ms) = at(&v)?;
                let (x, y) = xy
                    .split_once(',')
                    .ok_or_else(|| format!("--tap {v}: expected X,Y@MS"))?;
                let (x, y) = (
                    x.parse::<f32>().map_err(|_| format!("bad x in {v}"))?,
                    y.parse::<f32>().map_err(|_| format!("bad y in {v}"))?,
                );
                args.events.push((ms, Action::Down(x, y)));
                args.events.push((ms + HOLD_MS, Action::Up(x, y)));
            }
            "--key" => {
                let v = value()?;
                let (vk, ms) = at(&v)?;
                let vk = number(vk)?;
                args.events.push((ms, Action::KeyDown(vk)));
                args.events.push((ms + HOLD_MS, Action::KeyUp(vk)));
            }
            "--key-down" | "--key-up" => {
                let v = value()?;
                let (vk, ms) = at(&v)?;
                let vk = number(vk)?;
                let action = if a == "--key-down" {
                    Action::KeyDown(vk)
                } else {
                    Action::KeyUp(vk)
                };
                args.events.push((ms, action));
            }
            "--cmd" => {
                let v = value()?;
                let (n, ms) = at(&v)?;
                args.events.push((ms, Action::Command(number(n)? as i32)));
            }
            "--shot" => {
                let v = value()?;
                let (path, ms) = at(&v)?;
                args.events.push((ms, Action::Shot(path.into())));
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    args.game = game.ok_or("usage: silky-mobile-run <game> --font F [options]")?;
    // Stable: events at the same time keep their order.
    args.events.sort_by_key(|e| e.0);
    Ok(args)
}

#[allow(unsafe_code)]
extern "C" fn print_log(level: i32, target: *const c_char, message: *const c_char, _: *mut c_void) {
    // SAFETY: the strings are valid for the call (see log::emit).
    let (target, message) = unsafe { (CStr::from_ptr(target), CStr::from_ptr(message)) };
    println!(
        "log[{level}] {}: {}",
        target.to_string_lossy(),
        message.to_string_lossy()
    );
}

fn write_png(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .and_then(|mut w| w.write_image_data(rgba))
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn run() -> Result<bool, String> {
    let args = parse()?;
    log::set(Some(print_log), std::ptr::null_mut(), log::DEBUG);
    let languages = mikage_silky::session::languages(&args.game)?;
    println!("languages: {languages:?}");
    if args.fonts.is_empty() {
        return Err("no font registered (pass --font)".into());
    }
    let saves = args
        .saves
        .clone()
        .unwrap_or_else(|| std::env::temp_dir().join("silky-mobile-run-saves"));
    let mut s = MobileSession::open(Config {
        game_dir: args.game.clone(),
        save_dir: Some(saves),
        language: args.language,
        fonts: args.fonts.clone(),
    })?;
    let (gw, gh) = s.screen_size();
    let gpu = s.enable_headless(args.height.unwrap_or(gh));
    println!(
        "screen {gw}x{gh}; frames from {}",
        if gpu {
            "the GPU compositor"
        } else {
            "the software canvas"
        }
    );
    let end = args
        .end
        .unwrap_or_else(|| args.events.last().map_or(1000, |e| e.0 + 500));
    let mut events = args.events.into_iter().peekable();
    let mut clock = 0u64;
    let mut state = None::<State>;
    let mut controls = None::<u32>;
    let mut ok = true;
    loop {
        while let Some((_, action)) = events.next_if(|e| e.0 <= clock) {
            match action {
                Action::Down(x, y) => s.pointer(POINTER_LEFT_DOWN, x, y),
                Action::Up(x, y) => s.pointer(POINTER_LEFT_UP, x, y),
                Action::KeyDown(vk) => s.key(vk, true),
                Action::KeyUp(vk) => s.key(vk, false),
                Action::Command(n) => {
                    let done = s.command(n);
                    println!(
                        "{clock} ms: command {n}: {}",
                        if done { "done" } else { "not now" }
                    );
                }
                Action::Shot(path) => {
                    let frame = s.snapshot()?;
                    let (w, h) = frame.output_size();
                    let rgba = if frame.rgba.len() == (w * h * 4) as usize {
                        &frame.rgba[..]
                    } else {
                        return Err(format!("frame of {w}x{h} has no pixels"));
                    };
                    write_png(&path, w, h, rgba)?;
                    println!("{clock} ms: wrote {} ({w}x{h})", path.display());
                }
            }
        }
        let status = s.step(TICK_MS as u32);
        if state != Some(s.state()) {
            state = Some(s.state());
            println!("{clock} ms: state {:?}", s.state());
        }
        let c = s.control_state();
        if controls != Some(c) {
            controls = Some(c);
            println!("{clock} ms: controls {c:#010x} {:?}", s.host_controls());
        }
        match status {
            Status::Running => {}
            Status::Ended => {
                println!("{clock} ms: the game ended");
                break;
            }
            Status::Failed(e) => {
                println!("{clock} ms: failed: {e}");
                ok = false;
                break;
            }
        }
        clock += TICK_MS;
        if clock > end {
            break;
        }
    }
    s.close();
    Ok(ok)
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("silky-mobile-run: {e}");
            ExitCode::FAILURE
        }
    }
}

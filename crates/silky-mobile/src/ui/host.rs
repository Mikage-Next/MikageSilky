//! The window's measures. On a desktop, environment variables stand in
//! for a phone's, to try the screens there.

use winit::dpi::{LogicalSize, PhysicalSize, Size};
use winit::window::Window;

use crate::platform::{self, Insets, Pick};

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn var(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn var(_name: &str) -> Option<String> {
    None
}

fn numbers(name: &str, split: char) -> Vec<f32> {
    var(name)
        .map(|v| {
            v.split(split)
                .filter_map(|n| n.trim().parse().ok())
                .collect()
        })
        .unwrap_or_default()
}

/// Pixels per point: `SILKY_UI_SCALE`, else the window's.
pub fn scale(window: &Window) -> f32 {
    var("SILKY_UI_SCALE")
        .and_then(|v| v.parse().ok())
        .filter(|s: &f32| *s > 0.0)
        .unwrap_or(window.scale_factor() as f32)
}

/// The safe area's edges in pixels; `SILKY_UI_INSETS=l,t,r,b` in points.
pub fn insets(window: &Window) -> Insets {
    match numbers("SILKY_UI_INSETS", ',')[..] {
        [l, t, r, b] => {
            let s = scale(window);
            Insets {
                left: l * s,
                top: t * s,
                right: r * s,
                bottom: b * s,
            }
        }
        _ => platform::insets(window),
    }
}

/// The window's first size: `SILKY_UI_SIZE=390x844` in points.
pub fn first_size() -> Size {
    match numbers("SILKY_UI_SIZE", 'x')[..] {
        [w, h] => match var("SILKY_UI_SCALE").and_then(|v| v.parse::<f32>().ok()) {
            Some(s) => PhysicalSize::new((w * s) as u32, (h * s) as u32).into(),
            None => LogicalSize::new(w, h).into(),
        },
        _ => LogicalSize::new(1280, 720).into(),
    }
}

/// A desktop window given a phone's shape turns with the game.
pub fn turn(window: &Window, game: bool) {
    if let [w, h] = numbers("SILKY_UI_SIZE", 'x')[..] {
        if w < h {
            let s = scale(window);
            let (w, h) = ((w * s) as u32, (h * s) as u32);
            let (w, h) = if game { (h, w) } else { (w, h) };
            let _ = window.request_inner_size(PhysicalSize::new(w, h));
        }
    }
}

/// Whether to look as on Android (`SILKY_UI_ANDROID=1` to see that).
pub fn android() -> bool {
    cfg!(target_os = "android") || var("SILKY_UI_ANDROID").is_some()
}

/// The pickers to offer (`SILKY_UI_PICKERS=1` shows one that does
/// nothing).
pub fn pickers() -> &'static [Pick] {
    if var("SILKY_UI_PICKERS").is_some() {
        &[Pick::Any]
    } else {
        platform::PICKERS
    }
}

/// Folders to add at start, from `SILKY_UI_IMPORT` (`:` between).
pub fn imports() -> Vec<std::path::PathBuf> {
    var("SILKY_UI_IMPORT")
        .map(|v| v.split(':').map(Into::into).collect())
        .unwrap_or_default()
}

//! The mobile app: a list of the game folders in the app's folder, and the
//! player for the one picked. Touches drive both: a tap clicks, a second
//! finger (or the back key) is a right click.
//!
//! Each game folder goes straight into the app's folder (the app's
//! Documents on iOS, `Android/data/<package>/files` on Android). Saves go
//! to `saves/<game folder>` there, and fonts in `fonts/` are used before
//! the system's.

mod app;
mod controls;
#[cfg(target_os = "ios")]
mod coretext;
mod fonts;
mod import;
mod platform;
mod settings;
mod text;
mod ui;

use std::path::PathBuf;

use winit::event_loop::EventLoop;

pub use app::Launcher;

/// Where the app keeps its games, and how to tell the user where that is.
pub struct Place {
    pub data: PathBuf,
    /// Where the folder is, in words for the game list.
    pub hint: String,
}

/// Runs the app until the system closes it.
pub fn run(event_loop: EventLoop<()>, place: Place) {
    let mut app = Launcher::new(place);
    if let Err(e) = event_loop.run_app(&mut app) {
        eprintln!("{e}");
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    platform::init(&app);
    let data = app
        .external_data_path()
        .or_else(|| app.internal_data_path())
        .unwrap_or_else(|| PathBuf::from("/sdcard/silky-rs"));
    let hint = match data.to_str().and_then(|p| p.find("Android/")) {
        Some(i) => data.to_string_lossy()[i..].to_string(),
        None => data.display().to_string(),
    };
    let event_loop = match EventLoop::builder().with_android_app(app).build() {
        Ok(l) => l,
        Err(e) => return eprintln!("{e}"),
    };
    run(event_loop, Place { data, hint });
}

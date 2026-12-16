//! The iOS app; on a desktop, the game list for a folder given on the
//! command line (the current folder without one).

use std::path::PathBuf;

use silky_mobile::{run, Place};
use winit::event_loop::EventLoop;

fn main() {
    let place = if cfg!(target_os = "ios") {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        Place {
            data: home.join("Documents"),
            hint: "Files > On My iPhone (or iPad) > Silky Player".into(),
        }
    } else {
        let data = std::env::args_os()
            .nth(1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let hint = data.display().to_string();
        Place { data, hint }
    };
    match EventLoop::new() {
        Ok(event_loop) => run(event_loop, place),
        Err(e) => eprintln!("{e}"),
    }
}

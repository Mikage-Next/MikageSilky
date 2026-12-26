//! Desktop player: opens a game folder in a window (see the library for the
//! window itself).

use std::path::PathBuf;

use anyhow::{Context as _, Result};
use clap::Parser;
use silky_format::game::Game;
use silky_player::{App, Options};
use silky_runtime::audio::Mixer;
use silky_runtime::save::Saves;
use silky_runtime::text::TextRenderer;
use silky_runtime::{Config, Language, Session};
use winit::event_loop::EventLoop;

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// Game folder (with Patch.xml or the archives), or a disc image (.iso).
    game: PathBuf,
    /// Text language: en, zh-hans, zh-hant or ja (0, 1, 2 also work).
    /// Default: the game's first language.
    #[arg(long)]
    lang: Option<String>,
    /// Font files for the message text, in fallback order. Without one,
    /// the system fonts the game itself uses are tried.
    #[arg(long)]
    font: Vec<PathBuf>,
    /// Script to start with.
    #[arg(long, default_value = "start.mes")]
    start: String,
    /// Folder for save files. Default: a folder named after the game
    /// folder in the user's data folder.
    #[arg(long)]
    saves: Option<PathBuf>,
    /// Draw and scale everything in software, without the GPU.
    #[arg(long)]
    software: bool,
    /// Write the engine calls of the run to this trace file when the
    /// window closes (see docs/trace.md). Each call carries the session
    /// clock in milliseconds.
    #[arg(long)]
    trace: Option<PathBuf>,
}

/// `%APPDATA%\silky-rs\<game>` on Windows, `~/Library/Application
/// Support/silky-rs/<game>` on macOS, `$XDG_DATA_HOME/silky-rs/<game>`
/// (or `~/.local/share/...`) elsewhere.
fn default_save_dir(game: &std::path::Path) -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let base = if cfg!(windows) {
        env("APPDATA")?
    } else if cfg!(target_os = "macos") {
        env("HOME")?.join("Library/Application Support")
    } else {
        env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local/share")))?
    };
    let name = std::fs::canonicalize(game)
        .ok()
        // A disc image without its extension.
        .and_then(|p| {
            let name = if p.is_file() {
                p.file_stem()
            } else {
                p.file_name()
            };
            name.map(|n| n.to_owned())
        })
        .unwrap_or_else(|| "game".into());
    Some(base.join("silky-rs").join(name))
}

/// Fonts the game names in its settings, by language, then common
/// fallbacks on other systems.
fn default_fonts(lang: Language) -> Vec<PathBuf> {
    let windows = std::env::var_os("WINDIR")
        .map(|w| PathBuf::from(w).join("Fonts"))
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows\Fonts"));
    let mut names: Vec<PathBuf> = match lang {
        Language::English => vec![windows.join("arial.ttf")],
        Language::SimplifiedChinese => vec![windows.join("msyh.ttc")],
        Language::TraditionalChinese => vec![windows.join("msjh.ttc")],
        Language::Japanese => vec![windows.join("msgothic.ttc")],
    };
    names.extend(
        [
            r"C:\Windows\Fonts\msyh.ttc",
            "/System/Library/Fonts/PingFang.ttc",
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ]
        .map(PathBuf::from),
    );
    names
}

fn load_fonts(cli: &Cli, lang: Language) -> Result<Option<TextRenderer>> {
    let files = if cli.font.is_empty() {
        let found: Vec<_> = default_fonts(lang)
            .into_iter()
            .filter(|p| p.is_file())
            .take(2)
            .collect();
        if found.is_empty() {
            eprintln!("no font found: text is not shown (pass --font)");
            return Ok(None);
        }
        found
    } else {
        cli.font.clone()
    };
    let data = files
        .iter()
        .map(|f| std::fs::read(f).with_context(|| format!("reading {}", f.display())))
        .collect::<Result<Vec<_>>>()?;
    Ok(Some(TextRenderer::new(&data)?))
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let game = Game::open(&cli.game)
        .with_context(|| format!("cannot open game folder {}", cli.game.display()))?;
    let available = silky_runtime::assets::languages(&game);
    let language = match &cli.lang {
        None => available[0],
        Some(name) => Language::parse(name)
            .filter(|l| available.contains(l))
            .with_context(|| format!("--lang {name}: this game has {available:?}"))?,
    };
    let text = load_fonts(&cli, language)?;
    // Keep the stream alive for the whole run.
    let audio = silky_player::start_audio();
    let config = Config {
        language,
        audio: audio
            .as_ref()
            .map(|a| a.mixer.clone())
            .unwrap_or_else(Mixer::disabled),
        ..Config::default()
    };
    let title = game.title;
    let mut session = Session::new(game, config, text, &cli.start)?;
    if cli.trace.is_some() {
        // From the first call: start again with recording on.
        session.vm.trace_start();
        session.vm.set_trace_tick(0);
        session.restart()?;
    }
    match cli.saves.clone().or_else(|| default_save_dir(&cli.game)) {
        Some(dir) => session.set_saves(Saves::new(dir)),
        None => eprintln!("no folder for save files: saving is off (pass --saves)"),
    }
    let event_loop = EventLoop::new()?;
    let options = Options {
        software: cli.software,
        ..Options::default()
    };
    let mut app = App::new(session, audio, options);
    event_loop.run_app(&mut app)?;
    if let Some(path) = &cli.trace {
        let mut t = silky_trace::Trace::runtime("silky-player");
        t.game = Some(format!("{title:?}"));
        t.calls = app.session_mut().vm.trace_take();
        t.write(path)
            .with_context(|| format!("writing {}", path.display()))?;
    }
    match app.take_error() {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

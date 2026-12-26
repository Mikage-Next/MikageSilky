//! Headless runner. For now it runs the scripts with every engine function
//! logged instead of performed, which shows the order of engine calls and
//! the story text without any graphics or audio.

use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use silky_format::game::{Game, Kind};
use silky_format::map::MapFile;
use silky_format::mes::{Profile, Script};
use silky_vm::native::{self, script, GAME, SCRIPT};

mod play;

/// Native class of the backlog.
const BACKLOG: i32 = 22;
use silky_vm::{Flow, Host, Stop, Value, Vm};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run the game's scripts headless and print every engine call.
    Trace {
        /// Game folder (with Patch.xml or the archives), or a disc image (.iso).
        game: PathBuf,
        /// Script to start with.
        #[arg(long, default_value = "start.mes")]
        start: String,
        /// Text language: en, zh-hans, zh-hant or ja (0, 1, 2 also name the
        /// sections of the MAP tables). Default: the game's first language.
        #[arg(long)]
        lang: Option<String>,
        /// Option to take at every selection (from 0).
        #[arg(long, default_value_t = 0)]
        choose: usize,
        /// Stop after this many engine calls.
        #[arg(long, default_value_t = 2000)]
        max_calls: u64,
        /// Print only story text and selections.
        #[arg(long)]
        text_only: bool,
        /// Little-endian PUSH operands (older builds).
        #[arg(long)]
        push_le: bool,
        /// Result of an engine call, as CLASS.SUB=VALUE (for class 29 the
        /// command number), e.g. 29.110=1 picks "Start" on the title menu.
        /// Several values, as 29.42=1,1,2, are returned by successive calls,
        /// the last one from then on. Other calls that return a value
        /// return 0.
        #[arg(long = "result", value_parser = parse_result)]
        results: Vec<((i32, i32), Vec<i32>)>,
        /// Also write the calls to this trace file (see docs/trace.md).
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Run the game headless with the runtime and save frames as PNG: the
    /// title screen and the chosen message lines.
    Snap {
        /// Game folder (with Patch.xml or the archives), or a disc image (.iso).
        game: PathBuf,
        /// Folder for the PNG files.
        #[arg(long, default_value = "snaps")]
        out: PathBuf,
        /// Message lines to save, counted from the start of the game
        /// (0 = first line), comma separated.
        #[arg(
            long,
            value_delimiter = ',',
            default_value = "0,1,2,3,4,5,10,20,50,100"
        )]
        lines: Vec<u64>,
        /// Text language: en, zh-hans, zh-hant or ja (0, 1, 2 also work).
        /// Default: the game's first language.
        #[arg(long)]
        lang: Option<String>,
        /// Font files for the message text, in fallback order. Without
        /// one, the text is left out of the frames.
        #[arg(long)]
        font: Vec<PathBuf>,
        /// Option to take at every selection.
        #[arg(long, default_value_t = 0)]
        choose: usize,
        /// Options for the first selections, in order, comma separated;
        /// later selections take --choose. The run stops when the game
        /// comes back to the title (an ending).
        #[arg(long, value_delimiter = ',')]
        path: Vec<usize>,
        /// With --path: how many times the game comes back to the title
        /// before the run stops; the path goes on through the plays (the
        /// system data, such as the clear flags, carries over).
        #[arg(long, default_value_t = 1)]
        plays: usize,
        /// バタフライシーカー: press skip on a deduction screen whenever
        /// the script has enabled it (the screens were cleared in an
        /// earlier playthrough), instead of answering it.
        #[arg(long)]
        skip_deductions: bool,
        /// Result the title menu returns (default 1, start): 257 on the
        /// 先輩が私の妄想にドージンする extras page opens the doujinshi, 258 to 260
        /// the other modes.
        #[arg(long)]
        title: Option<i32>,
        /// きまぐれテンプテーション2: buttons to take at the first action
        /// menus, counted from 0, comma separated. Later menus take the
        /// buttons without a pink tick in turn. The first five menus and
        /// maps are saved as actionsN.png and mapN.png.
        #[arg(long, value_delimiter = ',')]
        actions: Vec<usize>,
        /// Height of the saved frames in pixels. The game is laid out in
        /// 1280 x 720; pictures are scaled up and text is drawn at this size.
        #[arg(long, default_value_t = 1080)]
        height: u32,
        /// Milliseconds the pictures over the scene (effects, panels)
        /// play on before a chosen line is saved, as if the player waited
        /// there. The run itself goes on as without it.
        #[arg(long, default_value_t = 0)]
        settle: u64,
        /// Also save a frame every this many milliseconds through each
        /// timed wait (an effect playing) on the way to a chosen line, to
        /// compare an effect's course with the original's. 0: none.
        #[arg(long, default_value_t = 0)]
        wait_frames: u64,
        /// Preset value of the original's configuration, `PATH=VALUE`, as
        /// if a script had written it: `--xml /Config/Movie/Play=0` turns
        /// the movies off. Repeat for more values.
        #[arg(long = "xml", value_name = "PATH=VALUE", value_parser = parse_xml)]
        xml: Vec<(String, i32)>,
        /// How frames are drawn: `cpu` directly, `record` as the draw
        /// lists a GPU compositor gets, played back in software (to check
        /// them against `cpu`), `gpu` by that compositor (feature `gpu`).
        #[arg(long, default_value = "cpu")]
        renderer: String,
        /// Write the engine calls of the run to this trace file (see
        /// docs/trace.md).
        #[arg(long)]
        trace: Option<PathBuf>,
        /// Play the story as this trace of the original did: selections,
        /// rooms, maps and menus are answered with the results it
        /// recorded. The run stops where the trace gives no answer, or
        /// where the two part.
        #[arg(long)]
        replay: Option<PathBuf>,
    },
    /// Play a plan of clicks, keys, waits and screenshots, the same the
    /// agent plays on the original program (see docs/trace.md).
    Play {
        /// Game folder (with Patch.xml or the archives), or a disc image (.iso).
        game: PathBuf,
        /// The plan.
        #[arg(long)]
        plan: PathBuf,
        /// The plan's seed, for one that plays at random.
        #[arg(long)]
        seed: Option<u64>,
        /// Hold Ctrl from the start.
        #[arg(long)]
        ctrl: bool,
        /// Size of the window the plan's places are in, `1600x1200`. The
        /// picture lies in it as large as it fits. Default: the game's
        /// screen.
        #[arg(long, value_parser = parse_size)]
        client: Option<(u32, u32)>,
        /// End the run after this much game time, in seconds.
        #[arg(long, default_value_t = 600)]
        seconds: u64,
        /// Folder for the plan's screenshots.
        #[arg(long, default_value = "shots")]
        shots: PathBuf,
        /// Height of the screenshots in pixels.
        #[arg(long, default_value_t = 1080)]
        height: u32,
        /// Folder with the saves to start from; without one there are none
        /// and nothing is kept.
        #[arg(long)]
        saves: Option<PathBuf>,
        /// Preset value of the original's configuration, as for `snap`.
        #[arg(long = "xml", value_name = "PATH=VALUE", value_parser = parse_xml)]
        xml: Vec<(String, i32)>,
        /// Text language, as for `snap`.
        #[arg(long)]
        lang: Option<String>,
        /// Font file for the message text; repeat for fallbacks.
        #[arg(long)]
        font: Vec<PathBuf>,
        /// Write the engine calls of the run to this trace file.
        #[arg(long)]
        trace: Option<PathBuf>,
    },
    /// Compare two trace files and show where they part. Exits with 1 when
    /// they differ.
    Diff {
        /// The trace taken as right (the original program, or a run known
        /// to be good).
        expected: PathBuf,
        /// The trace checked against it.
        actual: PathBuf,
        /// Fields left out, comma separated: tick, script, pc, args,
        /// result. Against the original program, usually `tick,pc`.
        #[arg(long, default_value = "")]
        ignore: String,
        /// Compare only these calls: classes (Sprite), calls (Game.24) or
        /// kinds (message), comma separated.
        #[arg(long, value_delimiter = ',')]
        only: Vec<String>,
        /// Leave these calls out (same patterns as --only).
        #[arg(long, value_delimiter = ',')]
        skip: Vec<String>,
        /// Start each trace at its first call that matches, as `message`,
        /// `message:120` or `Script.0:FK001.MES` (call:first argument).
        #[arg(long)]
        from: Option<String>,
        /// Calls shown before each divergence.
        #[arg(long, default_value_t = 3)]
        context: usize,
        /// Divergences to show before stopping.
        #[arg(long, default_value_t = 1)]
        max: usize,
        /// How many calls of each trace to align at a divergence to find
        /// where they agree again.
        #[arg(long, default_value_t = 200)]
        window: usize,
        /// Calls shown of each side of a divergence.
        #[arg(long, default_value_t = 12)]
        show: usize,
        /// Keep loops that repeat (waiting for a sound or a fade) as they
        /// ran, instead of counting each repeated block once.
        #[arg(long)]
        no_squash: bool,
        /// An expected call matches an actual one of the same name when
        /// its arguments end with the actual's: the original leaves the
        /// values a handler did not take on the stack, and its later calls
        /// carry them in front.
        #[arg(long)]
        leftovers: bool,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Trace {
            game,
            start,
            lang,
            choose,
            max_calls,
            text_only,
            push_le,
            results,
            out,
        } => {
            let mut game = Game::open(&game)
                .with_context(|| format!("cannot open game folder {}", game.display()))?;
            let profile = Profile {
                push_big_endian: !push_le,
            };
            let language = pick_language(&silky_runtime::assets::languages(&game), lang)?;
            if !game.has_text_tables() {
                game.use_translation(language.translation_tag());
            }
            let options = TraceOptions {
                lang: language.map_section(),
                choose,
                max_calls,
                text_only,
                results: results.into_iter().collect(),
                out,
            };
            trace(game, profile, &start, options)
        }
        Command::Snap {
            game,
            out,
            lines,
            lang,
            font,
            choose,
            path,
            plays,
            skip_deductions,
            title: title_choice,
            actions,
            height,
            settle,
            wait_frames,
            xml,
            renderer,
            trace,
            replay,
        } => {
            let game = Game::open(&game)
                .with_context(|| format!("cannot open game folder {}", game.display()))?;
            let language = pick_language(&silky_runtime::assets::languages(&game), lang)?;
            let picks = Picks {
                title: title_choice,
                plays,
                skip_deductions,
                choose,
                path,
                actions,
                renderer,
                settle,
                wait_frames,
                xml,
                replay: replay.map(|p| Replay::read(&p)).transpose()?,
            };
            let mut vm = Vm::new(Profile::default());
            // A replay finds its place by the calls made.
            if trace.is_some() || picks.replay.is_some() {
                vm.trace_start();
            }
            let title = game.title;
            let result = snap(&mut vm, game, &out, &lines, language, &font, &picks, height);
            // The trace is written even when the run stops on an error: the
            // calls up to it are what shows the cause.
            if let Some(path) = trace {
                write_trace(&mut vm, "silky-run snap", title, &path)?;
            }
            result
        }
        Command::Play {
            game,
            plan,
            seed,
            ctrl,
            client,
            seconds,
            shots,
            height,
            saves,
            xml,
            lang,
            font,
            trace,
        } => {
            let text = std::fs::read_to_string(&plan)
                .with_context(|| format!("reading {}", plan.display()))?;
            let mut plan: serde_json::Value = serde_json::from_str(&text)
                .with_context(|| format!("reading {}", plan.display()))?;
            if let Some(seed) = seed {
                plan["seed"] = seed.into();
            }
            let mut plan = silky_trace::plan::Plan::parse(&plan).map_err(anyhow::Error::msg)?;
            if ctrl {
                let ctrl = silky_trace::plan::parse_action("down ctrl").unwrap();
                plan.start.insert(0, ctrl);
            }
            let game = Game::open(&game)
                .with_context(|| format!("cannot open game folder {}", game.display()))?;
            let title = game.title;
            let config = silky_runtime::Config {
                language: pick_language(&silky_runtime::assets::languages(&game), lang)?,
                ..Default::default()
            };
            std::fs::create_dir_all(&shots)?;
            let mut session =
                silky_runtime::session::Session::new(game, config, load_font(&font)?, "start.mes")?;
            session.set_output_height(height);
            if let Some(dir) = saves {
                session.set_saves(silky_runtime::save::Saves::new(dir));
            }
            for (path, value) in &xml {
                session.rt.set_xml(path, *value);
            }
            let mut play = play::Play::new(session, plan, client, &shots)?;
            let end = play.run(seconds);
            // As with `snap`, the trace is written even after an error.
            if let Some(path) = trace {
                write_trace(&mut play.session_mut().vm, "silky-run play", title, &path)?;
            }
            println!("ended: {}", end?);
            Ok(())
        }
        Command::Diff {
            expected,
            actual,
            ignore,
            only,
            skip,
            from,
            context,
            max,
            window,
            show,
            no_squash,
            leftovers,
        } => {
            let read = |p: &PathBuf| {
                silky_trace::Trace::read(p).with_context(|| format!("reading {}", p.display()))
            };
            let (e, a) = (read(&expected)?, read(&actual)?);
            let projection = silky_trace::Projection {
                ignore: silky_trace::Fields::parse(&ignore).map_err(anyhow::Error::msg)?,
                only,
                skip,
                from,
                squash: !no_squash,
                leftovers,
            };
            let walk = silky_trace::Walk {
                context,
                max: max.max(1),
                window,
                show,
            };
            let report = silky_trace::diff(&e.calls, &a.calls, &projection, walk);
            print!("{report}");
            if !report.same() {
                std::process::exit(1);
            }
            Ok(())
        }
    }
}

/// A `--xml PATH=VALUE` of `snap`: a configuration path and its value.
fn parse_xml(s: &str) -> std::result::Result<(String, i32), String> {
    let (path, value) = s
        .rsplit_once('=')
        .ok_or_else(|| format!("{s}: expected PATH=VALUE"))?;
    let value = value.parse().map_err(|e| format!("{s}: bad value ({e})"))?;
    Ok((path.to_string(), value))
}

/// `1600x1200`.
fn parse_size(s: &str) -> std::result::Result<(u32, u32), String> {
    s.split_once('x')
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
        .filter(|&(w, h)| w > 0 && h > 0)
        .ok_or_else(|| format!("{s}: expected WIDTHxHEIGHT"))
}

/// The font files given, or none when frames go without message text.
fn load_font(fonts: &[PathBuf]) -> Result<Option<silky_runtime::text::TextRenderer>> {
    if fonts.is_empty() {
        println!("no --font given: frames are saved without message text");
        return Ok(None);
    }
    let files = fonts
        .iter()
        .map(|f| std::fs::read(f).with_context(|| format!("reading {}", f.display())))
        .collect::<Result<Vec<_>>>()?;
    Ok(Some(silky_runtime::text::TextRenderer::new(&files)?))
}

/// Writes the calls `vm` recorded to a trace file. The command line goes
/// into its notes, without the game folder (a path of this computer).
fn write_trace(
    vm: &mut Vm,
    tool: &str,
    title: silky_format::game::Title,
    path: &std::path::Path,
) -> Result<()> {
    let mut t = silky_trace::Trace::runtime(tool);
    t.game = Some(format!("{title:?}"));
    let args: Vec<String> = std::env::args().skip(2).collect();
    // The first argument after the subcommand that is not an option is
    // the game folder.
    let mut skip_next = false;
    let mut folder_done = false;
    let mut kept = Vec::new();
    for a in args {
        if skip_next {
            skip_next = false;
            kept.push(a);
        } else if a.starts_with("--") {
            skip_next = !a.contains('=') && !matches!(a.as_str(), "--text-only" | "--push-le");
            kept.push(a);
        } else if !folder_done {
            folder_done = true;
            kept.push("<game>".into());
        } else {
            kept.push(a);
        }
    }
    // Other paths (--out, --trace, fonts) by their file name only; a
    // `PATH=VALUE` (--xml) is kept whole.
    let kept: Vec<String> = kept
        .into_iter()
        .map(|a| {
            let path = std::path::Path::new(&a);
            match (path.is_absolute() && !a.contains('='), path.file_name()) {
                (true, Some(name)) => name.to_string_lossy().into_owned(),
                _ => a,
            }
        })
        .collect();
    t.notes.push(kept.join(" "));
    t.calls = vm.trace_take();
    t.write(path)
        .with_context(|| format!("writing {}", path.display()))?;
    println!("trace: {} calls in {}", t.calls.len(), path.display());
    Ok(())
}

/// `scene` with its effects and panels played on for `ms` milliseconds,
/// a frame at a time.
fn settled(scene: &silky_runtime::Scene, ms: u64) -> silky_runtime::Scene {
    let mut scene = scene.clone();
    // The doujinshi screen's words: all up when no time is given.
    if let Some(comic) = &mut scene.comic {
        if ms == 0 {
            comic.finish();
        } else {
            comic.advance(ms);
        }
    }
    if let Some(roll) = &mut scene.kano_ending {
        roll.ms = ms;
    }
    let mut left = ms;
    while left > 0 {
        let step = left.min(16);
        left -= step;
        scene.effects.advance(step);
        for paint in scene.effects.take_painted() {
            scene.panels.paint(paint);
        }
        if let Some(holo) = &mut scene.holo {
            holo.advance(step);
        }
        if let Some(m) = &mut scene.mail {
            if m.advance(step).1 {
                scene.mail = None;
            }
        }
        scene.panels.advance(step);
        scene.bsfx.advance(step);
    }
    // バタフライシーカー: a screen shown for review has faded in.
    if let Some(s) = &mut scene.search_select {
        s.advance(ms.max(silky_runtime::games::butterflyseeker::search::FADE_MS));
    }
    scene
}

/// きまぐれテンプテーション's headless route, from the environment variable
/// `K1_ROUTE`: entries separated by `;`.
///
/// - `sel=LABEL,LABEL`: at a talk list holding one of these labels, take it
///   (the first of them in list order). Other lists go as before.
/// - `KIND@SCRIPT=N,N,...`: the results the screens of KIND (`actmenu`,
///   `area`, `exselect`, `item`, `map`) answer to the commands of SCRIPT
///   (lower case, e.g. `05_03_1.mes`), one per screen in turn. Once they
///   are used up the screen's own pick is made.
#[derive(Default)]
struct K1Route {
    labels: Vec<String>,
    screens: std::collections::HashMap<(String, String), std::collections::VecDeque<i32>>,
}

impl K1Route {
    fn from_env() -> Self {
        let mut route = Self::default();
        let Ok(text) = std::env::var("K1_ROUTE") else {
            return route;
        };
        for entry in text.split(';').map(str::trim).filter(|e| !e.is_empty()) {
            let Some((key, values)) = entry.split_once('=') else {
                continue;
            };
            if key == "sel" {
                route
                    .labels
                    .extend(values.split(',').map(|v| v.trim().into()));
            } else if let Some((kind, script)) = key.split_once('@') {
                let queue = route
                    .screens
                    .entry((kind.into(), script.to_lowercase()))
                    .or_default();
                queue.extend(
                    values
                        .split(',')
                        .filter_map(|v| v.trim().parse::<i32>().ok()),
                );
            }
        }
        route
    }

    /// The next result wanted from a screen of `kind` run by `script`.
    fn next(&mut self, kind: &str, script: &str) -> Option<i32> {
        self.screens
            .get_mut(&(kind.into(), script.to_lowercase()))?
            .pop_front()
    }

    /// The index of the first label of `choices` the route prefers.
    fn label(&self, choices: &[String]) -> Option<usize> {
        choices.iter().position(|c| self.labels.contains(c))
    }
}

/// What the original's player did, from a trace with results: the calls
/// that ask the player something, by name and in order.
struct Replay {
    calls: std::collections::HashMap<String, Vec<silky_trace::Call>>,
}

impl Replay {
    fn read(path: &std::path::Path) -> Result<Self> {
        let trace = silky_trace::Trace::read(path)
            .with_context(|| format!("reading {}", path.display()))?;
        if trace.calls.iter().all(|c| c.result.is_none()) {
            anyhow::bail!("{} has no results to replay", path.display());
        }
        let mut calls = std::collections::HashMap::<String, Vec<_>>::new();
        for c in trace.calls {
            calls.entry(c.call.clone()).or_default().push(c);
        }
        Ok(Self { calls })
    }

    /// Whether the player's answer at this pause comes from the trace. The
    /// other screens return nothing, or are answered as without a replay.
    fn answers(pause: &silky_runtime::Pause, rt: &silky_runtime::Runtime) -> bool {
        use silky_runtime::{games::doukyuusei::Panel, Pause};
        match pause {
            Pause::Choice => {
                !(rt.tutorial_up()
                    || rt.notebook_up()
                    || rt.case_allocation_up()
                    || rt.fill_blank_up()
                    || rt.search_select_up())
                    && !rt.scene.mail_select.as_ref().is_some_and(|m| m.shown)
            }
            Pause::Actions | Pause::Map => true,
            Pause::Panel => !matches!(
                rt.panel,
                Some(Panel::Name(_) | Panel::Notice(_) | Panel::Unlocked(_))
            ),
            _ => false,
        }
    }

    /// The original's answer to the last of the calls made so far: the
    /// result of its call of that name at the same place in their order.
    /// `Game.20`, the walking map, is counted per command: how often the
    /// map's timer commands run depends on where the hero stands, and a
    /// replay does not walk him.
    fn answer(&self, made: &[silky_trace::Call]) -> Result<i32, String> {
        let last = made.last().ok_or("no call yet")?;
        let same = |c: &&silky_trace::Call| {
            c.call == last.call && (c.call != "Game.20" || c.args.last() == last.args.last())
        };
        let n = made.iter().filter(same).count();
        let theirs = self.calls.get(&last.call);
        let theirs = theirs.and_then(|c| c.iter().filter(same).nth(n - 1));
        let place = format!("{} number {n}", last.call);
        let theirs = theirs.ok_or(format!("the trace has no {place}"))?;
        if !theirs.args.ends_with(&last.args) {
            return Err(format!(
                "{place} is {} in the trace, {} here",
                silky_trace::show(theirs),
                silky_trace::show(last)
            ));
        }
        match theirs.result {
            Some(silky_trace::Arg::Int(v)) => Ok(v),
            _ => Err(format!("the trace has no answer to {place}")),
        }
    }
}

/// Playthroughs of きまぐれテンプテーション a `snap` without --path makes.
const K1_PLAYS: usize = 30;

/// What `snap` answers at selections and action menus.
struct Picks {
    /// Result of the title menu.
    title: Option<i32>,
    /// With a path: returns to the title that end the run.
    plays: usize,
    /// バタフライシーカー: press skip where it is enabled.
    skip_deductions: bool,
    choose: usize,
    path: Vec<usize>,
    actions: Vec<usize>,
    renderer: String,
    /// Milliseconds the pictures over the scene play on before a line is
    /// saved.
    settle: u64,
    /// Milliseconds between the frames saved through a timed wait.
    wait_frames: u64,
    /// Configuration values preset with `--xml`.
    xml: Vec<(String, i32)>,
    /// A trace of the original to take the player's answers from.
    replay: Option<Replay>,
}

#[allow(clippy::too_many_arguments)]
use silky_runtime::games::kotonatsu::title::Title;

fn snap(
    vm: &mut Vm,
    game: Game,
    out: &std::path::Path,
    lines: &[u64],
    language: silky_runtime::Language,
    fonts: &[PathBuf],
    picks: &Picks,
    height: u32,
) -> Result<()> {
    let (choose, path) = (picks.choose, &picks.path);
    let mut route = K1Route::from_env();
    let mut replayed = 0;
    let mut title_replayed = false;
    use silky_runtime::render::Renderer;
    use silky_runtime::ui::{Layout, Ui};
    use silky_runtime::{Assets, Config, Pause, Runtime};

    std::fs::create_dir_all(out)?;
    let text = load_font(fonts)?;
    // The screens of きまぐれテンプテーション write their own labels and
    // help lines, so they get a renderer of their own.
    let k1_text = match text {
        Some(_) => load_font(fonts)?,
        None => None,
    };
    let mut renderer = Renderer::new(text, language);
    match picks.renderer.as_str() {
        "cpu" => {}
        "record" => renderer.record = true,
        #[cfg(feature = "gpu")]
        "gpu" => {
            renderer.record = true;
            let c = silky_runtime::compose::Compositor::headless()
                .context("no GPU adapter for the compositor")?;
            COMPOSITOR.with(|g| *g.borrow_mut() = Some(c));
        }
        other => anyhow::bail!("unknown renderer {other} (cpu, record, or gpu with feature gpu)"),
    }
    let config = Config {
        language,
        title_choice: picks.title.unwrap_or(1),
        ..Config::default()
    };
    renderer.set_title(game.title);
    let game_title = game.title;
    renderer.scale = (height as f32 / renderer.size().1 as f32).max(1.0);
    let st = silky_runtime::system::Settings::for_title(game.title);
    renderer.window = (st.window_color, st.window_opacity);
    let k1_game = game.title == silky_format::game::Title::Kimaten1;
    let bs_game = game.title.is_butterfly() && picks.title.is_none();
    let mut extras_after = false;
    let assets = Assets::new(game);
    let layout = Layout::load(&assets, language)?;
    let mut rt = Runtime::new(assets, config);
    for (path, value) in &picks.xml {
        rt.set_xml(path, *value);
    }
    rt.boot(vm, "start.mes")?;
    let last = lines.iter().copied().max().unwrap_or(0);
    let mut line_no = 0u64;
    let mut title_saved = false;
    let mut selections = 0usize;
    let mut asked = std::collections::HashSet::<(String, usize)>::new();
    let mut bs_selects = 0;
    let mut bs_paged = false;
    let mut blinks = 0;
    let mut mail_selects = 0usize;
    let mut search_selects = 0usize;
    let mut skips = 0usize;
    let mut titles = 0usize;
    let mut fill_blanks = 0usize;
    let mut notebooks = 0usize;
    let mut tutorials = 0usize;
    let mut allocations = 0usize;
    let mut rolls = 0usize;
    let mut action_menus = 0usize;
    let mut maps = 0usize;
    let mut k1_screens = 0usize;
    let mut plays = 0usize;
    let mut k1_shots: std::collections::HashMap<&'static str, usize> = Default::default();
    let mut rooms = 0usize;
    let mut trains = 0usize;
    let mut towns = 0;
    let mut last_menu: (Vec<u32>, usize) = (Vec::new(), 0);
    // Frame shown when the game first waits after a movie (the movie's
    // still picture, the end card after the ending).
    let mut after_movie: Option<String> = None;
    let mut script = String::new();
    let mut polls = 0u64;
    let mut waits = 0usize;
    // What the voice of the message shown changes in the picture.
    let mut voice_pictures = Vec::new();
    loop {
        if rt.assets.game().title.is_apeiria() && !voice_pictures.is_empty() {
            // Its time comes at the latest when the player reads on.
            let due = voice_pictures.drain(..).map(|(_, step)| step).collect();
            silky_runtime::games::apeiria::vo::flush(&mut rt.scene, due);
        }
        // A pause a follow-up put up is answered before the scripts go on.
        let stop = if rt.pause.is_some() {
            Stop::Yield
        } else {
            vm.run(&mut rt, 50_000_000)?
        };
        match stop {
            Stop::Yield => match rt.pause.take() {
                Some(p) if picks.replay.is_some() && Replay::answers(&p, &rt) => {
                    let replay = picks.replay.as_ref().unwrap();
                    let answer = match replay.answer(vm.trace_calls()) {
                        Ok(a) => a,
                        Err(why) => {
                            println!("replay stopped after {replayed} answers: {why}");
                            break;
                        }
                    };
                    replayed += 1;
                    match p {
                        Pause::Choice => {
                            let n = rt.choices.len();
                            let Some(i) = (0..n).find(|&i| rt.option_result(i) == answer) else {
                                println!("replay stopped: no option returns {answer}");
                                break;
                            };
                            rt.answer_choice(vm, i);
                        }
                        _ => rt.answer_action(vm, answer),
                    }
                }
                Some(Pause::Title) => {
                    if !path.is_empty() && title_saved {
                        println!("back to the title after {line_no} lines, from {script}");
                        titles += 1;
                        if titles >= picks.plays {
                            // バタフライシーカー: the extras are opened once
                            // more, with what the plays unlocked, before
                            // the run ends.
                            if bs_game && !extras_after {
                                extras_after = true;
                                rt.config.title_choice = layout
                                    .title_result(silky_runtime::ui::title::CG_MODE)
                                    .unwrap_or(257);
                                println!("extras with what the plays unlocked");
                            } else {
                                break;
                            }
                        }
                    }
                    if !title_saved {
                        let mut frame = renderer.render_scene(&rt.scene, &mut rt.assets, false)?;
                        // The menu as it settles (its buttons jump in first).
                        // 言の葉舞い散る夏の風鈴 draws its own menu, with
                        // or without the list of extras.
                        let koto = |list: bool, assets: &Assets| {
                            (game_title == silky_format::game::Title::Kotonatsu)
                                .then(|| Title::settled(list, |i| vm.var_b(i), assets))
                        };
                        let mut menu = koto(false, &rt.assets);
                        if let Some(k) = &mut menu {
                            k.advance(10_000);
                        }
                        let kano = |list: bool| {
                            (game_title == silky_format::game::Title::Kanoseka).then(|| {
                                silky_runtime::games::kanoseka::title::Title::settled(list)
                            })
                        };
                        let ui = Ui {
                            title: Some(false),
                            koto: menu,
                            kano: kano(false),
                            clock: 10_000,
                            title_shown: 0,
                            title_opened: 10_000,
                            ..Ui::default()
                        };
                        layout.draw(&mut frame, &mut rt.assets, &ui, false, None)?;
                        let path = out.join("title.png");
                        write_png(&path, &frame)?;
                        println!("{}", path.display());
                        if layout.is_kimaten1() || bs_game || ui.koto.is_some() || ui.kano.is_some()
                        {
                            let mut frame =
                                renderer.render_scene(&rt.scene, &mut rt.assets, false)?;
                            let mut menu = koto(true, &rt.assets);
                            if let Some(k) = &mut menu {
                                k.advance(10_000);
                            }
                            let ui = Ui {
                                title: Some(true),
                                koto: menu,
                                kano: kano(true),
                                ..ui
                            };
                            layout.draw(&mut frame, &mut rt.assets, &ui, false, None)?;
                            let path = out.join("title_extras.png");
                            write_png(&path, &frame)?;
                            println!("{}", path.display());
                        }
                        title_saved = true;
                    }
                    // きまぐれテンプテーション: without --path the story starts
                    // again after each ending, with other picks; stop once
                    // that no longer brings anything new.
                    if k1_game {
                        plays += 1;
                        if plays > K1_PLAYS {
                            println!("stopped after {K1_PLAYS} playthroughs");
                            break;
                        }
                    }
                    // "Start" is the new game entry of the game's own menu.
                    let choice = match rt.config.title_choice {
                        1 => layout
                            .title_result(silky_runtime::ui::title::NEW_GAME)
                            .unwrap_or(1),
                        c => c,
                    };
                    // A replay takes the entry the original's player took, and
                    // ends at the menu the trace ends at.
                    let theirs = picks.replay.as_ref().filter(|_| picks.title.is_none());
                    let choice = match theirs.map(|r| r.answer(vm.trace_calls())) {
                        Some(Ok(c)) if c > 0 => {
                            title_replayed = true;
                            c
                        }
                        Some(Err(why)) if title_replayed => {
                            println!("replay stopped at the title: {why}");
                            break;
                        }
                        _ => choice,
                    };
                    rt.answer_title(vm, choice);
                }
                Some(Pause::Text { index }) => {
                    rt.jolts.clear();
                    voice_pictures = std::mem::take(&mut rt.vo_steps);
                    after_movie = None;
                    let name = rt.message_script();
                    if name != script {
                        script = name.to_string();
                        k1_screens = 0;
                        println!("script {script} at line {line_no}");
                    }
                    // Snow falls on for a second each message; the faces
                    // take their first step.
                    renderer.progress_snow(&rt.scene, 1000);
                    rt.tick_anime(1);
                    if lines.contains(&line_no) {
                        let scene = settled(&rt.scene, picks.settle);
                        let mut frame = renderer.render(&scene, &mut rt.assets)?;
                        let ui = Ui {
                            waiting: true,
                            plate: rt.plate(&vm),
                            jump_off: layout.is_kimaten2() && !rt.read_before,
                            menu_lock: st.menu_lock,
                            ..Ui::default()
                        };
                        layout.draw(&mut frame, &mut rt.assets, &ui, true, None)?;
                        let script = rt.message_script().replace('.', "_");
                        let path = out.join(format!("line{line_no:05}-{script}-{index}.png"));
                        write_png(&path, &frame)?;
                        println!("{}", path.display());
                    }
                    if line_no >= last {
                        break;
                    }
                    line_no += 1;
                }
                // Headless: transitions and waits end at once; input polls
                // see a click now and then so wait-for-click loops end.
                Some(Pause::Transition(t)) => {
                    // バタフライシーカー: the bar's title icon blinks; the
                    // first blink is saved at its first two steps.
                    if std::mem::take(&mut rt.bs_blink) && blinks == 0 {
                        blinks += 1;
                        for (n, ms) in [0u64, 400].into_iter().enumerate() {
                            let mut frame = renderer.render(&rt.scene, &mut rt.assets)?;
                            let ui = Ui {
                                bs_blink: Some(0),
                                clock: ms,
                                ..Ui::default()
                            };
                            layout.draw(&mut frame, &mut rt.assets, &ui, true, renderer.text())?;
                            let path = out.join(format!("blink{n}.png"));
                            write_png(&path, &frame)?;
                            println!("{}", path.display());
                        }
                    }
                    // The course of an effect on the way to a chosen line.
                    if picks.wait_frames > 0
                        && t.live
                        && lines.iter().any(|&l| l >= line_no && l <= line_no + 3)
                    {
                        waits += 1;
                        let mut ms = 0u64;
                        while ms <= t.ms as u64 {
                            let scene = settled(&rt.scene, ms);
                            let frame = renderer.render_scene(&scene, &mut rt.assets, false)?;
                            let path =
                                out.join(format!("line{line_no:05}-wait{waits}-{ms:05}.png"));
                            write_png(&path, &frame)?;
                            println!("{}", path.display());
                            ms += picks.wait_frames;
                        }
                    }
                    // The staff roll plays through; a few frames of it are
                    // saved (the first roll only).
                    if t.live && rt.rolling() && rolls == 0 {
                        rolls += 1;
                        for ms in [1500u64, 4000, 9000, 20_000, 60_000, 132_000] {
                            if ms >= t.ms as u64 {
                                break;
                            }
                            let scene = settled(&rt.scene, ms);
                            let frame = renderer.render_scene(&scene, &mut rt.assets, false)?;
                            let path = out.join(format!("staff-{ms:06}.png"));
                            write_png(&path, &frame)?;
                            println!("{}", path.display());
                        }
                    }
                    // A live wait: the pictures over the scene play to its
                    // end, as they would while the player waits.
                    if t.live {
                        rt.scene = settled(&rt.scene, t.ms as u64);
                    }
                    // Characters that slid in or out are where they go.
                    rt.scene.slide = None;
                    // A still picture held after a movie.
                    if let (Some(name), true) = (&after_movie, t.ms >= 1000) {
                        let frame = renderer.render(&rt.scene, &mut rt.assets)?;
                        let path = out.join(format!("after-{}.png", name.replace('.', "_")));
                        write_png(&path, &frame)?;
                        println!("{}", path.display());
                        after_movie = None;
                    }
                    // The train of a live wait: a few frames of its way.
                    if t.live
                        && trains < 3
                        && rt.scene.train.as_ref().is_some_and(|x| x.moved.is_some())
                    {
                        trains += 1;
                        for pct in [0u32, 25, 50, 75] {
                            let mut scene = rt.scene.clone();
                            if let Some(train) = &mut scene.train {
                                train.progress(t.ms * pct / 100, t.ms);
                            }
                            let frame = renderer.render_scene(&scene, &mut rt.assets, false)?;
                            let path = out.join(format!("train{trains}-{pct:02}.png"));
                            write_png(&path, &frame)?;
                            println!("{}", path.display());
                        }
                    }
                    // The intro of the first start: a frame every few
                    // passes of its wait (and the last).
                    if t.live && rt.scene.intro.is_some() {
                        use silky_runtime::games::doukyuusei::intro::FRAMES;
                        for f in (0..FRAMES).step_by(16).chain([FRAMES]) {
                            let mut scene = rt.scene.clone();
                            if let Some(intro) = &mut scene.intro {
                                intro.frame = f;
                            }
                            let frame = renderer.render_scene(&scene, &mut rt.assets, false)?;
                            let path = out.join(format!("intro{f:03}.png"));
                            write_png(&path, &frame)?;
                            println!("{}", path.display());
                        }
                    }
                    // So do the hologram's and the panels' fades.
                    if let Some(holo) = &mut rt.scene.holo {
                        holo.finish();
                    }
                    rt.scene.panels.finish();
                    if rt.scene.mail.as_mut().is_some_and(|m| m.finish()) {
                        rt.scene.mail = None;
                    }
                    // Second steps of effects end at once too; a choice or
                    // a message one puts up is kept for its own arm.
                    while rt.follow_up(vm) {
                        if matches!(rt.pause, Some(Pause::Choice | Pause::Text { .. })) {
                            break;
                        }
                        rt.pause = None;
                    }
                }
                Some(Pause::Frame) => {
                    if let Some(name) = &after_movie {
                        let frame = renderer.render(&rt.scene, &mut rt.assets)?;
                        let path = out.join(format!("after-{}.png", name.replace('.', "_")));
                        write_png(&path, &frame)?;
                        println!("{}", path.display());
                        after_movie = None;
                    }
                    polls += 1;
                    if polls % 600 == 0 {
                        rt.clicked = true;
                    }
                }
                // Headless: H mode is left at once with its finish button.
                Some(Pause::HMode) => println!("H mode (finished at once)"),
                // Headless: the quit box is answered no.
                Some(Pause::Quit) => println!("quit asked (answered no)"),
                // アンネの部屋's costume screen: 次へ.
                Some(Pause::Costume(_)) => {
                    println!("costume screen -> next");
                    rt.answer_action(vm, 2);
                }
                Some(Pause::Choice) if rt.tutorial_up() => {
                    // バタフライシーカー's tutorial: shown, then closed at
                    // once.
                    tutorials += 1;
                    if tutorials > 50 {
                        println!("the tutorial keeps coming back; stopped");
                        break;
                    }
                    if tutorials <= 2 {
                        let mut shown = rt.scene.clone();
                        shown.bsfx.advance(1000);
                        let scene = settled(&shown, picks.settle);
                        let frame = renderer.render(&scene, &mut rt.assets)?;
                        let path = out.join(format!("tutorial{tutorials}.png"));
                        write_png(&path, &frame)?;
                        println!("{}", path.display());
                    }
                    rt.close_notebook();
                    println!("tutorial {tutorials}: closed");
                }
                Some(Pause::Choice) if rt.notebook_up() => {
                    // バタフライシーカー's notebook: opened by the script
                    // and closed at once, as a player who looked would.
                    notebooks += 1;
                    if notebooks > 200 {
                        println!("the notebook keeps coming back; stopped");
                        break;
                    }
                    if notebooks <= 2 {
                        let scene = settled(&rt.scene, picks.settle);
                        let frame = renderer.render(&scene, &mut rt.assets)?;
                        let path = out.join(format!("notebook{notebooks}.png"));
                        write_png(&path, &frame)?;
                        println!("{}", path.display());
                    }
                    rt.close_notebook();
                    println!("notebook {notebooks}: closed");
                }
                Some(Pause::Choice) if picks.skip_deductions && rt.skip_available() => {
                    // A deduction screen the player cleared before: skip.
                    skips += 1;
                    if skips > 200 {
                        println!("skip keeps coming back; stopped");
                        break;
                    }
                    rt.press_skip(vm);
                    println!("deduction screen {skips}: skip pressed");
                }
                Some(Pause::Choice) if rt.case_allocation_up() => {
                    // バタフライシーカー's case allocation: answered as a
                    // player who knows the answer, every card on its side.
                    allocations += 1;
                    if allocations > 20 {
                        println!("the case allocation keeps coming back; stopped");
                        break;
                    }
                    if allocations <= 2 {
                        let scene = settled(&rt.scene, picks.settle);
                        let frame = renderer.render(&scene, &mut rt.assets)?;
                        let path = out.join(format!("casealloc{allocations}a.png"));
                        write_png(&path, &frame)?;
                        println!("{}", path.display());
                        let mut shown = rt.scene.clone();
                        if let Some(s) = shown.case_allocation.as_mut() {
                            s.show_answer();
                        }
                        let scene = settled(&shown, picks.settle);
                        let frame = renderer.render(&scene, &mut rt.assets)?;
                        let path = out.join(format!("casealloc{allocations}b.png"));
                        write_png(&path, &frame)?;
                        println!("{}", path.display());
                    }
                    rt.answer_case_allocation(vm);
                    println!("case allocation {allocations}: answered");
                }
                Some(Pause::Choice) if rt.fill_blank_up() => {
                    // バタフライシーカー's fill-in-the-blank puzzle: answered
                    // as a player who knows the answer, by dropping the
                    // right keyword in each blank and pressing OK.
                    fill_blanks += 1;
                    if fill_blanks > 60 {
                        println!("the fill-in-the-blank puzzle keeps coming back; stopped");
                        break;
                    }
                    let (puzzle, blanks) = {
                        let s = rt.scene.fill_blank.as_ref().unwrap();
                        (s.puzzle, s.count())
                    };
                    if fill_blanks <= 3 {
                        let scene = settled(&rt.scene, picks.settle);
                        let frame = renderer.render(&scene, &mut rt.assets)?;
                        let path = out.join(format!("fillblank{fill_blanks}a.png"));
                        write_png(&path, &frame)?;
                        println!("{}", path.display());
                        // The same puzzle answered, up to the last drop.
                        let mut shown = rt.scene.clone();
                        if let Some(s) = shown.fill_blank.as_mut() {
                            s.show_answer();
                        }
                        let scene = settled(&shown, picks.settle);
                        let frame = renderer.render(&scene, &mut rt.assets)?;
                        let path = out.join(format!("fillblank{fill_blanks}b.png"));
                        write_png(&path, &frame)?;
                        println!("{}", path.display());
                    }
                    rt.answer_fill_blank(vm);
                    println!("fill in the blank {puzzle} ({blanks} blanks): answered");
                }
                Some(Pause::Choice) if rt.search_select_up() => {
                    // バタフライシーカー's search select screen: answered
                    // as a player who knows the answer, by picking the
                    // options the key marks and pressing OK.
                    search_selects += 1;
                    if search_selects > 60 {
                        println!("the search select screen keeps coming back; stopped");
                        break;
                    }
                    let (question, picks_n) = {
                        let s = rt.scene.search_select.as_ref().unwrap();
                        (s.question.clone(), s.required)
                    };
                    if search_selects <= 3 {
                        let scene = settled(&rt.scene, picks.settle);
                        let frame = renderer.render(&scene, &mut rt.assets)?;
                        let path = out.join(format!("search{search_selects}a.png"));
                        write_png(&path, &frame)?;
                        println!("{}", path.display());
                        // The same screen with the answer picked.
                        let mut shown = rt.scene.clone();
                        if let Some(s) = shown.search_select.as_mut() {
                            let key = s.key;
                            s.selected = s
                                .options
                                .iter()
                                .map(|o| o.number)
                                .filter(|&n| key.get(n as usize) == Some(&1))
                                .collect();
                        }
                        let scene = settled(&shown, picks.settle);
                        let frame = renderer.render(&scene, &mut rt.assets)?;
                        let path = out.join(format!("search{search_selects}b.png"));
                        write_png(&path, &frame)?;
                        println!("{}", path.display());
                    }
                    rt.answer_search_select(vm);
                    println!("search select \"{question}\" ({picks_n} picks): answered");
                }
                Some(Pause::Choice) => {
                    // On the mail forward screen (景の海のアペイリア) the
                    // default is the first mail not forwarded yet (bytes
                    // 1050 on), which the story scripts take to go on.
                    let wanted = rt.scene.mail_select.as_ref().and_then(|m| {
                        m.rows
                            .iter()
                            .position(|&k| m.shown && vm.var_b(1050 + k) == 0)
                    });
                    // きまぐれテンプテーション: its talk lists come back until
                    // every entry was asked, so take the first one of this
                    // list not picked yet.
                    let wanted = wanted.or_else(|| {
                        if !k1_game {
                            return None;
                        }
                        if let Some(i) = route.label(&rt.choices) {
                            return Some(i);
                        }
                        // By script and labels, so that the story played
                        // again from the start (after an ending) takes the
                        // next entry of each list: other branches and
                        // endings come up.
                        let key = format!(
                            "{}|{}",
                            vm.script_name().unwrap_or("?"),
                            rt.choices.join("|")
                        );
                        let i = (0..rt.choices.len()).find(|i| !asked.contains(&(key.clone(), *i)));
                        i.inspect(|&i| {
                            asked.insert((key.clone(), i));
                        })
                    });
                    let choose = path.get(selections).copied().or(wanted).unwrap_or(choose);
                    selections += 1;
                    println!("select [{}] -> {}", rt.choices.join(" | "), choose);
                    if std::env::var_os("K1_TRACE").is_some() {
                        let e: Vec<u8> = (205..242).map(|i| vm.var_b(i)).collect();
                        println!(
                            "   g18 {:?} b138 {} b800 {} b801 {} b807 {} bytes 205-241 {e:?}",
                            vm.var_g(18),
                            vm.var_b(138),
                            vm.var_b(800),
                            vm.var_b(801),
                            vm.var_b(807)
                        );
                    }
                    let mail = rt.scene.mail_select.as_ref().is_some_and(|m| m.shown);
                    mail_selects = if mail { mail_selects + 1 } else { 0 };
                    if mail_selects > 30 {
                        println!("the mail forward screen keeps coming back; stopped");
                        break;
                    }
                    if mail && mail_selects <= 3 {
                        let scene = settled(&rt.scene, picks.settle);
                        let frame = renderer.render(&scene, &mut rt.assets)?;
                        let path = out.join(format!("mailselect{selections}.png"));
                        write_png(&path, &frame)?;
                        println!("{}", path.display());
                    }
                    // バタフライシーカー: the first ordinary selections are
                    // saved without and with the pointer on the last
                    // bar (with pages, on the last page).
                    let paged = rt.choices.len() > 4;
                    if (bs_selects < 3 || paged && !bs_paged)
                        && !mail
                        && rt.assets.game().title.is_butterfly()
                    {
                        bs_paged |= paged;
                        bs_selects += 1;
                        for (suffix, hover) in [("a", None), ("b", Some(rt.choices.len() - 1))] {
                            let scene = settled(&rt.scene, picks.settle);
                            let mut frame = renderer.render(&scene, &mut rt.assets)?;
                            let ui = Ui {
                                choices: rt.choices.clone(),
                                hover: hover.map(silky_runtime::ui::Button::Choice),
                                choice_page: hover.map_or(0, |h| h / 4),
                                clock: 1000,
                                ..Ui::default()
                            };
                            layout.draw(&mut frame, &mut rt.assets, &ui, false, renderer.text())?;
                            let path = out.join(format!("select{bs_selects}{suffix}.png"));
                            write_png(&path, &frame)?;
                            println!("{}", path.display());
                        }
                    }
                    let pick = choose.min(rt.choices.len().saturating_sub(1));
                    rt.answer_choice(vm, pick);
                }
                Some(Pause::Actions) => {
                    if action_menus < 5 {
                        let mut frame = renderer.render_scene(&rt.scene, &mut rt.assets, false)?;
                        let ui = Ui {
                            actions: rt.actions.clone(),
                            ..Ui::default()
                        };
                        layout.draw(&mut frame, &mut rt.assets, &ui, false, None)?;
                        let path = out.join(format!("actions{action_menus}.png"));
                        write_png(&path, &frame)?;
                        println!("{}", path.display());
                    }
                    // Buttons not done yet (no pink tick), taken in turn
                    // while the same menu comes back.
                    let icons: Vec<u32> = rt.actions.iter().map(|a| a.icon).collect();
                    if last_menu.0 == icons {
                        last_menu.1 += 1;
                    } else {
                        last_menu = (icons, 0);
                    }
                    let open: Vec<_> = rt.actions.iter().filter(|a| a.tick != 2).collect();
                    let turn = match open.len() {
                        0 => rt.actions.first(),
                        n => Some(open[last_menu.1 % n]),
                    };
                    let pick = picks
                        .actions
                        .get(action_menus)
                        .and_then(|&i| rt.actions.get(i))
                        .or(turn)
                        .map_or(-1, |a| a.result);
                    println!("actions {:?} -> {pick}", last_menu.0);
                    action_menus += 1;
                    rt.answer_action(vm, pick);
                }
                Some(Pause::Map) => {
                    use silky_runtime::games::kimaten2::map::{Click, BACK};
                    let mut m = rt.map.clone().unwrap();
                    // The first place not done yet, through its panel on
                    // the second map; else back.
                    let mut pick = BACK;
                    for i in 0..m.places() {
                        let spot = m.place(i);
                        if !spot.shown || spot.done {
                            continue;
                        }
                        match m.click_place(i) {
                            Some(Click::Result(r)) => pick = r,
                            Some(Click::OpenPanel(p)) => {
                                m.panel = Some(p);
                                let (spots, _) = m.panel_spots(p);
                                match spots.iter().find(|(_, s)| s.enabled && !s.done) {
                                    Some((k, _)) => match m.click_panel(*k) {
                                        Some(Click::Result(r)) => pick = r,
                                        _ => continue,
                                    },
                                    None => continue,
                                }
                            }
                            _ => continue,
                        }
                        break;
                    }
                    if maps < 5 {
                        let mut frame = renderer.render_scene(&rt.scene, &mut rt.assets, false)?;
                        let ui = Ui {
                            map: Some(m.clone()),
                            ..Ui::default()
                        };
                        layout.draw(&mut frame, &mut rt.assets, &ui, false, None)?;
                        let path = out.join(format!("map{maps}.png"));
                        write_png(&path, &frame)?;
                        println!("{}", path.display());
                    }
                    println!("map {} -> {pick}", if m.second { 2 } else { 1 });
                    maps += 1;
                    rt.answer_action(vm, pick);
                }
                Some(Pause::Kimaten1) => {
                    // A screen of きまぐれテンプテーション: the first three
                    // frames of each kind, then the screen's own presses
                    // until it answers.
                    use silky_runtime::games::kimaten1::Click;
                    let mut screen = rt.k1.take().unwrap();
                    let (_, name) = screen.auto_pick();
                    let n = k1_shots.entry(name).or_default();
                    // A fade the screen started (the viewer's model) is over.
                    rt.scene.effects.settle();
                    if *n < 3 {
                        let mut frame = renderer.render_scene(&rt.scene, &mut rt.assets, false)?;
                        // K1_HOVER=x,y puts the pointer there in the saved frames.
                        let hover = std::env::var("K1_HOVER").ok().and_then(|v| {
                            let (x, y) = v.split_once(',')?;
                            screen.hit(x.trim().parse().ok()?, y.trim().parse().ok()?)
                        });
                        // The map and the notebook fade in; the frame is saved
                        // after the fade.
                        let fades = matches!(
                            screen,
                            silky_runtime::games::kimaten1::Screen::Map(_)
                                | silky_runtime::games::kimaten1::Screen::Action(_)
                                | silky_runtime::games::kimaten1::Screen::Area(_)
                                | silky_runtime::games::kimaten1::Screen::Ex(_)
                                | silky_runtime::games::kimaten1::Screen::Item(_)
                                | silky_runtime::games::kimaten1::Screen::Notebook(_)
                                | silky_runtime::games::kimaten1::Screen::NanairoMusic(_)
                                | silky_runtime::games::kimaten1::Screen::NanairoCg(_)
                                | silky_runtime::games::kimaten1::Screen::NanairoScene(_)
                        );
                        let ui = Ui {
                            k1: Some(screen.clone()),
                            hover: hover.map(silky_runtime::ui::Button::Kimaten1),
                            clock: if fades { 1000 } else { 0 },
                            ..Ui::default()
                        };
                        layout.draw(&mut frame, &mut rt.assets, &ui, false, k1_text.as_ref())?;
                        let path = out.join(format!("{name}{n}.png"));
                        write_png(&path, &frame)?;
                        println!("{}", path.display());
                    }
                    *n += 1;
                    let mut click = Click::None;
                    // A result the route asks for: the element that
                    // answers it.
                    let mut forced =
                        route
                            .next(name, vm.script_name().unwrap_or(""))
                            .and_then(|want| {
                                (-2..400).find(|&id| {
                                    let mut s = screen.clone();
                                    let mut c = s.click(id);
                                    if c == Click::None {
                                        c = s.settle().unwrap_or(c);
                                    }
                                    matches!(c, Click::Result(r) if r == want)
                                })
                            });
                    let mut extras_mode = match &screen {
                        silky_runtime::games::kimaten1::Screen::Butterfly(o) => {
                            Some((o.mode(), o.view()))
                        }
                        _ => None,
                    };
                    for _ in 0..64 {
                        let id = forced.take().or_else(|| screen.auto_pick().0);
                        // K1_TRACE: where a player would press (the point of
                        // the element nearest its centre).
                        if let (Some(id), true) = (id, std::env::var_os("K1_TRACE").is_some()) {
                            let mut hits = Vec::new();
                            for y in (0..720).step_by(4) {
                                for x in (0..1280).step_by(4) {
                                    if screen.hit(x, y) == Some(id) {
                                        hits.push((x, y));
                                    }
                                }
                            }
                            if !hits.is_empty() {
                                let n = hits.len() as i32;
                                let cx = hits.iter().map(|p| p.0).sum::<i32>() / n;
                                let cy = hits.iter().map(|p| p.1).sum::<i32>() / n;
                                let at = hits
                                    .iter()
                                    .min_by_key(|p| (p.0 - cx).pow(2) + (p.1 - cy).pow(2))
                                    .unwrap();
                                println!(
                                    "   press element {id} at ({}, {}) in {} line {line_no}",
                                    at.0,
                                    at.1,
                                    vm.script_name().unwrap_or("?")
                                );
                            }
                        }
                        click = match id {
                            Some(id) => screen.click(id),
                            None => screen.cancel(),
                        };
                        // A fade out holds the answer back; there is no time
                        // here, so it ends at once.
                        if click == Click::None {
                            if let Some(c) = screen.settle() {
                                click = c;
                            }
                        }
                        for (i, v) in screen.take_bytes() {
                            vm.set_var_b(i, v);
                        }
                        // The extras of バタフライシーカー: a frame of each
                        // mode its tabs lead to.
                        if let silky_runtime::games::kimaten1::Screen::Butterfly(o) = &screen {
                            let now = (o.mode(), o.view());
                            if extras_mode.is_some_and(|m| m != now) && click == Click::None {
                                let mut frame =
                                    renderer.render_scene(&rt.scene, &mut rt.assets, false)?;
                                let ui = Ui {
                                    k1: Some(screen.clone()),
                                    ..Ui::default()
                                };
                                layout.draw(
                                    &mut frame,
                                    &mut rt.assets,
                                    &ui,
                                    false,
                                    k1_text.as_ref(),
                                )?;
                                let view = ["", "-grid", "-picture"][now.1 as usize];
                                let path = out.join(format!("extras-mode{}{view}.png", now.0));
                                write_png(&path, &frame)?;
                                println!("{}", path.display());
                            }
                            extras_mode = Some(now);
                        }
                        if !matches!(click, Click::None | Click::Bar(_)) {
                            break;
                        }
                    }
                    println!("{name} -> {click:?}");
                    if std::env::var_os("K1_TRACE").is_some() {
                        let b: Vec<u8> = (0..4).chain(100..110).map(|i| vm.var_b(i)).collect();
                        println!("   bytes 0-3,100-109: {b:?}");
                        let e: Vec<u8> = (205..242).map(|i| vm.var_b(i)).collect();
                        println!(
                            "   g18 {:?} b138 {} b800 {} b801 {} b807 {} bytes 205-241 {e:?}",
                            vm.var_g(18),
                            vm.var_b(138),
                            vm.var_b(800),
                            vm.var_b(801),
                            vm.var_b(807)
                        );
                    }
                    k1_screens += 1;
                    if k1_screens > 600 {
                        println!("the screens keep coming back; stopped in {script}");
                        break;
                    }
                    match click {
                        Click::Result(r) => rt.answer_action(vm, r),
                        Click::Close => rt.close_k1(),
                        Click::None | Click::Bar(_) => {
                            anyhow::bail!("the {name} screen gave no answer")
                        }
                    }
                }
                Some(Pause::Panel)
                    if matches!(
                        rt.panel,
                        Some(silky_runtime::games::doukyuusei::Panel::Town)
                    ) =>
                {
                    // The walk on the map: the frame as it opens, then the
                    // shortest way to the nearest place at least a few
                    // steps away.
                    use silky_runtime::games::doukyuusei::town::Input;
                    if towns < 5 {
                        let mut frame = renderer.render_scene(&rt.scene, &mut rt.assets, false)?;
                        let ui = Ui {
                            panel: rt.panel.clone(),
                            plate: rt.plate(&vm),
                            ..Ui::default()
                        };
                        layout.draw(&mut frame, &mut rt.assets, &ui, false, None)?;
                        let path = out.join(format!("town{towns}.png"));
                        write_png(&path, &frame)?;
                        println!("{}", path.display());
                    }
                    let keys = rt
                        .town
                        .as_ref()
                        .and_then(|t| route_to_place(t, 4, towns))
                        .unwrap_or_default();
                    let mut found = None;
                    for (k, &key) in keys.iter().chain([0u8; 8].iter()).enumerate() {
                        let input = Input {
                            keys: key,
                            ..Default::default()
                        };
                        if let Some(id) = rt.town_tick(vm, &input) {
                            found = Some(id);
                            break;
                        }
                        let _ = k;
                    }
                    let Some(id) = found else {
                        let frame = renderer.render_scene(&rt.scene, &mut rt.assets, false)?;
                        write_png(&out.join("town_stuck.png"), &frame)?;
                        let h = rt.town.as_ref().map(|t| t.walkers[0]);
                        anyhow::bail!("no place reached on the map: {h:?}");
                    };
                    if towns < 5 {
                        let frame = renderer.render_scene(&rt.scene, &mut rt.assets, false)?;
                        let path = out.join(format!("town{towns}_end.png"));
                        write_png(&path, &frame)?;
                        println!("{}", path.display());
                    }
                    println!(
                        "town -> {id} (day {:?} time {:?})",
                        vm.var_g(7),
                        vm.var_g(19)
                    );
                    towns += 1;
                    rt.answer_action(vm, id);
                }
                Some(Pause::Panel) => {
                    use silky_runtime::games::doukyuusei::{room::THING, Click, Panel};
                    let mut panel = rt.panel.clone().unwrap();
                    let (name, pick) = match &mut panel {
                        // Each thing in turn but the bed (the last) at
                        // home, then talk (away from home), then out.
                        Panel::Room(r) => {
                            use silky_runtime::games::doukyuusei::room::{EXIT, SLEEP};
                            let mut things = r.things();
                            if r.set() == 0 {
                                things.pop();
                            }
                            let mut ids: Vec<i32> = things.iter().map(|&t| THING + t).collect();
                            // The plain area selection: things only.
                            if r.is_plain() {
                                let pick = match ids.is_empty() {
                                    true => Click::Result(0),
                                    false => r.click(ids[rooms % ids.len()]),
                                };
                                ("area", pick)
                            } else {
                                if r.set() != 0 {
                                    ids.push(SLEEP as i32);
                                }
                                ids.push(EXIT as i32);
                                let pick = r.click(ids[rooms % ids.len()]);
                                ("room", pick)
                            }
                        }
                        // One hour.
                        Panel::Hours(h) => ("hours", Click::Result(h.click(0))),
                        // The first girl that can be picked, else back.
                        Panel::Picker(p) => {
                            use silky_runtime::games::doukyuusei::picker::{BACK, CARDS};
                            let card = (0..CARDS as i32).find(|&i| p.enabled(i));
                            let pick = match (card, p.sub) {
                                (Some(i), _) => p.click(i),
                                (None, 0) => p.click(BACK),
                                (None, _) => Click::Result(1),
                            };
                            ("picker", pick)
                        }
                        // Leave.
                        Panel::Album(a) => {
                            use silky_runtime::games::doukyuusei::album::BACK;
                            ("album", a.click(BACK))
                        }
                        // Leave.
                        Panel::Reel(r) => {
                            use silky_runtime::games::doukyuusei::reel::BACK;
                            ("reel", r.click(BACK))
                        }
                        // Leave.
                        Panel::Music(m) => {
                            use silky_runtime::games::doukyuusei::music::BACK;
                            ("music", m.click(BACK))
                        }
                        // Leave.
                        Panel::Comment(c) => {
                            use silky_runtime::games::doukyuusei::comment::BACK;
                            ("comment", c.click(BACK))
                        }
                        // Confirm the default name.
                        Panel::Name(n) => {
                            use silky_runtime::games::doukyuusei::name::CONFIRM;
                            ("name", n.click(CONFIRM))
                        }
                        // Close it.
                        Panel::Notice(n) => {
                            use silky_runtime::games::doukyuusei::notice::CLOSE;
                            ("notice", n.click(CLOSE))
                        }
                        // Close it.
                        Panel::Unlocked(u) => {
                            use silky_runtime::games::doukyuusei::unlocked::BACK;
                            ("unlocked", u.click(BACK))
                        }
                        Panel::Town | Panel::Jump(_) => unreachable!(),
                    };
                    let pick = match pick {
                        Click::Result(pick) => pick,
                        Click::Name | Click::Close => 0,
                        _ => unreachable!(),
                    };
                    if rooms < 5
                        || name == "picker"
                        || name == "album"
                        || name == "reel"
                        || name == "music"
                        || name == "comment"
                        || name == "name"
                        || name == "notice"
                        || name == "unlocked"
                    {
                        let mut frame = renderer.render_scene(&rt.scene, &mut rt.assets, false)?;
                        let ui = Ui {
                            panel: Some(panel.clone()),
                            plate: rt.plate(&vm),
                            ..Ui::default()
                        };
                        layout.draw(&mut frame, &mut rt.assets, &ui, false, None)?;
                        let path = out.join(format!("{name}{rooms}.png"));
                        write_png(&path, &frame)?;
                        println!("{}", path.display());
                        // The first room again with its menu open.
                        if rooms == 0 {
                            let mut frame =
                                renderer.render_scene(&rt.scene, &mut rt.assets, false)?;
                            let ui = Ui {
                                side_menu: true,
                                ..ui
                            };
                            layout.draw(&mut frame, &mut rt.assets, &ui, false, None)?;
                            let path = out.join("room0_menu.png");
                            write_png(&path, &frame)?;
                            println!("{}", path.display());
                        }
                    }
                    println!("{name} -> {pick}");
                    rooms += 1;
                    match &panel {
                        Panel::Name(n) => rt.finish_name(vm, &n.text()),
                        Panel::Notice(_) | Panel::Unlocked(_) => rt.panel = None,
                        _ => rt.answer_action(vm, pick),
                    }
                }
                // Headless: leave extras screens, movies end at once.
                Some(Pause::Extras(_)) => rt.answer_extras(vm, -1),
                Some(Pause::Movie) => {
                    println!("movie {}", rt.movie.as_deref().unwrap_or("?"));
                    after_movie = rt.movie.clone();
                    let answer = !rt.movie_answers_skip();
                    rt.answer_movie(vm, answer)
                }
                None => {}
            },
            Stop::Options => {
                let numbers: Vec<i32> = vm.options().iter().map(|(_, v)| v.int()).collect();
                // A further run of options for the same selection keeps
                // the labels of the runs before it, as the player does.
                let kept = if rt.options_pending() {
                    std::mem::take(&mut vm.option_labels)
                } else {
                    Vec::new()
                };
                rt.begin_options(&numbers);
                vm.run_all_options()?;
                vm.option_labels = kept;
            }
            Stop::Ended => {
                println!("end of scripts in {}", vm.script_name().unwrap_or("?"));
                break;
            }
            Stop::Budget => anyhow::bail!("no message line within the step budget"),
        }
    }
    println!(
        "{} engine calls carried out; not yet carried out:",
        rt.handled
    );
    let mut skipped: Vec<_> = rt.unhandled.iter().collect();
    skipped.sort_by(|a, b| b.1.cmp(a.1));
    for (name, count) in skipped {
        println!("  {name:<16} {count}");
    }
    Ok(())
}

#[cfg(feature = "gpu")]
thread_local! {
    static COMPOSITOR: std::cell::RefCell<Option<silky_runtime::compose::Compositor>> =
        const { std::cell::RefCell::new(None) };
}

/// Writes a frame at its output size (see `Canvas::present`).
fn write_png(path: &std::path::Path, frame: &silky_runtime::render::Canvas) -> Result<()> {
    #[cfg(feature = "gpu")]
    let gpu = COMPOSITOR.with(|g| g.borrow_mut().as_mut().and_then(|c| c.render_rgba(frame)));
    #[cfg(not(feature = "gpu"))]
    let gpu = None;
    let frame = &gpu.unwrap_or_else(|| frame.present());
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut enc = png::Encoder::new(file, frame.width, frame.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&frame.rgba)?;
    Ok(())
}

fn load_script(game: &Game, name: &str) -> Result<Script> {
    game.script(name)
        .with_context(|| format!("cannot read script {name}"))
}

/// The language asked for, which the game must have, or its first one.
fn pick_language(
    available: &[silky_runtime::Language],
    asked: Option<String>,
) -> Result<silky_runtime::Language> {
    let Some(name) = asked else {
        return Ok(available[0]);
    };
    let lang = silky_runtime::Language::parse(&name)
        .with_context(|| format!("unknown language {name:?}: use en, zh-hans, zh-hant or ja"))?;
    anyhow::ensure!(
        available.contains(&lang),
        "this game has no {lang:?} text (it has {available:?})"
    );
    Ok(lang)
}

fn parse_result(s: &str) -> std::result::Result<((i32, i32), Vec<i32>), String> {
    let err = || format!("expected CLASS.SUB=VALUE, got {s:?}");
    let (key, value) = s.split_once('=').ok_or_else(err)?;
    let (class, sub) = key.split_once('.').ok_or_else(err)?;
    let num = |t: &str| t.trim().parse::<i32>().map_err(|_| err());
    let values = value
        .split(',')
        .map(num)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(((num(class)?, num(sub)?), values))
}

struct TraceOptions {
    lang: usize,
    choose: usize,
    max_calls: u64,
    text_only: bool,
    /// Values still to return, by call; the last one stays.
    results: HashMap<(i32, i32), Vec<i32>>,
    /// Trace file to write.
    out: Option<PathBuf>,
}

fn trace(game: Game, profile: Profile, start: &str, options: TraceOptions) -> Result<()> {
    let max_calls = options.max_calls;
    let mut vm = Vm::new(profile);
    if options.out.is_some() {
        vm.trace_start();
    }
    let title = game.title;
    vm.jump_script(start, load_script(&game, start)?);
    let mut host = TraceHost {
        game,
        map: None,
        calls: 0,
        options,
    };
    let result = (|| -> Result<()> {
        loop {
            let stop = vm.run(&mut host, 1_000_000)?;
            match stop {
                Stop::Yield => {}
                Stop::Options => {
                    // The option bodies register labels; the selection
                    // itself is Game.20, answered with --choose.
                    println!("options: {}", vm.options().len());
                    vm.run_all_options()?;
                }
                Stop::Ended => {
                    println!("end of script after {} instructions", vm.steps);
                    return Ok(());
                }
                Stop::Budget => {}
            }
            if host.calls >= max_calls {
                println!(
                    "stopped after {} engine calls ({} instructions)",
                    host.calls, vm.steps
                );
                return Ok(());
            }
        }
    })();
    if let Some(path) = host.options.out.take() {
        write_trace(&mut vm, "silky-run trace", title, &path)?;
    }
    result
}

struct TraceHost {
    game: Game,
    /// Text table loaded by the script (name, table).
    map: Option<(String, MapFile)>,
    calls: u64,
    options: TraceOptions,
}

impl TraceHost {
    fn log(&self, vm: &Vm, what: &str) {
        if !self.options.text_only {
            println!(
                "{:>12} {:06x}  {what}",
                vm.script_name().unwrap_or("?"),
                vm.pc()
            );
        }
    }

    fn result(&mut self, vm: &mut Vm, class: i32, sub: i32) {
        if let Some(values) = self.options.results.get_mut(&(class, sub)) {
            let v = if values.len() > 1 {
                values.remove(0)
            } else {
                values[0]
            };
            vm.push(v);
        } else if (class, sub) == (GAME, 20) {
            println!("select -> option {}", self.options.choose);
            vm.push(self.options.choose as i32 + 1);
        } else if native::returns_value(self.game.title, &self.game.engine, class, sub) {
            vm.push(0);
        }
    }

    fn host_err(e: anyhow::Error) -> silky_vm::Error {
        silky_vm::Error::Host(format!("{e:#}"))
    }
}

fn join(args: &[Value]) -> String {
    args.iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

impl Host for TraceHost {
    fn native(&mut self, vm: &mut Vm, class: i32) -> silky_vm::Result<Flow> {
        self.calls += 1;
        let name = native::class_name(class).unwrap_or("?");
        match class {
            SCRIPT => {
                let sub = vm.pop_int()?;
                let file = vm.pop_str()?;
                self.log(vm, &format!("Script.{sub}({file:?})"));
                let s = load_script(&self.game, &file).map_err(Self::host_err)?;
                match sub {
                    script::JUMP => vm.jump_script(&file, s),
                    script::CALL | script::LIBRARY => vm.call_script(&file, s),
                    _ => return Err(silky_vm::Error::Host(format!("Script.{sub}"))),
                }
                return Ok(Flow::Continue);
            }
            GAME => {
                let mut args = vm.pop_statement();
                let Some(Value::Int(cmd)) = args.pop() else {
                    return Err(silky_vm::Error::Host("Game call without a command".into()));
                };
                // Command 23 shows story text from the loaded MAP table:
                // sub 2 loads a table, sub 0 shows the line at an index.
                if cmd == 23 {
                    match args.as_slice() {
                        [Value::Str(file), Value::Int(2)] => {
                            let data = self
                                .game
                                .set(Kind::Data)
                                .read(file)
                                .map_err(|e| silky_vm::Error::Host(e.to_string()))?;
                            let map = MapFile::parse(&data)?;
                            self.log(vm, &format!("Game.23.2 text table {file:?}"));
                            self.map = Some((file.clone(), map));
                            vm.push(0);
                        }
                        [Value::Int(index), Value::Int(0)] => {
                            let text = self
                                .map
                                .as_ref()
                                .and_then(|(_, m)| m.line(self.options.lang, *index as usize))
                                .unwrap_or("<no text>");
                            println!("{:>12} {:>6}  {text}", "text", index);
                        }
                        _ => self.log(vm, &format!("Game.23({})", join(&args))),
                    }
                    return Ok(Flow::Continue);
                }
                if let (11, [Value::Str(speaker)], true) =
                    (cmd, args.as_slice(), self.options.text_only)
                {
                    println!("{:>12}  {speaker}", "speaker");
                }
                self.log(vm, &format!("Game.{cmd}({})", join(&args)));
                self.result(vm, class, cmd);
            }
            _ => {
                let mut args = vm.pop_statement();
                let sub = match args.pop() {
                    Some(Value::Int(s)) => s,
                    _ => -1,
                };
                // Japanese builds: the message text is in the script and
                // goes to BackLog.3 before MesWnd.3 shows it.
                if (class, sub) == (BACKLOG, 3) && self.options.text_only {
                    if let [Value::Str(text)] = args.as_slice() {
                        println!("{:>12}  {}", "text", text.replace('\n', " / "));
                        return Ok(Flow::Continue);
                    }
                }
                self.log(vm, &format!("{name}.{sub}({})", join(&args)));
                self.result(vm, class, sub);
            }
        }
        Ok(Flow::Continue)
    }

    fn message(&mut self, vm: &mut Vm, number: u32) -> silky_vm::Result<Flow> {
        self.log(vm, &format!("message {number}"));
        Ok(Flow::Continue)
    }

    fn select_message(&mut self, vm: &mut Vm, number: u32) -> silky_vm::Result<Flow> {
        self.log(vm, &format!("select message {number}"));
        Ok(Flow::Continue)
    }
}

/// Arrow keys, a step each, that take the hero of a walking map into a
/// place at least `min` steps away: the `pick`-th nearest (counting
/// around), breadth first and without the sliding along walls.
fn route_to_place(
    t: &silky_runtime::games::doukyuusei::town::Town,
    min: usize,
    pick: usize,
) -> Option<Vec<u8>> {
    use silky_runtime::games::doukyuusei::town::dir;
    use std::collections::{HashMap, VecDeque};
    let hero = t.walkers.iter().position(|w| w.flags & 0x40 != 0)?;
    let h = t.walkers[hero];
    let (mw, mh) = t.size();
    let (bw, bh) = (h.w as i32, h.h as i32);
    let places = t.places();
    let start = (h.x as i32, h.y as i32);
    let mut came: HashMap<(i32, i32), ((i32, i32), u8)> = HashMap::new();
    let mut depth: HashMap<(i32, i32), usize> = HashMap::from([(start, 0)]);
    let mut queue = VecDeque::from([start]);
    let mut found: Vec<(u16, (i32, i32))> = Vec::new();
    // Key, facing bit of the place table.
    let moves = [
        (dir::UP, 1u16, 0, -1),
        (dir::DOWN, 2, 0, 1),
        (dir::LEFT, 4, -1, 0),
        (dir::RIGHT, 8, 1, 0),
    ];
    while let Some((x, y)) = queue.pop_front() {
        let d = depth[&(x, y)];
        for &(key, bit, dx, dy) in &moves {
            let blocked = match key {
                dir::UP => y == 0 || (0..bw).any(|k| t.wall(x + k, y)),
                dir::DOWN => y + bh >= mh || (0..bw).any(|k| t.wall(x + k, y + bh)),
                dir::LEFT => x == 0 || (1..bh).any(|k| t.wall(x - 1, y + k)),
                _ => x + bw >= mw || (1..bh).any(|k| t.wall(x + bw, y + k)),
            };
            if blocked {
                continue;
            }
            let n = (x + dx, y + dy);
            if depth.contains_key(&n) {
                continue;
            }
            depth.insert(n, d + 1);
            came.insert(n, ((x, y), key));
            let inside = places.iter().find(|&&(_, l, tp, r, b, f)| {
                n.0 <= r as i32
                    && n.0 + bw > l as i32
                    && n.1 + 1 <= b as i32
                    && n.1 + bh > tp as i32
                    && f & bit != 0
            });
            match inside {
                Some(p) if d + 1 >= min => {
                    if !found.iter().any(|f| f.0 == p.0) {
                        found.push((p.0, n));
                    }
                }
                // Walking through another place would end the walk there.
                Some(_) => {}
                None => queue.push_back(n),
            }
        }
    }
    let &(_, mut at) = found.get(pick % found.len().max(1))?;
    let mut keys = Vec::new();
    while let Some(&(from, key)) = came.get(&at) {
        keys.push(key);
        at = from;
    }
    keys.reverse();
    Some(keys)
}

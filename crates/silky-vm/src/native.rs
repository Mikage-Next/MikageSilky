//! Engine function classes called by opcode 0x18 (`native`).
//!
//! The script pushes the arguments, then a sub-command number, then the
//! class number, and executes `native`. The interpreter pops the class; the
//! class pops its sub-command and arguments. Numbers and class names come
//! from the engine's native dispatcher and its run-time type information.
//! Class 29 is game specific: the engine hands it to an object the game
//! installs, which pops a command number, usually a sub-command, then
//! arguments.

/// Class numbers and names. Numbers 4 to 9 are not used.
pub const CLASSES: &[(i32, &str)] = &[
    (1, "Select"),
    (2, "MesWnd"),
    (3, "Shake"),
    (10, "Font"),
    (11, "Value"),
    (12, "Mouse"),
    (13, "Anime"),
    (14, "Flag"),
    (15, "Music"),
    (16, "Effect"),
    (17, "HEffect"),
    (18, "Voice"),
    (19, "Sprite"),
    (20, "Screen"),
    (21, "Script"),
    (22, "BackLog"),
    (23, "Movie"),
    (24, "OneMes"),
    (25, "Xml"),
    (26, "Ui"),
    (27, "Save"),
    (28, "Wait"),
    (29, "Game"),
];

pub use silky_format::engine::Engine;
pub use silky_format::game::Title;

pub const SELECT: i32 = 1;
pub const SCRIPT: i32 = 21;
pub const GAME: i32 = 29;

/// `Script` sub-commands, each with one string argument (the file name).
pub mod script {
    /// Replace the running script.
    pub const JUMP: i32 = 0;
    /// Run a script, returning here when it executes `ret`.
    pub const CALL: i32 = 1;
    /// Run a function library (its `fdef`s), returning here.
    pub const LIBRARY: i32 = 2;
}

/// Name of a class number.
pub fn class_name(class: i32) -> Option<&'static str> {
    CLASSES.iter().find(|c| c.0 == class).map(|c| c.1)
}

/// Whether a native pushes a result. `sub` is the sub-command, or for class
/// [`GAME`] the command number. The engine classes are shared; class
/// [`GAME`] is written for each game; where engine builds differ, the
/// build's profile decides. Natives not listed push nothing.
///
/// ふゆから、くるる。: from how its scripts use the results.
/// きまぐれテンプテーション2: Game commands whose handler in the exe pushes
/// onto the script stack.
pub fn returns_value(title: Title, engine: &Engine, class: i32, sub: i32) -> bool {
    if class == GAME {
        return match title {
            Title::Fuyukuru => matches!(sub, 20 | 30 | 31 | 32 | 110 | 223 | 1009),
            // The common commands that return a value.
            Title::Unknown => matches!(sub, 20 | 30 | 31 | 32 | 110 | 223),
            // 景の海のアペイリア: provisional, from how its scripts use the
            // results.
            Title::Apeiria | Title::Casablanca => {
                matches!(sub, 30..=32 | 110 | 960 | 990 | 1009 | 1016)
            }
            // 同級生 Remake: the handlers that push onto the script stack
            // (17 only with its sub 1, the plain area selection; its
            // panel answers it).
            Title::Doukyuusei => matches!(sub, 10 | 16 | 23 | 28 | 29 | 33 | 36 | 50..=53),
            // きまぐれテンプテーション: the handlers that push onto the
            // script stack. 44 (sub 4) and 1006 (sub 0) push for one sub
            // only; its module answers those.
            Title::Kimaten1 => matches!(sub, 30..=33 | 41..=43 | 45 | 46 | 110 | 990 | 1009),
            // なないろリンカネーション: the handlers that push onto the
            // script stack.
            Title::Nanairo => matches!(sub, 18 | 30..=32 | 34),
            // 先輩が私の妄想にドージンする: the handlers that push onto the
            // script stack. 40 (subs 0 and 1) and 1006 (sub 0) push for
            // those subs only; its module answers them.
            Title::Doujin => matches!(sub, 20 | 30..=32 | 110 | 990 | 1009),
            // バタフライシーカー: the handlers that push onto the script
            // stack. 20 (subs 1 and 4), 21 and 23 (sub 1) and 1006 (sub 0)
            // push for those subs only; its module answers them.
            Title::ButterflySeeker | Title::ChaosNightmare => {
                matches!(sub, 30..=33 | 110 | 990 | 1009)
            }
            // 言の葉舞い散る夏の風鈴: the handlers that push onto the script
            // stack. 1006 pushes for its sub 0 only; its module answers it.
            // The same in 缶詰少女ノ終末世界.
            Title::Kotonatsu | Title::Kanoseka => matches!(sub, 30..=32 | 110 | 990 | 1009),
            Title::Kimaten2 => matches!(
                sub,
                20 | 24
                    | 30
                    | 31
                    | 32
                    | 34
                    | 42
                    | 43
                    | 44
                    | 51
                    | 110
                    | 959
                    | 990
                    | 1006
                    | 1009
                    | 1010
            ),
        };
    }
    // Engine calls where the builds differ (see `docs/builds/`).
    if let Some(r) = engine.returns_value(class, sub) {
        return r;
    }
    matches!(
        (class, sub),
        (1, 2)
            | (2, 3)
            | (12, 4)
            | (15..=18, 7)
            | (19, 25)
            | (20, 4)
            | (23, 2)
            | (25, 0)
            | (26, 1)
            | (27, 2)
    )
}

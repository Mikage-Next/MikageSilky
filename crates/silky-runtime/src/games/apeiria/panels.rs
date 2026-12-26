//! Pictures 景の海のアペイリア lays over the scene with its own commands,
//! read from the executable: copies of one picture at fixed spots
//! (`Game.995`), the deduction board (994), the notes and explanation
//! screens (996), the item panel (997), the DNA PC (1014) and the HP
//! gauges (1015). The copies, the explanation screen, the item panel,
//! the DNA PC's window and strand, the deduction board and the gauges
//! move as the executable has them; the notes appear and go at once.

use std::collections::BTreeMap;

use std::sync::Arc;

use silky_format::akb::Image;

/// Kept with the scene so saves keep it.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Panels {
    /// Copies of one picture (995).
    pub swarm: Option<Swarm>,
    /// Picture on the deduction board (994).
    pub board: Option<String>,
    /// The board opening, closing or changing its picture.
    pub board_anim: Option<BoardAnim>,
    /// Page of the notes panel, `k01_0N.akb` (996 subs 0 to 3).
    pub notes: Option<i32>,
    /// Picture of the explanation screen, over `kbg.akb` (996 subs 10 to
    /// 19).
    pub explain: Option<String>,
    /// Its opacity while it fades out (sub 17).
    pub explain_fade: Option<Tween>,
    /// The next picture laid over it as it comes (subs 13, 14) or blinks
    /// (15, 19).
    pub explain_over: Option<(String, Tween)>,
    /// The screen drawn into a layer (sub 18), kept until the background
    /// changes.
    pub explain_kept: Option<String>,
    /// Picture of the item panel (997).
    pub item: Option<String>,
    /// The item panel opening or closing.
    pub item_anim: Option<ItemAnim>,
    /// The HP gauges (1015).
    pub battle: Option<Battle>,
    /// The monitor of the DNA PC over its screen (1014).
    pub monitor: bool,
    /// The Apeiria system window on that screen (1014).
    pub system: bool,
    /// The system window opening or closing.
    pub system_anim: Option<WindowAnim>,
    /// Time its emblem has turned.
    pub system_ms: u64,
    /// The strand of DNA in it (1014 subs 4 and 5).
    pub dna: Option<Dna>,
    /// The list of conclusions drawn into this background (992): cells
    /// of [`CONCLUSIONS_SHEET`], top first.
    pub conclusions: Option<(String, Vec<u8>)>,
    /// A mail header and its text drawn into this background (992 sub
    /// 1): background, cell, text, page.
    pub note: Option<(String, i32, String, i32)>,
    /// The mail list drawn into the background (1016 sub 1): candidates
    /// listed top down, and the one checked.
    pub mail_rows: Option<(Vec<usize>, Option<usize>)>,
    /// The explanation slides (991).
    pub slides: Option<super::slides::Slides>,
    /// What the slides left in the background (991 sub 8), until it
    /// changes.
    pub slides_kept: Option<super::slides::SlideShot>,
    /// What the attack and spell effects drew into this background
    /// (998 kind 14, 1002 subs 0, 1, 4 and 6), in the order drawn.
    pub painted: Vec<Paint>,
    /// What lay in the background when the script put the screen aside
    /// (`Sprite.3` to sprite 7), for it to put back.
    pub set_aside: Option<(Vec<Paint>, BTreeMap<i32, String>)>,
    /// The last picture of a clothes-change movie, laid over the scene
    /// until the script fades it out (999). Not kept in saves.
    #[serde(skip)]
    pub movie_cover: Option<MovieCover>,
    /// The message window's opacity while it fades away (`MesWnd.2(0)`)
    /// or back in. Not kept in saves.
    #[serde(skip)]
    pub window_fade: Option<Tween>,
    /// The fade brings the window back in.
    #[serde(skip)]
    pub window_coming: bool,
    /// `MesWnd.2(0)` took the window away and nothing has brought it
    /// back yet.
    #[serde(skip)]
    pub window_away: bool,
    /// The message (text and index) the window is fading in for.
    #[serde(skip)]
    pub window_message: Option<(String, usize)>,
}

/// The layer a clothes-change movie played on (the screen's size, over
/// everything of the scene): it keeps the movie's last picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovieCover {
    pub image: Arc<Image>,
    /// Its opacity while it fades out.
    pub out: Option<Tween>,
}

/// Frames of the movie layer's fade-out.
pub const MOVIE_OUT_FRAMES: i32 = 32;
/// Frames of the message window's fade-out and fade-in.
pub const WINDOW_FADE_FRAMES: i32 = 12;

impl Panels {
    /// A clothes-change movie ended: its last picture stays.
    pub fn cover_with(&mut self, image: Arc<Image>) {
        self.movie_cover = Some(MovieCover { image, out: None });
    }

    /// Starts the layer's fade-out and says how long it takes (ms); 0
    /// with no layer.
    pub fn cover_out(&mut self) -> u64 {
        let Some(c) = &mut self.movie_cover else {
            return 0;
        };
        let t = Tween::once(MOVIE_OUT_FRAMES, 255, 0);
        let ms = t.length_ms();
        c.out = Some(t);
        ms
    }
}

/// Something drawn into the background over its whole screen.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Paint {
    /// The screen in a colour (0xRRGGBB).
    Fill(u32),
    /// A picture of the screen's size.
    Picture(String),
}

impl Panels {
    /// Steps the fades; whether anything on screen changed.
    pub fn advance(&mut self, ms: u64) -> bool {
        let mut moved = false;
        if let Some(s) = &mut self.swarm {
            moved |= s.advance(ms);
        }
        if let Some(s) = &mut self.slides {
            moved |= s.advance(ms);
        }
        if let Some(t) = self.movie_cover.as_mut().and_then(|c| c.out.as_mut()) {
            moved |= t.advance(ms);
        }
        if let Some(t) = &mut self.window_fade {
            moved |= t.advance(ms);
        }
        if let Some(t) = &mut self.explain_fade {
            moved |= t.advance(ms);
        }
        if let Some((_, t)) = &mut self.explain_over {
            moved |= t.advance(ms);
        }
        if let Some(a) = &mut self.item_anim {
            a.ms += ms;
            moved = true;
        }
        if let Some(a) = &mut self.system_anim {
            a.ms += ms;
            moved = true;
        } else if self.system && self.dna.is_none() {
            let step = self.system_ms / SYSTEM_STEP_MS;
            self.system_ms += ms;
            moved |= self.system_ms / SYSTEM_STEP_MS != step;
        }
        if let Some(a) = &mut self.board_anim {
            a.ms += ms;
            moved = true;
        }
        if let Some(d) = &mut self.dna {
            let frame = d.ms / TICK_MS;
            d.ms += ms;
            moved |= d.alpha.advance(ms);
            moved |= d.opacity() > 0 && d.ms / TICK_MS != frame;
        }
        self.settle();
        moved
    }

    /// Ends the fades that the script waits for.
    pub fn finish_waited(&mut self) {
        if let Some(s) = &mut self.swarm {
            s.end_change();
        }
        if let Some(s) = &mut self.slides {
            s.finish();
        }
        if let Some(t) = &mut self.explain_fade {
            t.ms = t.length_ms();
        }
        if let Some((_, t)) = self.explain_over.as_mut().filter(|(_, t)| !t.looped) {
            t.ms = t.length_ms();
        }
        if let Some(a) = &mut self.item_anim {
            a.ms = a.length_ms();
        }
        if let Some(a) = &mut self.system_anim {
            a.ms = a.length_ms();
        }
        if let Some(a) = &mut self.board_anim {
            a.ms = a.length_ms();
        }
        if let Some(d) = &mut self.dna {
            d.alpha.ms = d.alpha.length_ms();
        }
        self.settle();
    }

    /// Ends every change under way, the gauges' too.
    pub fn finish(&mut self) {
        if let Some(b) = &mut self.battle {
            b.finish();
        }
        self.finish_waited();
    }

    /// A picture that came takes the screen's place; a screen that went
    /// is gone.
    fn settle(&mut self) {
        if self.dna.as_ref().is_some_and(Dna::gone) {
            self.dna = None;
            self.system_ms = 0;
        }
        if let Some(a) = self.system_anim.filter(|a| a.done()) {
            if !a.opening {
                self.system = false;
            }
            self.system_anim = None;
        }
        if let Some(a) = self.item_anim.filter(|a| a.done()) {
            if !a.opening {
                self.item = None;
            }
            self.item_anim = None;
        }
        if self.board_anim.as_ref().is_some_and(BoardAnim::done) {
            if self.board_anim.as_ref().map(|a| a.kind) == Some(BoardKind::Close) {
                self.board = None;
            }
            self.board_anim = None;
        }
        if self
            .movie_cover
            .as_ref()
            .is_some_and(|c| c.out.as_ref().is_some_and(Tween::done))
        {
            self.movie_cover = None;
        }
        if self.explain_fade.as_ref().is_some_and(|t| t.done()) {
            self.explain = None;
            self.explain_fade = None;
        }
        let came = |(_, t): &(String, Tween)| !t.looped && t.stopped.is_none() && t.done();
        if self.explain_over.as_ref().is_some_and(came) {
            self.explain = self.explain_over.take().map(|(p, _)| p);
        }
    }

    /// The background changed: what was drawn into the old one goes.
    pub fn background_changed(&mut self) {
        self.explain_kept = None;
        self.slides_kept = None;
        self.mail_rows = None;
        self.set_aside = None;
        self.painted.clear();
    }

    /// Draws into the background; a colour over the whole screen hides
    /// all that was drawn before it.
    pub fn paint(&mut self, paint: Paint) {
        if matches!(paint, Paint::Fill(_)) {
            self.painted.clear();
        }
        self.painted.push(paint);
    }
}

/// Length of a frame of the engine's sprite animation.
pub const TICK_MS: u64 = super::anim::TICK_MS;

/// An opacity changing as the engine's keyframes change it: keys of
/// (wait, frames, from, to), each holding `from` through its wait and
/// then going linearly to `to`, played once or for ever.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Tween {
    pub keys: Vec<(i32, i32, u8, u8)>,
    pub looped: bool,
    /// Time since the start.
    pub ms: u64,
    /// Stopped at this value.
    pub stopped: Option<u8>,
}

impl Tween {
    /// From `from` to `to` over `frames` frames (one at least).
    pub fn once(frames: i32, from: u8, to: u8) -> Self {
        Self {
            keys: vec![(0, frames.max(1), from, to)],
            ..Self::default()
        }
    }

    pub fn looping(keys: Vec<(i32, i32, u8, u8)>) -> Self {
        Self {
            keys,
            looped: true,
            ..Self::default()
        }
    }

    /// Frames of one round.
    fn length(&self) -> u64 {
        self.keys
            .iter()
            .map(|&(w, n, _, _)| (w.max(0) + n.max(1)) as u64)
            .sum()
    }

    pub fn length_ms(&self) -> u64 {
        self.length() * TICK_MS
    }

    pub fn value(&self) -> u8 {
        if let Some(v) = self.stopped {
            return v;
        }
        let len = self.length();
        let mut t = self.ms / TICK_MS;
        if len == 0 {
            return 255;
        }
        if self.looped {
            t %= len;
        } else if t >= len {
            return self.keys.last().map_or(255, |k| k.3);
        }
        for &(w, n, a, b) in &self.keys {
            let (w, n) = (w.max(0) as u64, n.max(1) as u64);
            if t < w + n {
                let f = t.saturating_sub(w) as i32;
                let (a, b) = (a as i32, b as i32);
                return ((b - a) * f / n as i32 + a) as u8;
            }
            t -= w + n;
        }
        255
    }

    pub fn done(&self) -> bool {
        self.stopped.is_some() || !self.looped && self.ms >= self.length_ms()
    }

    /// Steps `ms`; whether the value changed.
    pub fn advance(&mut self, ms: u64) -> bool {
        if self.done() {
            return false;
        }
        let before = self.value();
        self.ms += ms;
        self.value() != before || self.done()
    }

    /// Stops where it is.
    pub fn stop(&mut self) {
        self.stopped = Some(self.value());
    }

    /// Runs every key to its end: it stays at the last key's value.
    pub fn flush(&mut self) {
        self.stopped = Some(self.keys.last().map_or(255, |k| k.3));
    }
}

/// The mail drawn into the background (992 sub 1): a 303 x 88 header
/// cell of [`CONCLUSIONS_SHEET`] (from x = 500, eight a column) at
/// (655, 73), and the text in a 300 x 272 window at (641, 161), pages of
/// 272 pixels. The text is black 14-pixel characters (7 for a narrow
/// one) from (20, 20), lines 16 apart; one that reaches x = 300, 20
/// characters long, is full.
pub const NOTE_CELL: (u32, u32, u32) = (500, 303, 88);
pub const NOTE_CELL_AT: (i32, i32) = (655, 73);
pub const NOTE_AT: (i32, i32) = (641, 161);
pub const NOTE_VIEW: (i32, i32) = (300, 272);
/// A full line in half-width characters.
pub const NOTE_COLUMNS: usize = 40;

/// The conclusions list (992): 250 x 51 cells of this sheet, column
/// `v / 100` and row `v % 100` for a value `v` of the bytes from 1300
/// (Casablanca: `v - 1` in place of `v`; as many as byte 1320 says, the
/// last seven, last first), drawn from (356, 103) down. A value under 100 gets 100 added once drawn, so the next list
/// shows it in the second column.
pub const CONCLUSIONS_SHEET: &str = "dnapcA_mailparts.akb";
pub const CONCLUSIONS_AT: (i32, i32) = (356, 103);
pub const CONCLUSION_CELL: (u32, u32) = (250, 51);
pub const CONCLUSIONS_BYTES: usize = 1300;
pub const CONCLUSIONS_COUNT: usize = 1320;

/// The DNA PC's screen, drawn into the background layer, and the monitor
/// laid over it.
pub const MONITOR_SCREEN: &str = "dnapc_alphaB_bg.akb";
pub const MONITOR: &str = "dnapc_alphaA_bg.akb";
/// The system window: pieces of `apeirasystem.akb` (source left, top,
/// width, height, then the place in the window), the window at (305, 37).
pub const SYSTEM_SHEET: &str = "apeirasystem.akb";
pub const SYSTEM_AT: (i32, i32) = (305, 37);
pub const SYSTEM_PARTS: [((u32, u32, u32, u32), (i32, i32)); 3] = [
    ((0, 430, 670, 430), (0, 0)),
    ((1180, 430, 75, 87), (301, 281)),
    ((670, 760, 360, 16), (268, 368)),
];

/// The emblem in the window, the second of [`SYSTEM_PARTS`], turns by a cell
/// of its column of four at this step.
pub const SYSTEM_STEP_MS: u64 = 100;
pub const SYSTEM_EMBLEM: usize = 1;

/// The cell of a picture that turns over `cells` cells, one each `step`:
/// the first step draws the first cell once more.
pub fn turning(ms: u64, step: u64, cells: u64) -> u32 {
    ((ms / step).saturating_sub(1) % cells) as u32
}

/// Copies of a 512 x 512 picture, each at its spot for the count, scaled
/// about its centre.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Swarm {
    pub picture: String,
    /// Size in percent.
    pub size: i32,
    /// Opacity of each copy once shown.
    pub alpha: u8,
    /// Which copies are shown.
    pub shown: Vec<bool>,
    /// Opacity and size in percent of each copy once shown, where a
    /// movement has left it; `alpha` and `size` otherwise.
    pub alphas: Vec<u8>,
    pub sizes: Vec<i32>,
    /// Copies coming or going (subs 1 and 2).
    pub change: Option<SwarmChange>,
    /// Copies moving (subs 4, 5, 6 and 8).
    pub motion: Option<SwarmMotion>,
}

/// The black smoke of sub 4, its place, and the swing and step (degrees
/// a row) of its waver.
pub const SMOKE: &str = "ch08_02_03.akb";
pub const SMOKE_AT: (i32, i32) = (384, 104);
pub const SMOKE_WAVER: (f32, f32) = (64.0, 1.0);

/// Size in percent that a jump (sub 5), a hop (sub 6 and 7) and the two
/// halves of a burst (sub 8) reach.
const JUMP_SIZE: i32 = 200;
const HOP_SIZE: i32 = 120;
const BURST_SIZE: (i32, i32) = (200, 300);
/// How high a hop goes, and the frames between one copy and the next.
const HOP_HEIGHT: i32 = 224;
const STAGGER: i32 = 10;

/// How a copy looks: opacity, size in percent, and how far down from its
/// spot it is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SwarmLook {
    pub alpha: u8,
    pub size: i32,
    pub dy: i32,
}

/// Frames to wait, holding what there was, then frames from one look to
/// another.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SwarmKey {
    pub wait: i32,
    pub frames: i32,
    pub from: SwarmLook,
    pub to: SwarmLook,
}

/// The keys of the moving copies, while the script waits.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SwarmMotion {
    /// Copy, its look at the start, and its keys.
    pub tracks: Vec<(usize, SwarmLook, Vec<SwarmKey>)>,
    /// Opacity of the smoke (sub 4).
    pub smoke: Option<Tween>,
    /// Time since the start.
    pub ms: u64,
}

impl SwarmMotion {
    fn frames(keys: &[SwarmKey]) -> u64 {
        keys.iter().map(|k| (k.wait + k.frames) as u64).sum()
    }

    pub fn length_ms(&self) -> u64 {
        let copies = self.tracks.iter().map(|t| Self::frames(&t.2)).max();
        let smoke = self.smoke.as_ref().map_or(0, Tween::length_ms);
        (copies.unwrap_or(0) * TICK_MS).max(smoke)
    }

    /// How copy `i` looks now, if it is one of the moving ones.
    pub fn look(&self, i: usize) -> Option<SwarmLook> {
        let (_, start, keys) = self.tracks.iter().find(|t| t.0 == i)?;
        let mut look = *start;
        let mut t = (self.ms / TICK_MS) as i32;
        for k in keys {
            if t < k.wait {
                break;
            }
            t -= k.wait;
            if t < k.frames {
                let mix = |a: i32, b: i32| a + (b - a) * t / k.frames;
                return Some(SwarmLook {
                    alpha: mix(k.from.alpha.into(), k.to.alpha.into()) as u8,
                    size: mix(k.from.size, k.to.size),
                    dy: mix(k.from.dy, k.to.dy),
                });
            }
            t -= k.frames;
            look = k.to;
        }
        Some(look)
    }
}

/// Copies `from` to `to` (exclusive) fading in from nothing to the
/// swarm's opacity, or out to nothing, while the script waits. With
/// `ripple` the first of them wavers row by row as it goes
/// (`CRasterAnime` modes 1 and 2): coming, from 256 pixels and 20
/// degrees a row down to nothing and 1 degree; going, the other way.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SwarmChange {
    pub from: usize,
    pub to: usize,
    pub coming: bool,
    pub ripple: bool,
    pub alpha: Tween,
}

impl SwarmChange {
    /// Swing and step (degrees a row) of the ripple, and its phase.
    pub fn ripple(&self) -> Option<(f32, f32, f32)> {
        if !self.ripple {
            return None;
        }
        let n = self.alpha.length().max(1) as f32;
        let f = (self.alpha.ms / TICK_MS).clamp(1, n as u64) as f32;
        Some(if self.coming {
            (256.0 * (1.0 - f / n), 20.0 - 19.0 * f / n, f)
        } else {
            (256.0 * f / n, 19.0 * f / n + 1.0, f)
        })
    }
}

/// The deduction board: 1016 x 424 at (132, 15).
pub const BOARD_AT: (i32, i32) = (132, 15);
/// The marker that zooms onto a spot of the board (sub 5).
pub const BOARD_MARKER: &str = "d00_00.akb";
/// The rule picture the board wipes in through in Casablanca.
pub const BOARD_RULE: u32 = 1;

/// What the board does while the script waits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BoardKind {
    /// Opens from a line in the middle to its full height (sub 2).
    #[default]
    Open,
    /// Closes to a line in the middle (sub 3).
    Close,
    /// The new picture fades in over the old (sub 4, Apeiria).
    Fade,
    /// The new picture wipes in over the old through this rule (sub 4,
    /// Casablanca).
    Wipe(u32),
    /// A marker zooms from double size onto this spot while the new
    /// picture is already there (sub 5).
    Marker(i32, i32),
}

/// The deduction board opening, closing or changing its picture: 24
/// frames, or 12 for the marker.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BoardAnim {
    pub kind: BoardKind,
    /// The picture it changes from (fade, wipe).
    pub from: Option<String>,
    /// Time since the start.
    pub ms: u64,
}

impl BoardAnim {
    pub fn frames(&self) -> u64 {
        match self.kind {
            BoardKind::Marker(..) => 12,
            _ => 24,
        }
    }

    pub fn length_ms(&self) -> u64 {
        self.frames() * TICK_MS
    }

    pub fn done(&self) -> bool {
        self.ms >= self.length_ms()
    }

    /// How far it is, 0 to 1, by whole frames.
    pub fn progress(&self) -> f32 {
        (self.ms / TICK_MS).min(self.frames()) as f32 / self.frames() as f32
    }

    /// The rule wipe's level now, 0 to 512 (Casablanca's new picture,
    /// flags 0x102: the sprite wipe step, see
    /// [`super::mail::wipe_level`]).
    pub fn level(&self) -> f32 {
        let n = self.frames();
        super::mail::wipe_level((self.ms / TICK_MS).min(n), n as i32)
    }

    /// Height factor of the board now (open, close).
    pub fn height(&self) -> f32 {
        match self.kind {
            BoardKind::Open => self.progress(),
            BoardKind::Close => 1.0 - self.progress(),
            _ => 1.0,
        }
    }

    /// Opacity of the new picture now (fade).
    pub fn alpha(&self) -> u8 {
        (255.0 * self.progress()) as u8
    }

    /// Size factor of the marker now: double, going to its own size.
    pub fn marker_scale(&self) -> f32 {
        2.0 - self.progress()
    }
}

impl Panels {
    fn board_start(&mut self, kind: BoardKind, from: Option<String>) -> u64 {
        let a = BoardAnim { kind, from, ms: 0 };
        let ms = a.length_ms();
        self.board_anim = Some(a);
        ms
    }

    /// Sub 2: the board opens with this picture. Returns how long the
    /// script waits (ms).
    pub fn board_open(&mut self, file: String) -> u64 {
        self.board = Some(file);
        self.board_start(BoardKind::Open, None)
    }

    /// Sub 3: the board closes (nothing if there is none).
    pub fn board_close(&mut self) -> u64 {
        if self.board.is_none() {
            return 0;
        }
        self.board_start(BoardKind::Close, None)
    }

    /// Sub 4: a new picture comes over the old one, fading in
    /// (Apeiria) or wiping in through rule 1 (Casablanca).
    pub fn board_change(&mut self, file: String, casablanca: bool) -> u64 {
        let kind = if casablanca {
            BoardKind::Wipe(BOARD_RULE)
        } else {
            BoardKind::Fade
        };
        let from = self.board.replace(file);
        self.board_start(kind, from)
    }

    /// Sub 5: a new picture, and a marker zooming onto (x, y).
    pub fn board_marker(&mut self, at: (i32, i32), file: String) -> u64 {
        self.board = Some(file);
        self.board_start(BoardKind::Marker(at.0, at.1), None)
    }

    /// Subs 0 and 1: no board.
    pub fn board_clear(&mut self) {
        self.board = None;
        self.board_anim = None;
    }
}
/// The notes panel: 958 x 538 at (145, 0).
pub const NOTES_AT: (i32, i32) = (145, 0);
/// The explanation screen's frame, drawn under its picture.
pub const EXPLAIN_FRAME: &str = "kbg.akb";
/// The item panel's bottom edge; it sits at the left edge.
pub const ITEM_BOTTOM: i32 = 495;

/// The DNA PC's system window opening (its height growing from nothing)
/// or closing (going to nothing) about its middle over 16 frames, while
/// the script waits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct WindowAnim {
    pub opening: bool,
    /// Time since the start.
    pub ms: u64,
}

impl WindowAnim {
    pub const FRAMES: u64 = 16;

    pub fn new(opening: bool) -> Self {
        Self { opening, ms: 0 }
    }

    pub fn length_ms(&self) -> u64 {
        Self::FRAMES * TICK_MS
    }

    pub fn done(&self) -> bool {
        self.ms >= self.length_ms()
    }

    /// Height factor now.
    pub fn height(&self) -> f32 {
        let f = (self.ms / TICK_MS).min(Self::FRAMES) as f32 / Self::FRAMES as f32;
        if self.opening {
            f
        } else {
            1.0 - f
        }
    }
}

/// Middle of the system window, about which it opens and closes.
pub const SYSTEM_MIDDLE: f32 = (SYSTEM_AT.1 + 215) as f32;

/// The strand of DNA turning in the system window (1014 sub 4): a red
/// and a blue 16 x 430 line, their rows moved sideways along a sine
/// wave 85 pixels wide, half a degree a row, the wave going on 2
/// degrees a frame, the blue half a turn behind. Over the top half the
/// blue line lies over the red, over the bottom half the red over the
/// blue. It comes in over 16 frames and goes over 16 (sub 5) while the
/// script waits; the window shows only its background meanwhile.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Dna {
    /// Time since it was set up.
    pub ms: u64,
    /// Its opacity.
    pub alpha: Tween,
    /// Fading out, to go once faded.
    pub leaving: bool,
}

impl Dna {
    pub const LINES: [&'static str; 2] = ["RedLine.akb", "BlueLine.akb"];
    /// Place of the lines in the system window, and the rows drawn.
    pub const AT: (i32, i32) = (330, 15);
    pub const ROWS: u32 = 400;
    pub const AMP: f64 = 85.0;
    pub const FADE_FRAMES: i32 = 16;

    /// Set up, still hidden.
    pub fn new() -> Self {
        Self {
            alpha: Tween {
                stopped: Some(0),
                ..Tween::default()
            },
            ..Self::default()
        }
    }

    /// Wave angle of line `i` now, in degrees.
    pub fn phase(&self, i: usize) -> f64 {
        let frame = self.ms / TICK_MS + 1;
        (frame * 2 % 360) as f64 + 180.0 * i as f64
    }

    /// How far row `row` of line `i` moves sideways.
    pub fn shift(&self, i: usize, row: u32) -> i32 {
        let a = self.phase(i) + 0.5 * (row + 1) as f64;
        ((a * 3.141592 / 180.0).sin() * Self::AMP) as i32
    }

    /// Lines and rows in the order drawn: (line, first row, end row).
    pub fn order() -> [(usize, u32, u32); 4] {
        let half = Self::ROWS / 2;
        [
            (0, 0, half),
            (1, 0, half),
            (1, half, Self::ROWS),
            (0, half, Self::ROWS),
        ]
    }

    pub fn opacity(&self) -> u8 {
        self.alpha.value()
    }

    /// Whether it has faded out.
    pub fn gone(&self) -> bool {
        self.leaving && self.alpha.done()
    }

    /// Fades it to `to` over [`Self::FADE_FRAMES`]; how long the script
    /// waits. A fade still running ends at `to` at once instead.
    pub fn fade(&mut self, to: u8) -> u64 {
        self.leaving = to == 0;
        if !self.alpha.done() {
            self.alpha.stopped = Some(to);
            return 0;
        }
        self.alpha = Tween::once(Self::FADE_FRAMES, 255 - to, to);
        self.alpha.length_ms()
    }
}

/// The item panel opening like a screen switched on, about its middle:
/// a line 1 % high grows to its width over 8 frames, then to its height
/// over 4; or closing, its height going to nothing over 12. The script
/// waits for either.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ItemAnim {
    pub opening: bool,
    /// Time since the start.
    pub ms: u64,
}

impl ItemAnim {
    pub const FRAMES: u64 = 12;

    pub fn new(opening: bool) -> Self {
        Self { opening, ms: 0 }
    }

    pub fn length_ms(&self) -> u64 {
        Self::FRAMES * TICK_MS
    }

    pub fn done(&self) -> bool {
        self.ms >= self.length_ms()
    }

    /// Width and height factors now.
    pub fn scale(&self) -> (f32, f32) {
        let f = (self.ms / TICK_MS).min(Self::FRAMES) as f32;
        match self.opening {
            true if f < 8.0 => (f / 8.0, 0.01 * f / 8.0),
            true => (1.0, 0.01 + 0.99 * (f - 8.0) / 4.0),
            false => (1.0, 1.0 - f / 12.0),
        }
    }
}

/// Top left of each copy by count (tables of 256 bytes
/// for each of 1, 2, 4, 8, 16 and 32 copies; any other count takes the
/// table of 32).
const SPOTS_1: [(i32, i32); 1] = [(384, 104)];
const SPOTS_2: [(i32, i32); 2] = [(128, 104), (640, 104)];
const SPOTS_4: [(i32, i32); 4] = [(551, 104), (219, 104), (0, -66), (768, -66)];
const SPOTS_8: [(i32, i32); 8] = [
    (551, 104),
    (219, 104),
    (0, -66),
    (768, -66),
    (531, -116),
    (239, -66),
    (0, 124),
    (768, 124),
];
const SPOTS_16: [(i32, i32); 16] = [
    (521, 104),
    (249, 104),
    (40, -116),
    (728, -136),
    (501, -116),
    (269, -116),
    (0, 124),
    (768, 124),
    (581, 284),
    (149, 284),
    (-170, -116),
    (938, -126),
    (640, -6),
    (389, 4),
    (-150, 254),
    (928, 254),
];
const SPOTS_32: [(i32, i32); 32] = [
    (552, -37),
    (113, 2),
    (40, -196),
    (728, -216),
    (501, -196),
    (269, -196),
    (-50, -6),
    (747, -43),
    (390, -38),
    (-33, 153),
    (-170, -196),
    (938, -206),
    (946, -23),
    (-211, -13),
    (-220, 174),
    (974, 151),
    (825, 102),
    (277, 78),
    (341, 257),
    (531, 119),
    (701, 104),
    (640, 332),
    (529, 436),
    (157, 157),
    (-210, -126),
    (978, 343),
    (833, 275),
    (814, 436),
    (94, 311),
    (-40, 384),
    (372, 417),
    (183, 446),
];

/// The spots for `count` copies.
pub fn spots(count: usize) -> &'static [(i32, i32)] {
    match count {
        1 => &SPOTS_1,
        2 => &SPOTS_2,
        4 => &SPOTS_4,
        8 => &SPOTS_8,
        16 => &SPOTS_16,
        _ => &SPOTS_32,
    }
}

impl Swarm {
    /// `count` hidden copies of `picture`.
    pub fn new(picture: String, count: i32, size: i32, alpha: i32) -> Self {
        Swarm {
            picture,
            size,
            alpha: alpha.clamp(0, 255) as u8,
            shown: vec![false; count.clamp(0, 32) as usize],
            alphas: Vec::new(),
            sizes: Vec::new(),
            change: None,
            motion: None,
        }
    }

    /// Opacity and size of copy `i` as it stands.
    pub fn still(&self, i: usize) -> SwarmLook {
        SwarmLook {
            alpha: self.alphas.get(i).copied().unwrap_or(self.alpha),
            size: self.sizes.get(i).copied().unwrap_or(self.size),
            dy: 0,
        }
    }

    fn leave(&mut self, i: usize, alpha: u8, size: i32) {
        let n = self.shown.len();
        self.alphas.resize(n, self.alpha);
        self.sizes.resize(n, self.size);
        self.alphas[i] = alpha;
        self.sizes[i] = size;
    }

    /// Where copy `i` starts a movement from: a hidden one is clear.
    fn start(&self, i: usize) -> SwarmLook {
        let mut look = self.still(i);
        if !self.shown[i] {
            look.alpha = 0;
        }
        look
    }

    fn begin(
        &mut self,
        tracks: Vec<(usize, SwarmLook, Vec<SwarmKey>)>,
        smoke: Option<Tween>,
    ) -> u64 {
        let motion = SwarmMotion {
            tracks,
            smoke,
            ms: 0,
        };
        let ms = motion.length_ms();
        if ms > 0 {
            self.motion = Some(motion);
        }
        ms
    }

    /// Sub 4: black smoke comes and goes over 256 frames while the first
    /// copy fades in from the 32nd for 256; the time the script waits.
    pub fn smoke(&mut self) -> u64 {
        self.end_change();
        if self.shown.is_empty() {
            return 0;
        }
        let start = self.start(0);
        let key = SwarmKey {
            wait: 32,
            frames: 256,
            from: SwarmLook { alpha: 0, ..start },
            to: SwarmLook {
                alpha: 255,
                ..start
            },
        };
        let smoke = Tween {
            keys: vec![(0, 128, 0, 128), (0, 128, 128, 0)],
            ..Tween::default()
        };
        self.begin(vec![(0, start, vec![key])], Some(smoke))
    }

    /// Sub 5: copy `i`, if shown, swells to double size over 12 frames,
    /// holds 2 and shrinks back over 12.
    pub fn jump(&mut self, i: i32) -> u64 {
        self.end_change();
        let i = i as usize;
        if self.shown.get(i) != Some(&true) {
            return 0;
        }
        let start = self.still(i);
        let big = SwarmLook {
            size: JUMP_SIZE,
            ..start
        };
        let keys = vec![
            SwarmKey {
                wait: 0,
                frames: 12,
                from: start,
                to: big,
            },
            SwarmKey {
                wait: 2,
                frames: 12,
                from: big,
                to: start,
            },
        ];
        self.begin(vec![(i, start, keys)], None)
    }

    /// Sub 6: the shown copies hop one after another, 10 frames apart: up
    /// in 4 frames, growing to 1.2, and after 2 down in 4.
    pub fn hop(&mut self) -> u64 {
        self.end_change();
        let shown = (0..self.shown.len()).filter(|&i| self.shown[i]);
        let tracks = shown
            .enumerate()
            .map(|(n, i)| {
                let start = self.still(i);
                let up = SwarmLook {
                    size: HOP_SIZE,
                    dy: -HOP_HEIGHT,
                    ..start
                };
                let keys = vec![
                    SwarmKey {
                        wait: n as i32 * STAGGER,
                        frames: 4,
                        from: start,
                        to: up,
                    },
                    SwarmKey {
                        wait: 2,
                        frames: 4,
                        from: up,
                        to: SwarmLook { dy: 0, ..up },
                    },
                ];
                (i, start, keys)
            })
            .collect();
        self.begin(tracks, None)
    }

    /// Sub 7: every copy takes the size of a hop at once.
    pub fn enlarge(&mut self) {
        self.end_change();
        for i in 0..self.shown.len() {
            self.leave(i, self.still(i).alpha, HOP_SIZE);
        }
    }

    /// Sub 8: every copy, 10 frames apart, comes up from clear while
    /// swelling to double size over 8 frames, and after 2 goes clear
    /// while swelling to triple over 4.
    pub fn burst(&mut self) -> u64 {
        self.end_change();
        let tracks = (0..self.shown.len())
            .map(|i| {
                let start = self.start(i);
                let full = SwarmLook {
                    alpha: 255,
                    size: BURST_SIZE.0,
                    dy: 0,
                };
                let keys = vec![
                    SwarmKey {
                        wait: i as i32 * STAGGER,
                        frames: 8,
                        from: SwarmLook { alpha: 0, ..start },
                        to: full,
                    },
                    SwarmKey {
                        wait: 2,
                        frames: 4,
                        from: full,
                        to: SwarmLook {
                            alpha: 0,
                            size: BURST_SIZE.1,
                            dy: 0,
                        },
                    },
                ];
                (i, start, keys)
            })
            .collect();
        self.begin(tracks, None)
    }

    /// Starts copies `from` to `to` coming (or going) over `frames`
    /// frames; the time the script waits.
    pub fn change(&mut self, from: i32, to: i32, coming: bool, frames: i32, ripple: bool) -> u64 {
        self.end_change();
        let (from, to) = self.range(from, to);
        let alpha = if coming {
            Tween::once(frames, 0, self.alpha)
        } else {
            Tween::once(frames, self.alpha, 0)
        };
        let ms = alpha.length_ms();
        self.change = Some(SwarmChange {
            from,
            to,
            coming,
            ripple,
            alpha,
        });
        ms
    }

    /// Ends a change or a movement at once.
    pub fn end_change(&mut self) {
        if let Some(c) = self.change.take() {
            for i in c.from..c.to {
                self.shown[i] = c.coming;
                if c.coming {
                    self.leave(i, self.alpha, self.still(i).size);
                }
            }
        }
        for (i, _, keys) in self.motion.take().map_or_else(Vec::new, |m| m.tracks) {
            if let Some(k) = keys.last() {
                self.shown[i] = true;
                self.leave(i, k.to.alpha, k.to.size);
            }
        }
    }

    /// Steps the change or movement; whether anything moved.
    pub fn advance(&mut self, ms: u64) -> bool {
        if let Some(m) = &mut self.motion {
            m.ms += ms;
            if let Some(t) = &mut m.smoke {
                t.advance(ms);
            }
            if m.ms >= m.length_ms() {
                self.end_change();
            }
            return true;
        }
        let Some(c) = &mut self.change else {
            return false;
        };
        let moved = c.alpha.advance(ms) || c.ripple;
        if c.alpha.done() {
            self.end_change();
        }
        moved
    }

    fn range(&self, from: i32, to: i32) -> (usize, usize) {
        let n = self.shown.len() as i32;
        let from = if from < 0 { 0 } else { from.min(n) };
        let to = if to < 0 { n } else { to.min(n) };
        (from as usize, to.max(from) as usize)
    }

    /// Shows or hides copies `from` to `to` (exclusive); -1 means from the
    /// first or to the last.
    pub fn set(&mut self, from: i32, to: i32, shown: bool) {
        let (from, to) = self.range(from, to);
        for s in &mut self.shown[from..to] {
            *s = shown;
        }
    }
}

/// `img` with its alpha scaled by `alpha`.
pub fn faded(img: &Image, alpha: u8) -> Arc<Image> {
    let mut rgba = img.rgba.clone();
    for px in rgba.chunks_exact_mut(4) {
        px[3] = (px[3] as u32 * alpha as u32 / 255) as u8;
    }
    Arc::new(Image {
        width: img.width,
        height: img.height,
        rgba,
    })
}

/// The HP gauges of the battles (`Game.1015`):
/// Reiichi's at the top, then Apeiria, Miu, Mashiro and Kuon, cut from
/// `hp.akb`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Battle {
    /// HP of each gauge, out of 100.
    pub hp: [i32; 5],
    /// Which gauges have slid in.
    pub shown: [bool; 5],
    /// Steps queued with sub 4: (kind, gauge, value); kind 0 slides a gauge
    /// in, 1 out, 2 moves its HP to the value, 3 waits that long. The first
    /// starts once its gauge has nothing else to do; sub 9 ends them all.
    pub queue: Vec<(i32, i32, i32)>,
    /// HP changing over time (sub 6), until done or stopped (sub 7).
    pub drains: Vec<Drain>,
    /// Gauges sliding: their left edge going from one x to another.
    pub slides: [Option<Slide>; 5],
    /// HP going from one value to another (sub 3).
    pub hp_moves: [Option<Slide>; 5],
    /// Gauges shaking as their HP drops: how hard (0 to 2) and the
    /// frame.
    pub shakes: [Option<(usize, i32)>; 5],
    /// Until when a queued step has a gauge wait.
    pub waits: [Option<u64>; 5],
    /// Frame of the clock last stepped.
    pub frame: Option<u64>,
}

/// A value going linearly from `from` to `to` over `frames` frames, one
/// step a frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Slide {
    pub from: i32,
    pub to: i32,
    pub frames: i32,
    /// Frames stepped.
    pub done: i32,
}

impl Slide {
    pub fn new(from: i32, to: i32, frames: i32) -> Self {
        Self {
            from,
            to,
            frames: frames.max(1),
            done: 0,
        }
    }

    pub fn value(&self) -> i32 {
        (self.to - self.from) * self.done.min(self.frames) / self.frames + self.from
    }

    pub fn over(&self) -> bool {
        self.done > self.frames
    }
}

/// Left edge of a gauge slid in, and out of view.
pub const GAUGE_IN: i32 = 8;
pub const GAUGE_OUT: i32 = -424;
/// Frames of a slide (subs 1 and 2) and of an HP move (sub 3).
pub const SLIDE_FRAMES: i32 = 16;
/// Frames of a queued slide.
const QUEUED_SLIDE_FRAMES: i32 = 12;
pub const HP_FRAMES: i32 = 128;
/// A gauge whose HP drops shakes for 16 frames, going round these four
/// offsets: by 2 pixels for a drop up to 20, 8 up to 40, 16 above.
pub const SHAKE_FRAMES: i32 = 16;
const SHAKES: [[(i32, i32); 4]; 3] = [
    [(2, 0), (0, 2), (-2, 0), (0, -2)],
    [(8, 0), (0, 8), (-8, 0), (0, -8)],
    [(16, 0), (0, 16), (-16, 0), (0, -16)],
];

/// One HP change over time (`Game.1015` sub 6), read from the
/// executable: every `interval` milliseconds the gauge's HP moves by
/// `delta` (kept between 1 and 100), `count` times; it ends early once
/// the HP is 1.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Drain {
    pub id: i32,
    pub gauge: usize,
    pub delta: i32,
    pub count: i32,
    pub interval: u64,
    pub done: i32,
    /// Clock time of the next step; set at the first frame.
    pub next: Option<u64>,
}

impl Default for Battle {
    fn default() -> Self {
        Battle {
            hp: [100; 5],
            shown: [false; 5],
            queue: Vec::new(),
            drains: Vec::new(),
            slides: [None; 5],
            hp_moves: [None; 5],
            shakes: [None; 5],
            waits: [None; 5],
            frame: None,
        }
    }
}

/// A gauge's place in `hp.akb` and on screen.
pub struct Gauge {
    /// Frame: source top left and size; the screen top left once slid in.
    pub frame: (u32, u32, u32, u32),
    pub at: (i32, i32),
    /// Bar: source top left (the empty bar lies under it) and size, and
    /// its top left in the frame.
    pub bar: (u32, u32, u32, u32),
    pub bar_at: (i32, i32),
    /// Where the skull goes in the frame at 0 HP.
    pub skull_at: (i32, i32),
}

/// The skull at 0 HP: 33 x 36 at (254, 53) of `hp.akb`.
pub const SKULL: (u32, u32, u32, u32) = (254, 53, 33, 36);

impl Battle {
    /// Runs the HP changes due by clock time `now`; true when an HP
    /// changed.
    pub fn advance(&mut self, now: u64) -> bool {
        let mut changed = false;
        let hp = &mut self.hp;
        self.drains.retain_mut(|d| {
            let next = *d.next.get_or_insert(now + d.interval);
            if now < next {
                return true;
            }
            let h = &mut hp[d.gauge.min(4)];
            *h = (*h + d.delta).clamp(1, 100);
            changed = true;
            if *h != 1 && d.done < d.count {
                d.done += 1;
                d.next = Some(now + d.interval);
                true
            } else {
                false
            }
        });
        changed
    }

    /// Gauge `i` (0 to 4).
    pub fn gauge(i: usize) -> Gauge {
        if i == 0 {
            Gauge {
                frame: (0, 0, 416, 53),
                at: (8, 8),
                bar: (0, 217, 297, 34),
                bar_at: (88, 8),
                skull_at: (220, 7),
            }
        } else {
            let i = i as u32;
            Gauge {
                frame: (0, 41 * i + 11, 254, 41),
                at: (8, 41 * i as i32 + 20),
                bar: (0, 285, 160, 22),
                bar_at: (88, 10),
                skull_at: (152, 3),
            }
        }
    }

    /// The colour set's column in `hp.akb` for `hp`: green from
    /// half, orange from a tenth, red below.
    pub fn column(hp: i32) -> u32 {
        let f = hp as f32 / 100.0;
        if f >= 0.5 {
            0
        } else if f >= 0.1 {
            416
        } else {
            832
        }
    }

    /// Width of the coloured bar out of `width` for `hp`; at least 1 while
    /// any is left.
    pub fn filled(width: u32, hp: i32) -> u32 {
        let f = hp.max(0) as f32 / 100.0;
        let w = (((width as f32 - 7.0) * f * 10.0 + 5.0) / 10.0) as i32;
        if hp == 0 {
            0
        } else {
            w.max(1) as u32
        }
    }

    /// Left edge of gauge `i` now, if it is in view.
    pub fn x(&self, i: usize) -> Option<i32> {
        match (self.slides[i], self.shown[i]) {
            (Some(s), _) => Some(s.value()),
            (None, true) => Some(GAUGE_IN),
            (None, false) => None,
        }
    }

    /// Slides gauge `i` in or out over [`SLIDE_FRAMES`] frames from where
    /// it is; a slide in drops the queued slides out of it, a slide out
    /// the whole queue.
    pub fn slide(&mut self, i: usize, coming: bool) {
        let from = self.x(i).unwrap_or(GAUGE_OUT);
        let to = if coming { GAUGE_IN } else { GAUGE_OUT };
        if coming {
            self.queue.retain(|&(k, g, _)| !(k == 1 && g == i as i32));
        } else {
            self.queue.clear();
        }
        self.slides[i] = Some(Slide::new(from, to, SLIDE_FRAMES));
        self.shown[i] = true;
    }

    /// Whether gauge `i` slides, shakes, waits or changes its HP now.
    fn busy(&self, i: usize) -> bool {
        self.slides[i].is_some()
            || self.hp_moves[i].is_some()
            || self.shakes[i].is_some()
            || self.waits[i].is_some()
    }

    /// Starts the first queued step at clock time `now` if its gauge is
    /// free.
    fn start_queued(&mut self, now: u64) {
        let Some(&(kind, gauge, value)) = self.queue.first() else {
            return;
        };
        let Some(i) = usize::try_from(gauge).ok().filter(|i| *i < 5) else {
            self.queue.remove(0);
            return;
        };
        if self.busy(i) {
            return;
        }
        self.queue.remove(0);
        match kind {
            0 | 1 => {
                let from = self.x(i).unwrap_or(GAUGE_OUT);
                let to = if kind == 0 { GAUGE_IN } else { GAUGE_OUT };
                self.slides[i] = Some(Slide::new(from, to, QUEUED_SLIDE_FRAMES));
                self.shown[i] = true;
            }
            2 => self.start_hp_move(i, value),
            3 => self.waits[i] = Some(now + value.max(0) as u64),
            _ => {}
        }
    }

    /// Moves gauge `i`'s HP to `hp` over [`HP_FRAMES`] frames, dropping
    /// the queued HP moves of it; a drop shakes the gauge.
    pub fn move_hp(&mut self, i: usize, hp: i32) {
        self.queue.retain(|&(k, g, _)| !(k == 2 && g == i as i32));
        self.start_hp_move(i, hp);
    }

    fn start_hp_move(&mut self, i: usize, hp: i32) {
        let drop = self.hp[i] - hp;
        if drop > 0 {
            let kind = if drop > 40 {
                2
            } else if drop > 20 {
                1
            } else {
                0
            };
            self.shakes[i] = Some((kind, 0));
        }
        self.hp_moves[i] = Some(Slide::new(self.hp[i], hp, HP_FRAMES));
    }

    /// How far gauge `i` is shaken now.
    pub fn shake(&self, i: usize) -> (i32, i32) {
        self.shakes[i].map_or((0, 0), |(k, f)| SHAKES[k.min(2)][(f % 4) as usize])
    }

    /// Steps the slides and HP moves once a frame up to clock time `now`;
    /// true when anything moved.
    pub fn step(&mut self, now: u64) -> bool {
        let frame = now / TICK_MS;
        let last = *self.frame.get_or_insert(frame);
        self.frame = Some(frame);
        let mut moved = false;
        for frame in last + 1..=frame {
            let now = frame * TICK_MS;
            self.start_queued(now);
            if self.queue.is_empty() && !(0..5).any(|i| self.busy(i)) {
                break;
            }
            for i in 0..5 {
                if self.waits[i].is_some_and(|until| now >= until) {
                    self.waits[i] = None;
                }
                if let Some((_, f)) = &mut self.shakes[i] {
                    *f += 1;
                    moved = true;
                    if *f >= SHAKE_FRAMES {
                        self.shakes[i] = None;
                    }
                }
                if let Some(s) = &mut self.slides[i] {
                    s.done += 1;
                    moved = true;
                    if s.over() {
                        self.shown[i] = s.to == GAUGE_IN;
                        self.slides[i] = None;
                    }
                }
                if let Some(m) = &mut self.hp_moves[i] {
                    m.done += 1;
                    self.hp[i] = m.value();
                    moved = true;
                    if m.over() {
                        self.hp_moves[i] = None;
                    }
                }
            }
        }
        moved
    }

    /// Ends the slides and HP moves at once.
    pub fn finish(&mut self) {
        for i in 0..5 {
            if let Some(s) = self.slides[i].take() {
                self.shown[i] = s.to == GAUGE_IN;
            }
            if let Some(m) = self.hp_moves[i].take() {
                self.hp[i] = m.to;
            }
            self.shakes[i] = None;
            self.waits[i] = None;
        }
    }

    /// Ends the queued steps at once (sub 9).
    pub fn run(&mut self) {
        if !self.queue.is_empty() {
            self.finish();
        }
        for (kind, i, v) in std::mem::take(&mut self.queue) {
            let Some(i) = usize::try_from(i).ok().filter(|i| *i < 5) else {
                continue;
            };
            match kind {
                0 => self.shown[i] = true,
                1 => self.shown[i] = false,
                2 => self.hp[i] = v,
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod drain_tests {
    use super::*;

    #[test]
    fn queued_steps_run_one_after_the_other() {
        let mut b = Battle::default();
        b.queue = vec![(0, 0, 0), (2, 0, 60), (3, 0, 1000), (1, 0, 0)];
        b.step(0);
        let mut at = |frames: u64| {
            b.step(frames * TICK_MS);
            (b.x(0), b.hp[0], b.queue.len())
        };
        assert_eq!(at(1).2, 3);
        assert_eq!(at(14), (Some(GAUGE_IN), 100, 2));
        assert_eq!(at(143), (Some(GAUGE_IN), 60, 1));
        assert_eq!(at(200), (Some(GAUGE_IN), 60, 1));
        assert_eq!(at(230).0, None);
    }

    #[test]
    fn drains_until_one() {
        let mut b = Battle::default();
        b.hp[0] = 3;
        b.drains.push(Drain {
            gauge: 0,
            delta: -1,
            count: 99,
            interval: 500,
            ..Drain::default()
        });
        assert!(!b.advance(0));
        assert!(b.advance(500));
        assert_eq!(b.hp[0], 2);
        assert!(!b.advance(900));
        assert!(b.advance(1000));
        assert_eq!(b.hp[0], 1);
        assert!(b.drains.is_empty());
    }

    #[test]
    fn a_tween_holds_through_its_wait_then_loops() {
        let mut t = Tween::looping(vec![(0, 1, 255, 255), (2, 4, 255, 0)]);
        let mut seen = vec![t.value()];
        for _ in 0..8 {
            t.advance(TICK_MS);
            seen.push(t.value());
        }
        assert_eq!(seen, [255, 255, 255, 255, 192, 128, 64, 255, 255]);
        t.stop();
        assert!(!t.advance(TICK_MS * 3));
        assert_eq!(t.value(), 255);
    }

    #[test]
    fn copies_fade_in_and_are_shown_at_the_end() {
        let mut s = Swarm::new("x.akb".into(), 4, 100, 128);
        let ms = s.change(-1, 2, true, 10, true);
        assert_eq!(ms, 10 * TICK_MS);
        let c = s.change.as_ref().unwrap();
        assert_eq!((c.from, c.to, c.alpha.value()), (0, 2, 0));
        assert_eq!(c.ripple(), Some((256.0 * 0.9, 18.1, 1.0)));
        s.advance(5 * TICK_MS);
        assert_eq!(s.change.as_ref().unwrap().alpha.value(), 64);
        s.advance(5 * TICK_MS);
        assert!(s.change.is_none());
        assert_eq!(s.shown, [true, true, false, false]);
    }

    #[test]
    fn smoke_leaves_the_first_copy_solid() {
        let mut s = Swarm::new("x.akb".into(), 4, 100, 128);
        assert_eq!(s.smoke(), 288 * TICK_MS);
        s.advance(32 * TICK_MS);
        let m = s.motion.as_ref().unwrap();
        assert_eq!(m.look(0).unwrap().alpha, 0);
        assert_eq!(m.smoke.as_ref().unwrap().value(), 32);
        s.advance(128 * TICK_MS);
        assert_eq!(s.motion.as_ref().unwrap().look(0).unwrap().alpha, 127);
        s.end_change();
        assert!(s.motion.is_none());
        assert_eq!(s.shown, [true, false, false, false]);
        assert_eq!((s.still(0).alpha, s.still(1).alpha), (255, 128));
    }

    #[test]
    fn copies_jump_hop_and_burst() {
        let mut s = Swarm::new("x.akb".into(), 4, 100, 128);
        assert_eq!((s.jump(0), s.hop()), (0, 0));
        s.set(1, 3, true);
        assert_eq!(s.jump(1), 26 * TICK_MS);
        s.advance(13 * TICK_MS);
        assert_eq!(s.motion.as_ref().unwrap().look(1).unwrap().size, 200);
        s.advance(13 * TICK_MS);
        assert_eq!((s.motion.is_none(), s.still(1).size), (true, 100));

        assert_eq!(s.hop(), 20 * TICK_MS);
        s.advance(4 * TICK_MS);
        let m = s.motion.as_ref().unwrap();
        assert_eq!(m.look(1).unwrap().dy, -224);
        assert_eq!(m.look(2).unwrap().dy, 0);
        s.end_change();
        assert_eq!((s.still(1).size, s.still(0).size), (120, 100));

        assert_eq!(s.burst(), 44 * TICK_MS);
        s.advance(44 * TICK_MS);
        assert!(s.motion.is_none());
        assert_eq!(s.shown, [true; 4]);
        assert_eq!((s.still(3).alpha, s.still(3).size), (0, 300));
    }

    #[test]
    fn a_new_explanation_takes_the_old_ones_place() {
        let mut p = Panels {
            explain: Some("a.akb".into()),
            explain_over: Some(("b.akb".into(), Tween::once(12, 0, 255))),
            ..Panels::default()
        };
        p.advance(6 * TICK_MS);
        assert_eq!(p.explain.as_deref(), Some("a.akb"));
        p.finish();
        assert_eq!(p.explain.as_deref(), Some("b.akb"));
        assert!(p.explain_over.is_none());
    }

    #[test]
    fn dna_turns_comes_and_goes() {
        let mut d = Dna::new();
        assert_eq!(d.opacity(), 0);
        assert!(!d.gone());
        // First frame: 2 degrees, the blue half a turn on.
        assert_eq!(d.phase(0), 2.0);
        assert_eq!(d.phase(1), 182.0);
        // Row 179 of red: sin(92) * 85.
        assert_eq!(d.shift(0, 179), 84);
        assert_eq!(d.shift(1, 179), -84);
        let mut p = Panels {
            dna: Some(d),
            ..Panels::default()
        };
        assert_eq!(p.dna.as_mut().unwrap().fade(255), 16 * TICK_MS);
        p.advance(8 * TICK_MS);
        assert_eq!(p.dna.as_ref().unwrap().opacity(), 127);
        p.finish();
        assert_eq!(p.dna.as_ref().unwrap().opacity(), 255);
        assert_eq!(p.dna.as_mut().unwrap().fade(0), 16 * TICK_MS);
        p.advance(8 * TICK_MS);
        // Going again while going: gone at once.
        assert_eq!(p.dna.as_mut().unwrap().fade(0), 0);
        p.advance(0);
        assert!(p.dna.is_none());
    }

    #[test]
    fn board_opens_and_closes_about_its_middle() {
        let mut p = Panels::default();
        // Nothing to close.
        assert_eq!(p.board_close(), 0);
        assert!(p.board_anim.is_none());
        assert_eq!(p.board_open("a.akb".into()), 24 * TICK_MS);
        let a = p.board_anim.as_ref().unwrap();
        assert_eq!((a.kind, a.height()), (BoardKind::Open, 0.0));
        p.advance(6 * TICK_MS);
        assert_eq!(p.board_anim.as_ref().unwrap().height(), 0.25);
        p.advance(18 * TICK_MS);
        assert!(p.board_anim.is_none());
        assert_eq!(p.board.as_deref(), Some("a.akb"));
        assert_eq!(p.board_close(), 24 * TICK_MS);
        p.advance(12 * TICK_MS);
        assert_eq!(p.board_anim.as_ref().unwrap().height(), 0.5);
        assert_eq!(p.board.as_deref(), Some("a.akb"));
        p.finish();
        assert!(p.board.is_none() && p.board_anim.is_none());
    }

    #[test]
    fn board_picture_fades_in_in_apeiria_and_wipes_in_in_casablanca() {
        for casablanca in [false, true] {
            let mut p = Panels::default();
            p.board_open("a.akb".into());
            p.finish();
            assert_eq!(p.board_change("b.akb".into(), casablanca), 24 * TICK_MS);
            let a = p.board_anim.as_ref().unwrap();
            let kind = if casablanca {
                BoardKind::Wipe(1)
            } else {
                BoardKind::Fade
            };
            assert_eq!(a.kind, kind);
            assert_eq!(a.from.as_deref(), Some("a.akb"));
            assert_eq!((a.alpha(), a.progress()), (0, 0.0));
            // The new picture is the board's at once.
            assert_eq!(p.board.as_deref(), Some("b.akb"));
            p.advance(12 * TICK_MS);
            let a = p.board_anim.as_ref().unwrap();
            assert_eq!((a.alpha(), a.progress()), (127, 0.5));
            p.advance(12 * TICK_MS);
            assert!(p.board_anim.is_none());
            assert_eq!(p.board.as_deref(), Some("b.akb"));
        }
    }

    #[test]
    fn board_marker_zooms_for_12_frames() {
        let mut p = Panels::default();
        assert_eq!(p.board_marker((183, 190), "c.akb".into()), 12 * TICK_MS);
        assert_eq!(p.board.as_deref(), Some("c.akb"));
        assert_eq!(p.board_anim.as_ref().unwrap().marker_scale(), 2.0);
        p.advance(6 * TICK_MS);
        assert_eq!(p.board_anim.as_ref().unwrap().marker_scale(), 1.5);
        p.advance(6 * TICK_MS);
        assert!(p.board_anim.is_none());
        p.board_clear();
        assert!(p.board.is_none());
    }

    #[test]
    fn board_animation_is_kept_with_saves() {
        let mut p = Panels::default();
        p.board_change("a.akb".into(), true);
        let json = serde_json::to_string(&p).unwrap();
        let back: Panels = serde_json::from_str(&json).unwrap();
        assert_eq!(back.board_anim, p.board_anim);
    }
}

#[cfg(test)]
mod paint_tests {
    use super::*;

    #[test]
    fn blanking_the_background_takes_its_pictures() {
        let mut s = crate::scene::Scene::default();
        s.overlays.insert(0, "a.akb".into());
        s.panels.paint(Paint::Picture("b.akb".into()));
        s.set_screen_aside();
        s.blank_background(0);
        assert!(s.overlays.is_empty());
        assert_eq!(s.panels.painted, [Paint::Fill(0)]);
        s.put_screen_back();
        assert_eq!(s.overlays[&0], "a.akb");
        assert_eq!(s.panels.painted, [Paint::Picture("b.akb".into())]);
        s.blank_background(0);
        s.panels.mail_rows = Some((vec![0], None));
        s.panels.background_changed();
        assert!(s.panels.painted.is_empty() && s.panels.mail_rows.is_none());
    }

    #[test]
    fn a_colour_hides_what_was_before_and_a_background_clears_all() {
        let mut p = Panels::default();
        p.paint(Paint::Picture("a.akb".into()));
        p.paint(Paint::Fill(0));
        p.paint(Paint::Picture("b.akb".into()));
        assert_eq!(p.painted.len(), 2);
        let json = serde_json::to_string(&p).unwrap();
        let back: Panels = serde_json::from_str(&json).unwrap();
        assert_eq!(back.painted, p.painted);
        p.background_changed();
        assert!(p.painted.is_empty());
    }
}

#[cfg(test)]
mod movie_cover_tests {
    use super::*;

    fn picture() -> Arc<Image> {
        Arc::new(Image {
            width: 2,
            height: 1,
            rgba: vec![9; 8],
        })
    }

    #[test]
    fn the_last_picture_stays_until_the_fade_out_has_run_32_frames() {
        let mut p = Panels::default();
        // Nothing to fade: the script does not wait.
        assert_eq!(p.cover_out(), 0);
        p.cover_with(picture());
        p.advance(10 * TICK_MS);
        assert!(p.movie_cover.is_some());
        assert_eq!(p.cover_out(), 32 * TICK_MS);
        p.advance(16 * TICK_MS);
        let t = p.movie_cover.as_ref().and_then(|c| c.out.as_ref()).unwrap();
        assert_eq!(t.value(), 128);
        // A click ends the waits of the other panels, not this one.
        p.finish();
        assert!(p.movie_cover.is_some());
        p.advance(16 * TICK_MS);
        assert!(p.movie_cover.is_none());
    }

    #[test]
    fn the_layer_is_not_kept_in_saves() {
        let mut p = Panels::default();
        p.cover_with(picture());
        let back: Panels = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert!(back.movie_cover.is_none());
    }
}

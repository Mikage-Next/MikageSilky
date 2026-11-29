//! Software renderer: composes a [`Scene`] into one RGBA frame.
//!
//! The headless runner writes these frames to PNG; the desktop player will
//! draw the same layers with the GPU. Layout values marked "provisional"
//! are not confirmed against the original engine yet.

use std::collections::HashMap;
use std::sync::Arc;

use silky_format::akb::Image;

use crate::assets::{Assets, Language};
use crate::games::{kimaten1, kimaten2, nanairo};
use crate::scene::Scene;
use crate::text::TextRenderer;
use crate::{screen_size, Result};
use silky_format::game::Title;

pub use crate::canvas::Canvas;

/// Horizontal offset of a character slot from the screen centre, and its
/// stacking order (higher is drawn later), from the engine's slot table.
fn slot_layout(slot: i32) -> (f32, i32) {
    match slot {
        0 => (0.0, 3),
        1 => (-300.0, 2),
        2 => (300.0, 1),
        _ => (300.0, 0),
    }
}

/// Message window, measured under Wine. `message_p.akb` holds a dark band
/// (rows 0..220) drawn at the window opacity and a paper texture (rows
/// 220..440) drawn over it in full, both at the window position.
const WINDOW_BAND: (u32, u32, u32, u32) = (0, 0, 1280, 220);
const WINDOW_TEXTURE: (u32, u32, u32, u32) = (0, 220, 1280, 220);
const WINDOW_TOP: i32 = 500;
const WINDOW_OPACITY: u8 = 153;
/// 景の海のアペイリア: the window is a gradient band (rows 212..424 of
/// `message_p.akb`, the alpha mask the executable fills with the window
/// colour) at the bottom of the screen, under faint lines (rows 0..212).
const APEIRIA_WINDOW_BAND: (u32, u32, u32, u32) = (0, 212, 1280, 212);
const APEIRIA_WINDOW_TEXTURE: (u32, u32, u32, u32) = (0, 0, 1280, 212);
const APEIRIA_WINDOW_TOP: i32 = 508;
/// Nameplate: row `n` of `nameplate_<lang>.akb` is a 376 x 56 plate.
const NAMEPLATE_SIZE: (u32, u32) = (376, 56);
const NAMEPLATE_POS: (i32, i32) = (264, 500);
/// Window portrait: body (with face) scaled to 40 % with its top left here.
const PORTRAIT_SCALE: f32 = 0.4;
const PORTRAIT_POS: (f32, f32) = (-288.0, 320.0);

/// Edge of the message text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextEdge {
    /// A soft shadow (not measured).
    Soft,
    /// Bold, over a solid black shadow two pixels to the lower right
    /// (ふゆから、くるる。 under Wine).
    Drop,
    /// Bold, with a black edge all round (きまぐれテンプテーション2 under
    /// Wine).
    Outline,
}

/// Where the message text goes.
#[derive(Debug, Clone, Copy)]
pub struct TextLayout {
    pub left: f32,
    /// Baseline of the first line.
    pub baseline: f32,
    pub width: f32,
    pub line: f32,
    pub size: f32,
    /// Pen advance of CJK characters, as a multiple of the size.
    pub wide_advance: f32,
    /// How the engine edges the text, in place of the soft shadow.
    pub edge: TextEdge,
    /// Every character takes a cell, a half one if not wide, in every
    /// language.
    pub cells: bool,
}

impl TextLayout {
    pub fn for_title(title: Title, language: Language) -> Self {
        match title {
            // Under Wine, the 2021 package in Japanese and the download in
            // English and Chinese: Font.0(28, 28) cells (14 pixels for a
            // letter), glyphs about 24 pixels tall from x = 285 with their
            // kana rows at 565..585, lines 36 apart (English and Chinese
            // sit 8 pixels higher, lines 28 apart), a solid black shadow
            // two pixels to the lower right. A line holds at most 61
            // letters (854 pixels; the English text under Wine).
            // 同級生 Remake draws its text in bitmap fonts instead (see
            // `games::doukyuusei::window`).
            Title::Fuyukuru | Title::Unknown | Title::Doukyuusei => Self {
                left: 282.0,
                baseline: if language == Language::Japanese {
                    585.0
                } else {
                    577.0
                },
                width: 61.0 * 14.0,
                line: if language == Language::Japanese {
                    36.0
                } else {
                    28.0
                },
                size: 24.0,
                wide_advance: 28.0 / 24.0,
                edge: TextEdge::Drop,
                cells: true,
            },
            // 先輩が私の妄想にドージンする: measured under Wine, 28 pixel
            // cells from x = 180, lines 36 apart, a line of 33 cells
            // (the shared layout's rows and shadow).
            Title::Doujin => Self {
                left: crate::games::doujin::window::TEXT_LEFT,
                baseline: if language == Language::Japanese {
                    585.0
                } else {
                    577.0
                },
                width: crate::games::doujin::window::TEXT_WIDTH,
                line: if language == Language::Japanese {
                    36.0
                } else {
                    28.0
                },
                size: 24.0,
                wide_advance: 28.0 / 24.0,
                edge: TextEdge::Drop,
                cells: true,
            },
            // きまぐれテンプテーション: the text box starts at x = 280, 28
            // pixel cells, lines 36 apart (the executable's box); the first
            // line's kana rows sit at 582..602 under Wine.
            Title::Kimaten1 => Self {
                left: kimaten1::window::TEXT_LEFT,
                baseline: kimaten1::window::TEXT_BASELINE,
                width: kimaten1::window::TEXT_WIDTH,
                line: kimaten1::window::TEXT_LINE,
                size: 24.0,
                wide_advance: kimaten1::window::TEXT_CELL / 24.0,
                edge: TextEdge::Outline,
                cells: true,
            },
            // なないろリンカネーション: measured under Wine, 28 pixel cells
            // from x = 258, the first line's glyphs on rows 618..637 and
            // lines 32 apart; a line holds 31 cells (the executable's box).
            Title::Nanairo => Self {
                left: nanairo::window::TEXT_LEFT,
                baseline: nanairo::window::TEXT_BASELINE,
                width: nanairo::window::TEXT_WIDTH,
                line: nanairo::window::TEXT_LINE,
                size: 24.0,
                wide_advance: nanairo::window::TEXT_CELL / 24.0,
                edge: TextEdge::Outline,
                cells: true,
            },
            // Measured under Wine: glyphs about 24 pixels tall every 28.3
            // pixels (Font.0(28, 28) sets 28-pixel cells) from x = 152
            // (the full-width space that starts most lines ends at 180),
            // lines 41 apart. The line length is not measured yet.
            Title::Apeiria | Title::Casablanca => Self {
                left: 152.0,
                baseline: 601.0,
                width: 26.0 * 28.3,
                line: 41.0,
                size: 24.0,
                wide_advance: 28.3 / 24.0,
                edge: TextEdge::Outline,
                cells: false,
            },
            // Measured on PC screenshots of the Chinese patch and under
            // Wine: 24 pixel glyphs every 28 pixels from x = 180, lines 36
            // pixels apart, bold with a black edge. The line length is not
            // measured yet.
            Title::Kimaten2 => Self {
                left: kimaten2::window::TEXT_LEFT,
                baseline: kimaten2::window::TEXT_BASELINE,
                width: 30.0 * 28.0,
                line: 36.0,
                size: 24.0,
                wide_advance: 28.0 / 24.0,
                edge: TextEdge::Outline,
                cells: false,
            },
        }
    }
}

pub struct Renderer {
    text: Option<TextRenderer>,
    language: Language,
    characters: HashMap<(String, Option<String>, Option<String>), Arc<Image>>,
    /// 景の海のアペイリア: alpha masks of `message_p.akb` filled with the
    /// window colour, by sheet part and colour.
    tinted: HashMap<((u32, u32, u32, u32), [u8; 3]), Arc<Image>>,
    /// Message window colour (RGB, 0..1) and opacity (settings).
    pub window: ([f32; 3], f32),
    /// Output pixels per game pixel, for text (see [`Canvas::present`]).
    pub scale: f32,
    /// Frames are recorded for a GPU compositor instead of drawn.
    pub record: bool,
    /// Game whose message window is drawn.
    title: Title,
    pub text_layout: TextLayout,
    /// Name plate rows by speaker name (きまぐれテンプテーション2), for the
    /// language they were made for.
    speaker_rows: Option<HashMap<String, usize>>,
    /// E-mote pictures (きまぐれテンプテーション2): the standing models by
    /// slot and the companion under [`COMPANION`].
    #[cfg(feature = "emote")]
    emote: std::collections::BTreeMap<i32, crate::emote::Stage>,
    /// Files that failed to open, not tried again.
    #[cfg(feature = "emote")]
    emote_failed: std::collections::HashSet<[String; 2]>,
    /// Where E-mote models are drawn, if not in software.
    #[cfg(feature = "emote")]
    emote_gpu: Option<crate::emote::Gpu>,
    /// Snow while the scene has it.
    snow: Option<crate::games::fuyukuru::snow::Snow>,
    /// 景の海のアペイリア: the picture on the hologram panel, by its
    /// state.
    holo: Option<(crate::games::apeiria::holo::Holo, Arc<Image>)>,
    /// Rule pictures of the hologram's wipe laid over the panel, by rule
    /// and the panel's place.
    rules: std::collections::HashMap<(u32, i32, i32), Option<Arc<Vec<u8>>>>,
    /// Pictures with their opacity scaled, by name and opacity.
    faded: HashMap<(String, u8), Arc<Image>>,
    /// 景の海のアペイリア: pictures its effects made.
    effects: crate::games::apeiria::effects::Drawn,
    /// 同級生 Remake: its bitmap fonts, loaded with the first message.
    douk_font: Option<crate::games::doukyuusei::window::Font>,
}

impl Renderer {
    /// `text` is `None` to leave out message text (no font available).
    pub fn new(text: Option<TextRenderer>, language: Language) -> Self {
        if let Some(tr) = &text {
            crate::games::doukyuusei::window::set_fallback(tr.faces());
        }
        let mut r = Self {
            text,
            language,
            characters: HashMap::new(),
            tinted: HashMap::new(),
            window: ([0.0; 3], WINDOW_OPACITY as f32 / 255.0),
            scale: 1.0,
            record: false,
            title: Title::Fuyukuru,
            text_layout: TextLayout::for_title(Title::Fuyukuru, Language::English),
            speaker_rows: None,
            #[cfg(feature = "emote")]
            emote: Default::default(),
            #[cfg(feature = "emote")]
            emote_failed: Default::default(),
            #[cfg(feature = "emote")]
            emote_gpu: None,
            snow: None,
            holo: None,
            rules: std::collections::HashMap::new(),
            faded: HashMap::new(),
            effects: Default::default(),
            douk_font: None,
        };
        r.set_language(language);
        r
    }

    /// An empty (black) frame: drawn, or recorded for a compositor.
    pub fn canvas(&self) -> Canvas {
        if self.record {
            Canvas::recording(self.size().0, self.size().1, self.scale)
        } else {
            Canvas::with_scale(self.size().0, self.size().1, self.scale)
        }
    }

    /// Draws the message window of this game.
    /// The game's screen size.
    pub fn size(&self) -> (u32, u32) {
        screen_size(self.title)
    }

    pub fn set_title(&mut self, title: Title) {
        self.title = title;
        self.set_language(self.language);
    }

    /// Body with its expression drawn on, cached.
    fn character(
        &mut self,
        assets: &mut Assets,
        body: &str,
        face: Option<&str>,
    ) -> Result<Arc<Image>> {
        self.character_with(assets, body, face, None)
    }

    /// Body with its expression and a second picture over that drawn on,
    /// cached.
    fn character_with(
        &mut self,
        assets: &mut Assets,
        body: &str,
        face: Option<&str>,
        cheeks: Option<&str>,
    ) -> Result<Arc<Image>> {
        let key = (
            body.to_ascii_lowercase(),
            face.map(|f| f.to_ascii_lowercase()),
            cheeks.map(|f| f.to_ascii_lowercase()),
        );
        if let Some(img) = self.characters.get(&key) {
            return Ok(img.clone());
        }
        let body = assets.image(body)?;
        let tops: Vec<&str> = face.into_iter().chain(cheeks).collect();
        let img = if tops.is_empty() {
            body
        } else {
            let mut canvas = Canvas::from_rgba(body.width, body.height, body.rgba.clone());
            let faces = usize::from(face.is_some());
            for (i, top) in tops.into_iter().enumerate() {
                let rows = (i < faces && self.title == Title::Nanairo)
                    .then(|| nanairo::stage::face_rows(assets, top))
                    .flatten();
                let top = assets.image(top)?;
                if let Some(rows) = rows {
                    nanairo::stage::put_face(&mut canvas.rgba, canvas.width, &top, rows);
                } else if i >= faces && self.title == Title::Doujin {
                    crate::games::doujin::window::overlay_keep_alpha(&mut canvas, &top);
                } else {
                    overlay_rgba(&mut canvas, &top);
                }
            }
            Arc::new(Image {
                width: canvas.width,
                height: canvas.height,
                rgba: canvas.rgba,
            })
        };
        if self.characters.len() > 32 {
            self.characters.clear();
        }
        self.characters.insert(key, img.clone());
        Ok(img)
    }

    pub fn text(&self) -> Option<&TextRenderer> {
        self.text.as_ref()
    }

    /// Switches the language of nameplates and text spacing.
    pub fn set_language(&mut self, language: Language) {
        self.language = language;
        self.text_layout = TextLayout::for_title(self.title, language);
        let wide = self.text_layout.wide_advance;
        if let Some(t) = &mut self.text {
            let cells = self.text_layout.cells;
            t.set_wide_advance((cells || language != Language::English).then_some(wide));
            t.set_half_cells(cells);
        }
    }

    /// Name plate row of a speaker given by name.
    fn speaker_row(&mut self, name: &str) -> Option<usize> {
        self.speaker_rows
            .get_or_insert_with(kimaten2::speaker_rows)
            .get(name)
            .copied()
    }

    /// Draws the message text of the scene, only its first `limit`
    /// characters if given (the layout stays that of the whole text).
    pub fn draw_text(&self, canvas: &mut Canvas, scene: &Scene, limit: Option<usize>) {
        if scene.cover.is_some() {
            return;
        }
        self.draw_text_at(canvas, scene, limit, scene.shake);
    }

    /// The message window of きまぐれテンプテーション2: the band of
    /// `message_p.akb` and the speaker's row of `name_p.akb` (a name not in
    /// its list is written as text).
    fn kimaten2_window(
        &mut self,
        canvas: &mut Canvas,
        scene: &Scene,
        assets: &mut Assets,
    ) -> Result<()> {
        use kimaten2::window;
        let parts = assets.image("message_p.akb")?;
        let (color, opacity) = self.window;
        let alpha = (opacity.clamp(0.0, 1.0) * 255.0) as u8;
        canvas.draw_part(&parts, (0, 0, 1280, 300), 0, window::TOP, false, alpha);
        if color != [0.0; 3] {
            let rgb = color.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8);
            canvas.fill(
                0,
                window::TOP + 30,
                1280,
                215,
                [rgb[0], rgb[1], rgb[2], alpha / 2],
            );
        }
        if let Some(name) = &scene.speaker_name {
            let (x, y) = window::NAME;
            let (w, h) = window::NAME_SIZE;
            match self.speaker_row(name) {
                Some(row) => {
                    let sheet = assets.image("name_p.akb")?;
                    canvas.draw_part(&sheet, (0, h * row as u32, w, h), x, y, false, 255);
                }
                None => {
                    if let Some(tr) = &self.text {
                        let size = self.text_layout.size * 0.9;
                        tr.draw_line(
                            canvas,
                            name,
                            x as f32 + 24.0,
                            y as f32 + h as f32 - 10.0,
                            size,
                            [255, 255, 255, 255],
                        );
                    }
                }
            }
        }
        Ok(())
    }

    /// Draws one line of message text with the title's edge.
    fn draw_edged(&self, tr: &TextRenderer, canvas: &mut Canvas, line: &str, x: f32, y: f32) {
        let l = self.text_layout;
        let white = [255, 255, 255, 255];
        match l.edge {
            TextEdge::Soft => tr.draw_line(canvas, line, x, y, l.size, white),
            TextEdge::Drop => tr.draw_dropped(canvas, line, x, y, l.size, white),
            TextEdge::Outline => tr.draw_bold_outlined(canvas, line, x, y, l.size, white),
        }
    }

    fn draw_text_at(
        &self,
        canvas: &mut Canvas,
        scene: &Scene,
        limit: Option<usize>,
        shift: (i32, i32),
    ) {
        if let (Some(text), Some(font)) = (&scene.text, &self.douk_font) {
            font.draw_text(canvas, text, limit, shift);
            return;
        }
        let (Some(text), Some(tr)) = (&scene.text, &self.text) else {
            return;
        };
        let l = self.text_layout;
        let (plain, rubies) = silky_vm::split_ruby(text);
        let mut left = limit.unwrap_or(usize::MAX);
        // Each line with the number of plain characters before it (a line
        // break counts as one).
        let mut lines = Vec::new();
        let mut at = 0;
        for para in plain.split('\n') {
            for line in tr.wrap(para, l.size, l.width) {
                let n = line.chars().count();
                lines.push((at, line));
                at += n;
            }
            at += 1;
        }
        for (i, (start, line)) in lines.iter().enumerate() {
            let start = *start;
            if left == 0 {
                break;
            }
            let count = line.chars().count();
            let shown: String = line.chars().take(left).collect();
            let y = l.baseline + l.line * i as f32 + shift.1 as f32;
            let x = l.left + shift.0 as f32;
            self.draw_edged(tr, canvas, &shown, x, y);
            // A ruby starts above its text, at half the size, once that
            // text is shown; the script centres it with spaces.
            for (at, ruby) in &rubies {
                let Some(k) = at.checked_sub(start).filter(|&k| k <= count && k < left) else {
                    continue;
                };
                let before: String = line.chars().take(k).collect();
                let rx = x + tr.width(&before, l.size);
                let size = l.size / 2.0;
                tr.draw_line(canvas, ruby, rx, y - l.size, size, [255, 255, 255, 255]);
            }
            left = left.saturating_sub(count);
        }
    }

    /// Renders the scene with the message window, without engine-drawn
    /// buttons (see [`crate::ui`]).
    /// Brings the E-mote pictures up to date with the scene and returns
    /// the visible ones, back to front, with the screen position of their
    /// top left corners.
    #[cfg(feature = "emote")]
    fn draw_emotes(
        &mut self,
        canvas: &mut Canvas,
        scene: &Scene,
        assets: &mut Assets,
        lo: &mut i32,
    ) {
        if canvas.ops().is_none() {
            for (key, img, x, y) in self.emote_images(scene, assets) {
                self.k1_low(canvas, scene, assets, lo, k1_depth(key));
                let dx = emote_shift(scene, key) as f32;
                draw_faded(canvas, &img, x + dx, y, emote_fx(scene, key));
            }
            return;
        }
        // A compositor draws the models itself.
        self.open_emotes(scene, assets);
        for (key, emote) in emote_order(scene) {
            if !self.emote.contains_key(&key) {
                continue;
            }
            self.k1_low(canvas, scene, assets, lo, k1_depth(key));
            let Some(stage) = self.emote.get_mut(&key) else {
                continue;
            };
            stage.apply(emote);
            if emote.visible {
                if let Some(frame) = stage.frame() {
                    match emote_fx(scene, key) {
                        None => canvas.draw_model(&frame),
                        Some(fx) => {
                            if let Some((img, x, y)) = frame.rasterize() {
                                let dx = emote_shift(scene, key) as f32;
                                draw_faded(canvas, &Arc::new(img), x + dx, y, Some(fx));
                            }
                        }
                    }
                }
            }
        }
    }

    /// きまぐれテンプテーション: draws the effect sprites that lie below
    /// depth `hi` and not yet drawn (from `lo` up), so they come between
    /// the models by depth.
    fn k1_low(
        &mut self,
        canvas: &mut Canvas,
        scene: &Scene,
        assets: &mut Assets,
        lo: &mut i32,
        hi: i32,
    ) {
        if self.title != Title::Kimaten1 || hi <= *lo || scene.effects.sprites.is_empty() {
            return;
        }
        let from = *lo;
        self.effects
            .draw_where(canvas, &scene.effects, assets, |s| {
                kimaten1::fx::is_low(s) && s.z >= from && s.z < hi
            });
        *lo = hi;
    }

    /// Opens the E-mote pictures the scene shows and closes the others.
    #[cfg(feature = "emote")]
    fn open_emotes(&mut self, scene: &Scene, assets: &Assets) {
        let wanted = emote_order(scene);
        self.emote
            .retain(|k, s| wanted.iter().any(|(w, e)| w == k && s.files() == &e.files));
        for (key, emote) in &wanted {
            if self.emote.contains_key(key) || self.emote_failed.contains(&emote.files) {
                continue;
            }
            match crate::emote::Stage::open(emote, |name| assets.data(name).ok()) {
                Ok(stage) => {
                    self.emote.insert(*key, stage);
                }
                Err(e) => {
                    eprintln!("E-mote {}: {e}", emote.files[0]);
                    self.emote_failed.insert(emote.files.clone());
                }
            }
        }
    }

    #[cfg(feature = "emote")]
    fn emote_images(&mut self, scene: &Scene, assets: &Assets) -> Vec<(i32, Arc<Image>, f32, f32)> {
        self.open_emotes(scene, assets);
        let wanted = emote_order(scene);
        #[cfg(feature = "gpu")]
        if let Some(gpu) = &mut self.emote_gpu {
            gpu.retain(&self.emote.values().flat_map(|s| s.model_ids()).collect());
        }
        let mut out = Vec::new();
        for (key, emote) in wanted {
            let Some(stage) = self.emote.get_mut(&key) else {
                continue;
            };
            stage.apply(emote);
            if emote.visible {
                out.extend(
                    stage
                        .image(self.emote_gpu.as_mut())
                        .map(|(img, x, y)| (key, img, x, y)),
                );
            }
        }
        out
    }

    /// Draws E-mote models on `gpu` from now on.
    /// The E-mote picture of standing slot `slot`, once drawn.
    #[cfg(feature = "emote")]
    pub fn emote_stage(&mut self, slot: i32) -> Option<&mut crate::emote::Stage> {
        self.emote.get_mut(&slot)
    }

    #[cfg(feature = "emote")]
    pub fn set_emote_gpu(&mut self, gpu: crate::emote::Gpu) {
        self.emote_gpu = Some(gpu);
        self.emote.values_mut().for_each(|s| s.redraw());
    }

    /// Runs the snow for `ms`; true when it moved.
    pub fn progress_snow(&mut self, scene: &Scene, ms: u64) -> bool {
        if !scene.snow {
            return self.snow.take().is_some();
        }
        self.snow
            .get_or_insert_with(Default::default)
            .progress(ms as f32)
    }

    /// Runs the E-mote animation for `ms`; true when a picture changed.
    /// `talking` is the mouth opening while a voice plays.
    pub fn progress_emote(&mut self, scene: &Scene, ms: u64, talking: Option<f32>) -> bool {
        #[cfg(feature = "emote")]
        {
            // In software about 15 frames a second, on a GPU 60.
            let gpu = self.emote_gpu.is_some() || self.record;
            let interval = if gpu { 1000.0 / 60.0 } else { 66.0 };
            let mut changed = false;
            for (key, emote) in emote_order(scene) {
                if let Some(stage) = self.emote.get_mut(&key) {
                    if emote.visible {
                        changed |= stage.progress(ms as f32, talking, interval);
                    }
                }
            }
            changed
        }
        #[cfg(not(feature = "emote"))]
        {
            let _ = (scene, ms, talking);
            false
        }
    }

    /// Whether a sprite layer lies under the standing characters:
    /// なないろリンカネーション shows its backgrounds and pictures in sprite
    /// 2, below the figures.
    fn layer_under_characters(&self, id: i32) -> bool {
        self.title == Title::Nanairo && id <= nanairo::BACKGROUND_SPRITE
    }

    pub fn render(&mut self, scene: &Scene, assets: &mut Assets) -> Result<Canvas> {
        self.render_scene(scene, assets, true)
    }

    /// Renders the scene; `window` is false while the player hides the
    /// message window.
    pub fn render_scene(
        &mut self,
        scene: &Scene,
        assets: &mut Assets,
        window: bool,
    ) -> Result<Canvas> {
        self.render_parts(scene, assets, window, true)
    }

    /// Renders the scene; with `text` false the message window is drawn
    /// empty and [`Renderer::draw_text`] puts the text on later (text
    /// that appears letter by letter).
    pub fn render_parts(
        &mut self,
        scene: &Scene,
        assets: &mut Assets,
        window: bool,
        text: bool,
    ) -> Result<Canvas> {
        let under = self.render_under(scene, assets)?;
        self.render_over(under, scene, assets, window, text)
    }

    /// The scene below the E-mote pictures: background, overlays and
    /// characters. Kept by the session so that an E-mote frame only
    /// redraws what lies above it.
    pub fn render_under(&mut self, scene: &Scene, assets: &mut Assets) -> Result<Canvas> {
        let mut canvas = self.canvas();
        if let (None, Some(town)) = (&scene.background, &scene.town) {
            town.draw(&mut canvas, assets, self.language)?;
        }
        if let Some(bg) = &scene.background {
            let img = assets.image(bg)?;
            let (w, h) = self.size();
            let x = (w as i32 - img.width as i32) / 2 + scene.background_offset.0;
            let y = (h as i32 - img.height as i32) / 2 + scene.background_offset.1;
            match scene.background_zoom {
                0 | 100 => canvas.draw(&img, x, y, false),
                z if z > 100 => canvas.draw_zoomed(&img, x as f32, y as f32, z as f32 / 100.0),
                z => canvas.draw_scaled(&img, x as f32, y as f32, z as f32 / 100.0),
            }
        }
        // 景の海のアペイリア: what the effects drew into the background.
        for paint in &scene.panels.painted {
            use crate::games::apeiria::panels::Paint;
            match paint {
                Paint::Fill(c) => {
                    let rgba = [(c >> 16) as u8, (c >> 8) as u8, *c as u8, 255];
                    canvas.fill(0, 0, canvas.width, canvas.height, rgba);
                }
                Paint::Picture(name) => canvas.draw(&assets.image(name)?, 0, 0, false),
            }
        }
        for name in scene.overlays.values() {
            let img = assets.image(name)?;
            canvas.draw(&img, 0, 0, true);
        }
        // 同級生 Remake: picture objects over the background. While one is
        // up, the Anime cells are drawn onto it instead.
        for p in scene.pictures.values() {
            let alpha = (p.alpha.clamp(0, 100) * 255 / 100) as u8;
            for name in std::iter::once(&p.name).chain(&p.face) {
                let img = assets.image(name)?;
                let (w, h) = (img.width, img.height);
                canvas.draw_part(&img, (0, 0, w, h), 0, 0, false, alpha);
            }
        }
        // Cells of the Anime class, drawn into the background (or the
        // picture object); most put what lay under them back first.
        for cell in &scene.anime.shown {
            let (_, _, w, h) = cell.part;
            if cell.restore && !scene.pictures.is_empty() {
                for p in scene.pictures.values() {
                    for name in std::iter::once(&p.name).chain(&p.face) {
                        let img = assets.image(name)?;
                        if cell.x >= 0 && cell.y >= 0 {
                            let part = (cell.x as u32, cell.y as u32, w, h);
                            canvas.draw_part(&img, part, cell.x, cell.y, false, 255);
                        }
                    }
                }
            } else if cell.restore {
                if let (Some(bg), 0 | 100) = (&scene.background, scene.background_zoom) {
                    let img = assets.image(bg)?;
                    let (sw, sh) = self.size();
                    let bx = (sw as i32 - img.width as i32) / 2 + scene.background_offset.0;
                    let by = (sh as i32 - img.height as i32) / 2 + scene.background_offset.1;
                    let (sx, sy) = (cell.x - bx, cell.y - by);
                    if sx >= 0 && sy >= 0 {
                        canvas.draw_part(
                            &img,
                            (sx as u32, sy as u32, w, h),
                            cell.x,
                            cell.y,
                            false,
                            255,
                        );
                    }
                }
            }
            let sheet = assets.image(&cell.sheet)?;
            canvas.draw_part(&sheet, cell.part, cell.x, cell.y, false, 255);
        }

        // 同級生 Remake: the train of Misa's scenes.
        if let Some(train) = &scene.train {
            train.draw(&mut canvas, assets)?;
        }
        // 同級生 Remake: the petal and the colour picture of the intro.
        if let Some(intro) = &scene.intro {
            intro.draw(&mut canvas, assets)?;
        }

        // 景の海のアペイリア: the conclusions list is drawn into the
        // background it was drawn on.
        if let Some((bg, cells)) = &scene.panels.conclusions {
            if scene.background.as_deref() == Some(bg.as_str()) {
                use crate::games::apeiria::panels::*;
                let sheet = assets.image(CONCLUSIONS_SHEET)?;
                let (w, h) = CONCLUSION_CELL;
                for (k, &v) in cells.iter().enumerate() {
                    // Casablanca counts its cells from 1.
                    let v = if self.title == silky_format::game::Title::Casablanca {
                        v.saturating_sub(1)
                    } else {
                        v
                    };
                    let part = (v as u32 / 100 * w, v as u32 % 100 * h, w, h);
                    let (x, y) = CONCLUSIONS_AT;
                    canvas.draw_part(&sheet, part, x, y + k as i32 * h as i32, false, 255);
                }
            }
        }
        if let Some((bg, cell, text, page)) = &scene.panels.note {
            if scene.background.as_deref() == Some(bg.as_str()) {
                use crate::games::apeiria::panels::*;
                let sheet = assets.image(CONCLUSIONS_SHEET)?;
                let (x0, w, h) = NOTE_CELL;
                let c = (*cell).max(0) as u32;
                let part = (x0 + c / 8 * w, c % 8 * h, w, h);
                canvas.draw_part(&sheet, part, NOTE_CELL_AT.0, NOTE_CELL_AT.1, false, 255);
                if let Some(tr) = self.text.as_ref() {
                    tr.with_wide_advance(1.0, |tr| {
                        let lines: Vec<String> = text
                            .split("\\n")
                            .flat_map(|l| {
                                let w = tr.wrap(l, 14.0, 276.0);
                                if w.is_empty() {
                                    vec![String::new()]
                                } else {
                                    w
                                }
                            })
                            .collect();
                        let (_, vh) = NOTE_VIEW;
                        let height = 20 + 16 * lines.len() as i32;
                        let mut scroll = page.max(&0) * vh;
                        if height < scroll + vh {
                            scroll = (height - 256).max(0).min(scroll);
                        }
                        for (k, line) in lines.iter().enumerate() {
                            let top = 20 + 16 * k as i32 - scroll;
                            if top < 0 || top + 16 > vh {
                                continue;
                            }
                            let (x, y) = (NOTE_AT.0 + 20, NOTE_AT.1 + top + 12);
                            tr.draw_plain(
                                &mut canvas,
                                line,
                                x as f32,
                                y as f32,
                                14.0,
                                [0, 0, 0, 255],
                            );
                        }
                    });
                }
            }
        }
        // 景の海のアペイリア: the DNA PC's monitor and the hologram panel
        // lie under the characters.
        if scene.panels.monitor {
            let img = assets.image(crate::games::apeiria::panels::MONITOR)?;
            canvas.draw(&img, 0, 0, false);
        }
        if let Some(holo) = scene.holo.as_ref().filter(|h| h.shown) {
            self.draw_holo(&mut canvas, holo, assets)?;
        }
        // Characters: canvas scaled by size percent, centred on the slot's
        // position; the top edge follows the engine's formula
        // 300 - 700 * scale, which keeps faces in view at larger sizes.
        for (id, name) in &scene.layers {
            if self.layer_under_characters(*id) {
                draw_layer(&mut canvas, scene, assets, *id, name)?;
            }
        }
        // なないろリンカネーション: the pictures laid over the background;
        // pure green in them is clear.
        if self.title == Title::Nanairo {
            for name in scene.cg.on_screen() {
                let img = assets.image(name)?;
                canvas.draw(&img, 0, 0, true);
            }
        }
        // なないろリンカネーション: the glow behind the figures.
        if self.title == Title::Nanairo && !scene.effects.sprites.is_empty() {
            self.effects
                .draw_where(&mut canvas, &scene.effects, assets, |s| {
                    crate::games::nanairo::figures::is_under(s)
                        || crate::games::nanairo::video::is_background(s)
                });
        }
        let mut chars: Vec<_> = scene.characters.iter().collect();
        chars.sort_by_key(|(slot, _)| scene.figures.depth(**slot).unwrap_or(slot_layout(**slot).1));
        for (slot, c) in chars {
            let img =
                self.character_with(assets, &c.body, c.face.as_deref(), c.cheeks.as_deref())?;
            // A character put up at a lower opacity.
            let img = if c.alpha < 255 {
                let mut rgba = img.rgba.clone();
                for px in rgba.chunks_exact_mut(4) {
                    px[3] = (px[3] as i32 * c.alpha / 255) as u8;
                }
                Arc::new(Image {
                    width: img.width,
                    height: img.height,
                    rgba,
                })
            } else {
                img
            };
            let s = c.scale as f32 / 100.0;
            let jolt = scene.jolts.get(slot).copied().unwrap_or_default();
            let (dx, top) = if self.title.is_apeiria() {
                crate::games::apeiria::characters::place(*slot, &c.body, s)
            } else {
                (slot_layout(*slot).0, 300.0 - 700.0 * s)
            };
            let x = self.size().0 as f32 / 2.0 + dx - img.width as f32 * s / 2.0
                + (c.offset.0 + jolt.0) as f32;
            let y = top + (c.offset.1 + jolt.1) as f32;
            canvas.draw_scaled(&img, x, y, s);
        }
        if self.title.is_apeiria() {
            self.draw_panels(&mut canvas, &scene.panels, assets)?;
        }
        Ok(canvas)
    }

    /// 景の海のアペイリア's pictures over the scene (commands 994 to 997).
    fn draw_panels(
        &mut self,
        canvas: &mut Canvas,
        p: &crate::games::apeiria::panels::Panels,
        assets: &mut Assets,
    ) -> Result<()> {
        use crate::games::apeiria::panels::*;
        self.draw_slides(canvas, p, assets)?;
        if let Some(s) = &p.swarm {
            let spots = spots(s.shown.len());
            let f = s.factor();
            let change = s.change.as_ref();
            // The original makes the copies from the last to the first,
            // so the first lies on top.
            for i in (0..s.shown.len()).rev() {
                let changing = change.filter(|c| (c.from..c.to).contains(&i));
                if !s.shown[i] && changing.is_none() {
                    continue;
                }
                let name = match (&s.first, i) {
                    (Some(first), 0) => first.as_str(),
                    _ => s.picture.as_str(),
                };
                let (x, y) = spots.get(i).copied().unwrap_or_default();
                let Some(c) = changing else {
                    let key = (name.to_string(), s.alpha);
                    let img = match self.faded.get(&key) {
                        Some(img) => img.clone(),
                        None => {
                            let picture = assets.image(name)?;
                            let img = faded(&picture, s.alpha);
                            self.faded.insert(key, img.clone());
                            img
                        }
                    };
                    let half = img.width as f32 / 2.0;
                    let (cx, cy) = (x as f32 + half, y as f32 + img.height as f32 / 2.0);
                    canvas.draw_scaled(&img, cx - half * f, cy - img.height as f32 / 2.0 * f, f);
                    continue;
                };
                // Coming or going: drawn at the change's opacity, the
                // first of them wavering.
                let mut img = assets.image(name)?;
                if let Some((amp, step, phase)) = c.ripple().filter(|_| i == c.from) {
                    img = Arc::new(crate::games::apeiria::effects::rastered(
                        &img, amp, step, phase,
                    ));
                }
                let (w, h) = (img.width as f32, img.height as f32);
                let (x0, y0) = (
                    x as f32 + w / 2.0 * (1.0 - f),
                    y as f32 + h / 2.0 * (1.0 - f),
                );
                let corners = [[x0, y0], [x0 + w * f, y0], [x0, y0 + h * f]];
                let part = (0, 0, img.width, img.height);
                let a = c.alpha.value();
                canvas.draw_sprite(Some(&img), part, corners, [255, 255, 255, a], false);
            }
        }
        if let Some(b) = &p.board {
            self.draw_board(canvas, p, b, assets)?;
        }
        if let Some(n) = p.notes {
            let img = assets.image(&format!("k01_{:02}.akb", n))?;
            canvas.draw(&img, NOTES_AT.0, NOTES_AT.1, false);
        }
        if let Some(e) = &p.explain_kept {
            canvas.draw(&assets.image(EXPLAIN_FRAME)?, 0, 0, false);
            canvas.draw(&assets.image(e)?, 0, 0, false);
        }
        if p.explain.is_some() || p.explain_over.is_some() {
            // The screen is the scene under it with the frame and the
            // picture drawn in; a new one is laid over the old at its
            // opacity.
            let base = canvas.clone();
            let screen = |pic: &str, assets: &mut Assets| -> Result<Canvas> {
                let mut c = base.clone();
                c.draw(&assets.image(EXPLAIN_FRAME)?, 0, 0, false);
                c.draw(&assets.image(pic)?, 0, 0, false);
                Ok(c)
            };
            if let Some(e) = &p.explain {
                let to = screen(e, assets)?;
                *canvas = match p.explain_fade.as_ref().map(|t| t.value()) {
                    Some(a) => Canvas::blend(canvas, &to, a as f32 / 255.0, None),
                    None => to,
                };
            }
            if let Some((e, t)) = &p.explain_over {
                let a = t.value();
                if a > 0 {
                    let to = screen(e, assets)?;
                    *canvas = Canvas::blend(canvas, &to, a as f32 / 255.0, None);
                }
            }
        }
        if let Some(i) = &p.item {
            let img = assets.image(i)?;
            let y = ITEM_BOTTOM - img.height as i32;
            match p.item_anim {
                None => canvas.draw(&img, 0, y, false),
                Some(a) => {
                    let (sx, sy) = a.scale();
                    let (w, h) = (img.width as f32, img.height as f32);
                    let (x0, y0) = (w / 2.0 * (1.0 - sx), y as f32 + h / 2.0 * (1.0 - sy));
                    let corners = [[x0, y0], [x0 + w * sx, y0], [x0, y0 + h * sy]];
                    let part = (0, 0, img.width, img.height);
                    canvas.draw_sprite(Some(&img), part, corners, [255; 4], false);
                }
            }
        }
        if p.system {
            let sheet = assets.image(SYSTEM_SHEET)?;
            let k = p.system_anim.map_or(1.0, |a| a.height());
            // Only the background while the strand of DNA is there.
            let parts = if p.dna.is_some() {
                1
            } else {
                SYSTEM_PARTS.len()
            };
            for &(part, (x, y)) in &SYSTEM_PARTS[..parts] {
                let (x, y) = ((SYSTEM_AT.0 + x) as f32, (SYSTEM_AT.1 + y) as f32);
                let y = SYSTEM_MIDDLE + (y - SYSTEM_MIDDLE) * k;
                let (w, h) = (part.2 as f32, part.3 as f32 * k);
                let corners = [[x, y], [x + w, y], [x, y + h]];
                canvas.draw_sprite(Some(&sheet), part, corners, [255; 4], false);
            }
        }
        if let Some(d) = p.dna.as_ref().filter(|d| p.system && d.opacity() > 0) {
            let lines = [assets.image(Dna::LINES[0])?, assets.image(Dna::LINES[1])?];
            let (x, y) = (SYSTEM_AT.0 + Dna::AT.0, SYSTEM_AT.1 + Dna::AT.1);
            let a = d.opacity();
            for (i, from, to) in Dna::order() {
                let img = &lines[i];
                for row in from..to.min(img.height) {
                    let dx = d.shift(i, row);
                    let part = (0, row, img.width, 1);
                    canvas.draw_part(img, part, x + dx, y + row as i32, false, a);
                }
            }
        }
        if let Some(b) = &p.battle {
            let hp = assets.image("hp.akb")?;
            for (i, x) in (0..5).filter_map(|i| Some((i, b.x(i)?))) {
                let mut g = Battle::gauge(i);
                let (dx, dy) = b.shake(i);
                g.at = (x + dx, g.at.1 + dy);
                let col = Battle::column(b.hp[i]);
                let (fx, fy, fw, fh) = g.frame;
                canvas.draw_part(&hp, (fx + col, fy, fw, fh), g.at.0, g.at.1, false, 255);
                let (bx, by, bw, bh) = g.bar;
                let (x, y) = (g.at.0 + g.bar_at.0, g.at.1 + g.bar_at.1);
                canvas.draw_part(&hp, (bx + col, by + bh, bw, bh), x, y, false, 255);
                let w = Battle::filled(bw, b.hp[i]);
                if w > 0 {
                    canvas.draw_part(&hp, (bx + 5 + col, by, w, bh), x + 5, y, false, 255);
                } else {
                    let (sx, sy) = (g.at.0 + g.skull_at.0, g.at.1 + g.skull_at.1);
                    canvas.draw_part(&hp, SKULL, sx, sy, false, 255);
                }
            }
        }
        Ok(())
    }

    /// The explanation slides (`Game.991`): their background, the layer's
    /// picture at its place, and the picture over it.
    fn draw_slides(
        &mut self,
        canvas: &mut Canvas,
        p: &crate::games::apeiria::panels::Panels,
        assets: &mut Assets,
    ) -> Result<()> {
        use crate::games::apeiria::slides::{Slides, BACKGROUNDS};
        // Draws lines `rows` of a picture whose top sits at `at`, as far
        // as they are on the screen.
        fn put(canvas: &mut Canvas, img: &Arc<Image>, at: (i32, i32), rows: (u32, u32), alpha: u8) {
            let (x, y) = at;
            let top = (rows.0 as i32).max(-y).clamp(0, img.height as i32);
            let bottom = (rows.1 as i32)
                .min(canvas.height as i32 - y)
                .clamp(top, img.height as i32);
            if bottom > top {
                let part = (0, top as u32, img.width, (bottom - top) as u32);
                canvas.draw_part(img, part, x, y + top, false, alpha);
            }
        }
        // The pictures of the layer: each shows the lines no later one
        // covers. A picture fading in covers the top `to` lines in turn.
        fn stack(
            canvas: &mut Canvas,
            assets: &mut Assets,
            pictures: &[(String, u32)],
            at: (i32, i32),
            fading: Option<(&str, u32, (i32, i32), u8)>,
        ) -> Result<()> {
            let cover = fading.map_or(0, |f| f.1);
            for (i, (name, h)) in pictures.iter().enumerate() {
                let lo = pictures.get(i + 1).map_or(0, |p| p.1);
                let img = assets.image(name)?;
                if fading.is_some() && lo < cover {
                    // Where the new picture comes, this one goes.
                    let a = fading.map_or(255, |f| 255 - f.3);
                    put(canvas, &img, at, (lo, cover.min(*h)), a);
                    put(canvas, &img, at, (cover.max(lo), *h), 255);
                } else {
                    put(canvas, &img, at, (lo, *h), 255);
                }
            }
            if let Some((name, h, at, a)) = fading {
                put(canvas, &assets.image(name)?, at, (0, h), a);
            }
            Ok(())
        }
        // What an earlier slide left in the scene.
        if let Some(k) = &p.slides_kept {
            canvas.draw(
                &assets.image(BACKGROUNDS[k.kind.clamp(0, 1) as usize])?,
                0,
                0,
                false,
            );
            // Sub 8 copies the 1280 x 720 window of the layer's canvas that
            // starts at (x, |y|) to the screen's corner, so the layer's
            // picture lands at (-x, -|y|). That is where the live layer is
            // drawn for x = 0 and y <= 0, the only places scripts use; a
            // layer put elsewhere is copied from that window all the same.
            stack(
                canvas,
                assets,
                &k.pictures,
                (-k.pos.0, -k.pos.1.abs()),
                None,
            )?;
        }
        let Some(s) = p.slides.as_ref() else {
            return Ok(());
        };
        let layer = |canvas: &mut Canvas, s: &Slides, assets: &mut Assets| -> Result<()> {
            let at = s.position();
            match &s.fade_in {
                // A picture fading in on the screen's corner (sub 3) goes
                // over the layer; one fading in the layer (sub 4) takes
                // its place.
                Some(f) if f.on_screen => {
                    stack(canvas, assets, &s.pictures, at, None)?;
                    let img = assets.image(&f.picture)?;
                    put(canvas, &img, (0, 0), (0, f.height), f.alpha());
                    Ok(())
                }
                Some(f) => {
                    let new = (f.picture.as_str(), f.height, at, f.alpha());
                    stack(canvas, assets, &s.pictures, at, Some(new))
                }
                None => stack(canvas, assets, &s.pictures, at, None),
            }
        };
        if s.shown || s.out.is_some() {
            canvas.draw(&assets.image(s.background())?, 0, 0, false);
            match &s.out {
                // The layer fades; its background stays.
                Some(t) => {
                    let mut to = canvas.clone();
                    layer(&mut to, s, assets)?;
                    *canvas = Canvas::blend(canvas, &to, t.value() as f32 / 255.0, None);
                }
                None => layer(canvas, s, assets)?,
            }
        }
        if let Some((name, t)) = &s.over {
            let a = t.value();
            if s.shown && a > 0 {
                canvas.draw_part(&assets.image(name)?, (0, 0, 1280, 720), 0, 0, false, a);
            }
        }
        Ok(())
    }

    /// The opacity a picture has of its own, one byte per pixel: what
    /// `draw` puts on a canvas, read from drawing it over black and over
    /// white.
    fn own_opacity(
        w: u32,
        h: u32,
        mut draw: impl FnMut(&mut Canvas) -> Result<()>,
    ) -> Result<Vec<u8>> {
        let mut over = |bg: u8| -> Result<Canvas> {
            let mut c = Canvas::new(w, h);
            c.fill(0, 0, w, h, [bg, bg, bg, 255]);
            draw(&mut c)?;
            Ok(c)
        };
        let (dark, light) = (over(0)?, over(255)?);
        Ok((0..(w * h) as usize)
            .map(|i| {
                let d: i32 = (0..3)
                    .map(|k| light.rgba[i * 4 + k] as i32 - dark.rgba[i * 4 + k] as i32)
                    .sum();
                (255 - d / 3).clamp(0, 255) as u8
            })
            .collect())
    }

    /// A rule picture the size of a panel, from the top left corner of
    /// its file, laid over the panel at `at` on a screen-size mask that
    /// is 255 elsewhere.
    fn rule_mask(
        &mut self,
        assets: &mut Assets,
        rule: u32,
        at: (i32, i32),
        size: (u32, u32),
        canvas: &Canvas,
    ) -> Option<Arc<Vec<u8>>> {
        let (px, py) = at;
        let (w, h) = size;
        self.rules
            .entry((rule, px, py))
            .or_insert_with(|| {
                let data = assets.data(&format!("{rule:02}.bin")).ok()?;
                let (sw, sh) = (canvas.width as i32, canvas.height as i32);
                let mut m = vec![255u8; (sw * sh) as usize];
                for y in 0..h as i32 {
                    for x in 0..w as i32 {
                        let (dx, dy) = (px + x, py + y);
                        if dx < 0 || dy < 0 || dx >= sw || dy >= sh {
                            continue;
                        }
                        if let Some(&v) = data.get((y * 1280 + x) as usize) {
                            m[(dy * sw + dx) as usize] = v;
                        }
                    }
                }
                Some(Arc::new(m))
            })
            .clone()
    }

    /// The deduction board (`Game.994`): its picture, opening, closing
    /// or changing as the script asked.
    fn draw_board(
        &mut self,
        canvas: &mut Canvas,
        p: &crate::games::apeiria::panels::Panels,
        name: &str,
        assets: &mut Assets,
    ) -> Result<()> {
        use crate::games::apeiria::panels::{BoardKind, BOARD_AT, BOARD_MARKER};
        let (bx, by) = BOARD_AT;
        let img = assets.image(name)?;
        let whole = (0, 0, img.width, img.height);
        let Some(a) = &p.board_anim else {
            canvas.draw(&img, bx, by, false);
            return Ok(());
        };
        match a.kind {
            BoardKind::Open | BoardKind::Close => {
                // About the middle row, whole width.
                let (w, h) = (img.width as f32, img.height as f32);
                let k = a.height();
                if k > 0.0 {
                    let y = by as f32 + h / 2.0 * (1.0 - k);
                    let corners = [[bx as f32, y], [bx as f32 + w, y], [bx as f32, y + h * k]];
                    canvas.draw_sprite(Some(&img), whole, corners, [255; 4], false);
                }
            }
            BoardKind::Fade => {
                if let Some(old) = &a.from {
                    canvas.draw(&assets.image(old)?, bx, by, false);
                }
                let (w, h) = (img.width as f32, img.height as f32);
                let (x, y) = (bx as f32, by as f32);
                let corners = [[x, y], [x + w, y], [x, y + h]];
                canvas.draw_sprite(
                    Some(&img),
                    whole,
                    corners,
                    [255, 255, 255, a.alpha()],
                    false,
                );
            }
            BoardKind::Wipe(rule) => {
                let mut from = canvas.clone();
                if let Some(old) = &a.from {
                    from.draw(&assets.image(old)?, bx, by, false);
                }
                canvas.draw(&img, bx, by, false);
                // The rule picture covers the whole screen.
                let size = (canvas.width, canvas.height);
                let mask = self.rule_mask(assets, rule, (0, 0), size, canvas);
                // The sprite wipe step: the picture's own opacity capped
                // by `level - r`.
                let own = Self::own_opacity(canvas.width, canvas.height, |c| {
                    c.draw(&img, bx, by, false);
                    Ok(())
                })?;
                *canvas = Canvas::blend_capped(
                    &from,
                    canvas,
                    a.level(),
                    mask.as_deref().map(Vec::as_slice),
                    &own,
                );
            }
            BoardKind::Marker(x, y) => {
                canvas.draw(&img, bx, by, false);
                let marker = assets.image(BOARD_MARKER)?;
                let (w, h) = (marker.width as f32, marker.height as f32);
                let k = a.marker_scale();
                let (x0, y0) = (
                    x as f32 + w / 2.0 * (1.0 - k),
                    y as f32 + h / 2.0 * (1.0 - k),
                );
                let corners = [[x0, y0], [x0 + w * k, y0], [x0, y0 + h * k]];
                let part = (0, 0, marker.width, marker.height);
                canvas.draw_sprite(Some(&marker), part, corners, [255; 4], false);
            }
        }
        Ok(())
    }

    /// Light specks rising (hologram, αMAIL panel), added to the screen.
    fn draw_lights(
        canvas: &mut Canvas,
        lights: &crate::games::apeiria::holo::Lights,
        assets: &mut Assets,
    ) -> Result<()> {
        let light = assets.image(crate::games::apeiria::holo::LIGHT)?;
        let (w, h) = (light.width as f32, light.height as f32);
        for p in &lights.specks {
            let Some((x, y, a)) = p.at else { continue };
            let k = p.size as f32 / 100.0;
            let (x, y) = (x as f32, y as f32);
            let corners = [[x, y], [x + w * k, y], [x, y + h * k]];
            canvas.draw_sprite(
                Some(&light),
                (0, 0, light.width, light.height),
                corners,
                [255, 255, 255, a],
                true,
            );
        }
        Ok(())
    }

    /// 景の海のアペイリア's hologram panel (`Game.1013`).
    fn draw_holo(
        &mut self,
        canvas: &mut Canvas,
        holo: &crate::games::apeiria::holo::Holo,
        assets: &mut Assets,
    ) -> Result<()> {
        use crate::games::apeiria::holo::{cut, PANEL_SIZE};
        let panel = assets.image("sld_mini.akb")?;
        let (px, py) = holo.panel_at();
        let (w, h) = PANEL_SIZE;
        let half = (holo.panel.clamp(0, 1) as u32) * h;
        let (her, panel_alpha) = holo.fade_alpha();
        canvas.draw_part(&panel, (0, half, w, h), px, py, false, panel_alpha);
        let key = crate::games::apeiria::holo::Holo {
            offset: (0, 0),
            fade: None,
            lights: None,
            ..holo.clone()
        };
        let img = match &self.holo {
            Some((k, img)) if *k == key => img.clone(),
            _ => {
                let body = assets.image(&holo.body)?;
                let mut c = Canvas::from_rgba(body.width, body.height, body.rgba.clone());
                for f in &holo.faces {
                    let face = assets.image(f)?;
                    overlay_rgba(&mut c, &face);
                }
                let picture = Image {
                    width: c.width,
                    height: c.height,
                    rgba: c.rgba,
                };
                let img = cut(&picture, holo.window(), holo.alpha());
                self.holo = Some((key, img.clone()));
                img
            }
        };
        let img = if her < 255 {
            crate::games::apeiria::panels::faded(&img, her)
        } else {
            img
        };
        let (x, y) = holo.window_at();
        match holo.wipe() {
            // She wipes in over what is drawn so far.
            Some((rule, t)) => {
                let from = canvas.clone();
                canvas.draw_scaled(&img, x, y, holo.factor());
                // The rule picture is the panel's size in the top left
                // corner of a screen: it is laid over the panel.
                let mask = self.rule_mask(assets, rule, (px, py), (w, h), canvas);
                // The sprite wipe step: her own opacity capped by
                // `level - r`.
                let own = Self::own_opacity(canvas.width, canvas.height, |c| {
                    c.draw_scaled(&img, x, y, holo.factor());
                    Ok(())
                })?;
                *canvas = Canvas::blend_capped(
                    &from,
                    canvas,
                    t,
                    mask.as_deref().map(Vec::as_slice),
                    &own,
                );
            }
            None => canvas.draw_scaled(&img, x, y, holo.factor()),
        }
        if let Some(lights) = &holo.lights {
            Self::draw_lights(canvas, lights, assets)?;
        }
        Ok(())
    }

    /// A part of `parts` as an alpha mask filled with `rgb` (景の海の
    /// アペイリア's window and name plate); the window opacity is applied
    /// when it is drawn.
    fn tinted(&mut self, parts: &Image, part: (u32, u32, u32, u32), rgb: [u8; 3]) -> Arc<Image> {
        if let Some(img) = self.tinted.get(&(part, rgb)) {
            return img.clone();
        }
        let (l, t, w, h) = part;
        let w = w.min(parts.width.saturating_sub(l));
        let h = h.min(parts.height.saturating_sub(t));
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in t..t + h {
            for x in l..l + w {
                let a = parts.rgba[((y * parts.width + x) * 4 + 3) as usize];
                rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], a]);
            }
        }
        let img = Arc::new(Image {
            width: w,
            height: h,
            rgba,
        });
        if self.tinted.len() > 16 {
            self.tinted.clear();
        }
        self.tinted.insert((part, rgb), img.clone());
        img
    }

    /// Name plate of 景の海のアペイリア, read from the executable: a left
    /// cap, 14-pixel middle pieces for the name's width and a right end
    /// with its flourish, from row 584 of `message_p.akb`, each over the
    /// same piece of row 643 filled with the window colour. The name goes
    /// 69 pixels in and 17 down; the plate's place was measured under Wine.
    fn apeiria_name_plate(
        &mut self,
        canvas: &mut Canvas,
        parts: &Arc<Image>,
        name: &str,
        rgb: [u8; 3],
        alpha: u8,
        x: i32,
    ) {
        let pos = (x, 498);
        const CAP: u32 = 69;
        const PIECE: u32 = 14;
        const END: (u32, u32) = (81, 218);
        const HEIGHT: u32 = 59;
        const ROW: u32 = 584;
        const MASK_ROW: u32 = 643;
        const NAME_SIZE: f32 = 24.0;
        let Some(width) = self.text.as_ref().map(|t| t.width(name, NAME_SIZE)) else {
            return;
        };
        let n = (width / PIECE as f32).ceil().max(0.0) as u32;
        let mut pieces = vec![(0, CAP, 0)];
        pieces.extend((0..n).map(|i| (CAP, PIECE, CAP + PIECE * i)));
        pieces.push((END.0, END.1, CAP + PIECE * n));
        for (sx, w, dx) in pieces {
            let x = pos.0 + dx as i32;
            let mask = self.tinted(parts, (sx, MASK_ROW, w, HEIGHT), rgb);
            canvas.draw_part(
                &mask,
                (0, 0, mask.width, mask.height),
                x,
                pos.1,
                false,
                alpha,
            );
            canvas.draw_part(parts, (sx, ROW, w, HEIGHT), x, pos.1, false, 255);
        }
        if let Some(tr) = &self.text {
            let (x, y) = (pos.0 + CAP as i32, pos.1 + 17);
            tr.draw_line(canvas, name, x as f32, y as f32 + 21.0, NAME_SIZE, [255; 4]);
        }
    }

    /// Draws the E-mote pictures and everything above them (layers,
    /// effects, the message window) over [`Renderer::render_under`].
    pub fn render_over(
        &mut self,
        mut canvas: Canvas,
        scene: &Scene,
        assets: &mut Assets,
        window: bool,
        text: bool,
    ) -> Result<Canvas> {
        let mut lo = i32::MIN;
        #[cfg(feature = "emote")]
        self.draw_emotes(&mut canvas, scene, assets, &mut lo);
        self.k1_low(&mut canvas, scene, assets, &mut lo, kimaten1::fx::LOW + 1);

        for (id, name) in &scene.layers {
            if self.layer_under_characters(*id) {
                continue;
            }
            draw_layer(&mut canvas, scene, assets, *id, name)?;
        }
        if let Some((c, a)) = scene.dim {
            let rgba = [(c >> 16) as u8, (c >> 8) as u8, c as u8, a];
            canvas.fill(0, 0, canvas.width, canvas.height, rgba);
        }
        if !scene.effects.sprites.is_empty() {
            let k1 = self.title == Title::Kimaten1;
            let nanairo = self.title == Title::Nanairo;
            self.effects
                .draw_where(&mut canvas, &scene.effects, assets, |s| {
                    !(k1 && kimaten1::fx::is_low(s))
                        && !(nanairo
                            && (crate::games::nanairo::figures::is_under(s)
                                || crate::games::nanairo::video::is_background(s)))
                });
        }
        if scene.snow {
            self.snow
                .get_or_insert_with(Default::default)
                .draw(&mut canvas, assets);
        }
        if let Some(z) = scene.zoom.filter(|&z| z > 100) {
            let z = z as f32 / 100.0;
            let (w, h) = (self.size().0 as f32, self.size().1 as f32);
            canvas.zoom_whole(z, -w * (z - 1.0) / 2.0, -h * (z - 1.0) / 2.0);
        }

        if let Some(mail) = &scene.mail {
            use crate::games::apeiria::mail::{Mail, WIPE_RULE};
            match mail.anim {
                None => mail.draw(&mut canvas, assets, self.text.as_ref())?,
                // It wipes in over what is drawn so far.
                Some(a) if a.opening => {
                    let from = canvas.clone();
                    mail.draw(&mut canvas, assets, self.text.as_ref())?;
                    let (at, size) = Mail::panel();
                    let mask = self.rule_mask(assets, WIPE_RULE, at, size, &canvas);
                    // The rule wipe of a sprite: the
                    // panel's own opacity is capped by `level - r`.
                    let own = Self::own_opacity(canvas.width, canvas.height, |c| {
                        mail.draw(c, assets, None)
                    })?;
                    canvas = Canvas::blend_capped(
                        &from,
                        &canvas,
                        a.level(),
                        mask.as_deref().map(Vec::as_slice),
                        &own,
                    );
                }
                // It shrinks about its middle as it draws itself.
                Some(_) => mail.draw(&mut canvas, assets, self.text.as_ref())?,
            }
            if let Some(lights) = &mail.lights {
                Self::draw_lights(&mut canvas, lights, assets)?;
            }
        }
        if let Some(ms) = &scene.mail_select {
            ms.draw(&mut canvas, assets)?;
        }
        if scene.text.is_some() && window && self.title == Title::Doukyuusei {
            let (color, opacity) = self.window;
            let rgb = color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
            let parts = assets.image("message_p.akb")?;
            let band = self.tinted(&parts, crate::games::doukyuusei::window::BAND, rgb);
            let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
            if self.douk_font.is_none() {
                self.douk_font = Some(crate::games::doukyuusei::window::Font::load(assets)?);
            }
            let font = self.douk_font.as_ref().unwrap();
            let speaker = scene.speaker_name.as_deref();
            crate::games::doukyuusei::window::draw_window(
                &mut canvas,
                assets,
                font,
                (&band, alpha),
                speaker,
                scene.speaker_hero,
                scene.speaker_icon,
            )?;
            if text {
                self.draw_text_at(&mut canvas, scene, None, (0, 0));
            }
        } else if self.title == Title::Nanairo
            && ((scene.text.is_some() && window)
                || crate::games::nanairo::effects::window_fading(&scene.effects).is_some())
        {
            use crate::games::nanairo::window;
            // The mask filled with the window colour, at the window's
            // opacity (times the fade's while the window goes away).
            let (color, opacity) = self.window;
            let opacity = opacity
                * crate::games::nanairo::effects::window_fading(&scene.effects)
                    .map_or(1.0, |a| a as f32 / 255.0);
            let rgb = color.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8);
            let parts = assets.image(window::SHEET)?;
            let band = self.tinted(&parts, window::BAND, rgb);
            let alpha = (opacity.clamp(0.0, 1.0) * 255.0) as u8;
            let part = (0, 0, band.width, band.height);
            canvas.draw_part(&band, part, 0, window::TOP, false, alpha);
            crate::games::nanairo::stage::draw(&mut canvas, assets, scene, self.text())?;
            if text {
                self.draw_text_at(&mut canvas, scene, None, (0, 0));
            }
        } else if scene.text.is_some() && window && self.title == Title::Kimaten2 {
            self.kimaten2_window(&mut canvas, scene, assets)?;
            if text {
                self.draw_text_at(&mut canvas, scene, None, (0, 0));
            }
        } else if scene.text.is_some() && window && self.title == Title::Kimaten1 {
            let parts = assets.image("message_p.akb")?;
            let (color, opacity) = self.window;
            let alpha = (opacity.clamp(0.0, 1.0) * 255.0) as u8;
            let rgb = color.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8);
            kimaten1::window::draw_band(&mut canvas, &parts, rgb, alpha);
            if text {
                self.draw_text_at(&mut canvas, scene, None, (0, 0));
                // The speaker's name is a line of its own above the text.
                if let (Some(name), Some(tr)) = (&scene.speaker_name, &self.text) {
                    let l = self.text_layout;
                    let y = l.baseline - l.line;
                    self.draw_edged(tr, &mut canvas, name, l.left, y);
                }
            }
        } else if scene.text.is_some() && window {
            let parts = assets.image("message_p.akb")?;
            let (color, opacity) = self.window;
            let alpha = (opacity.clamp(0.0, 1.0) * 255.0) as u8;
            if self.title.is_apeiria() {
                // The band's alpha masks the window colour; the texture
                // goes over it at the same opacity.
                let top = APEIRIA_WINDOW_TOP;
                let rgb = color.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8);
                let band = self.tinted(&parts, APEIRIA_WINDOW_BAND, rgb);
                let part = (0, 0, band.width, band.height);
                canvas.draw_part(&band, part, 0, top, false, alpha);
                canvas.draw_part(&parts, APEIRIA_WINDOW_TEXTURE, 0, top, false, alpha);
                if let (true, Some((body, face))) = (scene.portrait_visible, &scene.portrait) {
                    let img = self.character_with(
                        assets,
                        body,
                        face.as_deref(),
                        scene.portrait_cheeks.as_deref(),
                    )?;
                    let (x, y, s) = crate::games::apeiria::characters::PORTRAIT;
                    let crop = crate::games::apeiria::characters::portrait_window(body);
                    let img = crate::games::apeiria::holo::cut(&img, crop, 255);
                    canvas.draw_scaled(&img, x, y, s);
                }
                // The plate makes room for a portrait from when one is set
                // (Game.10 subs 6 and 13) until it goes (sub 11).
                let plate_x = if scene.portrait.is_some() { 210 } else { 47 };
                if let Some(name) = &scene.speaker_name {
                    self.apeiria_name_plate(&mut canvas, &parts, name, rgb, alpha, plate_x);
                }
            } else {
                canvas.draw_part(&parts, WINDOW_BAND, 0, WINDOW_TOP, false, alpha);
                // The doujin game's window is the shaded band alone.
                if self.title != Title::Doujin {
                    canvas.draw_part(&parts, WINDOW_TEXTURE, 0, WINDOW_TOP, false, 255);
                }
            }
            if color != [0.0; 3] && !self.title.is_apeiria() {
                let rgb = color.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8);
                let (_, _, w, h) = WINDOW_BAND;
                canvas.fill(0, WINDOW_TOP, w, h, [rgb[0], rgb[1], rgb[2], alpha / 2]);
            }
            let portrait = scene.portrait.as_ref().filter(|_| !self.title.is_apeiria());
            if let (true, Some((body, face))) = (scene.portrait_visible, portrait) {
                let img = self.character(assets, body, face.as_deref())?;
                if self.title == Title::Doujin {
                    crate::games::doujin::window::draw_portrait(&mut canvas, &img, 0);
                } else {
                    let (x, y) = PORTRAIT_POS;
                    canvas.draw_scaled(&img, x, y, PORTRAIT_SCALE);
                }
            }
            if let (true, Some((body, face)), Title::Doujin) =
                (scene.portrait2_visible, &scene.portrait2, self.title)
            {
                let img = self.character_with(
                    assets,
                    body,
                    face.as_deref(),
                    scene.portrait2_over.as_deref(),
                )?;
                crate::games::doujin::window::draw_portrait(&mut canvas, &img, 1);
            }
            if let Some(row) = scene.speaker {
                let sheet = assets.localized_image("nameplate.akb", self.language)?;
                let (w, h) = NAMEPLATE_SIZE;
                let (x, y) = NAMEPLATE_POS;
                canvas.draw_part(&sheet, (0, h * row as u32, w, h), x, y, false, 255);
            }
            if text {
                // Shaken with the rest below.
                self.draw_text_at(&mut canvas, scene, None, (0, 0));
                if let (Title::Doujin, Some(name), Some(tr)) =
                    (self.title, &scene.speaker_name, &self.text)
                {
                    use crate::games::doujin::window::{NAME_BASELINE, NAME_LEFT, NAME_SIZE};
                    let white = [255, 255, 255, 255];
                    let (x, y, z) = (NAME_LEFT, NAME_BASELINE, NAME_SIZE);
                    match self.text_layout.edge {
                        TextEdge::Soft => tr.draw_line(&mut canvas, name, x, y, z, white),
                        TextEdge::Drop => tr.draw_dropped(&mut canvas, name, x, y, z, white),
                        TextEdge::Outline => {
                            tr.draw_bold_outlined(&mut canvas, name, x, y, z, white)
                        }
                    }
                }
            }
        }
        if let Some(comic) = &scene.comic {
            comic.draw(&mut canvas, assets, self.text());
        }
        if let Some(c) = scene.cover {
            let rgb = [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255];
            canvas.fill(0, 0, canvas.width, canvas.height, rgb);
        }
        if let Some(name) = &scene.flash {
            canvas.fill(0, 0, canvas.width, canvas.height, [0, 0, 0, 255]);
            let img = assets.image(name)?;
            canvas.draw(&img, 0, 0, false);
        }
        if scene.shake != (0, 0) {
            canvas.shift(scene.shake.0, scene.shake.1);
        }
        Ok(canvas)
    }
}

/// Alpha-composites `top` over `canvas` (same size).
fn overlay_rgba(canvas: &mut Canvas, top: &Image) {
    let n = (canvas.width.min(top.width) * canvas.height.min(top.height)) as usize;
    if top.width != canvas.width {
        return;
    }
    for i in 0..n {
        let s = &top.rgba[i * 4..i * 4 + 4];
        let a = s[3] as u32;
        if a == 0 {
            continue;
        }
        let d = &mut canvas.rgba[i * 4..i * 4 + 4];
        let da = d[3] as u32;
        // Weights over 255 so that the colour is an exact mean of the
        // two (no overshoot when the alpha is small).
        let den = a * 255 + da * (255 - a);
        for k in 0..3 {
            let num = s[k] as u32 * a * 255 + d[k] as u32 * da * (255 - a);
            d[k] = (num / den.max(1)) as u8;
        }
        let out_a = den / 255;
        d[3] = out_a as u8;
    }
}

/// Depth of the model under a key in きまぐれテンプテーション: slot 0 is at
/// 3, the slots behind it lower, the companion above them.
#[cfg(feature = "emote")]
fn k1_depth(key: i32) -> i32 {
    if key == COMPANION {
        kimaten1::fx::LOW + 1
    } else {
        3 - key.clamp(0, 3)
    }
}

/// Key of the companion E-mote picture among the slots.
#[cfg(feature = "emote")]
const COMPANION: i32 = i32::MIN;

/// The scene's E-mote pictures back to front: standing models from the
/// last slot to slot 0 (the engine gives slot 0 the highest order), then the
/// companion.
#[cfg(feature = "emote")]
fn emote_order(scene: &Scene) -> Vec<(i32, &crate::scene::Emote)> {
    // The models that are going lie behind the others.
    crate::games::kimaten1::effects::ghosts(scene)
        .chain(
            scene
                .emotes
                .iter()
                .rev()
                .map(|(k, e)| (*k, e))
                .chain(scene.emote.iter().map(|e| (COMPANION, e))),
        )
        .collect()
}

/// Draws a sprite layer, or the window of a taller or wider picture that
/// its view shows.
fn draw_layer(
    canvas: &mut Canvas,
    scene: &Scene,
    assets: &mut Assets,
    id: i32,
    name: &str,
) -> Result<()> {
    let img = assets.image(name)?;
    let (vx, vy) = scene.layer_offset(id);
    if (vx, vy) == (0, 0) {
        canvas.draw(&img, 0, 0, false);
    } else {
        let (x, y) = ((-vx).max(0), (-vy).max(0));
        let part = (
            vx.max(0) as u32,
            vy.max(0) as u32,
            canvas.width.saturating_sub(x as u32),
            canvas.height.saturating_sub(y as u32),
        );
        canvas.draw_part(&img, part, x, y, false, 255);
    }
    Ok(())
}

/// How the model drawn under `key` fades or whitens, if it does; a model
/// that is gone (opacity 0) is not drawn.
#[cfg(feature = "emote")]
fn emote_fx(scene: &Scene, key: i32) -> Option<(u8, u8)> {
    crate::games::kimaten1::effects::emote_fx(scene, key)
}

/// How far the model drawn under `key` is moved sideways, in pixels.
#[cfg(feature = "emote")]
fn emote_shift(scene: &Scene, key: i32) -> i32 {
    crate::games::kimaten1::effects::emote_shift(scene, key)
}

/// Draws a model picture at `opacity` with the model's colour byte (`None`:
/// as it is). The engine multiplies each colour channel by twice the byte
/// over 255, so 0x80 leaves the model as it is and 0xff doubles it, up to
/// white; the opacity is not touched by it.
#[cfg(feature = "emote")]
fn draw_faded(canvas: &mut Canvas, img: &Arc<Image>, x: f32, y: f32, fx: Option<(u8, u8)>) {
    let (x, y) = (x.round() as i32, y.round() as i32);
    let Some((alpha, byte)) = fx else {
        canvas.draw(img, x, y, false);
        return;
    };
    if alpha == 0 {
        return;
    }
    let img = if byte == 0x80 {
        img.clone()
    } else {
        let mut t = (**img).clone();
        for px in t.rgba.chunks_exact_mut(4) {
            for c in &mut px[..3] {
                *c = model_colour(*c, byte);
            }
        }
        Arc::new(t)
    };
    canvas.draw_part(&img, (0, 0, img.width, img.height), x, y, false, alpha);
}

/// One colour channel of a model picture under the model's colour byte.
#[cfg(feature = "emote")]
fn model_colour(c: u8, byte: u8) -> u8 {
    ((c as u32 * byte as u32 * 2 + 127) / 255).min(255) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two faint layers of one colour stay that colour (the sum of the
    /// weighted colours is not allowed to wrap round).
    #[test]
    fn overlay_of_faint_pixels_keeps_the_colour() {
        let mut canvas = Canvas::from_rgba(1, 1, vec![42, 255, 137, 1]);
        let top = Image {
            width: 1,
            height: 1,
            rgba: vec![42, 255, 137, 1],
        };
        overlay_rgba(&mut canvas, &top);
        assert_eq!(&canvas.rgba[..3], &[42, 255, 137]);
    }

    fn solid(w: u32, h: u32, px: [u8; 4]) -> Image {
        Image {
            width: w,
            height: h,
            rgba: px.repeat((w * h) as usize),
        }
    }

    #[test]
    fn green_key_and_alpha() {
        let mut c = Canvas::new(4, 1);
        c.draw(&Arc::new(solid(2, 1, [0, 255, 0, 255])), 0, 0, true);
        assert_eq!(&c.rgba[..4], &[0, 0, 0, 255]);
        c.draw(&Arc::new(solid(2, 1, [200, 100, 50, 128])), 2, 0, false);
        assert_eq!(&c.rgba[8..12], &[100, 50, 25, 255]);
    }

    #[test]
    fn scaled_draw_averages() {
        let mut img = solid(2, 2, [255, 255, 255, 255]);
        img.rgba[0..4].copy_from_slice(&[0, 0, 0, 255]);
        let mut c = Canvas::new(1, 1);
        c.draw_scaled(&Arc::new(img), 0.0, 0.0, 0.5);
        assert_eq!(c.rgba[0], 191);
    }

    #[test]
    fn blend_with_rule() {
        let from = Canvas::new(2, 1);
        let mut to = Canvas::new(2, 1);
        to.rgba = vec![200, 200, 200, 255, 200, 200, 200, 255];
        let half = Canvas::blend(&from, &to, 0.5, None);
        assert_eq!(half.rgba[0], 100);
        // Pixel 0 changes first (mask 0), pixel 1 last (mask 255).
        let r = Canvas::blend(&from, &to, 0.5, Some(&[0, 255]));
        assert_eq!((r.rgba[0], r.rgba[4]), (200, 0));
        let done = Canvas::blend(&from, &to, 1.0, Some(&[0, 255]));
        assert_eq!(done.rgba, to.rgba);
    }

    #[test]
    fn zoom_keeps_corners() {
        let mut img = solid(2, 1, [0, 0, 0, 255]);
        img.rgba[4..8].copy_from_slice(&[200, 200, 200, 255]);
        let mut c = Canvas::new(4, 1);
        c.draw_zoomed(&Arc::new(img), 0.0, 0.0, 2.0);
        assert_eq!((c.rgba[0], c.rgba[12]), (0, 200));
        assert!(c.rgba[4] > 0 && c.rgba[4] < 200);
    }

    #[test]
    fn shift_moves_picture() {
        let mut c = Canvas::new(2, 1);
        c.rgba[0] = 9;
        c.shift(1, 0);
        assert_eq!((c.rgba[0], c.rgba[4]), (0, 9));
    }

    #[test]
    fn face_over_body() {
        let mut body = Canvas::from_rgba(1, 1, vec![10, 10, 10, 255]);
        overlay_rgba(&mut body, &solid(1, 1, [250, 0, 0, 255]));
        assert_eq!(body.rgba, [250, 0, 0, 255]);
    }
}

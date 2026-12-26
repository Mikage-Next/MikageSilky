//! Software renderer: composes a [`Scene`] into one RGBA frame.
//!
//! The headless runner writes these frames to PNG; the desktop player will
//! draw the same layers with the GPU. Layout values marked "provisional"
//! are not confirmed against the original engine yet.

use std::collections::HashMap;
use std::sync::Arc;

use silky_format::akb::Image;

use crate::assets::{Assets, Language};
use crate::games::{butterflyseeker, kimaten1, kimaten2, nanairo};
use crate::scene::Scene;
use crate::text::TextRenderer;
use crate::{screen_size, Result};
use silky_format::game::Title;

pub use crate::canvas::Canvas;
#[cfg(feature = "emote")]
use crate::canvas::ModelLook;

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
            // バタフライシーカー: the text box of the executable (27 cells
            // of 28 pixels, lines 40 apart), bold with a black edge; not
            // compared under Wine yet.
            Title::ButterflySeeker | Title::ChaosNightmare => Self {
                left: butterflyseeker::window::TEXT_LEFT,
                baseline: butterflyseeker::window::TEXT_BASELINE,
                width: butterflyseeker::window::TEXT_WIDTH,
                line: butterflyseeker::window::TEXT_LINE,
                size: 24.0,
                wide_advance: butterflyseeker::window::TEXT_CELL / 24.0,
                edge: TextEdge::Outline,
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
            // Measured under Wine: glyphs about 24 pixels tall in 28-pixel
            // cells (Font.0(28, 28)) from x = 152 (the full-width space
            // that starts most lines ends at 180), lines 42 apart, 30 cells
            // to a line and closing marks past that. Messages of four lines
            // have smaller cells (see `sized`).
            Title::Apeiria | Title::Casablanca => Self {
                left: 152.0,
                baseline: 598.0,
                width: 30.0 * 28.0,
                line: 42.0,
                size: 24.0,
                wide_advance: 28.0 / 24.0,
                edge: TextEdge::Outline,
                cells: true,
            },
            // 言の葉舞い散る夏の風鈴: 景の海のアペイリア's text box with cells
            // of 28 pixels and lines 40 apart, as its scripts set; the first
            // line's glyphs are on rows 576..598 under Wine.
            Title::Kotonatsu => Self {
                left: 152.0,
                baseline: 596.0,
                width: 30.0 * 28.0,
                line: 40.0,
                size: 24.0,
                wide_advance: 28.0 / 24.0,
                edge: TextEdge::Outline,
                cells: true,
            },
            // 缶詰少女ノ終末世界: the same letters from x = 260, lines 36
            // apart.
            Title::Kanoseka => Self {
                left: 261.0,
                baseline: 553.0,
                width: 30.0 * 28.0,
                line: 36.0,
                size: 24.0,
                wide_advance: 28.0 / 24.0,
                edge: TextEdge::Outline,
                cells: true,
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

impl TextLayout {
    /// The layout with the cells and line distance a message is set in.
    fn sized(self, cell: Option<(i32, i32)>) -> Self {
        let Some((cell, line)) = cell else {
            return self;
        };
        let usual = self.size * self.wide_advance;
        let size = self.size * cell as f32 / usual;
        Self {
            baseline: self.baseline - (usual - cell as f32) * TEXT_RISE,
            line: line as f32,
            size,
            ..self
        }
    }
}

/// How much higher the letters stand per pixel their cell is smaller.
const TEXT_RISE: f32 = 2.4;

pub struct Renderer {
    pub(crate) text: Option<TextRenderer>,
    language: Language,
    characters: HashMap<(String, Option<String>, Option<String>), Arc<Image>>,
    /// 景の海のアペイリア: alpha masks of `message_p.akb` filled with the
    /// window colour, by sheet part and colour.
    tinted: HashMap<((u32, u32, u32, u32), [u8; 3]), Arc<Image>>,
    /// Message window colour (RGB, 0..1) and opacity (settings).
    pub window: ([f32; 3], f32),
    /// なないろリンカネーション: how far its message window was dragged
    /// from its place.
    pub(crate) nanairo_shift: i32,
    /// 缶詰少女ノ終末世界: how far its message window was dragged up.
    pub(crate) kanoseka_shift: i32,
    /// 缶詰少女ノ終末世界: the window's band, by colour and opacity.
    pub(crate) kanoseka_band: Option<(([u8; 3], u32), Arc<Image>)>,
    /// Output pixels per game pixel, for text (see [`Canvas::present`]).
    pub scale: f32,
    /// Frames are recorded for a GPU compositor instead of drawn.
    pub record: bool,
    /// Game whose message window is drawn.
    pub(crate) title: Title,
    pub text_layout: TextLayout,
    /// Name plate rows by speaker name (きまぐれテンプテーション2), for the
    /// language they were made for.
    speaker_rows: Option<(Language, HashMap<String, usize>)>,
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
    pub(crate) holo: Option<(crate::games::apeiria::holo::Holo, Arc<Image>)>,
    /// Rule pictures of the hologram's wipe laid over the panel, by rule
    /// and the panel's place.
    rules: std::collections::HashMap<(u32, i32, i32), Option<Arc<Vec<u8>>>>,
    /// Pictures with their opacity scaled, by name and opacity.
    pub(crate) faded: HashMap<(String, u8), Arc<Image>>,
    /// 言の葉舞い散る夏の風鈴: the pages of text drawn.
    pub(crate) libretto: crate::games::kotonatsu::libretto::Pictures,
    /// 言の葉舞い散る夏の風鈴: the two pictures of `Game.2014`, put together.
    pub(crate) sequence: [Option<std::sync::Arc<silky_format::akb::Image>>; 2],
    /// 景の海のアペイリア: the shaking copy of the picture, once made.
    pub(crate) ghost: Option<(crate::games::apeiria::shake::Ghost, Arc<Image>)>,
    /// 景の海のアペイリア: pictures its effects made.
    pub(crate) effects: crate::games::apeiria::effects::Drawn,
    /// 同級生 Remake: its bitmap fonts, loaded with the first message.
    douk_font: Option<crate::games::doukyuusei::window::Font>,
    /// バタフライシーカー: the message window picture, by its fill colour
    /// and mask alpha.
    bs_window: Option<(([u8; 3], u8), Arc<Image>)>,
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
            nanairo_shift: 0,
            kanoseka_shift: 0,
            kanoseka_band: None,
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
            ghost: None,
            libretto: Default::default(),
            sequence: Default::default(),
            effects: Default::default(),
            douk_font: None,
            bs_window: None,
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
    pub(crate) fn character(
        &mut self,
        assets: &mut Assets,
        body: &str,
        face: Option<&str>,
    ) -> Result<Arc<Image>> {
        self.character_with(assets, body, face, None)
    }

    /// Body with its expression and a second picture over that drawn on,
    /// cached.
    pub(crate) fn character_with(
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
            // These programs give the pixels the top's colour and keep the
            // body's alpha: on a see-through body the face shows as faintly.
            let keep_alpha =
                self.title.is_apeiria() || self.title.is_butterfly() || self.title == Title::Doujin;
            for (i, top) in tops.into_iter().enumerate() {
                let rows = (i < faces && self.title == Title::Nanairo)
                    .then(|| nanairo::stage::face_rows(assets, top))
                    .flatten();
                let top = assets.image(top)?;
                if let Some(rows) = rows {
                    nanairo::stage::put_face(&mut canvas.rgba, canvas.width, &top, rows);
                } else if keep_alpha && (i >= faces || self.title != Title::Doujin) {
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
    pub(crate) fn speaker_row(&mut self, assets: &Assets, name: &str) -> Option<usize> {
        if self
            .speaker_rows
            .as_ref()
            .is_none_or(|(l, _)| *l != self.language)
        {
            let rows = kimaten2::speaker_rows(assets.game());
            self.speaker_rows = Some((self.language, rows));
        }
        self.speaker_rows.as_ref()?.1.get(name).copied()
    }

    /// Draws the message text of the scene, only its first `limit`
    /// characters if given (the layout stays that of the whole text).
    pub fn draw_text(&self, canvas: &mut Canvas, scene: &Scene, limit: Option<usize>) {
        if scene.cover.is_some() {
            return;
        }
        let (dx, dy) = scene.shake;
        self.draw_text_at(canvas, scene, limit, (dx, dy + self.kanoseka_shift));
    }

    /// Draws one line of message text with the title's edge.
    pub(crate) fn draw_edged(
        &self,
        tr: &TextRenderer,
        canvas: &mut Canvas,
        line: &str,
        x: f32,
        y: f32,
        size: f32,
    ) {
        let white = [255, 255, 255, 255];
        match self.text_layout.edge {
            TextEdge::Soft => tr.draw_line(canvas, line, x, y, size, white),
            TextEdge::Drop => tr.draw_dropped(canvas, line, x, y, size, white),
            TextEdge::Outline => tr.draw_bold_outlined(canvas, line, x, y, size, white),
        }
    }

    pub(crate) fn draw_text_at(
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
        let l = self.text_layout.sized(scene.text_cell);
        let (plain, rubies) = silky_vm::split_ruby(text);
        let mut left = limit.unwrap_or(usize::MAX);
        // Each line with the number of plain characters before it (a line
        // break counts as one).
        let mut lines = Vec::new();
        let mut at = 0;
        for para in plain.split('\n') {
            let wrapped = if self.title.is_butterfly() || self.title.is_apeiria() {
                butterflyseeker::window::wrap(para, l.width, |c| tr.advance(c, l.size))
            } else {
                tr.wrap(para, l.size, l.width)
            };
            for line in wrapped {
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
            self.draw_edged(tr, canvas, &shown, x, y, l.size);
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
                // The colour byte is already in the picture, per mesh.
                let fx = emote_fx(scene, key).map(|(alpha, _)| (alpha, 0x80));
                draw_faded(canvas, &img, x + dx, y, fx);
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
                if let Some(frame) = stage.frame(canvas.scale()) {
                    // The colour byte works per mesh; the opacity on the
                    // picture.
                    let look = emote_fx(scene, key).map_or(ModelLook::PLAIN, |fx| ModelLook {
                        alpha: fx.0,
                        tint: model_tint(fx.1),
                        dx: emote_shift(scene, key) as f32,
                    });
                    canvas.draw_model(&frame, look);
                }
            }
        }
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
                let image = match emote_fx(scene, key) {
                    Some((_, byte)) if byte != 0x80 => {
                        stage.image_tinted(self.emote_gpu.as_mut(), model_tint(byte))
                    }
                    _ => stage.image(self.emote_gpu.as_mut()),
                };
                out.extend(image.map(|(img, x, y)| (key, img, x, y)));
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

    /// Titles whose backgrounds may be films (`Movie.0`, `Movie.1`).
    fn plays_films(&self) -> bool {
        matches!(self.title, Title::Nanairo | Title::Fuyukuru) || self.title.is_apeiria()
    }

    /// Keeps the background as composed so far for the effects made from
    /// it (缶詰少女ノ終末世界), while one is up.
    fn keep_layer0(&mut self, canvas: &Canvas, scene: &Scene) {
        let wanted = scene
            .effects
            .sprites
            .iter()
            .any(|s| matches!(s.look, crate::games::apeiria::anim::Look::Kano(_)));
        if !wanted {
            return;
        }
        let key = format!(
            "{:?}{:?}{}{:?}{:?}",
            scene.background,
            scene.background_offset,
            scene.background_zoom,
            scene.overlays,
            scene.anime
        );
        if self.effects.kano.key() != key {
            let c = canvas.rasterize();
            let image = Image {
                width: c.width,
                height: c.height,
                rgba: c.rgba,
            };
            self.effects.kano.layer0 = Some((key, Arc::new(image)));
        }
    }

    /// Sprite layers the script loads pictures into without showing them:
    /// the work surfaces of 缶詰少女ノ終末世界's effects.
    fn layer_hidden(&self, id: i32) -> bool {
        self.title == Title::Kanoseka && (2..=7).contains(&id)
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
        if let Some(slide) = &scene.slide {
            return self.render_slide(scene, slide, assets);
        }
        let mut canvas = self.canvas();
        if let (None, Some(town)) = (&scene.background, &scene.town) {
            town.draw(&mut canvas, assets, self.language)?;
        }
        // 景の海のアペイリア: a voice line's new event picture comes in over
        // the old one, drawn below.
        let (shown_bg, shown_overlays) = crate::games::apeiria::vo::picture_under(scene);
        // Some films have no still among the pictures.
        let film =
            self.plays_films() && crate::games::nanairo::video::background_up(&scene.effects);
        if let Some(bg) = shown_bg
            .as_deref()
            .filter(|bg| !film || assets.image(bg).is_ok())
        {
            let mut img = assets.image(bg)?;
            // The game copies the picture without its opacity.
            if self.title.is_apeiria() && img.rgba.chunks_exact(4).any(|p| p[3] != 255) {
                let mut whole = (*img).clone();
                whole.rgba.chunks_exact_mut(4).for_each(|p| p[3] = 255);
                img = Arc::new(whole);
            }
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
        for name in shown_overlays.values() {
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
                        let text = text.replace("\\n", "\n");
                        let lines = crate::games::apeiria::mail::body_lines(&text, NOTE_COLUMNS);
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
        // 景の海のアペイリア: the mail list drawn into the background.
        if let Some((rows, checked)) = &scene.panels.mail_rows {
            crate::games::apeiria::mail_select::draw_list(&mut canvas, assets, rows, *checked)?;
        }
        // 景の海のアペイリア: the shaking copy of the picture.
        self.draw_ghost(&mut canvas, scene, assets)?;
        // 景の海のアペイリア: what a dropped slide left in the background.
        if self.title.is_apeiria() {
            self.draw_slides(&mut canvas, &scene.panels, assets, true)?;
        }
        // 景の海のアペイリア: the DNA PC's monitor and the hologram panel
        // lie under the characters.
        if scene.panels.monitor {
            let img = assets.image(crate::games::apeiria::panels::MONITOR)?;
            canvas.draw(&img, 0, 0, false);
        }
        if let Some(holo) = scene.holo.as_ref().filter(|h| h.shown) {
            self.draw_holo(&mut canvas, holo, scene.vo_fade.as_ref(), assets)?;
        }
        // 景の海のアペイリア: the slides (priorities 0 to 2) lie under the
        // standing characters (5 to 8).
        if self.title.is_apeiria() {
            self.draw_slides(&mut canvas, &scene.panels, assets, false)?;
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
        // 景の海のアペイリア: the swarms and their smoke.
        if self.title.is_apeiria() {
            self.draw_swarm(&mut canvas, &scene.panels, assets)?;
        }
        // なないろリンカネーション: the glow behind the figures.
        if self.plays_films() && !scene.effects.sprites.is_empty() {
            let nanairo = self.title == Title::Nanairo;
            self.effects
                .draw_where(&mut canvas, &scene.effects, assets, |s| {
                    (nanairo && crate::games::nanairo::figures::is_under(s))
                        || crate::games::nanairo::video::is_background(s)
                });
        }
        // 言の葉舞い散る夏の風鈴: speed lines and petals behind them.
        if self.title == Title::Kotonatsu && !scene.effects.sprites.is_empty() {
            use crate::games::kotonatsu::effects::CHARACTERS;
            self.effects
                .draw_where(&mut canvas, &scene.effects, assets, |s| s.z < CHARACTERS);
        }
        // 缶詰少女ノ終末世界: what the effects do to the background.
        if self.title == Title::Kanoseka && !scene.effects.sprites.is_empty() {
            use crate::games::kanoseka::effects::CHARACTERS;
            self.keep_layer0(&canvas, scene);
            self.effects
                .draw_where(&mut canvas, &scene.effects, assets, |s| s.z < CHARACTERS);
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
            let (dx, top) = if self.title == Title::Kotonatsu {
                let (dx, _) = crate::games::apeiria::characters::place(*slot, &c.body, s);
                (dx, crate::games::kotonatsu::window::top(&c.body, s))
            } else if self.title == Title::Kanoseka {
                let (dx, _) = crate::games::apeiria::characters::place(*slot, &c.body, s);
                (dx, crate::games::kanoseka::window::top(&c.body, s))
            } else if self.title.is_apeiria() {
                crate::games::apeiria::characters::place(*slot, &c.body, s)
            } else if self.title.is_butterfly() {
                let last = if self.title == Title::ButterflySeeker {
                    b'i'
                } else {
                    b'j'
                };
                crate::games::butterflyseeker::figures::place(*slot, &c.body, c.scale, last)
            } else {
                (slot_layout(*slot).0, 300.0 - 700.0 * s)
            };
            let x = self.size().0 as f32 / 2.0 + dx - img.width as f32 * s / 2.0
                + (c.offset.0 + jolt.0) as f32;
            let y = top + (c.offset.1 + jolt.1) as f32;
            if self.title == Title::Kotonatsu {
                use crate::games::kotonatsu::effects::{lift_of, pulse_of};
                let y = y + lift_of(scene, *slot);
                if let Some(((sx, sy), (ax, ay))) = pulse_of(scene, *slot, &c.body) {
                    // Scaled about a point of the canvas, from where the
                    // unscaled canvas would be.
                    let x0 = x - img.width as f32 / 2.0 * (1.0 - s) + ax * (1.0 - sx);
                    let y0 = y + ay * (1.0 - sy);
                    let (w, h) = (img.width as f32 * sx, img.height as f32 * sy);
                    let corners = [[x0, y0], [x0 + w, y0], [x0, y0 + h]];
                    let part = (0, 0, img.width, img.height);
                    canvas.draw_sprite(Some(&img), part, corners, [255; 4], false);
                } else {
                    canvas.draw_scaled(&img, x, y, s);
                }
                continue;
            }
            canvas.draw_scaled(&img, x, y, s);
        }
        if let Some((slot, c)) = &scene.white {
            let img = assets.image(&c.body)?;
            let s = c.scale as f32 / 100.0;
            let (dx, top) = crate::games::apeiria::characters::place(*slot, &c.body, s);
            let (w, h) = (img.width as f32 * s, img.height as f32 * s);
            let x = self.size().0 as f32 / 2.0 + dx - w / 2.0 + c.offset.0 as f32;
            let y = top + c.offset.1 as f32;
            let corners = [[x, y], [x + w, y], [x, y + h]];
            let part = (0, 0, img.width, img.height);
            let color = [255, 255, 255, c.alpha.clamp(0, 255) as u8];
            canvas.draw_sprite(Some(&img), part, corners, color, true);
        }
        if self.title.is_apeiria() {
            self.apeiria_vo_picture(&mut canvas, scene, assets)?;
            self.draw_panels(&mut canvas, &scene.panels, assets)?;
            self.draw_movie_cover(&mut canvas, &scene.panels);
        }
        Ok(canvas)
    }

    /// The opacity a picture has of its own, one byte per pixel: what
    /// `draw` puts on a canvas, read from drawing it over black and over
    /// white.
    pub(crate) fn own_opacity(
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
    pub(crate) fn rule_mask(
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

    /// A part of `parts` as an alpha mask filled with `rgb` (景の海の
    /// アペイリア's window and name plate); the window opacity is applied
    /// when it is drawn.
    pub(crate) fn tinted(
        &mut self,
        parts: &Image,
        part: (u32, u32, u32, u32),
        rgb: [u8; 3],
    ) -> Arc<Image> {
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
        self.k1_low(
            &mut canvas,
            scene,
            assets,
            &mut lo,
            kimaten1::fx::COMPANION_DEPTH,
        );

        for (id, name) in &scene.layers {
            if self.layer_under_characters(*id) || self.layer_hidden(*id) {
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
            let films = self.plays_films();
            let koto = self.title == Title::Kotonatsu;
            let kano = self.title == Title::Kanoseka;
            self.effects
                .draw_where(&mut canvas, &scene.effects, assets, |s| {
                    !(koto && s.z < crate::games::kotonatsu::effects::CHARACTERS)
                        && !(kano && s.z < crate::games::kanoseka::effects::CHARACTERS)
                        && !(k1 && kimaten1::fx::is_low(s))
                        && !(nanairo && crate::games::nanairo::figures::is_under(s))
                        && !(films && crate::games::nanairo::video::is_background(s))
                });
        }
        if let Some(l) = &scene.koto.libretto {
            self.draw_libretto(&mut canvas, l, &scene.effects, assets)?;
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
        self.draw_butterflyseeker_overlays(&mut canvas, scene, assets)?;
        if let Some(ss) = &scene.search_select {
            ss.draw(&mut canvas, assets, self.text.as_ref())?;
        }
        if let Some(fb) = &scene.fill_blank {
            fb.draw(&mut canvas, assets, self.text.as_ref())?;
        }
        if let Some(ca) = &scene.case_allocation {
            ca.draw(&mut canvas, assets, self.text.as_ref())?;
        }
        if let Some(nb) = &scene.notebook {
            nb.draw(&mut canvas, assets)?;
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
            let dy = self.nanairo_shift;
            canvas.draw_part(&band, part, 0, window::TOP + dy, false, alpha);
            let fade = crate::games::nanairo::effects::window_fading(&scene.effects)
                .map_or(1.0, |a| a as f32 / 255.0);
            crate::games::nanairo::stage::draw(&mut canvas, assets, scene, self.text(), fade, dy)?;
            if text {
                self.draw_text_at(&mut canvas, scene, None, (0, dy));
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
            }
            // The speaker's name is a line of its own above the text; it is
            // there before the text runs.
            if let (Some(name), Some(tr)) = (&scene.speaker_name, &self.text) {
                let l = self.text_layout;
                let y = l.baseline - l.line;
                self.draw_edged(tr, &mut canvas, name, l.left, y, l.size);
            }
        } else if scene.text.is_some() && window && self.title.is_butterfly() {
            use butterflyseeker::window;
            let parts = assets.image(window::SHEET)?;
            let (color, opacity) = self.window;
            let fill = color.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8);
            let mask = window::mask_alpha(opacity);
            let img = match &self.bs_window {
                Some((key, img)) if *key == (fill, mask) => img.clone(),
                _ => {
                    let img = Arc::new(window::window_image(&parts, fill, mask));
                    self.bs_window = Some(((fill, mask), img.clone()));
                    img
                }
            };
            canvas.draw_part(
                &img,
                (0, 0, img.width, img.height),
                0,
                window::TOP,
                false,
                255,
            );
            if let (true, Some((body, face))) = (scene.portrait_visible, &scene.portrait) {
                let img = self.character(assets, body, face.as_deref())?;
                let img =
                    crate::games::apeiria::holo::cut(&img, window::portrait_window(body), 255);
                let (x, y) = window::PORTRAIT_AT;
                canvas.draw_scaled(&img, x, y, window::PORTRAIT_SCALE);
            }
            if text {
                self.draw_text_at(&mut canvas, scene, None, (0, 0));
            }
            // The speaker's name is a row of its own above the speech; it
            // is there before the speech runs.
            let name = scene.speaker_name.as_deref();
            if let (Some((name, x, y)), Some(tr)) = (window::name_row(name), &self.text) {
                self.draw_edged(tr, &mut canvas, name, x, y, self.text_layout.size);
            }
        } else if scene.text.is_some() && window && self.title == Title::Kanoseka {
            self.kanoseka_window(&mut canvas, scene, assets, text)?;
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
                    let ((x, y, s), crop) = if self.title == Title::Kotonatsu {
                        use crate::games::kotonatsu::window;
                        (window::PORTRAIT, window::portrait_window(body))
                    } else {
                        use crate::games::apeiria::characters;
                        (characters::PORTRAIT, characters::portrait_window(body))
                    };
                    let img = crate::games::apeiria::holo::cut(&img, crop, 255);
                    canvas.draw_scaled(&img, x, y, s);
                }
                // The plate makes room for a portrait from when one is set
                // (Game.10 subs 6 and 13) until it goes (sub 11).
                let plate_x = match (&scene.portrait, self.title) {
                    (None, _) => 47,
                    (_, Title::Kotonatsu) => crate::games::kotonatsu::window::PLATE_ASIDE,
                    _ => 210,
                };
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
            }
            if let (Title::Doujin, Some(name), Some(tr)) =
                (self.title, &scene.speaker_name, &self.text)
            {
                use crate::games::doujin::window::{NAME_BASELINE, NAME_LEFT, NAME_SIZE};
                let white = [255, 255, 255, 255];
                let (x, y, z) = (NAME_LEFT, NAME_BASELINE, NAME_SIZE);
                match self.text_layout.edge {
                    TextEdge::Soft => tr.draw_line(&mut canvas, name, x, y, z, white),
                    TextEdge::Drop => tr.draw_dropped(&mut canvas, name, x, y, z, white),
                    TextEdge::Outline => tr.draw_bold_outlined(&mut canvas, name, x, y, z, white),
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
        if let Some(seq) = &scene.koto.sequence {
            self.draw_sequence(&mut canvas, seq, &scene.effects, assets)?;
        }
        if scene.shake != (0, 0) {
            canvas.shift(scene.shake.0, scene.shake.1);
        }
        // 言の葉舞い散る夏の風鈴: the staff roll is a panel over it all.
        if let Some(roll) = &scene.ending {
            roll.draw(&mut canvas, assets)?;
        }
        if let Some(roll) = &scene.kano_ending {
            roll.draw(&mut canvas, assets)?;
        }
        Ok(canvas)
    }
}

/// Alpha-composites `top` over `canvas` (same size).
pub(crate) fn overlay_rgba(canvas: &mut Canvas, top: &Image) {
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
/// 3, the slots behind it lower, the companion far above them.
#[cfg(feature = "emote")]
fn k1_depth(key: i32) -> i32 {
    if key == COMPANION {
        kimaten1::fx::COMPANION_DEPTH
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

/// The factor the model's colour byte multiplies each colour channel by:
/// twice the byte over 255, with 0x80 as it is.
#[cfg(feature = "emote")]
fn model_tint(byte: u8) -> f32 {
    if byte == 0x80 {
        1.0
    } else {
        byte as f32 * 2.0 / 255.0
    }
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
    fn a_message_of_small_cells_has_smaller_letters_closer_together() {
        let l = TextLayout::for_title(Title::Apeiria, Language::Japanese);
        let usual = l.sized(Some((28, 42)));
        assert!((usual.size - 24.0).abs() < 0.01 && (usual.baseline - l.baseline).abs() < 0.01);
        let small = l.sized(Some((26, 37)));
        assert!((small.size * small.wide_advance - 26.0).abs() < 0.01);
        assert!(small.line == 37.0 && small.baseline < l.baseline);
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

//! E-mote characters. MikageMotion reads the models and runs their timelines
//! and physics ([`motion`]). A compositor bends and draws the sprites on the
//! GPU; [`raster`] and [`gpu`] draw them as triangles without one.
//!
//! きまぐれテンプテーション2 shows Anneliese's standing pictures this way
//! (`Game.10`): two models of one costume, `_h0007` with faces 0 to 7 and
//! `_h0813` with faces 8 to 13. Poses (main timelines) play on both; the
//! face picks the model that is drawn.

mod draws;
#[cfg(feature = "gpu")]
pub mod gpu;
pub(crate) mod motion;
mod raster;

/// The GPU E-mote models are drawn on (feature `gpu`).
#[cfg(feature = "gpu")]
pub use gpu::GpuRaster as Gpu;
/// Without the `gpu` feature there is none.
#[cfg(not(feature = "gpu"))]
pub enum Gpu {}

use std::collections::HashMap;

use silky_format::akb::Image;

use motion::Model;
pub use motion::ModelFrame;

#[cfg(feature = "gpu")]
pub(crate) use draws::tint;
pub use raster::Placement;
pub(crate) use raster::HALF_PICTURE;
use raster::{Target, Texture};

/// Keys of the games' E-mote files, tried before a key search.
const KNOWN_KEYS: &[u32] = &[
    // きまぐれテンプテーション2
    0x03C4_006B,
];

/// The key of an E-mote file: the one its header gives away, or else a
/// known one.
pub fn find_key(sample: &[u8]) -> Option<u32> {
    mikage_motion::find_header_key(sample).or_else(|| {
        let opens = |key: &u32| motion::load(sample, *key).is_ok();
        KNOWN_KEYS.iter().copied().find(opens)
    })
}

/// Model-space bounds of draws, `None` when there is nothing to draw.
fn draws_bounds(draws: &[draws::Draw]) -> Option<[f32; 4]> {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for d in draws {
        for v in &d.mesh.vertices {
            x0 = x0.min(v.x);
            y0 = y0.min(v.y);
            x1 = x1.max(v.x);
            y1 = y1.max(v.y);
        }
    }
    (x0 <= x1 && (x1 - x0).is_finite() && (y1 - y0).is_finite()).then_some([x0, y0, x1, y1])
}

static NEXT_MODEL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Draws triangles into a new image: model point (x, y) lands on
/// (x * scale - left, y * scale - top) of the image, where (left, top) is
/// returned with it.
#[cfg_attr(not(feature = "gpu"), allow(unused_variables))]
fn render_draws(
    id: u64,
    draws: &[draws::Draw],
    textures: &HashMap<u32, Texture>,
    scale: f32,
    picture: (f32, f32),
    gpu: Option<&mut Gpu>,
    tint: f32,
) -> Option<(Image, f32, f32)> {
    let mut tinted = Vec::new();
    let draws = if tint == 1.0 {
        draws
    } else {
        tinted.extend_from_slice(draws);
        draws::tint(&mut tinted, tint);
        &tinted
    };
    let [x0, y0, x1, y1] = draws_bounds(draws)?;
    let (left, top) = ((x0 * scale).floor(), (y0 * scale).floor());
    let width = ((x1 * scale).ceil() - left).clamp(1.0, 8192.0) as u32;
    let height = ((y1 * scale).ceil() - top).clamp(1.0, 8192.0) as u32;
    let at = Placement {
        scale,
        dx: -left,
        dy: -top,
        picture,
    };
    #[cfg(feature = "gpu")]
    if let Some(gpu) = gpu {
        gpu.upload(id, textures);
        let mut rgba = gpu.draw_all(id, draws, at, width, height);
        raster::unpremultiply(&mut rgba);
        return Some((
            Image {
                width,
                height,
                rgba,
            },
            left,
            top,
        ));
    }
    #[cfg(not(feature = "gpu"))]
    let _ = gpu;
    let mut target = Target::new(width, height);
    target.draw_all(draws, textures, at);
    let image = Image {
        width,
        height,
        rgba: target.to_rgba(),
    };
    Some((image, left, top))
}

/// Anneliese's standing picture in きまぐれテンプテーション2: both models of
/// one costume and the timelines the script chose.
pub struct Character {
    /// `_h0007` and `_h0813`.
    models: Vec<Model>,
    /// The model drawn.
    active: usize,
    pose: Option<usize>,
    face: Option<usize>,
    extra: Option<usize>,
    sub: Option<usize>,
}

impl Character {
    /// Opens the two models (`_h0007` first).
    pub fn open(files: [&[u8]; 2], key: u32, level: u32) -> Result<Self, String> {
        let models = files
            .iter()
            .map(|f| Model::open(f, key, level))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            models,
            active: 0,
            pose: None,
            face: None,
            extra: None,
            sub: None,
        })
    }

    /// A CG model: one file, no second one.
    pub fn open_one(file: &[u8], key: u32, level: u32) -> Result<Self, String> {
        Ok(Self {
            models: vec![Model::open(file, key, level)?],
            active: 0,
            pose: None,
            face: None,
            extra: None,
            sub: None,
        })
    }

    /// きまぐれテンプテーション `Game.48(n, 1)`: face `n` of a CG model is
    /// difference timeline `n`; the one before stops.
    pub fn set_cg_face(&mut self, n: usize) {
        let previous = self.face;
        self.models[0].play_diff(n, previous);
        self.face = Some(n);
    }

    /// `Game.10(extra, face, 7)`: faces 0 to 7 are on the first model,
    /// 8 to 13 on the second (which lists face 0, then 8 to 13). The extra
    /// timeline is counted from the one after the faces in each model's
    /// list (`h00`, `h01`, then the `a` ones).
    pub fn set_face(&mut self, face: usize, extra: usize) {
        let (model, face_index, extra_base) = if face < 8 {
            (0, face, 8)
        } else {
            (1, face - 7, 7)
        };
        let model = model.min(self.models.len() - 1);
        let (old_face, old_extra) = if model == self.active {
            (self.face, self.extra)
        } else {
            (None, None)
        };
        let m = &mut self.models[model];
        m.play_diff(extra_base + extra, old_extra);
        m.play_diff(face_index, old_face);
        self.active = model;
        self.face = Some(face_index);
        self.extra = Some(extra_base + extra);
    }

    /// `Game.10(n, 13)`: main timeline `n` on both models.
    pub fn set_pose(&mut self, index: usize) {
        let previous = self.pose;
        for m in &mut self.models {
            m.play_main(index, previous);
        }
        self.pose = Some(index);
    }

    /// `Game.10(n, 16)`: the `a` timelines (n from 0) on both models.
    pub fn set_sub(&mut self, n: usize) {
        let previous = self.sub;
        for (i, m) in self.models.iter_mut().enumerate() {
            let base = if i == 0 { 10 } else { 9 };
            m.play_diff(base + n, previous.map(|p| p + base));
        }
        self.sub = Some(n);
    }

    // H mode (command 49). Both files of an `hg` model hold the same
    // timelines; the game shows one of them (file 1 in dream mode) and
    // plays most timelines on both.

    /// Main timeline `index` on both models; `cut` stops the one before
    /// instead of fading it out.
    pub fn h_main(&mut self, index: usize, file: usize, cut: bool) {
        let previous = self.pose;
        for m in &mut self.models {
            if cut {
                m.cut_main(index, previous);
            } else {
                m.play_main(index, previous);
            }
        }
        self.pose = Some(index);
        self.show(file);
    }

    /// What the engine plays when it loads an H scene model: difference
    /// timelines 28, 0 and 13 (`f00`), 18 too in the second outfit, then
    /// main timeline 0. These reset the parts the model shows to its plain
    /// waiting picture.
    pub fn scene_start(&mut self, outfit: bool) {
        for index in [28, 0, 13] {
            self.h_diff(index, 0);
        }
        if outfit {
            self.h_diff(18, 0);
        }
        self.h_main(0, 0, false);
        self.h_pass();
    }

    /// Stops the main timeline.
    pub fn h_stop_main(&mut self) {
        if let Some(p) = self.pose.take() {
            for m in &mut self.models {
                m.stop_main(p);
            }
        }
    }

    /// Difference timeline `index` on both models, beside the others.
    pub fn h_diff(&mut self, index: usize, file: usize) {
        for m in &mut self.models {
            m.play_diff(index, None);
        }
        self.show(file);
    }

    /// Stops difference timeline `index` on both models.
    pub fn h_stop_diff(&mut self, index: usize) {
        for m in &mut self.models {
            m.stop_diff(index);
        }
    }

    /// Applies the timelines just set at once on both files (the
    /// driver's `Pass`).
    pub fn h_pass(&mut self) {
        for m in &mut self.models {
            m.pass();
        }
    }

    /// Snaps what runs on every model to its end (the driver's `Skip`).
    pub fn skip_all(&mut self) {
        for m in &mut self.models {
            m.skip();
        }
    }

    /// Face 0 to 13: 0 to 6 on the first file, 7 to 13 on the
    /// second, each the difference timelines `f00` (13) down to `f06` (7).
    pub fn h_face(&mut self, face: usize) {
        let file = usize::from(face >= 7);
        let index = 13 - face % 7;
        if let Some(m) = self.models.get_mut(file) {
            m.play_diff(index, None);
        }
        self.show(file);
    }

    /// Whether the shown model plays a main timeline.
    pub fn main_playing(&self) -> bool {
        self.models
            .get(self.active)
            .is_some_and(Model::main_playing)
    }

    fn show(&mut self, file: usize) {
        self.active = file.min(self.models.len() - 1);
    }

    /// The mouth while the voice speaks (0 closed .. 1 open).
    pub fn set_talk(&mut self, value: f32) {
        for m in &mut self.models {
            m.set_variable("face_talk", value);
        }
    }

    pub fn progress(&mut self, ms: f32) -> Result<(), String> {
        let ticks = ms * 60.0 / 1000.0;
        for m in &mut self.models {
            m.progress(ticks)?;
        }
        Ok(())
    }

    /// Ids of the models, whose textures a [`Gpu`] keeps.
    pub fn model_ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.models.iter().map(|m| m.id())
    }

    pub fn render(
        &mut self,
        scale: f32,
        picture: (f32, f32),
        gpu: Option<&mut Gpu>,
        tint: f32,
    ) -> Option<(Image, f32, f32)> {
        self.models
            .get_mut(self.active)?
            .render(scale, picture, gpu, tint)
    }

    /// `output` is the number of output pixels per game pixel, for which
    /// the frame is prepared.
    pub fn frame(
        &mut self,
        scale: f32,
        origin: (f32, f32),
        picture: (f32, f32),
        output: f32,
    ) -> Option<ModelFrame> {
        let model = self.models.get_mut(self.active)?;
        model.frame(scale, origin, picture, output)
    }
}

/// The E-mote picture of a scene: the open models and the last image.
pub struct Stage {
    character: Character,
    applied: crate::scene::Emote,
    image: Option<(std::sync::Arc<Image>, f32, f32)>,
    /// The model for a compositor, as of the last change.
    frame: Option<std::sync::Arc<ModelFrame>>,
    /// Output pixels per game pixel of `frame`.
    output: f32,
    /// Milliseconds of animation not yet run.
    pending: f32,
    talk: f32,
    /// A main timeline waiting for the one playing to end.
    queued: Option<usize>,
}

impl Stage {
    /// Opens the models of `emote` with `read` (file name to bytes).
    pub fn open(
        emote: &crate::scene::Emote,
        read: impl Fn(&str) -> Option<Vec<u8>>,
    ) -> Result<Self, String> {
        let a = read(&emote.files[0]).ok_or_else(|| format!("{} not found", emote.files[0]))?;
        let key = find_key(&a).ok_or("no E-mote key opens the file")?;
        let character = if emote.cg {
            Character::open_one(&a, key, 1)?
        } else {
            let b = read(&emote.files[1]).ok_or_else(|| format!("{} not found", emote.files[1]))?;
            Character::open([&a, &b], key, 1)?
        };
        let mut stage = Self {
            character,
            applied: crate::scene::Emote {
                files: emote.files.clone(),
                cg: emote.cg,
                ..Default::default()
            },
            image: None,
            frame: None,
            output: 1.0,
            pending: 0.0,
            talk: 0.0,
            queued: None,
        };
        if emote.place.is_some_and(|p| p.scene) {
            stage.character.scene_start(emote.outfit);
        }
        stage.apply(emote);
        // Settle the first pose before it is shown.
        let _ = stage.character.progress(500.0);
        Ok(stage)
    }

    pub fn files(&self) -> &[String; 2] {
        &self.applied.files
    }

    pub fn model_ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.character.model_ids()
    }

    /// Plays what changed in `emote` since the last call.
    pub fn apply(&mut self, emote: &crate::scene::Emote) {
        if emote.face != self.applied.face {
            if let Some((face, extra)) = emote.face {
                if emote.cg {
                    self.character.set_cg_face(face.max(0) as usize);
                } else {
                    self.character
                        .set_face(face.clamp(0, 13) as usize, extra.max(0) as usize);
                }
            }
        }
        if emote.sub != self.applied.sub {
            if let Some(n) = emote.sub {
                self.character.set_sub(n.max(0) as usize);
            }
        }
        if emote.pose != self.applied.pose || emote.pose_seq != self.applied.pose_seq {
            if let Some(n) = emote.pose {
                if emote.cut {
                    self.character.h_stop_main();
                }
                self.character.set_pose(n.max(0) as usize);
            }
        }
        if emote.skip_seq != self.applied.skip_seq {
            self.character.skip_all();
        }
        if emote.next_pose != self.applied.next_pose {
            self.queued = emote.next_pose.map(|n| n.max(0) as usize);
            self.play_queued();
        }
        if *emote != self.applied {
            self.forget();
        }
        self.applied = emote.clone();
    }

    /// Runs the animation in steps of at least `interval` ms; true when
    /// the picture changed.
    pub fn progress(&mut self, ms: f32, talking: Option<f32>, interval: f32) -> bool {
        let talk = talking.unwrap_or(0.0);
        if talk != self.talk {
            self.talk = talk;
            self.character.set_talk(talk);
        }
        self.pending += ms;
        if self.pending < interval {
            return false;
        }
        let step = std::mem::take(&mut self.pending).min(250.0);
        if self.character.progress(step).is_err() {
            return false;
        }
        self.play_queued();
        self.forget();
        true
    }

    /// Starts the queued main timeline when none plays.
    fn play_queued(&mut self) {
        if self.character.main_playing() {
            return;
        }
        if let Some(n) = self.queued.take() {
            self.character.set_pose(n);
        }
    }

    /// The models, for H mode; the picture is drawn again.
    pub fn character(&mut self) -> &mut Character {
        self.forget();
        &mut self.character
    }

    /// Draws the picture again on the next call to [`Stage::image`].
    pub fn redraw(&mut self) {
        self.forget();
    }

    fn forget(&mut self) {
        self.image = None;
        self.frame = None;
    }

    /// The model for a compositor (see [`crate::canvas::Op::Model`]).
    /// `output` is the canvas's number of output pixels per game pixel.
    pub fn frame(&mut self, output: f32) -> Option<std::sync::Arc<ModelFrame>> {
        if self.output != output {
            self.output = output;
            self.frame = None;
        }
        if self.frame.is_none() {
            let place = self.applied.place.unwrap_or(crate::scene::Place::COMPANION);
            let (x, y) = place.origin();
            let f = self.character.frame(
                place.scale as f32 / 100.0,
                (x, y),
                place.picture(),
                output,
            )?;
            self.frame = Some(std::sync::Arc::new(f));
        }
        self.frame.clone()
    }

    /// The picture and the screen position of its top left corner.
    pub fn image(&mut self, gpu: Option<&mut Gpu>) -> Option<(std::sync::Arc<Image>, f32, f32)> {
        if self.image.is_none() {
            let place = self.applied.place.unwrap_or(crate::scene::Place::COMPANION);
            let (x, y) = place.origin();
            let (img, left, top) =
                self.character
                    .render(place.scale as f32 / 100.0, place.picture(), gpu, 1.0)?;
            self.image = Some((std::sync::Arc::new(img), x + left, y + top));
        }
        self.image.clone()
    }

    /// Like [`Stage::image`], with every sprite's colour multiplied by
    /// `factor` before it blends (not kept: the factor changes by the
    /// frame while a model flashes).
    pub fn image_tinted(
        &mut self,
        gpu: Option<&mut Gpu>,
        factor: f32,
    ) -> Option<(std::sync::Arc<Image>, f32, f32)> {
        let place = self.applied.place.unwrap_or(crate::scene::Place::COMPANION);
        let (x, y) = place.origin();
        let (img, left, top) =
            self.character
                .render(place.scale as f32 / 100.0, place.picture(), gpu, factor)?;
        Some((std::sync::Arc::new(img), x + left, y + top))
    }
}

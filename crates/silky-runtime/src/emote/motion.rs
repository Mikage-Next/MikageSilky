// SPDX-License-Identifier: GPL-3.0-or-later
//! Characters through MikageMotion. The CPU only decides the pose: a frame
//! holds matrices and control points, and [`Painter`] bends and draws the
//! sprites on the GPU.

use std::collections::HashMap;
#[cfg(feature = "gpu")]
use std::sync::Weak;
use std::sync::{Arc, OnceLock};

use mikage_motion::{FramePlan, Mesh, Op, ParseOptions, PlayFlags, Player};
#[cfg(feature = "gpu")]
use mikage_motion_wgpu::{Load, Renderer};
use silky_format::akb::Image;

use super::draws::{self, StencilGroup, Style, Vertex};
use super::raster::{Texture, HALF_PICTURE};
use super::{draws_bounds, render_draws, Gpu};
#[cfg(feature = "gpu")]
use crate::compose::FORMAT;

/// The largest canvas side MikageMotion takes.
const MAX_CANVAS: f32 = 8192.0;
/// Targets come in steps of this many pixels.
const STEP: u32 = 32;
const PARALLEL: PlayFlags = PlayFlags {
    parallel: true,
    differential: false,
    skip_instant: false,
};

/// The atlases for the software rasterizer, copied when it first needs them.
struct Sheets {
    /// Number of each atlas, by address.
    numbers: HashMap<usize, u32>,
    copies: OnceLock<Arc<HashMap<u32, Texture>>>,
}

/// One model with its MikageMotion player.
pub(super) struct Model {
    player: Player,
    /// Main and difference timelines in the file's order.
    main: Vec<String>,
    diff: Vec<String>,
    id: u64,
    sheets: Arc<Sheets>,
    /// The part of the canvas drawn so far. It only grows, so that the target
    /// keeps its size from frame to frame.
    window: Option<[u32; 4]>,
    /// Canvas side, model scale and picture corner `window` holds for.
    window_for: (u32, f32, (f32, f32)),
    failed: bool,
}

fn text(e: mikage_motion::Error) -> String {
    e.to_string()
}

fn address<T>(p: &Arc<T>) -> usize {
    Arc::as_ptr(p) as usize
}

/// Reads a model file.
pub(super) fn load(file: &[u8], key: u32) -> mikage_motion::Result<mikage_motion::Model> {
    let mut options = ParseOptions {
        key: Some(key),
        accept_mdf: true,
        ..ParseOptions::default()
    };
    mikage_motion::Model::load(file, &mut options)
}

impl Model {
    /// Opens a model; its atlases are kept halved `level` times.
    pub fn open(file: &[u8], key: u32, level: u32) -> Result<Self, String> {
        let mut model = load(file, key).map_err(text)?;
        model.halve_atlases(level).map_err(text)?;
        // The main one-shots of きまぐれテンプテーション2's `hg` models
        // (`…１ショット`) say a `lastTime` of 3 ticks while their frames run to
        // 50 or 55; the game waits for them to end, so they end at their last
        // frame.
        for t in &mut model.timelines {
            let frames = t.variables.iter().flat_map(|v| &v.frames);
            let last = frames.map(|f| f.time).fold(0.0, f64::max);
            if t.diff == 0 && t.loop_begin < 0.0 && last > t.last_time {
                t.last_time = last;
            }
        }
        let names = |diff: bool| {
            let of_kind = model.timelines.iter().filter(|t| (t.diff != 0) == diff);
            of_kind.map(|t| t.label.clone()).collect()
        };
        let (main, diff) = (names(false), names(true));
        let numbers = (0..)
            .zip(model.sources.values())
            .map(|(i, atlas)| (address(&atlas.texture), i))
            .collect();
        let mut player = Player::new(Arc::new(model)).map_err(text)?;
        let side = (HALF_PICTURE * 2.0) as u32;
        if player.frame_plan(side, side).map_err(text)?.is_blank() {
            return Err("nothing to draw".into());
        }
        Ok(Self {
            player,
            main,
            diff,
            id: super::NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            sheets: Arc::new(Sheets {
                numbers,
                copies: OnceLock::new(),
            }),
            window: None,
            window_for: Default::default(),
            failed: false,
        })
    }

    /// Reports the first error; the picture stays as it is after one.
    fn check(&mut self, result: mikage_motion::Result<()>) {
        if let Err(e) = result {
            if !std::mem::replace(&mut self.failed, true) {
                eprintln!("E-mote: {e}");
            }
        }
    }

    pub fn progress(&mut self, ticks: f32) -> Result<(), String> {
        self.player.progress(ticks).map_err(text)
    }

    fn play(&mut self, name: Option<String>, flags: PlayFlags) {
        if let Some(name) = name {
            let result = self.player.play_timeline(&name, flags);
            self.check(result);
        }
    }

    fn stop(&mut self, name: Option<&String>) {
        if let Some(name) = name {
            self.player.stop_timeline(name);
        }
    }

    /// Plays main timeline `index`, fading the one before out over 12
    /// ticks, as the game does.
    pub fn play_main(&mut self, index: usize, previous: Option<usize>) {
        let old = previous.filter(|&p| p != index);
        if let Some(old) = old.and_then(|i| self.main.get(i)) {
            let result = self.player.fade_out_timeline(old, 12.0, 1.0);
            self.check(result);
        }
        self.play(self.main.get(index).cloned(), PlayFlags::default());
    }

    /// Plays difference timeline `index` in parallel, stopping `previous`.
    pub fn play_diff(&mut self, index: usize, previous: Option<usize>) {
        self.stop(previous.and_then(|i| self.diff.get(i)).cloned().as_ref());
        self.play(self.diff.get(index).cloned(), PARALLEL);
    }

    /// Main timeline `index` after `previous`, cut at once.
    pub fn cut_main(&mut self, index: usize, previous: Option<usize>) {
        self.stop(previous.and_then(|i| self.main.get(i)).cloned().as_ref());
        self.play(self.main.get(index).cloned(), PlayFlags::default());
    }

    pub fn stop_main(&mut self, index: usize) {
        self.stop(self.main.get(index).cloned().as_ref());
    }

    pub fn stop_diff(&mut self, index: usize) {
        self.stop(self.diff.get(index).cloned().as_ref());
    }

    /// Whether a main timeline still runs (one-shots end by themselves).
    pub fn main_playing(&self) -> bool {
        self.main.iter().any(|n| self.player.is_timeline_playing(n))
    }

    pub fn set_variable(&mut self, name: &str, value: f32) {
        let result = self.player.set_variable(name, value, 0.0, 0.0);
        self.check(result);
    }

    pub fn pass(&mut self) {
        let result = self.player.pass();
        self.check(result);
    }

    pub fn skip(&mut self) {
        let result = self.player.skip();
        self.check(result);
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    /// The model on the game's square picture, cut to the part it covers:
    /// placed at `origin` with `scale` game pixels per model unit, prepared
    /// for `output` output pixels per game pixel.
    pub fn frame(
        &mut self,
        scale: f32,
        origin: (f32, f32),
        picture: (f32, f32),
        output: f32,
    ) -> Option<ModelFrame> {
        match self.build(scale, origin, picture, output) {
            Ok(frame) => frame,
            Err(e) => {
                self.check(Err(e));
                None
            }
        }
    }

    fn build(
        &mut self,
        scale: f32,
        origin: (f32, f32),
        picture: (f32, f32),
        output: f32,
    ) -> mikage_motion::Result<Option<ModelFrame>> {
        let output = output.min(MAX_CANVAS / (HALF_PICTURE * 2.0));
        let side = ((HALF_PICTURE * 2.0 * output).round() as u32).max(1);
        let zero = (-picture.0 * output, -picture.1 * output);
        let mut pose = self.player.display_pose()?;
        pose.scale = scale * output;
        pose.x = zero.0 - side as f32 * 0.5;
        pose.y = zero.1 - side as f32 * 0.5;
        let mut plan = FramePlan::build(self.player.model(), &pose, side, side)?;
        let Some(bounds) = plan.content_bounds() else {
            return Ok(None);
        };
        let clamp = |v: f64| v.clamp(0.0, f64::from(side)) as u32;
        let down = |v: f64| clamp(v.floor()) / STEP * STEP;
        let up = |v: f64| clamp(v.ceil()).next_multiple_of(STEP).min(side);
        let mut window = [
            down(bounds[0]),
            down(bounds[1]),
            up(bounds[2]),
            up(bounds[3]),
        ];
        if window[0] >= window[2] || window[1] >= window[3] {
            return Ok(None);
        }
        let now = (side, scale, picture);
        if let Some(old) = self.window.filter(|_| self.window_for == now) {
            window = [
                window[0].min(old[0]),
                window[1].min(old[1]),
                window[2].max(old[2]),
                window[3].max(old[3]),
            ];
        }
        self.window = Some(window);
        self.window_for = now;
        let [left, top, right, bottom] = window;
        plan.crop(left, top, right - left, bottom - top);
        // Of the window, relative to the model's origin, in output pixels.
        let corner = (left as f32 - zero.0, top as f32 - zero.1);
        Ok(Some(ModelFrame {
            id: self.id,
            scale,
            origin,
            picture,
            plan,
            output,
            corner,
            sheets: self.sheets.clone(),
            triangles: OnceLock::new(),
        }))
    }

    pub fn render(
        &mut self,
        scale: f32,
        picture: (f32, f32),
        gpu: Option<&mut Gpu>,
        tint: f32,
    ) -> Option<(Image, f32, f32)> {
        let frame = self.frame(scale, (0.0, 0.0), picture, 1.0)?;
        let t = frame.triangles();
        render_draws(frame.id, &t.draws, &t.textures, scale, picture, gpu, tint)
    }
}

/// A model as it stands and where it goes, for a compositor. Model point
/// (mx, my) lands on game pixel `origin + (mx, my) * scale`.
pub struct ModelFrame {
    pub(crate) id: u64,
    pub scale: f32,
    pub origin: (f32, f32),
    /// Top left corner of the game's picture of the model, from the
    /// origin in game pixels (see [`super::Placement::picture`]).
    pub picture: (f32, f32),
    plan: FramePlan,
    /// Output pixels per game pixel.
    output: f32,
    /// The plan's top left corner from the model's origin, in output pixels.
    corner: (f32, f32),
    sheets: Arc<Sheets>,
    triangles: OnceLock<Triangles>,
}

/// A frame for the rasterizers which take triangles.
pub(crate) struct Triangles {
    pub draws: Vec<draws::Draw>,
    pub textures: Arc<HashMap<u32, Texture>>,
}

#[cfg(feature = "gpu")]
impl Triangles {
    /// Model-space bounds of the draws (x0, y0, x1, y1).
    pub fn bounds(&self) -> Option<[f32; 4]> {
        draws_bounds(&self.draws)
    }
}

impl ModelFrame {
    /// The frame as triangles, made when first asked for.
    pub(crate) fn triangles(&self) -> &Triangles {
        self.triangles.get_or_init(|| Triangles {
            draws: self.draws(self.scale * self.output),
            textures: self.textures(),
        })
    }

    /// Drawn in software at game size: the image and the game position of
    /// its top left corner. Every sprite's colour is multiplied by `factor`
    /// (clamped to 1) before it blends, as the game's colour byte does per
    /// mesh.
    pub fn rasterize_tinted(&self, factor: f32) -> Option<(Image, f32, f32)> {
        let t = self.triangles();
        let (scale, picture) = (self.scale, self.picture);
        let (image, x, y) =
            render_draws(self.id, &t.draws, &t.textures, scale, picture, None, factor)?;
        Some((image, self.origin.0 + x, self.origin.1 + y))
    }

    fn textures(&self) -> Arc<HashMap<u32, Texture>> {
        let copies = self.sheets.copies.get_or_init(|| {
            let sources = self.plan.model.sources.values().map(|a| &a.texture);
            let copy = |t: &Arc<mikage_motion::Texture>| {
                let (width, height) = t.stored_size();
                let texture = Texture {
                    width,
                    height,
                    rgba: t.rgba.clone(),
                };
                Some((*self.sheets.numbers.get(&address(t))?, texture))
            };
            Arc::new(sources.filter_map(copy).collect())
        });
        copies.clone()
    }

    fn draws(&self, scale: f32) -> Vec<draws::Draw> {
        let mut members = vec![Vec::new(); self.plan.mask_count as usize];
        for op in &self.plan.ops {
            if let Op::DrawMask { mask, mesh } = *op {
                members[mask as usize].push(&self.plan.meshes[mesh as usize]);
            }
        }
        let colored = self.plan.colored();
        colored
            .map(|mesh| {
                let mut stencil = Vec::new();
                self.stencil(mesh, &members, scale, &mut stencil);
                stencil.sort_by_key(|g| g.phase);
                let inside = stencil.iter().filter(|g| g.phase == 1).count();
                let initial = u8::from(inside < stencil.len());
                draws::Draw {
                    mesh: self.mesh(mesh, scale),
                    stencil,
                    stencil_initial: initial,
                    stencil_final: initial + inside as u8,
                }
            })
            .collect()
    }

    /// The masks of `mesh`, those which clip its masks first.
    fn stencil(
        &self,
        mesh: &Mesh,
        members: &[Vec<&Mesh>],
        scale: f32,
        out: &mut Vec<StencilGroup>,
    ) {
        for clip in &mesh.clips {
            let masks = &members[clip.mask as usize];
            if let Some(first) = masks.first() {
                self.stencil(first, members, scale, out);
            }
            out.push(StencilGroup {
                phase: if clip.outside { 2 } else { 1 },
                masks: masks.iter().map(|m| self.mesh(m, scale)).collect(),
            });
        }
    }

    /// The triangles of `mesh` in model coordinates.
    fn mesh(&self, mesh: &Mesh, scale: f32) -> draws::Mesh {
        let atlas = &self.plan.atlases[mesh.atlas as usize];
        // The rasterizers double colours for the bit 0x10 and then clamp.
        let bright = mesh.gain[..3].iter().any(|&g| g > 1.0);
        let gain: [f32; 4] = std::array::from_fn(|k| match k {
            3 => (mesh.gain[3] * mesh.opacity) as f32,
            _ if bright => mesh.gain[k] as f32 * 0.5,
            _ => mesh.gain[k] as f32,
        });
        let points = self.plan.tessellate(mesh);
        let vertex = |x: u32, y: u32| {
            let p = points[(y * (mesh.grid.x + 1) + x) as usize];
            let mut color = gain;
            if let Some(corners) = &mesh.corner_colors {
                let c = mikage_motion::corner_color(corners, mesh.grid, x, y);
                for (a, b) in color.iter_mut().zip(c) {
                    *a *= f32::from(b) / 255.0;
                }
            }
            let at = |start: u32, size: u32, t: f64, whole: u32| {
                ((f64::from(start) + f64::from(size) * t) / f64::from(whole)) as f32
            };
            Vertex {
                x: (p.x as f32 + self.corner.0) / scale,
                y: (p.y as f32 + self.corner.1) / scale,
                u: at(mesh.left, mesh.width, p.u, atlas.width),
                v: at(mesh.top, mesh.height, p.v, atlas.height),
                color,
            }
        };
        let mut vertices = Vec::with_capacity((mesh.grid.x * mesh.grid.y * 6) as usize);
        for y in 0..mesh.grid.y {
            for x in 0..mesh.grid.x {
                let (tl, tr) = (vertex(x, y), vertex(x + 1, y));
                let (bl, br) = (vertex(x, y + 1), vertex(x + 1, y + 1));
                vertices.extend_from_slice(&[tl, bl, tr, tr, bl, br]);
            }
        }
        let cell = mesh.spatial_passes.first().map_or(0.0, |p| p.mosaic_cell);
        draws::Mesh {
            style: Style {
                texture: self
                    .sheets
                    .numbers
                    .get(&address(atlas))
                    .copied()
                    .unwrap_or(0),
                blend_mode: mesh.blend_mode | if bright { 0x10 } else { 0 },
                clip: [-1.0e30, -1.0e30, 1.0e30, 1.0e30],
                wipe: None,
                param: -(cell / self.output).max(1.0),
                tint: 1.0,
            },
            vertices,
        }
    }
}

#[cfg(feature = "gpu")]
/// Draws frames into textures of their own, for the compositor.
#[derive(Default)]
pub(crate) struct Painter {
    /// `None` before the first frame, and when the device can't do it.
    renderer: Option<Option<Renderer>>,
    /// Targets with the frame each shows; free once the frame is gone.
    targets: Vec<(Weak<ModelFrame>, wgpu::Texture)>,
}

#[cfg(feature = "gpu")]
impl Painter {
    /// Draws `m` and returns its texture and output rectangle; `None` when
    /// it has to be drawn as triangles ([`ModelFrame::triangles`]).
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        m: &Arc<ModelFrame>,
        tint: f32,
        scale: f32,
    ) -> Option<(wgpu::Texture, [f32; 4])> {
        let renderer = self
            .renderer
            .get_or_insert_with(|| {
                Renderer::new(device.clone(), queue.clone(), FORMAT)
                    .inspect_err(|e| {
                        eprintln!("E-mote: this GPU lacks what MikageMotion needs: {e}")
                    })
                    .ok()
            })
            .as_mut()?;
        let tinted = (tint != 1.0).then(|| {
            let mut plan = m.plan.clone();
            plan.tint(f64::from(tint));
            plan
        });
        let plan = tinted.as_ref().unwrap_or(&m.plan);
        let target = target(&mut self.targets, device, m, plan.width, plan.height);
        if let Err(e) = renderer.render(encoder, plan, &target, Load::Transparent) {
            eprintln!("E-mote: {e}");
            self.renderer = Some(None);
            return None;
        }
        // 1 unless the canvas was too large for the plan.
        let zoom = scale / m.output;
        let x = m.origin.0 * scale + m.corner.0 * zoom;
        let y = m.origin.1 * scale + m.corner.1 * zoom;
        let (width, height) = (plan.width as f32 * zoom, plan.height as f32 * zoom);
        Some((target, [x, y, x + width, y + height]))
    }
}

#[cfg(feature = "gpu")]
/// A free target of that size, or a new one.
fn target(
    targets: &mut Vec<(Weak<ModelFrame>, wgpu::Texture)>,
    device: &wgpu::Device,
    m: &Arc<ModelFrame>,
    width: u32,
    height: u32,
) -> wgpu::Texture {
    let size = |t: &wgpu::Texture| (t.width(), t.height()) == (width, height);
    let free = |t: &(Weak<ModelFrame>, wgpu::Texture)| t.0.strong_count() == 0;
    if let Some(t) = targets.iter_mut().find(|t| free(t) && size(&t.1)) {
        t.0 = Arc::downgrade(m);
        return t.1.clone();
    }
    // Another size is not likely to come back.
    targets.retain(|t| !free(t));
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("emote target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    targets.push((Arc::downgrade(m), texture.clone()));
    texture
}

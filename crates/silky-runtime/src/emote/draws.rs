// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Adapted from siglus_rs (crates/siglus_scene_vm/src/render_plan/emote.rs,
// MPL-2.0): the stencil grouping, with triangles in model coordinates for
// the software rasterizer instead of GPU vertices.

//! Sprites as triangle lists, in drawing order, with the stencil masks that
//! clip them.

/// One vertex, in model coordinates.
#[derive(Debug, Clone, Copy)]
pub struct Vertex {
    pub x: f32,
    pub y: f32,
    pub u: f32,
    pub v: f32,
    /// Straight RGBA, opacity included.
    pub color: [f32; 4],
}

/// Fragment state shared by a sprite's triangles.
#[derive(Debug, Clone, Copy)]
pub struct Style {
    pub texture: u32,
    /// Native blend mode: low nibble the equation, 0x10 modulate 2x.
    pub blend_mode: u32,
    /// Left, top, right, bottom in model coordinates.
    pub clip: [f32; 4],
    /// Alpha scale and bias of a stencil wipe.
    pub wipe: Option<(f32, f32)>,
    /// The frame's blend parameter (`bp`): for the mosaic, the number of
    /// cells across the picture the game draws into, or minus a cell size.
    pub param: f32,
    /// Factor the finished colour is multiplied by per channel, clamped
    /// to 1 before the blend: the game's colour byte on a model (1 leaves
    /// the sprite as it is).
    pub tint: f32,
}

#[derive(Debug, Clone)]
pub struct Mesh {
    pub style: Style,
    /// Three vertices per triangle.
    pub vertices: Vec<Vertex>,
}

/// Masks of one stencil phase: 1 increments inside, 2 decrements.
#[derive(Debug, Clone)]
pub struct StencilGroup {
    pub phase: u32,
    pub masks: Vec<Mesh>,
}

#[derive(Debug, Clone)]
pub struct Draw {
    pub mesh: Mesh,
    pub stencil: Vec<StencilGroup>,
    pub stencil_initial: u8,
    pub stencil_final: u8,
}

/// Sets the colour factor of every drawn sprite (not the stencil masks,
/// which write no colour): the model's colour byte, applied per sprite as
/// the original's pixel shader does.
pub fn tint(draws: &mut [Draw], factor: f32) {
    for d in draws {
        d.mesh.style.tint = factor;
    }
}

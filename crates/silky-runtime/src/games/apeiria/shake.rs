//! The screen shake of 景の海のアペイリア (`Game.993`), read from the
//! executable: a copy of the work surface with the background and its
//! difference pictures (no characters, no window) is put up over the
//! still picture at [`ALPHA`], under the characters, and it is this copy
//! that moves through the steps.

use std::collections::BTreeMap;
use std::sync::Arc;

use silky_format::akb::Image;

use crate::assets::Assets;
use crate::render::{Canvas, Renderer};
use crate::scene::Scene;
use crate::Result;

/// Opacity of the copy.
const ALPHA: u8 = 128;

/// What the copy shows: the pictures at the time it was taken.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Ghost {
    background: Option<String>,
    offset: (i32, i32),
    overlays: BTreeMap<i32, String>,
}

impl Ghost {
    /// The copy of what `scene` has now.
    pub fn of(scene: &Scene) -> Self {
        Self {
            background: scene.background.clone(),
            offset: scene.background_offset,
            overlays: scene.overlays.clone(),
        }
    }
}

impl Renderer {
    /// Draws the copy where the shake has it, while one is shaking.
    pub(crate) fn draw_ghost(
        &mut self,
        canvas: &mut Canvas,
        scene: &Scene,
        assets: &mut Assets,
    ) -> Result<()> {
        let (Some(ghost), Some(_)) = (&scene.quake_ghost, &scene.quake_steps) else {
            return Ok(());
        };
        let (w, h) = self.size();
        if self.ghost.as_ref().is_none_or(|(g, _)| g != ghost) {
            let mut c = Canvas::new(w, h);
            c.fill(0, 0, w, h, [0, 0, 0, 255]);
            if let Some(name) = &ghost.background {
                let img = assets.image(name)?;
                let x = (w as i32 - img.width as i32) / 2 + ghost.offset.0;
                let y = (h as i32 - img.height as i32) / 2 + ghost.offset.1;
                c.draw(&img, x, y, false);
            }
            for name in ghost.overlays.values() {
                c.draw(&assets.image(name)?, 0, 0, true);
            }
            let img = Image {
                width: w,
                height: h,
                rgba: c.rgba,
            };
            self.ghost = Some((ghost.clone(), Arc::new(img)));
        }
        if let Some((_, img)) = &self.ghost {
            let (x, y) = (scene.quake_at.0 as f32, scene.quake_at.1 as f32);
            let (w, h) = (w as f32, h as f32);
            let corners = [[x, y], [x + w, y], [x, y + h]];
            let part = (0, 0, img.width, img.height);
            canvas.draw_sprite(Some(img), part, corners, [255, 255, 255, ALPHA], false);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copy_keeps_the_picture_it_was_taken_from() {
        let mut scene = Scene {
            background: Some("a.akb".into()),
            ..Scene::default()
        };
        scene.overlays.insert(0, "b.akb".into());
        let ghost = Ghost::of(&scene);
        scene.background = Some("c.akb".into());
        assert_eq!(ghost.background.as_deref(), Some("a.akb"));
        assert_eq!(ghost.overlays.len(), 1);
    }
}

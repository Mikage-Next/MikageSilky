//! 缶詰少女ノ終末世界's message window on screen: the band, the portrait,
//! the speaker's name and the text.

use std::sync::Arc;

use super::window;
use crate::assets::Assets;
use crate::canvas::Canvas;
use crate::render::Renderer;
use crate::scene::Scene;
use crate::Result;

impl Renderer {
    /// The window under the buttons; `text` draws the whole message too.
    pub(crate) fn kanoseka_window(
        &mut self,
        canvas: &mut Canvas,
        scene: &Scene,
        assets: &mut Assets,
        text: bool,
    ) -> Result<()> {
        let (color, opacity) = self.window;
        let rgb = color.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8);
        let key = (rgb, opacity.to_bits());
        let band = match &self.kanoseka_band {
            Some((k, img)) if *k == key => img.clone(),
            _ => {
                let sheet = assets.image("message_p.akb")?;
                let img = Arc::new(window::band(&sheet, rgb, opacity));
                self.kanoseka_band = Some((key, img.clone()));
                img
            }
        };
        let top = window::TOP + self.kanoseka_shift;
        let part = (0, 0, band.width, band.height);
        canvas.draw_part(&band, part, 0, top, false, 255);
        if let (true, Some((body, face))) = (scene.portrait_visible, &scene.portrait) {
            let img = self.character(assets, body, face.as_deref())?;
            let img = crate::games::apeiria::holo::cut(&img, window::portrait_window(body), 255);
            let (x, y, s) = window::PORTRAIT;
            canvas.draw_scaled(&img, x, y, s);
        }
        // The name is up at once, above where the text is typed.
        if let (Some(name), Some(tr)) = (&scene.speaker_name, &self.text) {
            let l = self.text_layout;
            let (dx, dy) = scene.shake;
            let x = l.left + dx as f32;
            let y = l.baseline - window::NAME_LIFT + (dy + self.kanoseka_shift) as f32;
            self.draw_edged(tr, canvas, name, x, y, l.size);
        }
        if text {
            self.draw_text_at(canvas, scene, None, (0, self.kanoseka_shift));
        }
        Ok(())
    }
}

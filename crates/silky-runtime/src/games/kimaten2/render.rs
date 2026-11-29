//! きまぐれテンプテーション2: its message window.

use crate::assets::Assets;
use crate::games::kimaten2;
use crate::render::{Canvas, Renderer};
use crate::scene::Scene;
use crate::Result;

impl Renderer {
    /// The message window of きまぐれテンプテーション2: the band of
    /// `message_p.akb` and the speaker's row of `name_p.akb` (a name not in
    /// its list is written as text).
    pub(crate) fn kimaten2_window(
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
            match self.speaker_row(assets, name) {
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
}

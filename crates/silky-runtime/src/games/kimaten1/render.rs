//! きまぐれテンプテーション: its effect sprites between the models.

use crate::assets::Assets;
use crate::games::kimaten1;
use crate::render::{Canvas, Renderer};
use crate::scene::Scene;
use silky_format::game::Title;

impl Renderer {
    /// きまぐれテンプテーション: draws the effect sprites that lie below
    /// depth `hi` and not yet drawn (from `lo` up), so they come between
    /// the models by depth.
    pub(crate) fn k1_low(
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
}

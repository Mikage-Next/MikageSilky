//! Apeiria and Casablanca: the title menu sheet, and the message window's
//! ring of buttons folding and unfolding.

use silky_format::area::{self};

use crate::assets::Assets;
use crate::canvas::Canvas;
use crate::ui::{bar, title, Ring, SheetTitle, TitleCell, Ui};
use crate::Result;

/// How far the ring of window buttons is open while the window fades.
///
/// When the window fades away (`MesWnd.2(0)`) the eleven buttons slide in
/// a straight line from their places to the middle of the ball, staying
/// opaque; the backdrop shrinks to nothing about its middle while it fades
/// out, and the ball shrinks the same way without fading. When the window
/// fades back in, all of it runs the other way, the buttons fading in as
/// they slide out. All of it is part of the window's 12-frame fade.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingTurn {
    /// 1 open, 0 folded into the middle.
    pub open: f32,
    /// The window comes in (the ring unfolds).
    pub coming: bool,
}

/// Top left a ring button slides to (the ball's middle less half a
/// button).
pub const RING_MIDDLE: (i32, i32) = (1088, 596);

impl RingTurn {
    /// Top left of a ring button whose place is `place`: a straight line
    /// between its place and the middle, stepped from where the slide
    /// starts.
    pub fn button_at(self, place: (i32, i32)) -> (i32, i32) {
        let (mx, my) = RING_MIDDLE;
        let lerp = |from: i32, to: i32, t: f32| from + ((to - from) as f32 * t) as i32;
        if self.coming {
            (lerp(mx, place.0, self.open), lerp(my, place.1, self.open))
        } else {
            let t = 1.0 - self.open;
            (lerp(place.0, mx, t), lerp(place.1, my, t))
        }
    }

    /// Opacity of the ring buttons: they fade in as they unfold, and stay
    /// whole as they fold.
    pub fn button_opacity(self) -> u8 {
        if self.coming {
            (self.open.clamp(0.0, 1.0) * 255.0) as u8
        } else {
            255
        }
    }
}

impl Ring {
    /// Draws the ring while it turns: backdrop, ball, then the buttons.
    pub(crate) fn draw_turning(
        &self,
        canvas: &mut Canvas,
        assets: &mut Assets,
        ui: &Ui,
        turn: RingTurn,
    ) -> Result<()> {
        let balls = assets.image("menu_p00.akb")?;
        let sheet = assets.image("message_p.akb")?;
        let n = Self::BALL;
        let scale = turn.open.clamp(0.0, 1.0);
        // Scaled about the middle of the 302-pixel cell.
        let scaled = |canvas: &mut Canvas, row: u32, opacity: u8| {
            if scale <= 0.0 || opacity == 0 {
                return;
            }
            let half = n as f32 / 2.0;
            let size = n as f32 * scale;
            let x = Self::POS.0 as f32 + half - size / 2.0;
            let y = Self::POS.1 as f32 + half - size / 2.0;
            let corners = [[x, y], [x + size, y], [x, y + size]];
            canvas.draw_sprite(
                Some(&balls),
                (0, n * row, n, n),
                corners,
                [255, 255, 255, opacity],
                false,
            );
        };
        if !ui.ring_closed {
            scaled(canvas, Self::BACKDROP_ROW, (scale * 255.0) as u8);
        }
        scaled(canvas, Self::row(ui, bar::RING).min(2), 255);
        if ui.ring_closed {
            return Ok(());
        }
        let opacity = turn.button_opacity();
        for &(id, a, column) in &self.buttons {
            if matches!(id, bar::RING | bar::HIDE) {
                continue;
            }
            let (x, y) = turn.button_at((a.left, a.top));
            let c = Self::CELL;
            let part = (c * column, Self::SHEET_TOP + c * Self::row(ui, id), c, c);
            canvas.draw_part(&sheet, part, x, y, false, opacity);
        }
        Ok(())
    }
}

impl SheetTitle {
    pub(crate) fn load_apeiria(assets: &Assets) -> Result<Self> {
        let main_areas = area::parse(&assets.data("title.area")?)?;
        let extra_areas = area::parse(&assets.data("title2.area")?)?;
        // Area id, entry and sheet cell of each main entry; the bonus cell
        // is in the second block, 4 rows down.
        const MAIN: [(i32, usize, (u32, u32)); 6] = [
            (0, title::NEW_GAME, (0, 0)),
            (1, title::CONTINUE, (320, 0)),
            (2, title::LOAD, (160, 0)),
            (3, title::SETTINGS, (480, 0)),
            (4, title::EXTRAS, (0, 168)),
            (5, title::QUIT, (800, 0)),
        ];
        const EXTRAS: [(i32, usize, (u32, u32)); 4] = [
            (4, title::BACK, (0, 168)),
            (256, title::CG_MODE, (160, 168)),
            (257, title::SCENE_MODE, (320, 168)),
            (258, title::MUSIC_MODE, (480, 168)),
        ];
        let mut main = Vec::new();
        let mut extras = Vec::new();
        for (id, entry, cell) in MAIN {
            if let Some(a) = main_areas.iter().find(|a| a.id == id) {
                main.push(TitleCell::on_area(Some(entry), *a, cell, 42));
                // The extras page keeps the other main entries, disabled;
                // bonus stays live as the way back.
                if id != 4 {
                    extras.push(TitleCell::on_area(None, *a, cell, 42));
                }
            }
        }
        for (id, entry, cell) in EXTRAS {
            if let Some(a) = extra_areas.iter().find(|a| a.id == id) {
                extras.push(TitleCell::on_area(Some(entry), *a, cell, 42));
            }
        }
        Ok(Self {
            main,
            extras,
            sheet: "title_p.akb",
            localized: false,
            unlocks: &title::APEIRIA_UNLOCK,
            result: None,
            fade_ms: 0,
        })
    }
}

#[cfg(test)]
mod ring_tests {
    use super::*;

    #[test]
    fn the_buttons_fold_into_the_ball_and_come_back_out() {
        let place = (1007, 617);
        let at = |open, coming| RingTurn { open, coming }.button_at(place);
        assert_eq!(at(1.0, false), place);
        assert_eq!(at(0.0, false), RING_MIDDLE);
        assert_eq!(at(0.5, false), (1047, 607));
        assert_eq!(at(0.0, true), RING_MIDDLE);
        assert_eq!(at(1.0, true), place);
    }

    #[test]
    fn the_buttons_fade_in_only_as_they_unfold() {
        assert_eq!(
            RingTurn {
                open: 0.5,
                coming: false
            }
            .button_opacity(),
            255
        );
        assert_eq!(
            RingTurn {
                open: 0.0,
                coming: true
            }
            .button_opacity(),
            0
        );
        assert_eq!(
            RingTurn {
                open: 1.0,
                coming: true
            }
            .button_opacity(),
            255
        );
    }
}

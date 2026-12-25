//! The ordinary choice screen (`Select.2`, the program's `CNormalSelect`)
//! of 景の海のアペイリア and the games on its code, from the executables.
//!
//! Each option is a bar from `message_p.akb` (three state rows: normal,
//! hover, pressed), centred across the screen, the block centred in the
//! 508 pixels above the message window. The label is white (gray for an
//! option that cannot be taken), centred by an estimate of its width. The
//! layer fades in over 12 frames and takes no input meanwhile. With more
//! than four options the screen shows four to a page with a bar above and
//! one below (▲ and ▼) that turn it.

use silky_format::game::Title;

use crate::assets::Assets;
use crate::canvas::Canvas;
use crate::games::doukyuusei::select::{
    last_page, next_shown, page_range, paged, prev_shown, Hit, NEXT, PREV,
};
use crate::text::TextRenderer;
use crate::ui::{Button, Ui};
use crate::Result;

const SHEET: &str = "message_p.akb";
const TEXT_SIZE: f32 = 24.0;
/// The glyph's baseline below the top of the label's line.
const ASCENT: i32 = 21;
/// The fade-in of the layer, 12 frames of 16 ms.
pub const FADE_MS: u64 = 192;

/// The click sound (the OK sound, `/Config/Sound/OK`).
pub fn sound(title: Title) -> &'static str {
    match title {
        Title::Kotonatsu | Title::Kanoseka => "ses_001.wav",
        _ => "ses_001.ogg",
    }
}

/// What differs between the games.
#[derive(Debug, PartialEq)]
pub struct Bars {
    /// Top left of the state rows on the sheet.
    cell: (u32, u32),
    /// Height of the message window below the choices.
    window: i32,
    width: i32,
    height: i32,
    /// Space between two bars.
    gap: i32,
    /// Top of the bar above the options of a list with pages.
    paged_top: i32,
    /// The label's line below the bar's top.
    text_down: i32,
    /// Pixels the program counts for a full-width character of a label.
    counted: i32,
    /// How far right of that estimate the label's letters are seen.
    nudge: i32,
}

static APEIRIA: Bars = Bars {
    cell: (480, 424),
    window: 212,
    width: 537,
    height: 49,
    gap: 8,
    paged_top: 115,
    text_down: 11,
    counted: 26,
    nudge: 0,
};

static KANOSEKA: Bars = Bars {
    cell: (0, 450),
    window: 225,
    width: 690,
    height: 70,
    gap: 8,
    paged_top: 56,
    text_down: 23,
    counted: 24,
    nudge: 1,
};

static KOTONATSU: Bars = Bars {
    cell: (480, 424),
    window: 212,
    width: 780,
    height: 74,
    gap: 8,
    paged_top: 53,
    text_down: 25,
    counted: 24,
    nudge: 0,
};

impl Bars {
    pub fn of(title: Title) -> &'static Self {
        match title {
            Title::Kotonatsu => &KOTONATSU,
            Title::Kanoseka => &KANOSEKA,
            _ => &APEIRIA,
        }
    }

    fn pitch(&self) -> i32 {
        self.height + self.gap
    }

    fn left(&self) -> i32 {
        (1280 - self.width) / 2
    }

    /// The bars of a page and their tops, from the top of the screen down.
    fn tops(&self, count: usize, page: usize) -> Vec<(Hit, i32)> {
        let page = page.min(last_page(count));
        let range = page_range(count, page);
        let first = if paged(count) {
            self.paged_top + self.pitch()
        } else {
            (720 - self.window - self.pitch() * count as i32) / 2
        };
        let below = first + self.pitch() * range.len() as i32;
        let mut v: Vec<_> = range
            .enumerate()
            .map(|(row, i)| (Hit::Bar(i), first + self.pitch() * row as i32))
            .collect();
        if prev_shown(count, page) {
            v.insert(0, (Hit::Prev, self.paged_top));
        }
        if next_shown(count, page) {
            v.push((Hit::Next, below));
        }
        v
    }

    /// The bar under a point.
    pub fn hit(&self, ui: &Ui, x: i32, y: i32) -> Option<Button> {
        if ui.clock.saturating_sub(ui.choice_since) < FADE_MS {
            return None;
        }
        self.tops(ui.choices.len(), ui.choice_page)
            .into_iter()
            .find(|&(_, t)| {
                (self.left()..self.left() + self.width).contains(&x)
                    && (t..t + self.height).contains(&y)
            })
            .map(|(h, _)| button(h))
            .filter(|&b| ui.enabled(b))
    }

    /// Left edge of a label.
    fn text_left(&self, label: &str) -> i32 {
        let bytes: i32 = label
            .chars()
            .map(|c| if (c as u32) < 0x100 { 1 } else { 2 })
            .sum();
        self.left() + (self.width - bytes / 2 * self.counted) / 2 + self.nudge
    }

    pub fn draw(
        &self,
        canvas: &mut Canvas,
        assets: &mut Assets,
        ui: &Ui,
        text: Option<&TextRenderer>,
    ) -> Result<()> {
        let sheet = assets.image(SHEET)?;
        let since = ui.clock.saturating_sub(ui.choice_since);
        let alpha = (since.min(FADE_MS) * 255 / FADE_MS) as u8;
        for (h, top) in self.tops(ui.choices.len(), ui.choice_page) {
            let label = match h {
                Hit::Bar(i) => ui.choices[i].as_str(),
                Hit::Prev => "▲",
                Hit::Next => "▼",
            };
            let on = ui.enabled(button(h));
            let row = if on {
                (ui.state(button(h), true, false) as u32).min(2)
            } else {
                0
            };
            let (w, h) = (self.width as u32, self.height as u32);
            let part = (self.cell.0, self.cell.1 + h * row, w, h);
            canvas.draw_part(&sheet, part, self.left(), top, false, alpha);
            if let Some(tr) = text {
                let c = if on { 255 } else { 128 };
                tr.draw_bold_edged(
                    canvas,
                    label,
                    self.text_left(label) as f32,
                    (top + self.text_down + ASCENT) as f32,
                    TEXT_SIZE,
                    [c, c, c, alpha],
                    [0, 0, 0, alpha],
                );
            }
        }
        Ok(())
    }
}

fn button(h: Hit) -> Button {
    match h {
        Hit::Bar(i) => Button::Choice(i),
        Hit::Prev => Button::ChoicePage(PREV),
        Hit::Next => Button::ChoicePage(NEXT),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_stand_where_the_programs_put_them() {
        let tops = |b: &Bars, n, p| b.tops(n, p).iter().map(|t| t.1).collect::<Vec<_>>();
        assert_eq!(tops(&KOTONATSU, 3, 0), [131, 213, 295]);
        assert_eq!(tops(&APEIRIA, 2, 0), [197, 254]);
        assert_eq!(tops(&KANOSEKA, 2, 0), [169, 247]);
        // The first page of a long list has the bar below only.
        assert_eq!(tops(&KOTONATSU, 6, 0), [135, 217, 299, 381, 463]);
        assert_eq!(tops(&APEIRIA, 6, 1), [115, 172, 229]);
        assert_eq!(KOTONATSU.text_left("千歳と竜一郎"), 568);
    }
}

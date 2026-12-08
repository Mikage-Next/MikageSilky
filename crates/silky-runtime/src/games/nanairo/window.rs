//! The message window of なないろリンカネーション, from the executable.
//!
//! The window is the alpha mask in the top 199 rows of `meswaku.akb`,
//! filled with the window colour, on a layer at the top given by
//! `/Config/MesWnd/Pos` (521 in a new install). The buttons are cells of
//! the same sheet laid out over the click areas of `mes.area`, which are
//! relative to the window.

use silky_format::area::{self, Area};

use super::program::Program;
use super::toolbar;
use crate::assets::Assets;
use crate::render::Canvas;
use crate::text::TextRenderer;
use crate::ui::{Button, Ui};
use crate::Result;

/// Sheet of the window and its buttons.
pub const SHEET: &str = "meswaku.akb";
/// Top of the window on screen (`/Config/MesWnd/Pos` of a new install;
/// the window can be dragged up from here, see [`super::drag`]).
pub const TOP: i32 = 521;
/// Alpha mask of the window on the sheet.
pub const BAND: (u32, u32, u32, u32) = (0, 0, 1280, 199);

/// Window colour (red, green, blue of 268) and transparency (of 268) of a
/// new install; the executable scales each by 255 / 268.
pub const COLOUR: [u32; 3] = [19, 70, 133];
pub const ALPHA: u32 = 50;
pub const SCALE: u32 = 268;

/// Left of the text and the first line's baseline (measured under Wine:
/// glyph rows 618..637), the pen advance of a full-width character, the
/// line pitch and the line length.
///
/// The game starts every message with the text box at (256, 90) to
/// (1124, 186) on the window layer. A character is drawn, the pen moves on
/// by its width, and when the pen has reached the right edge the next
/// character starts a new line at the left edge. So a line holds 31
/// full-width characters (868 pixels from the left edge); there is no
/// word or line-start rule. The scripts break their lines by hand at 28
/// to 30 cells and show up to three lines to a message.
pub const TEXT_LEFT: f32 = 258.0;
pub const TEXT_BASELINE: f32 = 637.0;
pub const TEXT_CELL: f32 = 28.0;
pub const TEXT_LINE: f32 = 32.0;
pub const TEXT_COLUMNS: u32 = 31;
pub const TEXT_WIDTH: f32 = TEXT_COLUMNS as f32 * TEXT_CELL;

/// The click-wait mark: a 29 by 28 layer at x = 1050, 154 below the window
/// top. Its frames lie in two rows of the sheet from x = 691, 29 apart: a
/// triangle (11 frames, row y = 461) and a speaker (14 frames, row y = 433,
/// shown while a voice plays).
pub const WAIT_AT: (i32, i32) = (1050, TOP + 154);
const WAIT_X: u32 = 691;
const WAIT_W: u32 = 29;
const WAIT_H: u32 = 28;
const TRIANGLE: (u32, i32) = (461, 11);
const SPEAKER: (u32, i32) = (433, 14);

/// The animation of the click-wait mark. A timer steps it: the frames 0 to
/// 4 play in, 5 and 6 (triangle) or 5 to 8 (speaker) repeat, and when the
/// voice starts or stops the current picture plays out (triangle frames 7
/// to 10, speaker frames 9 to 13) before the other one plays in. Steps
/// are 100 ms, and 400 ms while repeating.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    frame: i32,
    phase: i32,
    speaker: i32,
    /// Sheet row and frame shown now.
    shown: (u32, i32),
    /// Clock time of the next step.
    due: u64,
}

impl Mark {
    /// A new message waits for a click at `clock`.
    pub fn new(clock: u64) -> Self {
        Self {
            frame: 0,
            phase: 0,
            speaker: -1,
            shown: (TRIANGLE.0, 0),
            due: clock,
        }
    }

    /// One step of the timer; returns the time to the next one.
    fn step(&mut self, voice: bool) -> u64 {
        let ((row, count), speaker) = if voice {
            if self.speaker == 0 && self.phase == 1 {
                self.phase = 2;
                self.frame = 7;
                (TRIANGLE, 1)
            } else if self.speaker == 0 || self.phase != 2 {
                (SPEAKER, 1)
            } else {
                (TRIANGLE, 1)
            }
        } else if self.speaker == 1 {
            if self.phase == 1 {
                self.phase = 2;
                self.frame = 9;
                (SPEAKER, 0)
            } else {
                (TRIANGLE, 0)
            }
        } else if self.phase == 2 {
            (SPEAKER, 0)
        } else {
            (TRIANGLE, 0)
        };
        self.speaker = speaker;
        self.shown = (row, self.frame);
        self.frame = (self.frame + 1) % count;
        match self.phase {
            0 => {
                if self.frame == 5 {
                    self.phase = 1;
                }
                100
            }
            1 => {
                let end = if voice { 9 } else { 7 };
                if self.frame == end {
                    self.frame = 5;
                }
                400
            }
            _ => {
                if self.frame == 0 {
                    self.phase = 0;
                    self.speaker = 1;
                }
                100
            }
        }
    }

    /// Brings the animation up to `clock` and gives the sheet cell to draw.
    pub fn at(&mut self, clock: u64, voice: bool) -> (u32, u32, u32, u32) {
        for _ in 0..64 {
            if clock < self.due {
                break;
            }
            self.due += self.step(voice);
        }
        if clock >= self.due {
            self.due = clock + 1;
        }
        let (row, f) = self.shown;
        (WAIT_X + WAIT_W * f as u32, row, WAIT_W, WAIT_H)
    }
}

/// The button layer's place: `x` on the screen and below the window top.
const BAR_AT: (i32, i32) = (828, 23);

/// One window button: the program's id, the click area on the screen, the
/// place of its picture, the sheet cell, the cell size and the state row
/// step. State rows are normal, hover, pressed and disabled.
#[derive(Clone, Copy, Debug)]
struct Spot {
    id: i32,
    area: Area,
    at: (i32, i32),
    cell: (u32, u32),
    size: (u32, u32),
    step: u32,
}

/// The window buttons.
pub struct Bar {
    buttons: Vec<Spot>,
    /// The wait mark's animation while a message waits.
    mark: std::cell::Cell<Option<Mark>>,
    /// How far the window was dragged from [`TOP`] (up is negative).
    shift: std::cell::Cell<i32>,
    /// The texts and the menu of the game's program.
    program: Program,
}

/// The program's table of the buttons: place on the button layer, sheet
/// cell and size. The pictures are placed from the layer, the clicks
/// from `mes.area`; the two agree but for the title button, whose
/// picture is one pixel right of its click area.
const CELLS: [((i32, i32), (u32, u32), (u32, u32)); 13] = [
    ((0, 0), (0, 433), (77, 22)),
    ((79, 0), (77, 433), (77, 22)),
    ((158, 0), (154, 433), (77, 22)),
    ((237, 0), (231, 433), (77, 22)),
    ((316, 0), (308, 433), (77, 22)),
    ((398, 0), (646, 433), (45, 44)),
    ((251, 61), (1000, 199), (45, 44)),
    ((300, 61), (1045, 199), (45, 44)),
    ((349, 61), (1135, 199), (45, 44)),
    ((398, 61), (1090, 199), (45, 44)),
    ((300, 123), (511, 433), (45, 44)),
    ((349, 123), (556, 433), (45, 44)),
    ((398, 123), (601, 433), (45, 44)),
];

impl Bar {
    pub fn load(assets: &Assets) -> Result<Self> {
        let mut buttons = Vec::new();
        for a in area::parse(&assets.data("mes.area")?)? {
            let Some(&((lx, ly), cell, size)) =
                usize::try_from(a.id).ok().and_then(|i| CELLS.get(i))
            else {
                continue;
            };
            let mut area = a;
            area.top += TOP;
            area.bottom += TOP;
            buttons.push(Spot {
                id: a.id,
                area,
                at: (BAR_AT.0 + lx, TOP + BAR_AT.1 + ly),
                cell,
                size,
                step: size.1,
            });
        }
        Ok(Self {
            buttons,
            mark: std::cell::Cell::new(None),
            shift: std::cell::Cell::new(0),
            program: Program::of_folder(&assets.game().root),
        })
    }

    /// The game's program as read from the game folder.
    pub fn program(&self) -> &Program {
        &self.program
    }

    /// Moves the window (and its buttons) `shift` pixels from [`TOP`].
    pub fn set_shift(&self, shift: i32) {
        self.shift.set(shift);
    }

    /// A button's click area where the window is now.
    fn area(&self, c: &Spot) -> Area {
        let dy = self.shift.get();
        Area {
            top: c.area.top + dy,
            bottom: c.area.bottom + dy,
            ..c.area
        }
    }

    /// The button under a point: a greyed button is not there for the
    /// pointer (no hover, and a press is a click on the text).
    pub fn hit(&self, ui: &Ui, x: i32, y: i32) -> Option<Button> {
        self.buttons
            .iter()
            .find(|c| self.area(c).contains(x, y) && !toolbar::greyed(ui, c.id))
            .map(|c| Button::Bar(toolbar::bar_id(c.id)))
    }

    /// The middle of a button's click area, by the program's id.
    pub fn middle(&self, id: i32) -> Option<(i32, i32)> {
        self.buttons.iter().find(|c| c.id == id).map(|c| {
            let a = self.area(c);
            ((a.left + a.right) / 2, (a.top + a.bottom) / 2)
        })
    }

    /// The scene skip's picture over the whole screen.
    pub fn draw_skip(&self, canvas: &mut Canvas, assets: &mut Assets) -> Result<()> {
        let skip = assets.image(toolbar::SKIP_PICTURE)?;
        canvas.draw(&skip, 0, 0, false);
        Ok(())
    }

    pub fn draw(
        &self,
        canvas: &mut Canvas,
        assets: &mut Assets,
        ui: &Ui,
        text: Option<&TextRenderer>,
    ) -> Result<()> {
        let sheet = assets.image(SHEET)?;
        let dy = self.shift.get();
        for c in &self.buttons {
            let b = Button::Bar(toolbar::bar_id(c.id));
            let enabled = !toolbar::greyed(ui, c.id);
            let state = ui.state(b, enabled, toolbar::shown_on(ui, c.id)) as u32;
            let (sx, sy) = c.cell;
            let (w, h) = c.size;
            canvas.draw_part(
                &sheet,
                (sx, sy + c.step * state, w, h),
                c.at.0,
                c.at.1 + dy,
                false,
                255,
            );
        }
        // The click-wait mark, from the start of each wait.
        if ui.waiting {
            let mut mark = self.mark.get().unwrap_or_else(|| Mark::new(ui.clock));
            let cell = mark.at(ui.clock, ui.voice);
            self.mark.set(Some(mark));
            canvas.draw_part(&sheet, cell, WAIT_AT.0, WAIT_AT.1 + dy, false, 255);
        } else {
            self.mark.set(None);
        }
        // The balloon of the button under the pointer.
        if let Some((id, tip)) = self.tip_shown(ui) {
            let c = self.buttons.iter().find(|c| c.id == id).unwrap();
            let b = balloon(tip, self.area(c), TOP + dy);
            b.draw(canvas, &sheet, text, tip);
        }
        Ok(())
    }

    /// The button whose balloon shows, with its text: the one under the
    /// pointer, while the setting is on (`/Config/MesHelp/Enable`), until
    /// it is pressed. A greyed button is never under the pointer.
    pub fn tip_shown(&self, ui: &Ui) -> Option<(i32, &str)> {
        if !ui.tooltips || ui.window_hidden {
            return None;
        }
        let Some(Button::Bar(b)) = ui.hover else {
            return None;
        };
        let id = toolbar::program_id(b)?;
        if ui.nanairo.tip_off == Some(id) || toolbar::greyed(ui, id) {
            return None;
        }
        self.buttons.iter().find(|c| c.id == id)?;
        Some((id, self.program.tip(id)?))
    }
}

/// A button's balloon: a rounded box built from pieces of the window
/// sheet, with a point towards the button, and the text in white.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Balloon {
    /// Top left of the balloon's layer on the screen.
    pub x: i32,
    pub y: i32,
    /// The text's width and height.
    pub text_w: i32,
    pub text_h: i32,
    /// The balloon hangs below the button (pointing up): the window is
    /// too near the top of the screen for it to go above.
    pub below: bool,
}

/// Pieces of the balloon on the window sheet: the three rows (top edge,
/// middle, bottom edge) start at these sheet rows, each with a corner, a
/// 10 pixel middle piece and the other corner at these columns; the
/// points are the last two 10 x 16 pieces.
const TIP_ROWS: [(u32, u32); 3] = [(489, 11), (500, 10), (553, 11)];
const TIP_COLUMNS: [u32; 3] = [691, 703, 863];
const TIP_POINT_UP: (u32, u32) = (828, 564);
const TIP_POINT_DOWN: (u32, u32) = (838, 564);
/// The text: 16 pixel glyphs, 8 pixels for a narrow character, lines 18
/// apart.
const TIP_SIZE: f32 = 16.0;
const TIP_LINE: i32 = 18;

/// The width the balloon gives a character.
fn tip_advance(c: char) -> i32 {
    if c.is_ascii() {
        8
    } else {
        16
    }
}

/// Lays out the balloon of a button's text: the point is 5 pixels left
/// of the button's middle; the balloon goes above the button unless the
/// window's top is less than the balloon's height.
pub fn balloon(text: &str, area: Area, window_top: i32) -> Balloon {
    let lines: Vec<&str> = text.split('\n').collect();
    let text_w = lines
        .iter()
        .map(|l| l.chars().map(tip_advance).sum::<i32>())
        .max()
        .unwrap_or(0);
    let text_h = 16 + TIP_LINE * (lines.len() as i32 - 1);
    let height = text_h + 32;
    let below = window_top < height;
    let middle = area.left + (area.right - area.left) / 2;
    Balloon {
        x: middle - (text_w - 8) - 10,
        y: if below {
            area.bottom
        } else {
            area.top - height
        },
        text_w,
        text_h,
        below,
    }
}

impl Balloon {
    /// The whole layer's height, the point included.
    pub fn height(&self) -> i32 {
        self.text_h + 32
    }

    fn draw(
        &self,
        canvas: &mut Canvas,
        sheet: &std::sync::Arc<silky_format::akb::Image>,
        tr: Option<&TextRenderer>,
        text: &str,
    ) {
        let (x0, y0) = (self.x, self.y);
        let mut put = |sx: u32, sy: u32, w: u32, h: u32, x: i32, y: i32| {
            if w > 0 && h > 0 {
                canvas.draw_part(sheet, (sx, sy, w, h), x0 + x, y0 + y, false, 255);
            }
        };
        let middle_w = (self.text_w - 8).max(0);
        let middle_h = (self.height() - 38).max(0);
        let top = if self.below { 16 } else { 0 };
        // One row of pieces: corner, middle pieces, corner.
        let mut row = |sy: u32, h: u32, y: i32| {
            put(TIP_COLUMNS[0], sy, 12, h, 0, y);
            let mut x = 0;
            while x < middle_w {
                let w = (middle_w - x).min(10);
                put(TIP_COLUMNS[1], sy, w as u32, h, 12 + x, y);
                x += w;
            }
            put(TIP_COLUMNS[2], sy, 12, h, 12 + middle_w, y);
        };
        let [(edge, edge_h), (mid, _), (bottom, _)] = TIP_ROWS;
        row(edge, edge_h, top);
        let mut y = 0;
        while y < middle_h {
            let h = (middle_h - y).min(10);
            row(mid, h as u32, top + 11 + y);
            y += h;
        }
        row(bottom, edge_h, top + 11 + middle_h);
        let (point, py) = if self.below {
            (TIP_POINT_UP, 0)
        } else {
            (TIP_POINT_DOWN, top + 22 + middle_h)
        };
        put(point.0, point.1, 10, 16, middle_w, py);
        // The text, one character to a cell.
        let Some(tr) = tr else {
            return;
        };
        let ty = top + 8;
        for (i, line) in text.split('\n').enumerate() {
            let mut x = x0 + 8;
            let base = (y0 + ty + TIP_LINE * i as i32) as f32 + 14.0;
            for c in line.chars() {
                let mut buf = [0u8; 4];
                tr.draw_line(
                    canvas,
                    c.encode_utf8(&mut buf),
                    x as f32,
                    base,
                    TIP_SIZE,
                    [255; 4],
                );
                x += tip_advance(c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pictures sit on the button layer at (828, top + 23); all but
    /// the title button's match their click areas, which starts one pixel
    /// left of its picture.
    #[test]
    fn title_picture_is_one_pixel_right_of_its_area() {
        let place = |i: usize| (BAR_AT.0 + CELLS[i].0 .0, TOP + BAR_AT.1 + CELLS[i].0 .1);
        assert_eq!(place(10), (1128, 667));
        assert_eq!(place(0), (828, 544));
        assert_eq!(place(12), (1226, 667));
    }

    /// The save button's balloon (six wide characters) as recorded: a
    /// 112 x 48 layer from (768, 496), above the button, the point 5
    /// pixels left of the button's middle.
    #[test]
    fn balloon_place() {
        let save = Area {
            id: 0,
            left: 828,
            top: 544,
            right: 905,
            bottom: 566,
        };
        let b = balloon("一二三四五六", save, TOP);
        assert_eq!((b.x, b.y, b.text_w, b.height()), (768, 496, 96, 48));
        assert!(!b.below);
        // Two lines and narrow characters.
        let b = balloon("一二/三\n四", save, TOP);
        assert_eq!((b.text_w, b.text_h, b.height()), (56, 34, 66));
        // With the window dragged near the top, it hangs below.
        let high = Area {
            top: 30,
            bottom: 52,
            ..save
        };
        let b = balloon("一二", high, 7);
        assert!(b.below);
        assert_eq!(b.y, 52);
    }

    fn session() -> Option<crate::session::Session> {
        let folder = std::env::var("SILKY_NANAIRO").ok()?;
        let game = silky_format::game::Game::open(&folder).unwrap();
        let config = crate::host::Config {
            language: crate::assets::Language::Japanese,
            ..Default::default()
        };
        let mut s = crate::session::Session::new(game, config, None, "start.mes").unwrap();
        use crate::session::State;
        for _ in 0..10_000 {
            match s.state {
                State::Title => s.press(Button::Title(crate::ui::title::NEW_GAME)).unwrap(),
                State::Text if !s.log.is_empty() => break,
                State::Text => s.proceed().unwrap(),
                _ => {}
            }
            s.tick(100).unwrap();
        }
        s.tick(1).unwrap();
        Some(s)
    }

    /// The balloon shows at once on a button under the pointer while the
    /// setting is on; a press puts it away until the pointer leaves the
    /// button; a greyed button has none.
    #[test]
    fn balloon_shows_on_hover() {
        let Some(mut s) = session() else { return };
        let shown = |s: &crate::session::Session| {
            s.layout
                .nanairo_bar()
                .unwrap()
                .tip_shown(&s.ui)
                .map(|t| t.0)
        };
        let middle =
            |s: &crate::session::Session, i| s.layout.nanairo_bar().unwrap().middle(i).unwrap();
        assert_eq!(shown(&s), None);
        let (x, y) = middle(&s, toolbar::id::AUTO);
        s.pointer_move(x, y);
        assert_eq!(shown(&s), Some(toolbar::id::AUTO));
        // Its picture is drawn over the scene above the button.
        let f = s.frame().unwrap().rasterize();
        let b = balloon(
            s.nanairo_program().unwrap().tip(toolbar::id::AUTO).unwrap(),
            Area {
                id: 6,
                left: 1079,
                top: 84 + TOP,
                right: 1124,
                bottom: 128 + TOP,
            },
            TOP,
        );
        let px = |x: i32, y: i32| {
            let i = ((y as u32 * f.width + x as u32) * 4) as usize;
            [f.rgba[i], f.rgba[i + 1], f.rgba[i + 2]]
        };
        // The middle of the box is dark, its edge light.
        let inside = px(b.x + 10, b.y + 20);
        assert!(inside.iter().all(|&c| c < 80), "{inside:?}");
        // A press puts it away; leaving and coming back shows it again.
        s.press(Button::Bar(crate::ui::bar::AUTO)).unwrap();
        assert_eq!(shown(&s), None);
        s.pointer_move(x, y + 1);
        assert_eq!(shown(&s), None);
        s.pointer_move(10, 10);
        s.pointer_move(x, y);
        assert_eq!(shown(&s), Some(toolbar::id::AUTO));
        // Off with the setting.
        s.rt.system.settings.tooltips = false;
        s.tick(1).unwrap();
        assert_eq!(shown(&s), None);
        s.rt.system.settings.tooltips = true;
        s.tick(1).unwrap();
        // The quick load button is greyed with no quick save: no balloon.
        assert!(!s.ui.has_quick);
        let (x, y) = middle(&s, toolbar::id::QUICK_LOAD);
        s.pointer_move(x, y);
        assert_eq!(shown(&s), None);
    }

    /// A line of the scripts' longest length (30 cells) fits the box, a
    /// 32nd cell does not.
    #[test]
    fn line_length() {
        assert_eq!(TEXT_WIDTH, 868.0);
        assert!(30.0 * TEXT_CELL <= TEXT_WIDTH);
        assert!(32.0 * TEXT_CELL > TEXT_WIDTH);
    }

    fn frames(voice: impl Fn(u64) -> bool, until: u64) -> Vec<(u32, u32)> {
        let mut m = Mark::new(0);
        let mut out = Vec::new();
        let mut t = 0;
        while t <= until {
            let c = m.at(t, voice(t));
            let f = ((c.0 - WAIT_X) / WAIT_W, c.1);
            if out.last() != Some(&f) {
                out.push(f);
            }
            t += 20;
        }
        out
    }

    /// Without a voice: the triangle plays in, then frames 5 and 6 repeat.
    #[test]
    fn triangle() {
        let f = frames(|_| false, 2000);
        let rows: Vec<u32> = f.iter().map(|x| x.0).collect();
        assert_eq!(&rows[..9], &[0, 1, 2, 3, 4, 5, 6, 5, 6]);
        assert!(f.iter().all(|x| x.1 == 461));
    }

    /// A voice that ends switches the speaker for the triangle through the
    /// speaker's play-out.
    #[test]
    fn speaker_ends() {
        let f = frames(|t| t < 1500, 4000);
        assert!(f.iter().any(|x| x.1 == 433));
        assert!(f.contains(&(13, 433)));
        assert_eq!(f.last().map(|x| x.1), Some(461));
    }
}
